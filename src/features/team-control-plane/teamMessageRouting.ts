import type { ActiveTeamRunState } from "./teamRunUiStore";
import type { TeamRun, TeamRunParticipant } from "./types";

export type TeamComposerRoute = {
  kind: "leader_dispatch" | "worker_direct";
  run: TeamRun;
  participant: TeamRunParticipant;
};

export function resolveTeamComposerRoute(
  active: ActiveTeamRunState | null,
  workspaceId: string | null | undefined,
  threadId: string | null | undefined,
): TeamComposerRoute | null {
  if (!active || !workspaceId || !threadId) return null;
  if (active.run.workspaceId !== workspaceId) return null;

  const participant =
    active.run.participants.find((candidate) => candidate.threadId === threadId) ??
    active.run.participants.find(
      (candidate) => candidate.id === active.run.activeParticipantId,
    );
  if (!participant) return null;

  return {
    kind: participant.role === "leader" ? "leader_dispatch" : "worker_direct",
    run: active.run,
    participant,
  };
}
