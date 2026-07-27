import type { TeamRun, TeamRunParticipant } from "./types";

/** A follow-up starts a new run, but remains in the existing Leader conversation. */
export function resolveContinuationLeaderThreadId(
  run: TeamRun,
  participant: TeamRunParticipant,
): string {
  if (participant.role !== "leader") {
    throw new Error("只有 Leader 会话可以继续派发团队任务");
  }
  if (!run.leaderThreadId || participant.threadId !== run.leaderThreadId) {
    throw new Error("Leader 会话绑定已失效，请从团队主会话继续");
  }
  return run.leaderThreadId;
}

/** Preserve a returning Worker's Codex context across Leader dispatch cycles. */
export function resolveContinuationWorkerThreadId(
  run: TeamRun,
  memberId: string,
): string | null {
  const participant = run.participants.find(
      (participant) =>
        participant.role === "worker" &&
        participant.memberId === memberId &&
        Boolean(participant.threadId),
    );
  if (
    participant?.status === "failed" &&
    participant.lastError?.toLowerCase().includes("thread not found")
  ) {
    return null;
  }
  return participant?.threadId ?? null;
}
