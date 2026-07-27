import { useEffect, useState } from "react";
import Bot from "lucide-react/dist/esm/icons/bot";
import CircleAlert from "lucide-react/dist/esm/icons/circle-alert";
import CircleCheck from "lucide-react/dist/esm/icons/circle-check";
import LoaderCircle from "lucide-react/dist/esm/icons/loader-circle";
import UserRoundCog from "lucide-react/dist/esm/icons/user-round-cog";
import {
  getTeamControlPlaneSnapshot,
  selectControlPlaneTeamParticipant,
} from "../../../services/tauri/teamControlPlane";
import {
  requestTeamParticipantNavigation,
  setActiveTeamRun,
  useActiveTeamRun,
} from "../teamRunUiStore";
import type { TeamRunParticipant } from "../types";
import "../team-run-strip.css";

function StatusIcon({ status }: { status: TeamRunParticipant["status"] }) {
  if (status === "running") return <LoaderCircle className="is-spinning" size={13} aria-hidden />;
  if (status === "completed") return <CircleCheck size={13} aria-hidden />;
  if (status === "failed" || status === "blocked") return <CircleAlert size={13} aria-hidden />;
  return null;
}

export function TeamParticipantStrip() {
  const active = useActiveTeamRun();
  const [selectingId, setSelectingId] = useState<string | null>(null);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    const refresh = async () => {
      try {
        const snapshot = await getTeamControlPlaneSnapshot();
        const run = snapshot.runs.find((candidate) => candidate.id === active.run.id);
        if (!cancelled && run) setActiveTeamRun(run);
      } catch {
        // Keep the last known participant state while the local service recovers.
      }
    };
    void refresh();
    const interval = window.setInterval(() => void refresh(), 1_500);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [active?.run.id]);

  if (!active) return null;
  const { run } = active;
  const selectedParticipant = run.participants.find(
    (participant) => participant.id === run.activeParticipantId,
  );

  const selectParticipant = async (participant: TeamRunParticipant) => {
    if (participant.threadId.startsWith("pending:")) return;
    setSelectingId(participant.id);
    try {
      const snapshot = await selectControlPlaneTeamParticipant(run.id, participant.id);
      const nextRun = snapshot.runs.find((candidate) => candidate.id === run.id);
      if (nextRun) setActiveTeamRun(nextRun);
      requestTeamParticipantNavigation({
        workspaceId: run.workspaceId,
        threadId: participant.threadId,
        participantId: participant.id,
      });
    } finally {
      setSelectingId(null);
    }
  };

  return (
    <div className="team-participant-strip" aria-label="团队成员会话">
      <div className="team-participant-strip__summary">
        <strong>团队运行</strong>
        <span data-status={run.status}>{run.status}</span>
        {selectedParticipant ? (
          <span className="team-participant-strip__current-session">
            当前会话：{selectedParticipant.memberName} · {selectedParticipant.role === "leader" ? "Leader" : "Worker"}
          </span>
        ) : null}
      </div>
      <div className="team-participant-strip__members">
        {run.participants.map((participant) => {
          const selected = participant.id === run.activeParticipantId;
          return (
            <button
              type="button"
              key={participant.id}
              className={selected ? "is-selected" : ""}
              disabled={selectingId === participant.id || participant.threadId.startsWith("pending:")}
              aria-pressed={selected}
              aria-current={selected ? "true" : undefined}
              aria-label={`${participant.role === "leader" ? "Leader" : "Worker"} ${participant.memberName}，${participant.status}${selected ? "，当前会话" : ""}`}
              onClick={() => void selectParticipant(participant)}
            >
              <span className="team-participant-strip__avatar">
                {participant.role === "leader" ? <UserRoundCog size={15} aria-hidden /> : <Bot size={15} aria-hidden />}
              </span>
              <span className="team-participant-strip__label">
                <strong>{participant.memberName}</strong>
                <small>{participant.role === "leader" ? "Leader" : "Worker"}</small>
              </span>
              {selected ? (
                <span className="team-participant-strip__current-badge" aria-hidden>
                  当前
                </span>
              ) : null}
              <StatusIcon status={participant.status} />
            </button>
          );
        })}
      </div>
    </div>
  );
}
