# AGENTS.md

## Overview
rSQL: a lightweight desktop client (Windows) to connect to a MySQL server, write SQL, run it and see the result. Full specification in [SPEC.md](SPEC.md). Out of MVP scope: object tree, autocomplete, tabs, grid editing, history, export, SSH and other databases.

## Stack
- Desktop: Tauri 2. Frontend: React, TypeScript, Vite, Tailwind, shadcn/ui, CodeMirror 6, TanStack Virtual.
- Core: Rust crate `db-core` (no UI dependency), `mysql_async` (feature `native-tls-tls`) + Tokio.
- Passwords: `keyring` (Windows Credential Manager), `secrecy` in memory.
- Rust edition 2024, `stable` toolchain pinned in `rust-toolchain.toml` (once created).
- JS/TS: **pnpm** (package manager) and **bun** (runtime). Confirm with the user before the first frontend change.

## Current state
Only `SPEC.md` and the Docker environment exist. `crates/db-core`, `src-tauri` and the frontend **have not been created yet**. Delivery order: SPEC §9. Plan for Delivery 1 (`db-core`): see the approved implementation plan.

## Structure (target)
```
Cargo.toml          workspace (members: crates/db-core, src-tauri)
crates/db-core/     Rust core, #![forbid(unsafe_code)]
src-tauri/          Tauri shell (thin commands; Delivery 2 only)
src/                frontend (create-tauri-app layout)
docker/mysql/       init SQL (fixtures) and test certs (git-ignored)
scripts/            dev.ps1 (Docker), gen-certs.ps1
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

Rust build/test commands (once `db-core` exists): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Conventions
- Everything in English: identifiers, comments, commit messages, UI strings, docs.
- No `unwrap()`/`expect()` in production code (Clippy). Typed errors with `thiserror`.
- Binary values in hexadecimal; `NULL` is distinct from empty text.
- Internal queries use parameters, never string concatenation.
- Logs via `tracing`, never passwords, SQL with data, or results.
- Frontend uses shadcn/ui whenever an equivalent exists.

## Tests
- `db-core`: integration tests against the Docker MySQL (3307). They fail with a clear message if the database is down, no silent skip.
- Frontend: Vitest.
- TDD flow: failing test first, then the smallest change that passes.

## Security
- The password lives only in the Credential Manager; the frontend never receives it.
- With "Use SSL" on: validate the certificate, no fallback to a non-TLS connection.
- Never commit `.env`, `docker/mysql/certs/`, passwords or real data. `Cargo.lock` is committed.
- Do not touch the user's local MySQL (port 3306); use the Docker one.

## Decisions
- Cargo workspace with `crates/*` and `src-tauri` next to the frontend at the root (standard Tauri layout).
- Single writer: `Session` with `&mut self` and a separate `CancelHandle` for `KILL QUERY`.
- Open risk: cost of discarding rows when truncating at 1000; measure in a spike.
