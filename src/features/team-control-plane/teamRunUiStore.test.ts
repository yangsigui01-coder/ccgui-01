import { describe, expect, it } from "vitest";
import type { TeamControlPlaneSnapshot, TeamRun } from "./types";
import { findTeamRunForThread } from "./teamRunUiStore";

function makeRun(overrides: Partial<TeamRun> = {}): TeamRun {
  return {
    id: "run_1",
    teamId: "team_1",
    workspaceId: "workspace_1",
    objective: "Ship the feature",
    status: "running",
    leaderThreadId: "thread_leader",
    activeParticipantId: "participant_leader",
    participants: [
      {
        id: "participant_leader",
        memberId: "member_leader",
        memberName: "Delivery lead",
        role: "leader",
        threadId: "thread_leader",
        sessionId: null,
        status: "running",
        sequence: 1,
        lastMessageAt: null,
        lastError: null,
      },
      {
        id: "participant_worker",
        memberId: "member_worker",
        memberName: "Engineer",
        role: "worker",
        threadId: "thread_worker",
        sessionId: null,
        status: "idle",
        sequence: 0,
        lastMessageAt: null,
        lastError: null,
      },
    ],
    createdAt: "2026-07-27T00:00:00Z",
    updatedAt: "2026-07-27T00:00:00Z",
    ...overrides,
  };
}

function makeSnapshot(runs: TeamRun[]): TeamControlPlaneSnapshot {
  return {
    version: 2,
    dispatchCapability: "leader_orchestrated",
    teams: [],
    runs,
    updatedAt: "2026-07-27T00:00:00Z",
  };
}

describe("findTeamRunForThread", () => {
  it("restores a persisted team run for either the Leader or a Worker thread", () => {
    const run = makeRun();
    const snapshot = makeSnapshot([run]);

    expect(findTeamRunForThread(snapshot, "workspace_1", "thread_leader"))
      .toEqual({ run, participant: run.participants[0] });
    expect(findTeamRunForThread(snapshot, "workspace_1", "thread_worker"))
      .toEqual({ run, participant: run.participants[1] });
  });

  it("does not attach the participant strip to an unrelated workspace or thread", () => {
    const snapshot = makeSnapshot([makeRun()]);

    expect(findTeamRunForThread(snapshot, "workspace_2", "thread_worker")).toBeNull();
    expect(findTeamRunForThread(snapshot, "workspace_1", "ordinary_thread")).toBeNull();
  });

  it("prefers the most recently updated run when history contains a reused thread id", () => {
    const older = makeRun({ id: "run_old", updatedAt: "2026-07-27T00:00:00Z" });
    const newer = makeRun({ id: "run_new", updatedAt: "2026-07-27T01:00:00Z" });

    expect(findTeamRunForThread(
      makeSnapshot([older, newer]),
      "workspace_1",
      "thread_worker",
    )?.run.id).toBe("run_new");
  });
});
