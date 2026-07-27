import { describe, expect, it, vi } from "vitest";
import { startFreshTeamThread } from "./teamThreadProvisioning";

describe("startFreshTeamThread", () => {
  it("starts a new hidden Worker thread for every TeamRun instead of reusing history", async () => {
    const startThreadForWorkspace = vi
      .fn()
      .mockResolvedValueOnce("worker-thread-run-1")
      .mockResolvedValueOnce("worker-thread-run-2");

    const first = await startFreshTeamThread(startThreadForWorkspace, {
      workspaceId: "ws-1",
      sessionPurpose: "team-worker:run-1:worker-1",
      visibility: "hidden",
      activate: false,
      failureMessage: "无法创建 Worker 会话：写作",
    });
    const second = await startFreshTeamThread(startThreadForWorkspace, {
      workspaceId: "ws-1",
      sessionPurpose: "team-worker:run-2:worker-1",
      visibility: "hidden",
      activate: false,
      failureMessage: "无法创建 Worker 会话：写作",
    });

    expect(first).toBe("worker-thread-run-1");
    expect(second).toBe("worker-thread-run-2");
    expect(startThreadForWorkspace).toHaveBeenCalledTimes(2);
    expect(startThreadForWorkspace).toHaveBeenNthCalledWith(2, "ws-1", {
      engine: "codex",
      activate: false,
      autoSession: {
        sessionPurpose: "team-worker:run-2:worker-1",
        visibility: "hidden",
        ownerFeature: "team-control-plane",
        createdBy: "user",
        autoArchive: false,
      },
    });
  });
});
