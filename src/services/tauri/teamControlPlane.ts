import { invoke } from "@tauri-apps/api/core";
import type {
  AddTeamMemberInput,
  CreateTeamInput,
  CreateTeamTaskInput,
  StartTeamRunInput,
  TeamControlPlaneSnapshot,
  TeamMemberEngine,
  TeamMemberTransport,
  TeamTaskStatus,
  TransitionTeamTaskInput,
} from "../../features/team-control-plane/types";

const ENGINES = new Set<TeamMemberEngine>(["codex", "claude", "opencode", "other"]);
const TRANSPORTS = new Set<TeamMemberTransport>([
  "codex_app_server",
  "direct_cli",
  "acp",
  "unassigned",
]);
const TASK_STATUSES = new Set<TeamTaskStatus>([
  "backlog",
  "ready",
  "in_progress",
  "blocked",
  "completed",
  "cancelled",
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNullableString(value: unknown): value is string | null {
  return typeof value === "string" || value === null;
}

function isTask(value: unknown): boolean {
  if (!isRecord(value)) return false;
  return (
    typeof value.id === "string" &&
    typeof value.title === "string" &&
    isNullableString(value.description) &&
    typeof value.status === "string" &&
    TASK_STATUSES.has(value.status as TeamTaskStatus) &&
    isNullableString(value.assigneeMemberId) &&
    isNullableString(value.assigneeLabel) &&
    isNullableString(value.workspaceId) &&
    isNullableString(value.runId) &&
    Array.isArray(value.events) &&
    typeof value.createdAt === "string" &&
    typeof value.updatedAt === "string"
  );
}

function isMember(value: unknown): boolean {
  if (!isRecord(value)) return false;
  return (
    typeof value.id === "string" &&
    typeof value.name === "string" &&
    typeof value.role === "string" &&
    (value.memberRole === "leader" || value.memberRole === "worker") &&
    isNullableString(value.jobDescription) &&
    typeof value.engine === "string" &&
    ENGINES.has(value.engine as TeamMemberEngine) &&
    typeof value.transport === "string" &&
    TRANSPORTS.has(value.transport as TeamMemberTransport) &&
    isNullableString(value.workspaceId) &&
    isNullableString(value.sessionId) &&
    isNullableString(value.runtimeId) &&
    isNullableString(value.model) &&
    isNullableString(value.effort) &&
    (value.accessMode === "read-only" || value.accessMode === "current" || value.accessMode === "full-access") &&
    typeof value.canExecute === "boolean" &&
    typeof value.createdAt === "string"
  );
}

function isParticipant(value: unknown): boolean {
  if (!isRecord(value)) return false;
  return (
    typeof value.id === "string" &&
    typeof value.memberId === "string" &&
    typeof value.memberName === "string" &&
    (value.role === "leader" || value.role === "worker") &&
    typeof value.threadId === "string" &&
    isNullableString(value.sessionId) &&
    ["idle", "running", "blocked", "completed", "failed", "stopped"].includes(String(value.status)) &&
    typeof value.sequence === "number" &&
    isNullableString(value.lastMessageAt) &&
    isNullableString(value.lastError)
  );
}

function isRun(value: unknown): boolean {
  if (!isRecord(value)) return false;
  return (
    typeof value.id === "string" &&
    typeof value.teamId === "string" &&
    typeof value.workspaceId === "string" &&
    typeof value.objective === "string" &&
    ["created", "running", "blocked", "completed", "failed", "stopped"].includes(String(value.status)) &&
    typeof value.leaderThreadId === "string" &&
    typeof value.activeParticipantId === "string" &&
    Array.isArray(value.participants) &&
    value.participants.every(isParticipant) &&
    typeof value.createdAt === "string" &&
    typeof value.updatedAt === "string"
  );
}

export function parseTeamControlPlaneSnapshot(value: unknown): TeamControlPlaneSnapshot {
  if (
    !isRecord(value) ||
    value.version !== 2 ||
    (value.dispatchCapability !== "manual" && value.dispatchCapability !== "leader_orchestrated") ||
    typeof value.updatedAt !== "string" ||
    !Array.isArray(value.teams) ||
    !Array.isArray(value.runs) ||
    !value.runs.every(isRun)
  ) {
    throw new Error("Team Control Plane returned an invalid snapshot");
  }
  for (const team of value.teams) {
    if (
      !isRecord(team) ||
      typeof team.id !== "string" ||
      typeof team.name !== "string" ||
      !isNullableString(team.description) ||
      !isNullableString(team.workspaceId) ||
      !isNullableString(team.leaderMemberId) ||
      !Array.isArray(team.members) ||
      !team.members.every(isMember) ||
      !Array.isArray(team.tasks) ||
      !team.tasks.every(isTask) ||
      typeof team.createdAt !== "string" ||
      typeof team.updatedAt !== "string"
    ) {
      throw new Error("Team Control Plane returned an invalid team payload");
    }
  }
  return value as TeamControlPlaneSnapshot;
}

async function invokeSnapshot(command: string, args?: Record<string, unknown>) {
  return parseTeamControlPlaneSnapshot(await invoke<unknown>(command, args));
}

export function getTeamControlPlaneSnapshot() {
  return invokeSnapshot("team_control_plane_snapshot");
}

export function createControlPlaneTeam(input: CreateTeamInput) {
  return invokeSnapshot("team_create", { input });
}

export function deleteControlPlaneTeam(teamId: string) {
  return invokeSnapshot("team_delete", { teamId });
}

export function addControlPlaneTeamMember(teamId: string, input: AddTeamMemberInput) {
  return invokeSnapshot("team_member_add", { teamId, input });
}

export function setControlPlaneTeamLeader(teamId: string, memberId: string) {
  return invokeSnapshot("team_leader_set", { teamId, input: { memberId } });
}

export type StartTeamRunResult = {
  snapshot: TeamControlPlaneSnapshot;
  runId: string;
};

export async function startControlPlaneTeamRun(
  teamId: string,
  input: StartTeamRunInput,
  leaderThreadId: string,
): Promise<StartTeamRunResult> {
  const value = await invoke<unknown>("team_run_start", {
    teamId,
    input,
    leaderThreadId,
  });
  if (!isRecord(value) || typeof value.runId !== "string") {
    throw new Error("Team Control Plane returned an invalid run payload");
  }
  return { snapshot: parseTeamControlPlaneSnapshot(value.snapshot), runId: value.runId };
}

export function bindControlPlaneParticipantThread(
  runId: string,
  participantId: string,
  threadId: string,
  sessionId?: string | null,
) {
  return invokeSnapshot("team_run_participant_bind", {
    runId,
    participantId,
    threadId,
    sessionId: sessionId ?? null,
  });
}

export function executeControlPlaneTeamRun(runId: string) {
  return invokeSnapshot("team_run_execute", { runId });
}

export function selectControlPlaneTeamParticipant(runId: string, participantId: string) {
  return invokeSnapshot("team_run_participant_select", { runId, participantId });
}

export function removeControlPlaneTeamMember(teamId: string, memberId: string) {
  return invokeSnapshot("team_member_remove", { teamId, memberId });
}

export function createControlPlaneTeamTask(teamId: string, input: CreateTeamTaskInput) {
  return invokeSnapshot("team_task_create", { teamId, input });
}

export function transitionControlPlaneTeamTask(
  teamId: string,
  taskId: string,
  input: TransitionTeamTaskInput,
) {
  return invokeSnapshot("team_task_transition", { teamId, taskId, input });
}
