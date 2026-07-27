import { createPortal } from "react-dom";
import X from "lucide-react/dist/esm/icons/x";
import { TeamControlPlaneView } from "./TeamControlPlaneView";
import type { ControlPlaneTeam } from "../types";

type TeamControlPlanePanelProps = {
  onClose: () => void;
  onLaunchTeam?: (team: ControlPlaneTeam) => void;
};

export function TeamControlPlanePanel({ onClose, onLaunchTeam }: TeamControlPlanePanelProps) {
  if (typeof document === "undefined") return null;

  return createPortal(
    <div className="team-control-plane-overlay" role="dialog" aria-modal="true" aria-label="员工团队控制面">
      <button
        type="button"
        className="team-control-plane-overlay__backdrop"
        aria-label="关闭员工团队控制面"
        onClick={onClose}
      />
      <section className="team-control-plane-overlay__surface">
        <button
          type="button"
          className="team-control-plane-overlay__close"
          aria-label="关闭员工团队控制面"
          title="关闭"
          onClick={onClose}
        >
          <X aria-hidden size={18} />
        </button>
        <TeamControlPlaneView onLaunchTeam={onLaunchTeam} />
      </section>
    </div>,
    document.body,
  );
}
