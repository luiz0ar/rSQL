# AGENTS.md

## Overview
rSQL: a lightweight desktop client (Windows) to connect to a MySQL server, write SQL, run it and see the result. Full specification in [SPEC.md](SPEC.md). Out of MVP scope: object tree, autocomplete, tabs, grid editing, history, export, SSH and other databases.

## Stack
- Desktop: Tauri 2 (`src-tauri`, v2.13). Frontend: React 19, TypeScript (strict), Vite 6, Tailwind CSS v4, shadcn/ui (`base-nova` / `@base-ui/react`), CodeMirror 6, TanStack Virtual, React Hook Form + Zod.
- Core: Rust crate `db-core` (no UI dependency), `mysql_async` 0.37 (`minimal-rust`, `native-tls-tls`) + Tokio.
- Passwords: `secrecy` in memory; `keyring` (Windows Credential Manager) arrives in Delivery 3.
- Rust edition 2024, `stable` toolchain (`rustc 1.101.0`) pinned in `rust-toolchain.toml`.
- JS/TS: **pnpm** (`12.31.0`, package manager) and **bun** (`1.5.0`, runtime; no `node` on PATH).

## Current state
Deliveries 1 (`db-core`) and 2 (Tauri 2 window + SQL editor + virtualized result grid + in-memory connections) and the Docker MySQL 8.4 test environment are implemented and verified. Next: Delivery 3 (saved connections JSON + Windows Credential Manager `keyring`). Delivery order: SPEC §9.

## Structure
```
Cargo.toml          workspace (members: crates/db-core, src-tauri)
rust-toolchain.toml stable toolchain + rustfmt + clippy
rustfmt.toml        Rust 2024 formatting rules
deny.toml           cargo-deny policy
package.json        frontend scripts (pnpm + bun)
pnpm-workspace.yaml pnpm build-script allowlist (esbuild: false)
components.json     shadcn/ui config (base-nova, Tailwind v4)
crates/db-core/     Rust core (#![forbid(unsafe_code)], no unwrap/expect)
src-tauri/          thin Tauri 2 shell (state, 5 SPEC §6 commands, minimal capabilities/CSP)
src/                React frontend (types/, lib/, hooks/, components/, components/ui/)
docker/mysql/       init SQL (fixtures) and test certs (git-ignored)
scripts/            dev.ps1 (Docker), gen-certs.ps1, check.ps1 (Rust + frontend gates)
```

## Commands
Test MySQL (requires Docker Desktop), in PowerShell:
```powershell
./scripts/dev.ps1 up      # generates certs on first run and starts MySQL 8.4 on localhost:3307
./scripts/dev.ps1 shell   # mysql client
./scripts/dev.ps1 reset   # drops the volume and recreates
./scripts/dev.ps1 down
```
Test connection: `localhost:3307`, database `rsql_test`, user `rsql` / `rsql_pass` (root: `rsql_root`). SSL on, CA at `docker/mysql/certs/ca.pem`. Fixtures: `users` (NULL, empty, binary) and `big_table` (1500 rows).

Verification, dev, and build:
```powershell
./scripts/check.ps1       # cargo fmt, clippy (-D warnings), cargo test, pnpm test, pnpm build
pnpm dev                  # Vite dev server on http://localhost:1420 (via bun)
pnpm test                 # Vitest + Testing Library + vitest-axe
pnpm build                # tsc -b && vite build
pnpm tauri dev            # runs the full Tauri 2 desktop window
cargo run -p db-core --example run_sql -- "SELECT * FROM users"
```

## Conventions
- Everything in English: identifiers, comments, commit messages, UI strings, docs.
- Workspace lints: `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `pedantic = "warn"`.
- Typed errors with `thiserror` (`DbError` -> `AppError { code, message }`).
- Binary values in uppercase hex (`0x...`); `NULL` is `None`, rendered dimmed and distinct from empty text (`Some("")`).
- Single statement per execution (validated before sending to MySQL, since `mysql_async` enables `CLIENT_MULTI_STATEMENTS`).
- Logs via `tracing`, never passwords, SQL with data, or results.
- Frontend uses shadcn/ui primitives (added via `bunx shadcn@latest add ...`), decoupled hooks (`useWorkspace`) vs presentational components, and discriminated unions (`QueryState`).

## Tests
- Rust: 19 `db-core` unit + 17 `db-core` integration (Docker MySQL 3307, fail loudly if down) + 4 `src-tauri` unit.
- Frontend: 11 Vitest tests (schema, `ResultPane` states + `vitest-axe`, `ConnectionDialog` form + `vitest-axe`).
- TDD flow: failing test first, then the smallest change that passes.

## Security
- Passwords stay in Rust (`SecretString`) and are never serialized to the frontend or logged.
- With "Use SSL" on (`SslMode::Required`): validate certificate and hostname, no fallback to plaintext.
- Restrictive Tauri CSP and minimal capability (`core:default` only).
- Never commit `.env`, `docker/mysql/certs/`, passwords or real data. `Cargo.lock` and `pnpm-lock.yaml` are committed.
- Do not touch the user's local MySQL (port 3306); use the Docker one.

## Decisions (ADR)
- Cargo workspace with `crates/*` and `src-tauri` next to the frontend at the root (standard Tauri layout).
- Single writer: `Session` takes `&mut self`; `AppState` guards `active_cancel` with a separate mutex so `cancel` never blocks behind `execute`.
- Cancellation flag: `CancelHandle` sets a shared `AtomicBool` before `KILL QUERY` so `SELECT SLEEP(30)` still returns `DbError::Cancelled`.
- Truncation drain (spike resolved): `SET SESSION sql_select_limit = 1001` on connect + concurrent `KILL QUERY` + `drop_result()` fallback reduced 2.25M-row truncation from 11.3 s to 23 ms.
- Delivery 2 keeps connections in memory behind the exact SPEC §6 IPC contract so Delivery 3 adds JSON + `keyring` without changing the frontend.
