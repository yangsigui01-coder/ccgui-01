// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import {
  clearActiveTeamRun,
  setActiveTeamRun,
} from "../teamRunUiStore";
import type { TeamRun } from "../types";
import { TeamParticipantStrip } from "./TeamParticipantStrip";

vi.mock("../../../services/tauri/teamControlPlane", () => ({
  getTeamControlPlaneSnapshot: vi.fn(async () => ({
    version: 2,
    dispatchCapability: "leader_orchestrated",
    teams: [],
    runs: [],
    updatedAt: "2026-07-27T00:00:00Z",
  })),
  selectControlPlaneTeamParticipant: vi.fn(),
}));

const run: TeamRun = {
  id: "run-1",
  teamId: "team-1",
  workspaceId: "workspace-1",
  objective: "Ship",
  status: "running",
  leaderThreadId: "leader-thread",
  activeParticipantId: "worker-participant",
  participants: [
    {
      id: "leader-participant",
      memberId: "leader-member",
      memberName: "Delivery lead",
      role: "leader",
      threadId: "leader-thread",
      sessionId: null,
      status: "running",
      sequence: 1,
      lastMessageAt: null,
      lastError: null,
    },
    {
      id: "worker-participant",
      memberId: "worker-member",
      memberName: "Engineer",
      role: "worker",
      threadId: "worker-thread",
      sessionId: null,
      status: "completed",
      sequence: 1,
      lastMessageAt: null,
      lastError: null,
    },
  ],
  createdAt: "2026-07-27T00:00:00Z",
  updatedAt: "2026-07-27T00:00:00Z",
};

afterEach(() => {
  cleanup();
  clearActiveTeamRun();
});

describe("TeamParticipantStrip", () => {
  it("clearly labels the participant whose independent conversation is active", () => {
    setActiveTeamRun(run);
    render(<TeamParticipantStrip />);

    expect(screen.getByText("当前会话：Engineer · Worker")).toBeTruthy();
    const activeButton = screen.getByRole("button", {
      name: "Worker Engineer，completed，当前会话",
    });
    expect(activeButton.getAttribute("aria-current")).toBe("true");
    expect(activeButton.textContent).toContain("当前");
  });
});
