import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import {
  createControlPlaneTeam,
  getTeamControlPlaneSnapshot,
  parseTeamControlPlaneSnapshot,
} from "./teamControlPlane";

const snapshot = {
  version: 2,
  dispatchCapability: "leader_orchestrated",
  runs: [],
  teams: [
    {
      id: "team_1",
      name: "Product team",
      description: null,
      workspaceId: null,
      leaderMemberId: null,
      members: [],
      tasks: [],
      createdAt: "2026-07-27T00:00:00Z",
      updatedAt: "2026-07-27T00:00:00Z",
    },
  ],
  updatedAt: "2026-07-27T00:00:00Z",
};

describe("teamControlPlane service", () => {
  beforeEach(() => invokeMock.mockReset());

  it("routes typed commands and returns the authoritative snapshot", async () => {
    invokeMock.mockResolvedValue(snapshot);
    await expect(getTeamControlPlaneSnapshot()).resolves.toEqual(snapshot);
    expect(invokeMock).toHaveBeenCalledWith("team_control_plane_snapshot", undefined);

    await createControlPlaneTeam({ name: "Product team" });
    expect(invokeMock).toHaveBeenLastCalledWith("team_create", {
      input: { name: "Product team" },
    });
  });

  it("rejects malformed backend payloads at the boundary", () => {
    expect(() =>
      parseTeamControlPlaneSnapshot({ ...snapshot, dispatchCapability: "automatic" }),
    ).toThrow("invalid snapshot");
    expect(() =>
      parseTeamControlPlaneSnapshot({
        ...snapshot,
        teams: [{ ...snapshot.teams[0], members: [{ engine: "imaginary" }] }],
      }),
    ).toThrow("invalid team payload");
  });
});
