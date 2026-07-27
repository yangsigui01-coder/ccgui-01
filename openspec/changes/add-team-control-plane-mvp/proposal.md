## Why

ccgui 已经能够通过 RuntimeManager、EngineManager 和 Codex App Server 管理单个工作区内的 Agent 会话，但还没有一个长期存在的团队控制面来表达“哪些数字员工属于同一团队、承担什么角色、有哪些待办任务、任务目前处于什么状态”。如果把 Team Mode 直接建立在 ACP 临时连接或 React 页面状态上，应用重启、Agent 切换和协议波动都会导致团队事实丢失。

第一版应扩展现有 `cc_gui_daemon`，建立独立于具体 Agent 协议的 Local Daemon / Control Plane。它先可靠管理团队状态，再在后续阶段把任务调度接入 Codex App Server、Claude CLI 或 ACP Adapter。

## Goals And Boundaries

- 在现有桌面 AppState 与 `cc_gui_daemon::DaemonState` 中复用同一个 Team Control Plane 领域实现。
- 支持创建/删除团队、添加/删除成员、创建任务和受控状态流转。
- 团队成员可以绑定现有 workspace、engine/runtime 和会话标识，但第一版不伪装为已完成自动派工。
- 使用版本化 JSON、原子写入和损坏文件备份，应用或 Daemon 重启后恢复状态。
- 提供 typed Tauri commands、Daemon RPC 和最小独立 UI，避免侵入现有 Kanban/Thread 主链。
- 不修改已安装 ccgui 应用、用户的 Codex/Claude 全局配置或既有会话。

## Non-Goals

- 不在第一版实现跨 Agent 的自动任务执行、复杂 DAG、聊天转发或自动重试。
- 不强制所有 Agent 走 ACP；Codex 的后续执行路径优先复用 App Server。
- 不新增云端服务、账号、远程同步或多用户权限系统。
- 不用 React root state 作为团队数据真相源。

## What Changes

- 新增 `team-control-plane` Rust domain，包含稳定类型、状态机、存储与管理器。
- 扩展桌面 `AppState` 和 `cc_gui_daemon::DaemonState`，由本地数据目录加载同一份控制面档案。
- 新增团队快照、团队/成员/任务 mutation commands，并在 command registry 注册。
- 扩展 Daemon JSON-RPC，使无桌面窗口的本地客户端也能读取和修改团队控制面。
- 新增前端 typed service、独立 feature 和最小团队控制面页面/入口。
- 增加 Rust/TypeScript 测试，覆盖输入校验、合法状态流转、原子恢复和跨层 payload。

## Capabilities

### New Capabilities

- `team-control-plane`: 提供与 Agent transport 解耦的本地团队、成员、任务生命周期和持久化控制面。

### Modified Capabilities

- （无）

## Impact

- Backend: `src-tauri/src/team_control_plane/**`, `state.rs`, `command_registry.rs`, `lib.rs`, `src/bin/cc_gui_daemon.rs` 与 Daemon RPC。
- Frontend: `src/services/tauri.ts`、新的 team control plane feature、导航入口与 locale/style。
- Persistence: app data 目录新增版本化 `team-control-plane.json`，不迁移现有 workspace/session 数据。
- Runtime: 第一版仅保存 runtime binding 和 dispatch readiness，不自动启动或停止现有 Agent runtime。

## Acceptance Criteria

- 用户能在源码版 UI 创建团队、添加成员、创建任务并更新任务状态。
- 非法 ID、空名称、重复成员与非法任务状态迁移被后端拒绝，并返回可读错误。
- 关闭并重新启动源码版后，团队、成员和任务仍然存在。
- 桌面 Tauri 与 `cc_gui_daemon` 使用相同领域模型和存储行为，不产生两套状态机。
- 快照明确显示 `dispatchCapability: manual`；第一版不得暗示任务已经被 Codex 自动执行。
- Codex、Claude/OpenCode 既有会话与 UI 回归测试保持通过。
