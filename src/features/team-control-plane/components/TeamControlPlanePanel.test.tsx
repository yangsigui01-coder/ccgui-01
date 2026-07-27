/** @vitest-environment jsdom */
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("./TeamControlPlaneView", () => ({
  TeamControlPlaneView: ({ onLaunchTeam }: { onLaunchTeam?: (team: { id: string }) => void }) => (
    <div>
      control-plane-content
      <button type="button" onClick={() => onLaunchTeam?.({ id: "team-1" })}>
        发起会话
      </button>
    </div>
  ),
}));

import { TeamControlPlanePanel } from "./TeamControlPlanePanel";

describe("TeamControlPlanePanel", () => {
  it("renders in the current document and can be closed", () => {
    const onClose = vi.fn();
    render(<TeamControlPlanePanel onClose={onClose} />);

    expect(screen.getByRole("dialog", { name: "员工团队控制面" })).toBeTruthy();
    expect(screen.getByText("control-plane-content")).toBeTruthy();
    screen.getAllByRole("button", { name: "关闭员工团队控制面" })[1]?.click();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("forwards launch actions from the control plane", () => {
    const onLaunchTeam = vi.fn();
    render(<TeamControlPlanePanel onClose={vi.fn()} onLaunchTeam={onLaunchTeam as never} />);

    screen.getByRole("button", { name: "发起会话" }).click();

    expect(onLaunchTeam).toHaveBeenCalledWith({ id: "team-1" });
  });
});
