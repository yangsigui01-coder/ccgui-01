import { useSyncExternalStore } from "react";

export type TeamLaunchIntent = {
  teamId: string;
  teamName: string;
  description: string | null;
  leaderName: string;
  memberCount: number;
  requestedAt: number;
};

let currentIntent: TeamLaunchIntent | null = null;
const listeners = new Set<() => void>();

function emitChange() {
  for (const listener of listeners) {
    listener();
  }
}

export function getTeamLaunchIntent(): TeamLaunchIntent | null {
  return currentIntent;
}

export function setTeamLaunchIntent(intent: TeamLaunchIntent) {
  currentIntent = intent;
  emitChange();
}

export function clearTeamLaunchIntent() {
  if (!currentIntent) return;
  currentIntent = null;
  emitChange();
}

export function subscribeTeamLaunchIntent(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useTeamLaunchIntent() {
  return useSyncExternalStore(
    subscribeTeamLaunchIntent,
    getTeamLaunchIntent,
    () => null,
  );
}
