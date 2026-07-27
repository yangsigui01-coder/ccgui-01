import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import Bot from "lucide-react/dist/esm/icons/bot";
import CheckCircle2 from "lucide-react/dist/esm/icons/check-circle-2";
import CircleAlert from "lucide-react/dist/esm/icons/circle-alert";
import Plus from "lucide-react/dist/esm/icons/plus";
import Rocket from "lucide-react/dist/esm/icons/rocket";
import RefreshCw from "lucide-react/dist/esm/icons/refresh-cw";
import Trash2 from "lucide-react/dist/esm/icons/trash-2";
import Users from "lucide-react/dist/esm/icons/users";
import {
  addControlPlaneTeamMember,
  createControlPlaneTeam,
  createControlPlaneTeamTask,
  deleteControlPlaneTeam,
  getTeamControlPlaneSnapshot,
  removeControlPlaneTeamMember,
  setControlPlaneTeamLeader,
  transitionControlPlaneTeamTask,
} from "../../../services/tauri";
import type {
  AddTeamMemberInput,
  ControlPlaneTeam,
  TeamControlPlaneSnapshot,
  TeamTaskStatus,
} from "../types";
import "../team-control-plane.css";

const EMPTY_SNAPSHOT: TeamControlPlaneSnapshot = {
  version: 2,
  dispatchCapability: "leader_orchestrated",
  teams: [],
  runs: [],
  updatedAt: "",
};

const STATUS_LABELS: Record<TeamTaskStatus, string> = {
  backlog: "待整理",
  ready: "可开始",
  in_progress: "进行中",
  blocked: "受阻",
  completed: "已完成",
  cancelled: "已取消",
};

const NEXT_STATUSES: Record<TeamTaskStatus, TeamTaskStatus[]> = {
  backlog: ["ready", "cancelled"],
  ready: ["backlog", "in_progress", "cancelled"],
  in_progress: ["blocked", "completed", "cancelled"],
  blocked: ["in_progress", "cancelled"],
  completed: [],
  cancelled: [],
};

function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function TeamControlPlaneView({
  onLaunchTeam,
}: {
  onLaunchTeam?: (team: ControlPlaneTeam) => void;
}) {
  const [snapshot, setSnapshot] = useState<TeamControlPlaneSnapshot>(EMPTY_SNAPSHOT);
  const [selectedTeamId, setSelectedTeamId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const selectedTeam = useMemo(
    () =>
      snapshot.teams.find((team) => team.id === selectedTeamId) ??
      snapshot.teams[0] ??
      null,
    [selectedTeamId, snapshot.teams],
  );

  const acceptSnapshot = useCallback((next: TeamControlPlaneSnapshot, preferredId?: string) => {
    setSnapshot(next);
    setSelectedTeamId((current) => {
      const candidate = preferredId ?? current;
      if (candidate && next.teams.some((team) => team.id === candidate)) return candidate;
      return next.teams[0]?.id ?? null;
    });
  }, []);

  const reload = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      acceptSnapshot(await getTeamControlPlaneSnapshot());
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }, [acceptSnapshot]);

  useEffect(() => {
    void reload();
  }, [reload]);

  const mutate = useCallback(
    async (operation: () => Promise<TeamControlPlaneSnapshot>, preferredId?: string) => {
      setBusy(true);
      setError(null);
      try {
        acceptSnapshot(await operation(), preferredId);
      } catch (cause) {
        setError(errorMessage(cause));
      } finally {
        setBusy(false);
      }
    },
    [acceptSnapshot],
  );

  return (
    <main className="team-control-plane" aria-busy={loading || busy}>
      <header className="team-control-plane__hero">
        <div>
          <span className="team-control-plane__eyebrow">LOCAL DAEMON · CONTROL PLANE MVP</span>
          <h1>员工团队控制面</h1>
          <p>先把团队、数字员工和任务变成稳定的本地事实，再逐步接入 Codex App Server 自动派工。</p>
        </div>
        <div className="team-control-plane__status" data-mode={snapshot.dispatchCapability}>
          <CircleAlert aria-hidden size={18} />
          <div>
            <strong>{snapshot.dispatchCapability === "leader_orchestrated" ? "Leader 编排已启用" : "当前为手动调度"}</strong>
            <span>{snapshot.dispatchCapability === "leader_orchestrated" ? "Leader 负责派发，Worker 使用独立 Thread" : "等待团队 Leader 与 App Server Dispatcher"}</span>
          </div>
          <button
            type="button"
            className="is-primary team-control-plane__launch-button"
            disabled={loading || busy || !selectedTeam?.leaderMemberId}
            title={selectedTeam?.leaderMemberId ? `使用“${selectedTeam.name}”发起会话` : "请先选择团队并设置 Leader"}
            onClick={() => selectedTeam && onLaunchTeam?.(selectedTeam)}
          >
            <Rocket aria-hidden size={15} /> 发起会话
          </button>
          <button type="button" onClick={() => void reload()} disabled={loading || busy}>
            <RefreshCw aria-hidden size={15} /> 刷新
          </button>
        </div>
      </header>

      {error ? <div className="team-control-plane__error" role="alert">{error}</div> : null}

      <section className="team-control-plane__layout">
        <aside className="team-control-plane__rail">
          <CreateTeamForm
            disabled={busy}
            onCreate={(name, description) =>
              mutate(async () => {
                const next = await createControlPlaneTeam({ name, description });
                return next;
              })
            }
          />
          <div className="team-control-plane__team-list" aria-label="团队列表">
            {snapshot.teams.map((team) => (
              <button
                type="button"
                key={team.id}
                className={team.id === selectedTeam?.id ? "is-active" : ""}
                onClick={() => setSelectedTeamId(team.id)}
              >
                <Users aria-hidden size={17} />
                <span><strong>{team.name}</strong><small>{team.members.length} 员工 · {team.tasks.length} 任务</small></span>
              </button>
            ))}
          </div>
        </aside>

        <section className="team-control-plane__workspace">
          {loading ? (
            <div className="team-control-plane__empty">正在读取本地控制面…</div>
          ) : selectedTeam ? (
            <TeamWorkspace
              team={selectedTeam}
              disabled={busy}
              onDelete={() =>
                mutate(() => deleteControlPlaneTeam(selectedTeam.id))
              }
              onAddMember={(input) =>
                mutate(() => addControlPlaneTeamMember(selectedTeam.id, input), selectedTeam.id)
              }
              onRemoveMember={(memberId) =>
                mutate(
                  () => removeControlPlaneTeamMember(selectedTeam.id, memberId),
                  selectedTeam.id,
                )
              }
              onSetLeader={(memberId) =>
                mutate(
                  () => setControlPlaneTeamLeader(selectedTeam.id, memberId),
                  selectedTeam.id,
                )
              }
              onCreateTask={(title, description, assigneeMemberId) =>
                mutate(
                  () =>
                    createControlPlaneTeamTask(selectedTeam.id, {
                      title,
                      description,
                      assigneeMemberId,
                      initialStatus: "backlog",
                    }),
                  selectedTeam.id,
                )
              }
              onTransition={(taskId, status) =>
                mutate(
                  () =>
                    transitionControlPlaneTeamTask(selectedTeam.id, taskId, {
                      status,
                      note: "Updated from Team Control Plane UI",
                    }),
                  selectedTeam.id,
                )
              }
            />
          ) : (
            <div className="team-control-plane__empty">
              <Users aria-hidden size={32} />
              <h2>先创建你的第一个 AI 员工团队</h2>
              <p>例如“产品团队”，然后添加“顶级产品经理”并绑定 Codex App Server。</p>
            </div>
          )}
        </section>
      </section>
    </main>
  );
}

function CreateTeamForm({
  disabled,
  onCreate,
}: {
  disabled: boolean;
  onCreate: (name: string, description: string | null) => Promise<void>;
}) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    await onCreate(name, description.trim() || null);
    setName("");
    setDescription("");
  };
  return (
    <form className="team-control-plane__form" onSubmit={(event) => void submit(event)}>
      <strong>新建团队</strong>
      <input value={name} onChange={(event) => setName(event.target.value)} placeholder="团队名称" maxLength={120} />
      <textarea value={description} onChange={(event) => setDescription(event.target.value)} placeholder="团队目标（可选）" maxLength={4000} rows={2} />
      <button type="submit" disabled={disabled || !name.trim()}><Plus aria-hidden size={15} /> 创建团队</button>
    </form>
  );
}

function TeamWorkspace({
  team,
  disabled,
  onDelete,
  onAddMember,
  onRemoveMember,
  onSetLeader,
  onCreateTask,
  onTransition,
}: {
  team: ControlPlaneTeam;
  disabled: boolean;
  onDelete: () => Promise<void>;
  onAddMember: (input: AddTeamMemberInput) => Promise<void>;
  onRemoveMember: (memberId: string) => Promise<void>;
  onSetLeader: (memberId: string) => Promise<void>;
  onCreateTask: (title: string, description: string | null, assignee: string | null) => Promise<void>;
  onTransition: (taskId: string, status: TeamTaskStatus) => Promise<void>;
}) {
  return (
    <>
      <header className="team-control-plane__team-header">
        <div><span>TEAM</span><h2>{team.name}</h2><p>{team.description || "尚未填写团队目标"}</p></div>
        <button type="button" className="is-danger" disabled={disabled} onClick={() => void onDelete()}>
          <Trash2 aria-hidden size={15} /> 删除团队
        </button>
      </header>

      <div className="team-control-plane__columns">
        <section className="team-control-plane__panel">
          <header><Bot aria-hidden size={18} /><div><h3>数字员工</h3><span>角色、底层 Agent 与传输方式</span></div></header>
          <MemberForm disabled={disabled} onAdd={onAddMember} />
          <div className="team-control-plane__cards">
            {team.members.map((member) => (
              <article key={member.id} className="team-control-plane__member">
                <div className="team-control-plane__avatar">{member.name.slice(0, 1).toUpperCase()}</div>
                <div><strong>{member.name}</strong><p>{member.role}</p><small>{member.engine} · {member.transport.replaceAll("_", " ")}</small></div>
                <div className="team-control-plane__member-actions">
                  {team.leaderMemberId === member.id ? <span className="team-control-plane__leader-badge">Leader</span> : <button type="button" disabled={disabled} onClick={() => void onSetLeader(member.id)}>设为 Leader</button>}
                  <button type="button" aria-label={`删除 ${member.name}`} disabled={disabled || team.leaderMemberId === member.id} onClick={() => void onRemoveMember(member.id)}><Trash2 aria-hidden size={14} /></button>
                </div>
              </article>
            ))}
            {team.members.length === 0 ? <p className="team-control-plane__hint">还没有员工。建议先创建一名 Codex 产品经理。</p> : null}
          </div>
        </section>

        <section className="team-control-plane__panel">
          <header><CheckCircle2 aria-hidden size={18} /><div><h3>团队任务</h3><span>受控生命周期，不伪造自动执行</span></div></header>
          <TaskForm disabled={disabled} members={team.members} onCreate={onCreateTask} />
          <div className="team-control-plane__cards">
            {team.tasks.map((task) => (
              <article key={task.id} className="team-control-plane__task" data-status={task.status}>
                <div className="team-control-plane__task-title"><span>{STATUS_LABELS[task.status]}</span><strong>{task.title}</strong></div>
                {task.description ? <p>{task.description}</p> : null}
                <small>负责人：{task.assigneeLabel || "未分配"} · {task.events.length} 条事件</small>
                {NEXT_STATUSES[task.status].length > 0 ? (
                  <div className="team-control-plane__task-actions">
                    {NEXT_STATUSES[task.status].map((status) => (
                      <button type="button" key={status} disabled={disabled} onClick={() => void onTransition(task.id, status)}>{STATUS_LABELS[status]}</button>
                    ))}
                  </div>
                ) : null}
              </article>
            ))}
            {team.tasks.length === 0 ? <p className="team-control-plane__hint">创建一个任务，控制面会记录每次状态变化。</p> : null}
          </div>
        </section>
      </div>
    </>
  );
}

function MemberForm({ disabled, onAdd }: { disabled: boolean; onAdd: (input: AddTeamMemberInput) => Promise<void> }) {
  const [name, setName] = useState("");
  const [role, setRole] = useState("");
  const [engine, setEngine] = useState<AddTeamMemberInput["engine"]>("codex");
  const [transport, setTransport] = useState<AddTeamMemberInput["transport"]>("codex_app_server");
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim() || !role.trim()) return;
    await onAdd({ name, role, engine, transport });
    setName("");
    setRole("");
  };
  return (
    <form className="team-control-plane__form is-inline" onSubmit={(event) => void submit(event)}>
      <input value={name} onChange={(event) => setName(event.target.value)} placeholder="员工名称" maxLength={120} />
      <input value={role} onChange={(event) => setRole(event.target.value)} placeholder="岗位职责" maxLength={240} />
      <div className="team-control-plane__selects">
        <select value={engine} onChange={(event) => setEngine(event.target.value as AddTeamMemberInput["engine"])} aria-label="底层 Agent"><option value="codex">Codex</option><option value="claude">Claude</option><option value="opencode">OpenCode</option><option value="other">其他</option></select>
        <select value={transport} onChange={(event) => setTransport(event.target.value as AddTeamMemberInput["transport"])} aria-label="连接方式"><option value="codex_app_server">Codex App Server</option><option value="direct_cli">Direct CLI</option><option value="acp">ACP</option><option value="unassigned">暂不绑定</option></select>
      </div>
      <button type="submit" disabled={disabled || !name.trim() || !role.trim()}><Plus aria-hidden size={14} /> 添加员工</button>
    </form>
  );
}

function TaskForm({ disabled, members, onCreate }: { disabled: boolean; members: ControlPlaneTeam["members"]; onCreate: (title: string, description: string | null, assignee: string | null) => Promise<void> }) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [assignee, setAssignee] = useState("");
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!title.trim()) return;
    await onCreate(title, description.trim() || null, assignee || null);
    setTitle("");
    setDescription("");
  };
  return (
    <form className="team-control-plane__form is-inline" onSubmit={(event) => void submit(event)}>
      <input value={title} onChange={(event) => setTitle(event.target.value)} placeholder="任务标题" maxLength={120} />
      <textarea value={description} onChange={(event) => setDescription(event.target.value)} placeholder="完成标准或说明（可选）" maxLength={4000} rows={2} />
      <select value={assignee} onChange={(event) => setAssignee(event.target.value)} aria-label="任务负责人"><option value="">暂不分配</option>{members.map((member) => <option key={member.id} value={member.id}>{member.name}</option>)}</select>
      <button type="submit" disabled={disabled || !title.trim()}><Plus aria-hidden size={14} /> 创建任务</button>
    </form>
  );
}
