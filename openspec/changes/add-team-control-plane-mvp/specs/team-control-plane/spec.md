## ADDED Requirements

### Requirement: Persistent Local Team Ownership

系统 MUST 在本地 Daemon 控制面中持久化 Team、Member 和 Task，而不是依赖 React 页面状态或某个 Agent transport 的临时连接。

#### Scenario: create and restore a team

- **WHEN** 用户创建包含有效名称的团队
- **THEN** 后端 MUST 生成稳定且不透明的团队 ID
- **AND** MUST 原子保存版本化控制面文档
- **AND** 桌面应用或 Daemon 重启后 MUST 恢复同一团队、成员和任务

#### Scenario: desktop and daemon share domain behavior

- **WHEN** 桌面 Tauri command 或 Daemon RPC 修改团队状态
- **THEN** 两者 MUST 委托同一个领域实现与校验规则
- **AND** MUST NOT 维护彼此不兼容的状态机

### Requirement: Bounded Team Member Configuration

Member MUST 描述数字员工的角色和可选运行时绑定，但绑定声明不得被当作 Agent 已在线的证据。

#### Scenario: add a member with a Codex binding preference

- **WHEN** 用户向团队添加成员并选择 `codex_app_server` transport
- **THEN** 系统 MUST 保存其角色、engine、transport 及可选 workspace/session/runtime binding
- **AND** 快照 MUST 将这些字段表达为配置偏好
- **AND** MUST NOT 因保存配置而报告 Codex 已经执行任务

#### Scenario: invalid member input is rejected

- **WHEN** 成员名称为空、文本超过上限或 transport 值未知
- **THEN** 后端 MUST 拒绝 mutation 并返回可读错误
- **AND** 已持久化团队状态 MUST 保持不变

### Requirement: Explicit Task Lifecycle

Task 状态 MUST 只通过后端定义的合法转换改变，并保留可审计的转换事件。

#### Scenario: task follows a legal working transition

- **GIVEN** 一个处于 `ready` 的任务
- **WHEN** 用户将其转换到 `in_progress`
- **THEN** 系统 MUST 更新当前状态
- **AND** MUST 追加包含时间、from、to 和可选 note 的事件
- **AND** mutation MUST 返回最新完整快照

#### Scenario: terminal task rejects invalid transition

- **GIVEN** 一个处于 `completed` 或 `cancelled` 的任务
- **WHEN** 用户尝试在 MVP 中重新打开或转到其他状态
- **THEN** 后端 MUST 拒绝该转换
- **AND** MUST NOT 修改任务或事件历史

### Requirement: Safe Versioned Persistence

控制面存储 MUST 使用仓库既有 storage lock 与原子写入能力，并在损坏数据时保存证据。

#### Scenario: concurrent mutation uses latest persisted document

- **WHEN** 桌面和 Daemon 可能先后发起 mutation
- **THEN** mutation MUST 在 storage lock 内重新读取最新文档
- **AND** MUST 对最新状态应用修改后再原子写入

#### Scenario: corrupted profile is preserved

- **WHEN** 控制面 JSON 无法解析或 schema version 不受支持
- **THEN** 系统 MUST 将原始文件保存为带时间戳的损坏备份
- **AND** MAY 返回一个干净的版本 1 快照
- **AND** MUST NOT 静默覆盖损坏证据

### Requirement: Honest Manual Dispatch MVP

第一版控制面 MUST 明确区分任务管理和 Agent 自动执行能力。

#### Scenario: snapshot communicates dispatch boundary

- **WHEN** UI 或 Daemon 客户端读取控制面快照
- **THEN** 快照 MUST 返回 `dispatchCapability: manual`
- **AND** UI MUST 明确说明 Codex App Server 自动派工属于后续阶段
- **AND** 系统 MUST NOT 因创建、分配或转换任务而自动修改项目或启动 Agent turn

### Requirement: Typed Cross-Layer Access

Team Control Plane MUST 通过 typed Tauri commands 和对应 Daemon RPC 暴露，前端不得直接读取持久化文件。

#### Scenario: UI mutation returns authoritative snapshot

- **WHEN** 前端通过 service wrapper 创建团队、成员或任务
- **THEN** wrapper MUST 调用注册的后端 command
- **AND** MUST 校验返回 payload 的必要字段
- **AND** UI MUST 以返回的权威快照更新，而不是维护竞争性本地真相源

### Requirement: Workspace-Scoped Codex Runtime State

团队执行使用的 Codex App Server MUST 保留用户现有 `CODEX_HOME` 能力配置，同时避免与 Codex Desktop 或其他工作区争用同一个 SQLite state runtime。

#### Scenario: start a team conversation while Codex Desktop is active

- **GIVEN** Codex Desktop 正在使用用户默认 `CODEX_HOME` 的 SQLite state runtime
- **WHEN** ccgui 为某个工作区启动 Codex App Server
- **THEN** child process MUST 使用该工作区独立的 `CODEX_SQLITE_HOME`
- **AND** MUST 继续读取原有 `CODEX_HOME` 的认证、配置、Skill、Plugin 与 session 文件
- **AND** 初始化等待窗口 MUST 长于 Codex CLI 的 30 秒 state backfill recovery window
- **AND** MUST NOT 删除、移动或覆盖用户原有的 SQLite 文件
