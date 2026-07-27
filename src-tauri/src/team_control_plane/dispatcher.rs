use std::collections::HashSet;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use tauri::AppHandle;

use crate::engine::codex_prompt_service::run_codex_prompt_on_thread_sync;
use crate::state::AppState;

use super::types::{
    TeamControlPlaneSnapshot, TeamMember, TeamMemberAccessMode, TeamParticipantRole,
    TeamParticipantStatus, TeamRunStatus,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LeaderEnvelope {
    actions: Vec<LeaderAction>,
    #[allow(dead_code)]
    summary: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LeaderAction {
    member_id: String,
    title: String,
    instructions: String,
    #[serde(default)]
    acceptance_criteria: Vec<String>,
}

fn parse_leader_envelope(text: &str) -> Result<LeaderEnvelope, String> {
    let trimmed = text.trim();
    if let Ok(envelope) = serde_json::from_str::<LeaderEnvelope>(trimmed) {
        return Ok(envelope);
    }
    let start = trimmed
        .find('{')
        .ok_or("Leader did not return a JSON control envelope")?;
    let end = trimmed
        .rfind('}')
        .ok_or("Leader returned incomplete JSON")?;
    let envelope = serde_json::from_str::<LeaderEnvelope>(&trimmed[start..=end])
        .map_err(|error| format!("Invalid Leader control envelope: {error}"))?;
    Ok(envelope)
}

fn assigned_worker_statuses_are_terminal(statuses: &[TeamParticipantStatus]) -> bool {
    !statuses.is_empty()
        && statuses.iter().all(|status| {
            matches!(
                status,
                TeamParticipantStatus::Completed
                    | TeamParticipantStatus::Blocked
                    | TeamParticipantStatus::Failed
                    | TeamParticipantStatus::Stopped
            )
        })
}

fn access_mode(member: &TeamMember) -> String {
    match member.access_mode {
        TeamMemberAccessMode::ReadOnly => "read-only",
        TeamMemberAccessMode::Current => "current",
        TeamMemberAccessMode::FullAccess => "full-access",
    }
    .to_string()
}

fn bounded(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let result: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{result}\n…[truncated]")
    } else {
        result
    }
}

fn leader_turn_timeout() -> Duration {
    Duration::from_secs(90)
}

fn worker_turn_timeout() -> Duration {
    Duration::from_secs(900)
}

struct TeamTurnPrompt {
    visible_text: String,
    internal_instructions: String,
}

fn build_leader_dispatch_turn(objective: &str, worker_catalog: &str) -> TeamTurnPrompt {
    TeamTurnPrompt {
        visible_text: objective.to_string(),
        internal_instructions: format!(
            "You are the read-only Leader of an AI employee team. You must not edit files, run shell commands, or execute the project task yourself. Your only job is to understand the user's objective, split it into Worker assignments, define acceptance criteria, and supervise delivery.\n\nAvailable Workers:\n{}\n\nReturn ONLY this JSON shape (no markdown):\n{{\"actions\":[{{\"memberId\":\"exact member id\",\"title\":\"short title\",\"instructions\":\"concrete worker instructions\",\"acceptanceCriteria\":[\"criterion\"]}}],\"summary\":\"dispatch summary or clarification question\"}}\nUse only listed Worker memberIds. Never assign work to yourself. If the user's message is only a greeting or lacks an actionable objective, return an empty actions array and ask one concise clarification question in summary.",
            worker_catalog
        ),
    }
}

fn build_leader_review_turn(objective: &str, worker_reports: &str) -> TeamTurnPrompt {
    TeamTurnPrompt {
        visible_text: "团队成员已返回，Leader 正在验收本轮交付。".to_string(),
        internal_instructions: format!(
            "The Workers have returned. Stay read-only. Review their evidence against the original objective, identify failures or missing work, and give the user a concise delivery report. Do not claim work that lacks evidence.\n\nOriginal objective:\n{}\n\nWorker reports:\n{}",
            objective, worker_reports
        ),
    }
}

pub(crate) async fn execute_team_run(
    run_id: &str,
    app: &AppHandle,
    state: &AppState,
) -> Result<TeamControlPlaneSnapshot, String> {
    let (run, team) = state.team_control_plane.run_context(run_id)?;
    let leader = team
        .members
        .iter()
        .find(|member| team.leader_member_id.as_deref() == Some(member.id.as_str()))
        .cloned()
        .ok_or("Team Leader is not configured")?;
    let leader_participant = run
        .participants
        .iter()
        .find(|participant| participant.role == TeamParticipantRole::Leader)
        .cloned()
        .ok_or("Leader participant is missing")?;

    let workers = run
        .participants
        .iter()
        .filter(|participant| participant.role == TeamParticipantRole::Worker)
        .map(|participant| {
            let member = team.members.iter().find(|member| member.id == participant.member_id);
            json!({
                "memberId": participant.member_id,
                "name": participant.member_name,
                "jobDescription": member.and_then(|member| member.job_description.clone()).unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    if workers.is_empty() {
        state
            .team_control_plane
            .update_run_status(run_id, TeamRunStatus::Failed)?;
        return Err("A TeamRun needs at least one Worker".to_string());
    }
    if run
        .participants
        .iter()
        .any(|participant| participant.thread_id.starts_with("pending:"))
    {
        state
            .team_control_plane
            .update_run_status(run_id, TeamRunStatus::Blocked)?;
        return Err("Worker threads are not fully bound".to_string());
    }

    state.team_control_plane.update_participant_status(
        run_id,
        &leader_participant.id,
        TeamParticipantStatus::Running,
        None,
    )?;
    let worker_catalog = serde_json::to_string_pretty(&workers)
        .map_err(|error| format!("Unable to serialize worker catalog: {error}"))?;
    let leader_turn = build_leader_dispatch_turn(&run.objective, &worker_catalog);
    let leader_response = match run_codex_prompt_on_thread_sync(
        &run.workspace_id,
        &leader_participant.thread_id,
        &leader_turn.visible_text,
        Some(&leader_turn.internal_instructions),
        leader.model.clone(),
        leader.effort.clone(),
        Some("read-only".to_string()),
        leader_turn_timeout(),
        app,
        state,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            state.team_control_plane.update_participant_status(
                run_id,
                &leader_participant.id,
                TeamParticipantStatus::Failed,
                Some(error.clone()),
            )?;
            state
                .team_control_plane
                .update_run_status(run_id, TeamRunStatus::Failed)?;
            return Err(error);
        }
    };
    let envelope = match parse_leader_envelope(&leader_response) {
        Ok(envelope) => envelope,
        Err(error) => {
            state.team_control_plane.update_participant_status(
                run_id,
                &leader_participant.id,
                TeamParticipantStatus::Failed,
                Some(error.clone()),
            )?;
            state
                .team_control_plane
                .update_run_status(run_id, TeamRunStatus::Failed)?;
            return Err(error);
        }
    };
    if envelope.actions.is_empty() {
        state.team_control_plane.update_participant_status(
            run_id,
            &leader_participant.id,
            TeamParticipantStatus::Blocked,
            None,
        )?;
        return state
            .team_control_plane
            .update_run_status(run_id, TeamRunStatus::Blocked);
    }

    let assigned_worker_ids = envelope
        .actions
        .iter()
        .map(|action| action.member_id.clone())
        .collect::<HashSet<_>>();
    let mut reports = Vec::new();
    let mut worker_failures = 0usize;
    for action in envelope.actions {
        let participant = run
            .participants
            .iter()
            .find(|participant| {
                participant.role == TeamParticipantRole::Worker
                    && participant.member_id == action.member_id
            })
            .cloned()
            .ok_or_else(|| format!("Leader selected an unknown Worker: {}", action.member_id))?;
        let member = team
            .members
            .iter()
            .find(|member| member.id == participant.member_id)
            .cloned()
            .ok_or_else(|| format!("Worker configuration is missing: {}", participant.member_id))?;
        if !member.can_execute {
            reports.push(json!({
                "memberId": member.id,
                "name": member.name,
                "status": "rejected",
                "result": "Worker execution is disabled by policy"
            }));
            worker_failures += 1;
            continue;
        }
        state.team_control_plane.update_participant_status(
            run_id,
            &participant.id,
            TeamParticipantStatus::Running,
            None,
        )?;
        let criteria = if action.acceptance_criteria.is_empty() {
            "- Return concrete result evidence".to_string()
        } else {
            action
                .acceptance_criteria
                .iter()
                .map(|criterion| format!("- {criterion}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let worker_prompt = format!(
            "You are Worker '{}'. Your configured job is: {}\n\nThe Leader assigned this task:\nTitle: {}\nInstructions: {}\n\nAcceptance criteria:\n{}\n\nExecute only this assignment within your configured permissions. When finished, report: result summary, evidence, changed files/actions, remaining risks, and whether each criterion passed.",
            member.name,
            member.job_description.clone().unwrap_or_else(|| member.role.clone()),
            action.title,
            action.instructions,
            criteria,
        );
        match run_codex_prompt_on_thread_sync(
            &run.workspace_id,
            &participant.thread_id,
            &worker_prompt,
            None,
            member.model.clone(),
            member.effort.clone(),
            Some(access_mode(&member)),
            worker_turn_timeout(),
            app,
            state,
        )
        .await
        {
            Ok(result) => {
                state.team_control_plane.update_participant_status(
                    run_id,
                    &participant.id,
                    TeamParticipantStatus::Completed,
                    None,
                )?;
                reports.push(json!({
                    "memberId": member.id,
                    "name": member.name,
                    "status": "completed",
                    "result": bounded(&result, 12_000),
                }));
            }
            Err(error) => {
                worker_failures += 1;
                state.team_control_plane.update_participant_status(
                    run_id,
                    &participant.id,
                    TeamParticipantStatus::Failed,
                    Some(error.clone()),
                )?;
                reports.push(json!({
                    "memberId": member.id,
                    "name": member.name,
                    "status": "failed",
                    "result": error,
                }));
            }
        }
    }

    let (observed_run, _) = state.team_control_plane.run_context(run_id)?;
    let assigned_worker_statuses = observed_run
        .participants
        .iter()
        .filter(|participant| {
            participant.role == TeamParticipantRole::Worker
                && assigned_worker_ids.contains(&participant.member_id)
        })
        .map(|participant| participant.status)
        .collect::<Vec<_>>();
    if assigned_worker_statuses.len() != assigned_worker_ids.len()
        || !assigned_worker_statuses_are_terminal(&assigned_worker_statuses)
    {
        let error =
            "Leader cannot finish while an assigned Worker is still idle or running".to_string();
        state.team_control_plane.update_participant_status(
            run_id,
            &leader_participant.id,
            TeamParticipantStatus::Blocked,
            Some(error.clone()),
        )?;
        state
            .team_control_plane
            .update_run_status(run_id, TeamRunStatus::Blocked)?;
        return Err(error);
    }
    if assigned_worker_statuses
        .iter()
        .any(|status| *status != TeamParticipantStatus::Completed)
    {
        worker_failures += 1;
    }

    let reports_json = serde_json::to_string_pretty(&reports)
        .map_err(|error| format!("Unable to serialize Worker reports: {error}"))?;
    let review_turn = build_leader_review_turn(&run.objective, &reports_json);
    let review_result = run_codex_prompt_on_thread_sync(
        &run.workspace_id,
        &leader_participant.thread_id,
        &review_turn.visible_text,
        Some(&review_turn.internal_instructions),
        leader.model,
        leader.effort,
        Some("read-only".to_string()),
        leader_turn_timeout(),
        app,
        state,
    )
    .await;
    match review_result {
        Ok(_) => {
            state.team_control_plane.update_participant_status(
                run_id,
                &leader_participant.id,
                if worker_failures == 0 {
                    TeamParticipantStatus::Completed
                } else {
                    TeamParticipantStatus::Blocked
                },
                None,
            )?;
            state.team_control_plane.update_run_status(
                run_id,
                if worker_failures == 0 {
                    TeamRunStatus::Completed
                } else {
                    TeamRunStatus::Blocked
                },
            )
        }
        Err(error) => {
            state.team_control_plane.update_participant_status(
                run_id,
                &leader_participant.id,
                TeamParticipantStatus::Failed,
                Some(error.clone()),
            )?;
            state
                .team_control_plane
                .update_run_status(run_id, TeamRunStatus::Failed)?;
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        assigned_worker_statuses_are_terminal, build_leader_dispatch_turn,
        build_leader_review_turn, leader_turn_timeout, parse_leader_envelope,
        worker_turn_timeout,
    };
    use crate::team_control_plane::types::TeamParticipantStatus;

    #[test]
    fn leader_wait_is_bounded_without_shortening_worker_execution() {
        assert_eq!(leader_turn_timeout().as_secs(), 90);
        assert_eq!(worker_turn_timeout().as_secs(), 900);
    }

    #[test]
    fn parses_plain_leader_control_envelope() {
        let envelope = parse_leader_envelope(
            r#"{"actions":[{"memberId":"worker-1","title":"实现","instructions":"完成任务","acceptanceCriteria":["有证据"]}],"summary":"已派发"}"#,
        )
        .expect("valid envelope");

        assert_eq!(envelope.actions.len(), 1);
        assert_eq!(envelope.actions[0].member_id, "worker-1");
    }

    #[test]
    fn parses_json_from_markdown_fence_without_trusting_surrounding_text() {
        let envelope = parse_leader_envelope(
            "```json\n{\"actions\":[{\"memberId\":\"worker-2\",\"title\":\"测试\",\"instructions\":\"运行验收\"}],\"summary\":\"已派发\"}\n```",
        )
        .expect("fenced envelope");

        assert_eq!(envelope.actions[0].member_id, "worker-2");
        assert!(envelope.actions[0].acceptance_criteria.is_empty());
    }

    #[test]
    fn rejects_unknown_leader_control_fields() {
        let error = parse_leader_envelope(
            r#"{"actions":[],"summary":"bad","shellCommand":"rm -rf project"}"#,
        )
        .expect_err("unknown action fields must be rejected");

        assert!(error.contains("Invalid Leader control envelope"));
    }

    #[test]
    fn accepts_a_leader_clarification_that_assigns_no_worker() {
        let envelope = parse_leader_envelope(
            r#"{"actions":[],"summary":"请补充需要团队完成的具体任务"}"#,
        )
        .expect("a clarification is a valid blocked outcome");

        assert!(envelope.actions.is_empty());
        assert_eq!(envelope.summary, "请补充需要团队完成的具体任务");
    }

    #[test]
    fn leader_cannot_finish_while_an_assigned_worker_is_not_terminal() {
        assert!(!assigned_worker_statuses_are_terminal(&[
            TeamParticipantStatus::Completed,
            TeamParticipantStatus::Running,
        ]));
        assert!(!assigned_worker_statuses_are_terminal(&[
            TeamParticipantStatus::Idle,
        ]));
        assert!(assigned_worker_statuses_are_terminal(&[
            TeamParticipantStatus::Completed,
            TeamParticipantStatus::Blocked,
            TeamParticipantStatus::Failed,
        ]));
    }

    #[test]
    fn leader_turn_keeps_internal_control_context_out_of_visible_user_messages() {
        let dispatch = build_leader_dispatch_turn("测试目标", "[{\"memberId\":\"worker-1\"}]");
        assert_eq!(dispatch.visible_text, "测试目标");
        assert!(!dispatch.visible_text.contains("Available Workers"));
        assert!(dispatch.internal_instructions.contains("Available Workers"));

        let review = build_leader_review_turn("测试目标", "[{\"status\":\"completed\"}]");
        assert_eq!(
            review.visible_text,
            "团队成员已返回，Leader 正在验收本轮交付。"
        );
        assert!(!review.visible_text.contains("测试目标"));
        assert!(review
            .internal_instructions
            .contains("Original objective:\n测试目标"));
    }
}
