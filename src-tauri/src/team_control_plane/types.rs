use serde::{Deserialize, Serialize};

pub(crate) const TEAM_CONTROL_PLANE_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamControlPlaneDocument {
    pub(crate) version: u32,
    pub(crate) teams: Vec<Team>,
    #[serde(default)]
    pub(crate) runs: Vec<TeamRun>,
    pub(crate) updated_at: String,
}

impl TeamControlPlaneDocument {
    pub(crate) fn empty(now: String) -> Self {
        Self {
            version: TEAM_CONTROL_PLANE_VERSION,
            teams: Vec::new(),
            runs: Vec::new(),
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamControlPlaneSnapshot {
    pub(crate) version: u32,
    pub(crate) dispatch_capability: DispatchCapability,
    pub(crate) teams: Vec<Team>,
    #[serde(default)]
    pub(crate) runs: Vec<TeamRun>,
    pub(crate) updated_at: String,
}

impl From<TeamControlPlaneDocument> for TeamControlPlaneSnapshot {
    fn from(document: TeamControlPlaneDocument) -> Self {
        Self {
            version: document.version,
            dispatch_capability: DispatchCapability::LeaderOrchestrated,
            teams: document.teams,
            runs: document.runs,
            updated_at: document.updated_at,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DispatchCapability {
    Manual,
    LeaderOrchestrated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Team {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: Option<String>,
    #[serde(default)]
    pub(crate) workspace_id: Option<String>,
    #[serde(default)]
    pub(crate) leader_member_id: Option<String>,
    pub(crate) members: Vec<TeamMember>,
    pub(crate) tasks: Vec<TeamTask>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamMember {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) role: String,
    #[serde(default)]
    pub(crate) member_role: TeamMemberRole,
    #[serde(default)]
    pub(crate) job_description: Option<String>,
    pub(crate) engine: TeamMemberEngine,
    pub(crate) transport: TeamMemberTransport,
    pub(crate) workspace_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) runtime_id: Option<String>,
    #[serde(default)]
    pub(crate) model: Option<String>,
    #[serde(default)]
    pub(crate) effort: Option<String>,
    #[serde(default)]
    pub(crate) access_mode: TeamMemberAccessMode,
    #[serde(default = "default_can_execute")]
    pub(crate) can_execute: bool,
    pub(crate) created_at: String,
}

fn default_can_execute() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamMemberRole {
    Leader,
    Worker,
}

impl Default for TeamMemberRole {
    fn default() -> Self {
        Self::Worker
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TeamMemberAccessMode {
    ReadOnly,
    Current,
    FullAccess,
}

impl Default for TeamMemberAccessMode {
    fn default() -> Self {
        Self::Current
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TeamMemberEngine {
    Codex,
    Claude,
    Opencode,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamMemberTransport {
    CodexAppServer,
    DirectCli,
    Acp,
    Unassigned,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamTask {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) status: TeamTaskStatus,
    pub(crate) assignee_member_id: Option<String>,
    pub(crate) assignee_label: Option<String>,
    pub(crate) workspace_id: Option<String>,
    pub(crate) events: Vec<TeamTaskEvent>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    #[serde(default)]
    pub(crate) run_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamTaskStatus {
    Backlog,
    Ready,
    InProgress,
    Blocked,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamTaskEvent {
    pub(crate) from: Option<TeamTaskStatus>,
    pub(crate) to: TeamTaskStatus,
    pub(crate) note: Option<String>,
    pub(crate) observed_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamRunStatus {
    Created,
    Running,
    Blocked,
    Completed,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamParticipantRole {
    Leader,
    Worker,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeamParticipantStatus {
    Idle,
    Running,
    Blocked,
    Completed,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamRunParticipant {
    pub(crate) id: String,
    pub(crate) member_id: String,
    pub(crate) member_name: String,
    pub(crate) role: TeamParticipantRole,
    pub(crate) thread_id: String,
    #[serde(default)]
    pub(crate) session_id: Option<String>,
    pub(crate) status: TeamParticipantStatus,
    pub(crate) sequence: u32,
    #[serde(default)]
    pub(crate) last_message_at: Option<String>,
    #[serde(default)]
    pub(crate) last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamRun {
    pub(crate) id: String,
    pub(crate) team_id: String,
    pub(crate) workspace_id: String,
    pub(crate) objective: String,
    pub(crate) status: TeamRunStatus,
    pub(crate) leader_thread_id: String,
    pub(crate) active_participant_id: String,
    pub(crate) participants: Vec<TeamRunParticipant>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateTeamInput {
    pub(crate) name: String,
    pub(crate) description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AddTeamMemberInput {
    pub(crate) name: String,
    pub(crate) role: String,
    pub(crate) engine: TeamMemberEngine,
    pub(crate) transport: TeamMemberTransport,
    pub(crate) workspace_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) runtime_id: Option<String>,
    #[serde(default)]
    pub(crate) member_role: Option<TeamMemberRole>,
    #[serde(default)]
    pub(crate) job_description: Option<String>,
    #[serde(default)]
    pub(crate) model: Option<String>,
    #[serde(default)]
    pub(crate) effort: Option<String>,
    #[serde(default)]
    pub(crate) access_mode: Option<TeamMemberAccessMode>,
    #[serde(default)]
    pub(crate) can_execute: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SetTeamLeaderInput {
    pub(crate) member_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StartTeamRunInput {
    pub(crate) workspace_id: String,
    pub(crate) objective: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamRunStartResult {
    pub(crate) snapshot: TeamControlPlaneSnapshot,
    pub(crate) run_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateTeamTaskInput {
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) assignee_member_id: Option<String>,
    pub(crate) workspace_id: Option<String>,
    #[serde(default)]
    pub(crate) initial_status: Option<TeamTaskStatus>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TransitionTeamTaskInput {
    pub(crate) status: TeamTaskStatus,
    pub(crate) note: Option<String>,
}
