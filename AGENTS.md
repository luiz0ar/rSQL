# AGENTS.md

## Overview
rSQL: a lightweight cross-platform desktop client (Windows, macOS, Linux) to connect to MySQL, MariaDB, PostgreSQL, and SQL Server instances, write SQL, run it and see the result. Full specification in [SPEC.md](SPEC.md).

## Stack
- Desktop: Tauri 2 (`src-tauri`, v2.13). Frontend: React 19, TypeScript (strict), Vite 6, Tailwind CSS v4, shadcn/ui (`base-nova` / `@base-ui/react`), CodeMirror 6 (`MySQL`, `MariaSQL`, `PostgreSQL` & `MSSQL` dialects), TanStack Virtual, React Hook Form + Zod.
- Core: Rust crate `db-core` (no UI dependency), `mysql_async` 0.37 (`minimal-rust`, `native-tls-tls`), `tokio-postgres` 0.7 + `postgres-native-tls` 0.5, `tiberius-ng` 0.14 (`native-tls`, `tds73`, `time`, `rust_decimal`), Tokio.
- Passwords: `secrecy` in memory; `keyring` v3 (`windows-native`, `apple-native`, `sync-secret-service`) in `src-tauri/src/storage.rs`.
- Rust edition 2024, `stable` toolchain (`rustc 1.101.0`) pinned in `rust-toolchain.toml`.
- JS/TS: **pnpm** (`12.31.0`, package manager) and **bun** (`1.5.0`, runtime; no `node` on PATH).

## Current state
All 5 MVP deliveries (SPEC §9) plus post-MVP upgrades (MySQL + PostgreSQL + SQL Server multi-engine support with engine selector & official icons, connection edit/delete + auth recovery, collapsible database/schema explorer sidebar with parameterized `information_schema` introspection, table Data/Structure inspection, multi-tab workspace with `Ctrl+T`/`Ctrl+W`/`Ctrl+B`, resizable grid columns, and GitHub Actions CI with `oxlint`) are implemented and verified.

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
src-tauri/          thin Tauri 2 shell (state, storage, importers/, 16 commands, minimal capabilities/CSP)
src/                React frontend (types/, lib/, hooks/, components/, components/ui/)
docker/mysql/       MySQL init SQL (fixtures) and test certs (git-ignored)
docker/postgres/    PostgreSQL init SQL (fixtures)
docker/mssql/       SQL Server reference init SQL (fixtures)
scripts/            dev.ps1 (Docker), gen-certs.ps1, check.ps1 (Rust + frontend gates)
```

## Commands
Test databases (requires Docker Desktop), in PowerShell:
```powershell
./scripts/dev.ps1 up      # generates certs on first run and starts MySQL 8.4 (3307), PostgreSQL 17 (5433) and SQL Server 2022 (1434)
./scripts/dev.ps1 shell   # mysql client
./scripts/dev.ps1 reset   # drops volumes and recreates
./scripts/dev.ps1 down
```
Test connections:
- MySQL: `localhost:3307`, database `rsql_test`, user `rsql` / `rsql_pass` (root: `rsql_root`). SSL on, CA at `docker/mysql/certs/ca.pem`.
- PostgreSQL: `localhost:5433`, database `rsql_test`, user `rsql` / `rsql_pass`.
- SQL Server: `localhost:1434`, database `rsql_test`, user `sa` / `Rsql_Pass123!`.
Fixtures in all three: `users` (NULL, empty, binary) and `big_table` (1500 rows).

Verification, dev, and build:
```powershell
./scripts/check.ps1       # cargo fmt, clippy (-D warnings), cargo test, pnpm lint (oxlint + tsc), pnpm test, pnpm build
pnpm dev                  # Vite dev server on http://localhost:1420 (via bun)
pnpm lint                 # oxlint --deny-warnings && tsc -b --noEmit
pnpm test                 # Vitest + Testing Library + vitest-axe
pnpm build                # tsc -b && vite build
pnpm tauri dev            # runs the full Tauri 2 desktop window
cargo run -p db-core --example run_sql -- "SELECT * FROM users"
```

## Conventions
- Everything in English: identifiers, comments, commit messages, UI strings, docs.
- Workspace lints: `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `pedantic = "warn"`.
- Typed errors with `thiserror` (`DbError` / `StorageError` -> `AppError { code, message }`).
- Binary values in uppercase hex (`0x...`); `NULL` is `None`, rendered dimmed and distinct from empty text (`Some("")`).
- Single statement per execution (validated before sending to MySQL, since `mysql_async` enables `CLIENT_MULTI_STATEMENTS`).
- Logs via `tracing`, never passwords, SQL with data, or results.
- Frontend uses shadcn/ui primitives (added via `bunx shadcn@latest add ...`), decoupled hooks (`useWorkspace`) vs presentational components, and discriminated unions (`QueryState`).

## Tests
- Rust: 26 `db-core` unit + 38 `db-core` integration (`execute.rs` + `schema.rs` against Docker MySQL 3307, `postgres.rs` against Docker PostgreSQL 5433, `mssql.rs` against Docker SQL Server 1434, fail loudly if down) + 34 `src-tauri` unit/storage/importer tests (fail-fast engine check across 7 third-party formats, batch import + rollback, and real OS keychain round-trip).
- Frontend: 49 Vitest tests across 13 suites (`connectionSchema`, `sqlStatement`, `useTheme`, `RsqlLogo`, `TopBar`, `TabBar`, `SchemaSidebar`, `TableStructureView`, `ResultPane`, `CommandPalette`, `ConnectionDialog`, `ImportConnectionsDialog`, `App` — all UI suites verified with `vitest-axe`).
- TDD flow: failing test first, then the smallest change that passes.

## Security
- Metadata lives in the OS app config dir (`com.rsql.app/connections.json`, versioned JSON, no password field); passwords live only in the OS keychain (`com.rsql.app`) and Rust `SecretString`, never sent to the frontend or logged.
- With "Use SSL" on (`SslMode::Required`): validate certificate and hostname, no fallback to plaintext.
- Restrictive Tauri CSP and minimal capability (`core:default` only).
- Never commit `.env`, `docker/mysql/certs/`, passwords or real data. `Cargo.lock` and `pnpm-lock.yaml` are committed.
- Do not touch the user's local MySQL (port 3306); use the Docker one.

## Decisions (ADR)
- Cargo workspace with `crates/*` and `src-tauri` next to the frontend at the root (standard Tauri layout).
- Single writer & dual-session isolation: `Session` takes `&mut self`; `AppState` separates `active_session` (user SQL queries, transactions, temp tables — never silently reconnected), `metadata_session` (stateless schema/table browsing & previews — never blocks or interferes with user queries), and `active_cancel` (concurrent query cancellation).
- Cancellation flag: `CancelHandle` sets a shared `AtomicBool` before `KILL QUERY` so `SELECT SLEEP(30)` still returns `DbError::Cancelled`.
- Truncation drain (spike resolved): `SET SESSION sql_select_limit = 1001` on connect + concurrent `KILL QUERY` + `drop_result()` fallback reduced 2.25M-row truncation from 11.3 s to 23 ms.
- Persistence boundary: `ConnectionStore` lives in `src-tauri/src/storage.rs` (atomic temp+rename JSON write + `SecretStore` trait with rollback on failed JSON write); `save_connection` and `update_connection` verify live MySQL connectivity before persisting and hand the live session to `connect(id)`. Blank password in edit mode reuses the Windows Credential Manager secret without exposing it to the UI. `test_connection` verifies without saving; `delete_connection` removes both JSON metadata and Credential Manager secret.
