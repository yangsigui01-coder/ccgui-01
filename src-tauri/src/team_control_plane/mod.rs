mod dispatcher;
mod manager;
mod store;
pub(crate) mod types;

use std::sync::Arc;

use tauri::State;

pub(crate) use manager::TeamControlPlane;
pub(crate) use types::{
    AddTeamMemberInput, CreateTeamInput, CreateTeamTaskInput, SetTeamLeaderInput,
    StartTeamRunInput, TeamControlPlaneSnapshot, TeamRunStartResult, TransitionTeamTaskInput,
};

/// Team participant threads run inside ccgui's App Server process, where MCPs
/// that require the native Codex desktop host cannot finish starting. Keep the
/// override thread-local so ordinary chats and the user's global config remain
/// untouched.
pub(crate) fn team_thread_runtime_config(
    session_purpose: Option<&str>,
) -> Option<serde_json::Value> {
    let is_team_thread = session_purpose.map(str::trim).is_some_and(|purpose| {
        purpose.starts_with("team-leader:") || purpose.starts_with("team-worker:")
    });
    is_team_thread.then(|| {
        serde_json::json!({
            "mcp_servers": {
                "codex_mirror_v5_mcp": {
                    "command": "node",
                    "args": [],
                    "enabled": false
                }
            }
        })
    })
}

#[tauri::command]
pub(crate) async fn team_control_plane_snapshot(
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.snapshot()
}

#[tauri::command]
pub(crate) async fn team_create(
    input: CreateTeamInput,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.create_team(input)
}

#[tauri::command]
pub(crate) async fn team_delete(
    team_id: String,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.delete_team(&team_id)
}

#[tauri::command]
pub(crate) async fn team_member_add(
    team_id: String,
    input: AddTeamMemberInput,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.add_member(&team_id, input)
}

#[tauri::command]
pub(crate) async fn team_leader_set(
    team_id: String,
    input: SetTeamLeaderInput,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.set_leader(&team_id, input)
}

#[tauri::command]
pub(crate) async fn team_run_start(
    team_id: String,
    input: StartTeamRunInput,
    leader_thread_id: String,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamRunStartResult, String> {
    let (snapshot, run_id) = state
        .team_control_plane
        .start_run(&team_id, input, leader_thread_id)?;
    Ok(TeamRunStartResult { snapshot, run_id })
}

#[tauri::command]
pub(crate) async fn team_run_participant_bind(
    run_id: String,
    participant_id: String,
    thread_id: String,
    session_id: Option<String>,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.bind_participant_thread(
        &run_id,
        &participant_id,
        thread_id,
        session_id,
    )
}

#[tauri::command]
pub(crate) async fn team_run_execute(
    run_id: String,
    app: tauri::AppHandle,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    dispatcher::execute_team_run(&run_id, &app, &state).await
}

#[tauri::command]
pub(crate) async fn team_run_participant_select(
    run_id: String,
    participant_id: String,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state
        .team_control_plane
        .select_participant(&run_id, &participant_id)
}

#[tauri::command]
pub(crate) async fn team_member_remove(
    team_id: String,
    member_id: String,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.remove_member(&team_id, &member_id)
}

#[tauri::command]
pub(crate) async fn team_task_create(
    team_id: String,
    input: CreateTeamTaskInput,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state.team_control_plane.create_task(&team_id, input)
}

#[tauri::command]
pub(crate) async fn team_task_transition(
    team_id: String,
    task_id: String,
    input: TransitionTeamTaskInput,
    state: State<'_, crate::state::AppState>,
) -> Result<TeamControlPlaneSnapshot, String> {
    state
        .team_control_plane
        .transition_task(&team_id, &task_id, input)
}

pub(crate) fn shared_manager(data_dir: &Path) -> Arc<TeamControlPlane> {
    Arc::new(TeamControlPlane::new(data_dir))
}

use std::path::Path;

#[cfg(test)]
mod tests {
    use super::team_thread_runtime_config;

    #[test]
    fn team_threads_disable_ui_bound_codex_mirror_mcp() {
        assert!(team_thread_runtime_config(Some("ordinary-chat")).is_none());

        let config = team_thread_runtime_config(Some("team-leader:team-1"))
            .expect("team threads need isolated runtime config");
        assert_eq!(
            config["mcp_servers"]["codex_mirror_v5_mcp"]["enabled"],
            false
        );
        assert_eq!(
            config["mcp_servers"]["codex_mirror_v5_mcp"]["command"],
            "node"
        );
    }
}
