# AGENTS.md

## Overview
rSQL: a lightweight desktop client (Windows) to connect to a MySQL server, write SQL, run it and see the result. Full specification in [SPEC.md](SPEC.md). Out of MVP scope: object tree, autocomplete, tabs, grid editing, history, export, SSH and other databases.

## Stack
- Desktop: Tauri 2 (Delivery 2). Frontend: React, TypeScript, Vite, Tailwind, shadcn/ui, CodeMirror 6, TanStack Virtual.
- Core: Rust crate `db-core` (no UI dependency), `mysql_async` 0.37 (`minimal-rust`, `native-tls-tls`) + Tokio.
- Passwords: `keyring` (Windows Credential Manager, Delivery 3), `secrecy` in memory.
- Rust edition 2024, `stable` toolchain (`rustc 1.101.0`) pinned in `rust-toolchain.toml`.
- JS/TS: **pnpm** (package manager) and **bun** (runtime). Confirm with the user before the first frontend change.

## Current state
Delivery 1 (`db-core`) and the Docker MySQL 8.4 test environment are implemented and verified. `src-tauri` and the frontend have not been created yet (Delivery 2+). Delivery order: SPEC §9.

## Structure
```
Cargo.toml          workspace (members: crates/db-core; src-tauri in Delivery 2)
rust-toolchain.toml stable toolchain + rustfmt + clippy
rustfmt.toml        Rust 2024 formatting rules
deny.toml           cargo-deny policy
crates/db-core/     Rust core (#![forbid(unsafe_code)], no unwrap/expect)
  src/              config, error, result, value, sql, session, cancel
  tests/            integration tests against Docker MySQL (localhost:3307)
  examples/         run_sql.rs manual CLI smoke test
docker/mysql/       init SQL (fixtures) and test certs (git-ignored)
scripts/            dev.ps1 (Docker), gen-certs.ps1, check.ps1 (Rust gates)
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

Rust verification and manual smoke test:
```powershell
./scripts/check.ps1                                             # fmt, clippy (-D warnings), test, audit/deny if installed
cargo run -p db-core --example run_sql -- "SELECT * FROM users" # prints query output in terminal
```

## Conventions
- Everything in English: identifiers, comments, commit messages, UI strings, docs.
- Workspace lints: `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `pedantic = "warn"`.
- Typed errors with `thiserror` (`DbError` -> `AppError { code, message }`).
- Binary values in uppercase hex (`0x...`); `NULL` is `None`, distinct from empty text (`Some("")`).
- Single statement per execution (validated before sending to MySQL, since `mysql_async` enables `CLIENT_MULTI_STATEMENTS`).
- Logs via `tracing`, never passwords, SQL with data, or results.
- Frontend uses shadcn/ui whenever an equivalent exists.

## Tests
- `db-core`: 19 unit tests + 17 integration tests against Docker MySQL (3307). Integration tests fail with a clear message if the database is down, no silent skip.
- Frontend: Vitest (Delivery 2+).
- TDD flow: failing test first, then the smallest change that passes.

## Security
- The password lives only in the Credential Manager; the frontend never receives it.
- With "Use SSL" on (`SslMode::Required`): validate certificate and hostname, no fallback to plaintext.
- Never commit `.env`, `docker/mysql/certs/`, passwords or real data. `Cargo.lock` is committed.
- Do not touch the user's local MySQL (port 3306); use the Docker one.

## Decisions (ADR)
- Cargo workspace with `crates/*` and `src-tauri` next to the frontend at the root (standard Tauri layout).
- Single writer: `Session` takes `&mut self` in `execute`; `CancelHandle` is separate and cloneable for `KILL QUERY`.
- Cancellation flag: `CancelHandle` sets a shared `AtomicBool` before `KILL QUERY` so `SELECT SLEEP(30)` (which MySQL interrupts by returning `1` instead of error 1317) still returns `DbError::Cancelled`.
- Truncation drain (spike resolved): draining 2.25M rows took 11.3 s with `drop_result()` and 6.6 s with `KILL QUERY` alone; setting `SET SESSION sql_select_limit = 1001` on connect with concurrent `KILL QUERY` + `drop_result()` as fallback (for explicit `LIMIT > 1000`) brought it down to 23 ms.
