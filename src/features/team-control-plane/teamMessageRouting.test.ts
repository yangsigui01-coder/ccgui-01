import { describe, expect, it } from "vitest";
import type { TeamRun } from "./types";
import { resolveTeamComposerRoute } from "./teamMessageRouting";

const run: TeamRun = {
  id: "run_1",
  teamId: "team_1",
  workspaceId: "workspace_1",
  objective: "Initial objective",
  status: "completed",
  leaderThreadId: "thread_leader",
  activeParticipantId: "participant_leader",
  participants: [
    {
      id: "participant_leader",
      memberId: "member_leader",
      memberName: "Leader",
      role: "leader",
      threadId: "thread_leader",
      sessionId: null,
      status: "completed",
      sequence: 3,
      lastMessageAt: null,
      lastError: null,
    },
    {
      id: "participant_worker",
      memberId: "member_worker",
      memberName: "Writer",
      role: "worker",
      threadId: "thread_worker",
      sessionId: null,
      status: "idle",
      sequence: 1,
      lastMessageAt: null,
      lastError: null,
    },
  ],
  createdAt: "2026-07-27T00:00:00Z",
  updatedAt: "2026-07-27T00:00:00Z",
};

describe("resolveTeamComposerRoute", () => {
  it("routes a follow-up in the Leader thread into another dispatch cycle", () => {
    expect(resolveTeamComposerRoute({ run }, "workspace_1", "thread_leader"))
      .toEqual({ kind: "leader_dispatch", run, participant: run.participants[0] });
  });

  it("keeps a direct Worker message inside that Worker's independent thread", () => {
    expect(resolveTeamComposerRoute({ run }, "workspace_1", "thread_worker"))
      .toEqual({ kind: "worker_direct", run, participant: run.participants[1] });
  });

  it("uses the selected member when Codex canonicalized the visible thread id", () => {
    expect(resolveTeamComposerRoute({ run }, "workspace_1", "canonical_thread_alias"))
      .toEqual({ kind: "leader_dispatch", run, participant: run.participants[0] });
  });

  it("does not intercept conversations outside an active team surface", () => {
    expect(resolveTeamComposerRoute({ run }, "workspace_2", "thread_leader")).toBeNull();
    expect(resolveTeamComposerRoute(null, "workspace_1", "thread_leader")).toBeNull();
  });
});
