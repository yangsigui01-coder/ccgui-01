import { useSyncExternalStore } from "react";
import type {
  TeamControlPlaneSnapshot,
  TeamRun,
  TeamRunParticipant,
} from "./types";

export const TEAM_PARTICIPANT_SELECT_EVENT = "ccgui:team-participant-select";

export type ActiveTeamRunState = {
  run: TeamRun;
};

export type TeamRunThreadMatch = {
  run: TeamRun;
  participant: TeamRunParticipant;
};

let currentState: ActiveTeamRunState | null = null;
const listeners = new Set<() => void>();

function emitChange() {
  for (const listener of listeners) listener();
}

export function getActiveTeamRunState() {
  return currentState;
}

export function findTeamRunForThread(
  snapshot: TeamControlPlaneSnapshot,
  workspaceId: string | null | undefined,
  threadId: string | null | undefined,
): TeamRunThreadMatch | null {
  if (!workspaceId || !threadId) return null;

  return snapshot.runs
    .filter((run) => run.workspaceId === workspaceId)
    .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    .map((run) => ({
      run,
      participant: run.participants.find(
        (candidate) => candidate.threadId === threadId,
      ),
    }))
    .find(
      (match): match is TeamRunThreadMatch => Boolean(match.participant),
    ) ?? null;
}

export function setActiveTeamRun(run: TeamRun) {
  currentState = { run };
  emitChange();
}

export function clearActiveTeamRun() {
  if (!currentState) return;
  currentState = null;
  emitChange();
}

export function subscribeActiveTeamRun(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useActiveTeamRun() {
  return useSyncExternalStore(
    subscribeActiveTeamRun,
    getActiveTeamRunState,
    () => null,
  );
}

export function requestTeamParticipantNavigation(detail: {
  workspaceId: string;
  threadId: string;
  participantId: string;
}) {
  window.dispatchEvent(
    new CustomEvent(TEAM_PARTICIPANT_SELECT_EVENT, { detail }),
  );
}
