use std::path::Path;

use chrono::{SecondsFormat, Utc};
use uuid::Uuid;

use super::store::TeamControlPlaneStore;
use super::types::{
    AddTeamMemberInput, CreateTeamInput, CreateTeamTaskInput, SetTeamLeaderInput,
    StartTeamRunInput, Team, TeamControlPlaneSnapshot, TeamMember, TeamMemberAccessMode,
    TeamMemberRole, TeamParticipantRole, TeamParticipantStatus, TeamRun, TeamRunParticipant,
    TeamRunStatus, TeamTask, TeamTaskEvent, TeamTaskStatus, TransitionTeamTaskInput,
};

const MAX_NAME_LEN: usize = 120;
const MAX_ROLE_LEN: usize = 240;
const MAX_DESCRIPTION_LEN: usize = 4_000;
const MAX_BINDING_LEN: usize = 512;
const MAX_NOTE_LEN: usize = 2_000;
const MAX_OBJECTIVE_LEN: usize = 8_000;

#[derive(Debug, Clone)]
pub(crate) struct TeamControlPlane {
    store: TeamControlPlaneStore,
}

impl TeamControlPlane {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            store: TeamControlPlaneStore::new(data_dir),
        }
    }

    pub(crate) fn snapshot(&self) -> Result<TeamControlPlaneSnapshot, String> {
        self.store
            .read_or_recover(now_string)
            .map(TeamControlPlaneSnapshot::from)
    }

    pub(crate) fn create_team(
        &self,
        input: CreateTeamInput,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let name = required_text(input.name, "Team name", MAX_NAME_LEN)?;
        let description =
            optional_text(input.description, "Team description", MAX_DESCRIPTION_LEN)?;
        let timestamp = now_string();
        let team = Team {
            id: new_id("team"),
            name,
            description,
            workspace_id: None,
            leader_member_id: None,
            members: Vec::new(),
            tasks: Vec::new(),
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let (_, document) = self.store.mutate(now_string, move |document| {
            if document
                .teams
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&team.name))
            {
                return Err(format!("A team named '{}' already exists", team.name));
            }
            document.teams.push(team);
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn delete_team(&self, team_id: &str) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let original_len = document.teams.len();
            document.teams.retain(|team| team.id != team_id);
            if document.teams.len() == original_len {
                return Err(format!("Team not found: {team_id}"));
            }
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn add_member(
        &self,
        team_id: &str,
        input: AddTeamMemberInput,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let name = required_text(input.name, "Member name", MAX_NAME_LEN)?;
        let role = required_text(input.role, "Member role", MAX_ROLE_LEN)?;
        let job_description = optional_text(input.job_description, "Job description", MAX_DESCRIPTION_LEN)?
            .or_else(|| Some(role.clone()));
        let workspace_id = optional_text(input.workspace_id, "Workspace id", MAX_BINDING_LEN)?;
        let session_id = optional_text(input.session_id, "Session id", MAX_BINDING_LEN)?;
        let runtime_id = optional_text(input.runtime_id, "Runtime id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let member = TeamMember {
            id: new_id("member"),
            name,
            role,
            member_role: input.member_role.unwrap_or(TeamMemberRole::Worker),
            job_description,
            engine: input.engine,
            transport: input.transport,
            workspace_id,
            session_id,
            runtime_id,
            model: optional_text(input.model, "Member model", MAX_BINDING_LEN)?,
            effort: optional_text(input.effort, "Member effort", MAX_BINDING_LEN)?,
            access_mode: input.access_mode.unwrap_or_default(),
            can_execute: input.can_execute.unwrap_or(true),
            created_at: timestamp.clone(),
        };
        let (_, document) = self.store.mutate(now_string, move |document| {
            let team = find_team_mut(document, &team_id)?;
            if team
                .members
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&member.name))
            {
                return Err(format!(
                    "A member named '{}' already exists in this team",
                    member.name
                ));
            }
            team.members.push(member);
            team.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn set_leader(
        &self,
        team_id: &str,
        input: SetTeamLeaderInput,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let member_id = required_text(input.member_id, "Member id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let team = find_team_mut(document, &team_id)?;
            if !team.members.iter().any(|member| member.id == member_id) {
                return Err(format!("Member not found: {member_id}"));
            }
            for member in &mut team.members {
                let is_leader = member.id == member_id;
                member.member_role = if is_leader {
                    TeamMemberRole::Leader
                } else {
                    TeamMemberRole::Worker
                };
                member.can_execute = !is_leader;
                if is_leader {
                    member.access_mode = TeamMemberAccessMode::ReadOnly;
                }
            }
            team.leader_member_id = Some(member_id);
            team.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn start_run(
        &self,
        team_id: &str,
        input: StartTeamRunInput,
        leader_thread_id: String,
    ) -> Result<(TeamControlPlaneSnapshot, String), String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let workspace_id = required_text(input.workspace_id, "Workspace id", MAX_BINDING_LEN)?;
        let objective = required_text(input.objective, "Team objective", MAX_OBJECTIVE_LEN)?;
        let leader_thread_id = required_text(leader_thread_id, "Leader thread id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let run_id = new_id("run");
        let run_id_for_mutation = run_id.clone();
        let leader_thread_for_mutation = leader_thread_id.clone();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let (resolved_team_id, participants) = {
                let team = find_team_mut(document, &team_id)?;
                let leader_id = team
                    .leader_member_id
                    .clone()
                    .ok_or_else(|| "Team leader is not configured".to_string())?;
                let leader = team
                    .members
                    .iter()
                    .find(|member| member.id == leader_id)
                    .ok_or_else(|| format!("Leader member not found: {leader_id}"))?;
                let mut participants = Vec::with_capacity(team.members.len());
                participants.push(TeamRunParticipant {
                    id: new_id("participant"),
                    member_id: leader.id.clone(),
                    member_name: leader.name.clone(),
                    role: TeamParticipantRole::Leader,
                    thread_id: leader_thread_for_mutation.clone(),
                    session_id: None,
                    status: TeamParticipantStatus::Running,
                    sequence: 1,
                    last_message_at: Some(timestamp.clone()),
                    last_error: None,
                });
                for member in team.members.iter().filter(|member| member.id != leader_id) {
                    participants.push(TeamRunParticipant {
                        id: new_id("participant"),
                        member_id: member.id.clone(),
                        member_name: member.name.clone(),
                        role: TeamParticipantRole::Worker,
                        thread_id: format!("pending:{run_id_for_mutation}:{}", member.id),
                        session_id: None,
                        status: TeamParticipantStatus::Idle,
                        sequence: 0,
                        last_message_at: None,
                        last_error: None,
                    });
                }
                team.updated_at = timestamp.clone();
                (team.id.clone(), participants)
            };
            document.runs.push(TeamRun {
                id: run_id_for_mutation,
                team_id: resolved_team_id,
                workspace_id,
                objective,
                status: TeamRunStatus::Running,
                leader_thread_id: leader_thread_for_mutation,
                active_participant_id: participants[0].id.clone(),
                participants,
                created_at: timestamp.clone(),
                updated_at: timestamp.clone(),
            });
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok((document.into(), run_id))
    }

    pub(crate) fn bind_participant_thread(
        &self,
        run_id: &str,
        participant_id: &str,
        thread_id: String,
        session_id: Option<String>,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let run_id = required_text(run_id.to_string(), "Run id", MAX_BINDING_LEN)?;
        let participant_id = required_text(participant_id.to_string(), "Participant id", MAX_BINDING_LEN)?;
        let thread_id = required_text(thread_id, "Thread id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let run = document
                .runs
                .iter_mut()
                .find(|run| run.id == run_id)
                .ok_or_else(|| format!("Run not found: {run_id}"))?;
            let participant = run
                .participants
                .iter_mut()
                .find(|participant| participant.id == participant_id)
                .ok_or_else(|| format!("Participant not found: {participant_id}"))?;
            participant.thread_id = thread_id;
            participant.session_id = session_id;
            participant.sequence = participant.sequence.saturating_add(1);
            participant.status = TeamParticipantStatus::Idle;
            run.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn run_context(&self, run_id: &str) -> Result<(TeamRun, Team), String> {
        let run_id = required_text(run_id.to_string(), "Run id", MAX_BINDING_LEN)?;
        let snapshot = self.snapshot()?;
        let run = snapshot
            .runs
            .iter()
            .find(|run| run.id == run_id)
            .cloned()
            .ok_or_else(|| format!("Run not found: {run_id}"))?;
        let team = snapshot
            .teams
            .iter()
            .find(|team| team.id == run.team_id)
            .cloned()
            .ok_or_else(|| format!("Team not found: {}", run.team_id))?;
        Ok((run, team))
    }

    pub(crate) fn update_run_status(
        &self,
        run_id: &str,
        status: TeamRunStatus,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let run_id = required_text(run_id.to_string(), "Run id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let run = document
                .runs
                .iter_mut()
                .find(|run| run.id == run_id)
                .ok_or_else(|| format!("Run not found: {run_id}"))?;
            run.status = status;
            run.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn update_participant_status(
        &self,
        run_id: &str,
        participant_id: &str,
        status: TeamParticipantStatus,
        error: Option<String>,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let run_id = required_text(run_id.to_string(), "Run id", MAX_BINDING_LEN)?;
        let participant_id = required_text(participant_id.to_string(), "Participant id", MAX_BINDING_LEN)?;
        let error = optional_text(error, "Participant error", MAX_NOTE_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let run = document
                .runs
                .iter_mut()
                .find(|run| run.id == run_id)
                .ok_or_else(|| format!("Run not found: {run_id}"))?;
            let participant = run
                .participants
                .iter_mut()
                .find(|participant| participant.id == participant_id)
                .ok_or_else(|| format!("Participant not found: {participant_id}"))?;
            participant.status = status;
            participant.last_error = error;
            participant.last_message_at = Some(timestamp.clone());
            participant.sequence = participant.sequence.saturating_add(1);
            run.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn select_participant(
        &self,
        run_id: &str,
        participant_id: &str,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let run_id = required_text(run_id.to_string(), "Run id", MAX_BINDING_LEN)?;
        let participant_id = required_text(participant_id.to_string(), "Participant id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let run = document
                .runs
                .iter_mut()
                .find(|run| run.id == run_id)
                .ok_or_else(|| format!("Run not found: {run_id}"))?;
            if !run.participants.iter().any(|participant| participant.id == participant_id) {
                return Err(format!("Participant not found: {participant_id}"));
            }
            run.active_participant_id = participant_id;
            run.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn remove_member(
        &self,
        team_id: &str,
        member_id: &str,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let member_id = required_text(member_id.to_string(), "Member id", MAX_BINDING_LEN)?;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let team = find_team_mut(document, &team_id)?;
            if team.leader_member_id.as_deref() == Some(member_id.as_str()) {
                return Err("Remove or replace the team leader before deleting this member".to_string());
            }
            let original_len = team.members.len();
            team.members.retain(|member| member.id != member_id);
            if team.members.len() == original_len {
                return Err(format!("Member not found: {member_id}"));
            }
            for task in &mut team.tasks {
                if task.assignee_member_id.as_deref() == Some(member_id.as_str()) {
                    task.assignee_member_id = None;
                    task.updated_at = timestamp.clone();
                }
            }
            team.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn create_task(
        &self,
        team_id: &str,
        input: CreateTeamTaskInput,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let title = required_text(input.title, "Task title", MAX_NAME_LEN)?;
        let description =
            optional_text(input.description, "Task description", MAX_DESCRIPTION_LEN)?;
        let assignee_member_id = optional_text(
            input.assignee_member_id,
            "Assignee member id",
            MAX_BINDING_LEN,
        )?;
        let workspace_id = optional_text(input.workspace_id, "Workspace id", MAX_BINDING_LEN)?;
        let status = input.initial_status.unwrap_or(TeamTaskStatus::Backlog);
        if matches!(
            status,
            TeamTaskStatus::Completed | TeamTaskStatus::Cancelled
        ) {
            return Err("A new task cannot start in a terminal state".to_string());
        }
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let team = find_team_mut(document, &team_id)?;
            let assignee_label = match assignee_member_id.as_deref() {
                Some(member_id) => Some(
                    team.members
                        .iter()
                        .find(|member| member.id == member_id)
                        .ok_or_else(|| format!("Member not found: {member_id}"))?
                        .name
                        .clone(),
                ),
                None => None,
            };
            team.tasks.push(TeamTask {
                id: new_id("task"),
                title,
                description,
                status,
                assignee_member_id,
                assignee_label,
                workspace_id,
                events: vec![TeamTaskEvent {
                    from: None,
                    to: status,
                    note: Some("Task created".to_string()),
                    observed_at: timestamp.clone(),
                }],
                run_id: None,
                created_at: timestamp.clone(),
                updated_at: timestamp.clone(),
            });
            team.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }

    pub(crate) fn transition_task(
        &self,
        team_id: &str,
        task_id: &str,
        input: TransitionTeamTaskInput,
    ) -> Result<TeamControlPlaneSnapshot, String> {
        let team_id = required_text(team_id.to_string(), "Team id", MAX_BINDING_LEN)?;
        let task_id = required_text(task_id.to_string(), "Task id", MAX_BINDING_LEN)?;
        let note = optional_text(input.note, "Transition note", MAX_NOTE_LEN)?;
        let next_status = input.status;
        let timestamp = now_string();
        let (_, document) = self.store.mutate(now_string, move |document| {
            let team = find_team_mut(document, &team_id)?;
            let task = team
                .tasks
                .iter_mut()
                .find(|task| task.id == task_id)
                .ok_or_else(|| format!("Task not found: {task_id}"))?;
            if task.status == next_status {
                return Err(format!("Task is already in state {next_status:?}"));
            }
            if !is_valid_transition(task.status, next_status) {
                return Err(format!(
                    "Invalid task transition from {:?} to {:?}",
                    task.status, next_status
                ));
            }
            let previous_status = task.status;
            task.status = next_status;
            task.updated_at = timestamp.clone();
            task.events.push(TeamTaskEvent {
                from: Some(previous_status),
                to: next_status,
                note,
                observed_at: timestamp.clone(),
            });
            team.updated_at = timestamp.clone();
            document.updated_at = timestamp;
            Ok(())
        })?;
        Ok(document.into())
    }
}

fn find_team_mut<'a>(
    document: &'a mut super::types::TeamControlPlaneDocument,
    team_id: &str,
) -> Result<&'a mut Team, String> {
    document
        .teams
        .iter_mut()
        .find(|team| team.id == team_id)
        .ok_or_else(|| format!("Team not found: {team_id}"))
}

fn is_valid_transition(from: TeamTaskStatus, to: TeamTaskStatus) -> bool {
    use TeamTaskStatus::*;
    matches!(
        (from, to),
        (Backlog, Ready | Cancelled)
            | (Ready, Backlog | InProgress | Cancelled)
            | (InProgress, Blocked | Completed | Cancelled)
            | (Blocked, InProgress | Cancelled)
    )
}

fn required_text(value: String, label: &str, max_len: usize) -> Result<String, String> {
    let value = value.trim().to_string();
    if value.is_empty() {
        return Err(format!("{label} cannot be empty"));
    }
    if value.chars().count() > max_len {
        return Err(format!("{label} exceeds the {max_len} character limit"));
    }
    Ok(value)
}

fn optional_text(
    value: Option<String>,
    label: &str,
    max_len: usize,
) -> Result<Option<String>, String> {
    value
        .map(|value| required_text(value, label, max_len))
        .transpose()
}

fn now_string() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4().simple())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::team_control_plane::types::{
        AddTeamMemberInput, CreateTeamInput, CreateTeamTaskInput, TeamMemberEngine,
        TeamMemberTransport, TransitionTeamTaskInput,
    };

    fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ccgui-team-control-plane-{}", Uuid::new_v4()))
    }

    fn create_team(manager: &TeamControlPlane) -> String {
        let snapshot = manager
            .create_team(CreateTeamInput {
                name: "Product team".to_string(),
                description: Some("Local digital employees".to_string()),
            })
            .expect("create team");
        snapshot.teams[0].id.clone()
    }

    #[test]
    fn persists_team_and_member_bindings_across_manager_instances() {
        let dir = temp_dir();
        let manager = TeamControlPlane::new(&dir);
        let team_id = create_team(&manager);
        manager
            .add_member(
                &team_id,
                AddTeamMemberInput {
                    name: "Product manager".to_string(),
                    role: "Clarify and verify product work".to_string(),
                    engine: TeamMemberEngine::Codex,
                    transport: TeamMemberTransport::CodexAppServer,
                    workspace_id: Some("workspace-1".to_string()),
                    session_id: None,
                    runtime_id: None,
                    member_role: None,
                    job_description: None,
                    model: None,
                    effort: None,
                    access_mode: None,
                    can_execute: None,
                },
            )
            .expect("add member");

        let restored = TeamControlPlane::new(&dir).snapshot().expect("restore");
        assert_eq!(restored.teams.len(), 1);
        assert_eq!(restored.teams[0].members.len(), 1);
        assert_eq!(
            restored.teams[0].members[0].transport,
            TeamMemberTransport::CodexAppServer
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn enforces_task_state_machine_and_records_events() {
        let dir = temp_dir();
        let manager = TeamControlPlane::new(&dir);
        let team_id = create_team(&manager);
        let snapshot = manager
            .create_task(
                &team_id,
                CreateTeamTaskInput {
                    title: "Validate product scope".to_string(),
                    description: None,
                    assignee_member_id: None,
                    workspace_id: None,
                    initial_status: Some(TeamTaskStatus::Ready),
                },
            )
            .expect("create task");
        let task_id = snapshot.teams[0].tasks[0].id.clone();
        let snapshot = manager
            .transition_task(
                &team_id,
                &task_id,
                TransitionTeamTaskInput {
                    status: TeamTaskStatus::InProgress,
                    note: Some("User approved work".to_string()),
                },
            )
            .expect("start task");
        assert_eq!(snapshot.teams[0].tasks[0].events.len(), 2);
        let error = manager
            .transition_task(
                &team_id,
                &task_id,
                TransitionTeamTaskInput {
                    status: TeamTaskStatus::Backlog,
                    note: None,
                },
            )
            .expect_err("invalid transition must fail");
        assert!(error.contains("Invalid task transition"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn configures_one_leader_and_creates_isolated_run_participants() {
        let dir = temp_dir();
        let manager = TeamControlPlane::new(&dir);
        let team_id = create_team(&manager);
        let snapshot = manager
            .add_member(
                &team_id,
                AddTeamMemberInput {
                    name: "Leader".to_string(),
                    role: "Coordinate workers".to_string(),
                    engine: TeamMemberEngine::Codex,
                    transport: TeamMemberTransport::CodexAppServer,
                    workspace_id: None,
                    session_id: None,
                    runtime_id: None,
                    member_role: None,
                    job_description: None,
                    model: None,
                    effort: None,
                    access_mode: None,
                    can_execute: None,
                },
            )
            .expect("add leader");
        let leader_id = snapshot.teams[0].members[0].id.clone();
        manager
            .add_member(
                &team_id,
                AddTeamMemberInput {
                    name: "Engineer".to_string(),
                    role: "Implement tasks".to_string(),
                    engine: TeamMemberEngine::Codex,
                    transport: TeamMemberTransport::CodexAppServer,
                    workspace_id: None,
                    session_id: None,
                    runtime_id: None,
                    member_role: None,
                    job_description: None,
                    model: None,
                    effort: None,
                    access_mode: None,
                    can_execute: None,
                },
            )
            .expect("add worker");
        manager
            .set_leader(
                &team_id,
                super::super::types::SetTeamLeaderInput {
                    member_id: leader_id.clone(),
                },
            )
            .expect("set leader");
        let (snapshot, run_id) = manager
            .start_run(
                &team_id,
                super::super::types::StartTeamRunInput {
                    workspace_id: "workspace-1".to_string(),
                    objective: "Build product".to_string(),
                },
                "leader-thread".to_string(),
            )
            .expect("start run");
        let run = snapshot.runs.iter().find(|run| run.id == run_id).expect("run");
        assert_eq!(run.participants.len(), 2);
        assert_eq!(run.participants[0].role, super::super::types::TeamParticipantRole::Leader);
        assert!(run.participants.iter().any(|participant| participant.thread_id.starts_with("pending:")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn backs_up_corrupt_profile_before_clean_recovery() {
        let dir = temp_dir();
        let manager = TeamControlPlane::new(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(manager.store.path(), "{not-json").expect("write corrupt profile");

        let snapshot = manager.snapshot().expect("recover snapshot");
        assert!(snapshot.teams.is_empty());
        assert!(!manager.store.path().exists());
        let backup_count = std::fs::read_dir(&dir)
            .expect("read temp dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains("corrupted"))
            .count();
        assert_eq!(backup_count, 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
