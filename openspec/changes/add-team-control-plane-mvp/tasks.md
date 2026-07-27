## 1. Contract And Baseline

- [x] 1.1 Confirm clean source branch, install dependencies and pass TypeScript + `cc_gui_daemon` Rust compile baseline. [P0][V: npm run typecheck; cargo check --bin cc_gui_daemon]
- [x] 1.2 Author and strictly validate the Team Control Plane change artifacts. [P0][V: openspec validate add-team-control-plane-mvp --strict --no-interactive]

## 2. Shared Rust Domain

- [x] 2.1 Add versioned Team/Member/Task/snapshot types, bounded input validation and explicit task transition rules. [P0][depends: 1.2][V: focused Rust tests]
- [x] 2.2 Add atomic JSON persistence with storage lock, latest-state reload and corrupt-file recovery. [P0][depends: 2.1][V: focused Rust tests]
- [x] 2.3 Add a cloneable TeamControlPlane manager and initialize it in desktop AppState and DaemonState. [P0][depends: 2.2][V: cargo check desktop + daemon]

## 3. Commands And Daemon RPC

- [x] 3.1 Add typed Tauri commands and register them in the central command registry. [P0][depends: 2.3][V: cargo check; command tests]
- [x] 3.2 Add equivalent Daemon RPC methods delegating to the shared manager. [P0][depends: 2.3][V: daemon RPC tests/smoke]

## 4. Frontend Surface

- [x] 4.1 Add strict TypeScript models and `src/services/tauri.ts` wrappers; reject malformed responses at the boundary. [P0][depends: 3.1][V: typecheck + service tests]
- [x] 4.2 Add an isolated Team Control Plane feature with create team/member/task and task transition controls. [P0][depends: 4.1][V: focused Vitest + production build]
- [x] 4.3 Add navigation/locale/style integration and clearly label MVP dispatch as manual. [P0][depends: 4.2][V: typecheck + production build]
- [x] 4.4 Isolate each ccgui workspace App Server SQLite runtime with `CODEX_SQLITE_HOME`, preserve the user's existing `CODEX_HOME`, and allow the CLI's first-run state backfill to finish before declaring initialization failure. [P0][depends: 4.3][V: focused Rust tests + source-app runtime smoke]

## 5. Verification And Delivery

- [ ] 5.1 Run focused and repository validation gates without auto-fixing baseline dependency findings. [P0][depends: 4.3][V: typecheck, lint, tests, runtime contracts, cargo]
- [ ] 5.2 Start the source-only app, create a team, restart, and verify persisted recovery without affecting the installed app. [P0][depends: 5.1][V: manual source-dev smoke]
- [ ] 5.3 Document the MVP usage and next App Server dispatch phase; keep automatic execution explicitly out of the completion claim. [P1][depends: 5.2][V: delivery review]
