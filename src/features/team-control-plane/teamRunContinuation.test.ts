import { describe, expect, it } from "vitest";
import {
  resolveContinuationLeaderThreadId,
  resolveContinuationWorkerThreadId,
} from "./teamRunContinuation";
import type { TeamRun, TeamRunParticipant } from "./types";

const leader: TeamRunParticipant = {
  id: "participant_leader",
  memberId: "member_leader",
  memberName: "Delivery lead",
  role: "leader",
  threadId: "thread_leader_original",
  sessionId: null,
  status: "completed",
  sequence: 1,
  lastMessageAt: null,
  lastError: null,
};

const run: TeamRun = {
  id: "run_1",
  teamId: "team_1",
  workspaceId: "workspace_1",
  objective: "Initial objective",
  status: "completed",
  leaderThreadId: leader.threadId,
  activeParticipantId: leader.id,
  participants: [
    leader,
    {
      id: "participant_writer",
      memberId: "member_writer",
      memberName: "Writer",
      role: "worker",
      threadId: "thread_writer_original",
      sessionId: null,
      status: "completed",
      sequence: 2,
      lastMessageAt: null,
      lastError: null,
    },
  ],
  createdAt: "2026-07-27T00:00:00Z",
  updatedAt: "2026-07-27T00:00:00Z",
};

describe("resolveContinuationLeaderThreadId", () => {
  it("reuses the current Leader thread for a follow-up dispatch cycle", () => {
    expect(resolveContinuationLeaderThreadId(run, leader)).toBe(
      "thread_leader_original",
    );
  });

  it("rejects using a Worker thread as the team continuation entry point", () => {
    expect(() =>
      resolveContinuationLeaderThreadId(run, {
        ...leader,
        role: "worker",
        threadId: "thread_worker",
      }),
    ).toThrow("Leader");
  });

  it("reuses the same Worker conversation for the same member in a follow-up cycle", () => {
    expect(resolveContinuationWorkerThreadId(run, "member_writer")).toBe(
      "thread_writer_original",
    );
  });

  it("creates a new Worker conversation only when the member has no prior team history", () => {
    expect(resolveContinuationWorkerThreadId(run, "member_researcher")).toBeNull();
  });

  it("does not retry a Worker thread that Codex has already reported as missing", () => {
    const missingThreadRun = {
      ...run,
      participants: run.participants.map((participant) =>
        participant.memberId === "member_writer"
          ? {
              ...participant,
              status: "failed" as const,
              lastError: "thread not found: thread_writer_original",
            }
          : participant,
      ),
    };

    expect(resolveContinuationWorkerThreadId(missingThreadRun, "member_writer")).toBeNull();
  });
});
