export type TeamDispatchCapability = "manual" | "leader_orchestrated";

export type TeamMemberEngine = "codex" | "claude" | "opencode" | "other";

export type TeamMemberTransport =
  | "codex_app_server"
  | "direct_cli"
  | "acp"
  | "unassigned";

export type TeamMemberRole = "leader" | "worker";
export type TeamMemberAccessMode = "read-only" | "current" | "full-access";
export type TeamRunStatus =
  | "created"
  | "running"
  | "blocked"
  | "completed"
  | "failed"
  | "stopped";
export type TeamParticipantRole = "leader" | "worker";
export type TeamParticipantStatus =
  | "idle"
  | "running"
  | "blocked"
  | "completed"
  | "failed"
  | "stopped";

export type TeamTaskStatus =
  | "backlog"
  | "ready"
  | "in_progress"
  | "blocked"
  | "completed"
  | "cancelled";

export type TeamTaskEvent = {
  from: TeamTaskStatus | null;
  to: TeamTaskStatus;
  note: string | null;
  observedAt: string;
};

export type TeamTask = {
  id: string;
  title: string;
  description: string | null;
  status: TeamTaskStatus;
  assigneeMemberId: string | null;
  assigneeLabel: string | null;
  workspaceId: string | null;
  events: TeamTaskEvent[];
  createdAt: string;
  updatedAt: string;
  runId: string | null;
};

export type TeamMember = {
  id: string;
  name: string;
  role: string;
  memberRole: TeamMemberRole;
  jobDescription: string | null;
  engine: TeamMemberEngine;
  transport: TeamMemberTransport;
  workspaceId: string | null;
  sessionId: string | null;
  runtimeId: string | null;
  model: string | null;
  effort: string | null;
  accessMode: TeamMemberAccessMode;
  canExecute: boolean;
  createdAt: string;
};

export type ControlPlaneTeam = {
  id: string;
  name: string;
  description: string | null;
  workspaceId: string | null;
  leaderMemberId: string | null;
  members: TeamMember[];
  tasks: TeamTask[];
  createdAt: string;
  updatedAt: string;
};

export type TeamRunParticipant = {
  id: string;
  memberId: string;
  memberName: string;
  role: TeamParticipantRole;
  threadId: string;
  sessionId: string | null;
  status: TeamParticipantStatus;
  sequence: number;
  lastMessageAt: string | null;
  lastError: string | null;
};

export type TeamRun = {
  id: string;
  teamId: string;
  workspaceId: string;
  objective: string;
  status: TeamRunStatus;
  leaderThreadId: string;
  activeParticipantId: string;
  participants: TeamRunParticipant[];
  createdAt: string;
  updatedAt: string;
};

export type TeamControlPlaneSnapshot = {
  version: 2;
  dispatchCapability: TeamDispatchCapability;
  teams: ControlPlaneTeam[];
  runs: TeamRun[];
  updatedAt: string;
};

export type CreateTeamInput = {
  name: string;
  description?: string | null;
};

export type AddTeamMemberInput = {
  name: string;
  role: string;
  engine: TeamMemberEngine;
  transport: TeamMemberTransport;
  workspaceId?: string | null;
  sessionId?: string | null;
  runtimeId?: string | null;
  memberRole?: TeamMemberRole;
  jobDescription?: string | null;
  model?: string | null;
  effort?: string | null;
  accessMode?: TeamMemberAccessMode;
  canExecute?: boolean;
};

export type StartTeamRunInput = {
  workspaceId: string;
  objective: string;
};

export type CreateTeamTaskInput = {
  title: string;
  description?: string | null;
  assigneeMemberId?: string | null;
  workspaceId?: string | null;
  initialStatus?: TeamTaskStatus | null;
};

export type TransitionTeamTaskInput = {
  status: TeamTaskStatus;
  note?: string | null;
};
