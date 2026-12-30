<div align="center">
  <img src="src/assets/rsql-logo-horizontal.png" alt="rSQL — Modern SQL IDE" width="360" />

  <p>
    A fast, lightweight, keyboard-first desktop SQL client for Windows, macOS, and Linux built with Rust, Tauri 2, and React 19.<br />
    Connect to <strong>MySQL</strong>, <strong>PostgreSQL</strong>, and <strong>SQL Server</strong> without Electron bloat.
  </p>

  <p>
    <a href="https://github.com/luiz0ar/rSQL/actions/workflows/ci.yml">
      <img src="https://github.com/luiz0ar/rSQL/actions/workflows/ci.yml/badge.svg" alt="CI" />
    </a>
    <a href="https://github.com/luiz0ar/rSQL/releases/latest">
      <img src="https://img.shields.io/github/v/release/luiz0ar/rSQL?label=Download&color=4F46E5" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Rust-2024-4F46E5?style=flat&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/Tauri-2.x-6366F1?style=flat&logo=tauri&logoColor=white" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/React-19-4F46E5?style=flat&logo=react&logoColor=white" alt="React 19" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-0A0E1A?style=flat" alt="MIT License" />
    </a>
  </p>
</div>

---

## Download

Pre-built native installers (no Rust, Node, or runtime dependencies required) are published on [**GitHub Releases**](https://github.com/luiz0ar/rSQL/releases/latest):

| Platform | Formats |
| :--- | :--- |
| **Windows (x64)** | `.exe` (NSIS installer), `.msi` |
| **macOS (Apple Silicon & Intel)** | `.dmg` (`aarch64` & `x64`) |
| **Linux (x64)** | `.AppImage`, `.deb`, `.rpm` |

> **Note:** Open-source releases are currently unsigned, so Windows SmartScreen or macOS Gatekeeper may display an "unverified developer" prompt on first launch.

---

## Highlights

- **Multi-Engine Support** — First-class native Rust drivers for **MySQL 8+**, **PostgreSQL 17+**, and **Microsoft SQL Server (TDS 7.3+)** with engine-specific SQL dialects, identifier quoting, and default ports (`3306`, `5432`, `1433`).
- **Fast, Bounded Execution** — Virtualized result grid (TanStack Virtual) with resizable columns, distinct dimmed `NULL` vs empty-string rendering, uppercase `0x...` hex for binary columns, 1,000-row safe truncation, and instant query cancellation (`Esc`).
- **Schema Explorer & Multi-Tab Workspace** — Collapsible, resizable sidebar to browse databases/schemas, tables, views, row estimates, Data previews, and Structure (columns, PK/UNI/MUL badges, indexes) across simultaneous tabs alongside free SQL query tabs.
- **Security by Default** — Connection metadata is stored in `%APPDATA%\com.rsql.app\connections.json` without passwords; credentials live exclusively in **Windows Credential Manager** and `secrecy::SecretString` in memory, never sent back to the UI or logged. Validated TLS (`SslMode::Required`) with zero plaintext fallback.
- **Keyboard-First & Theme-Aware** — Command Palette (`Ctrl+K`), Shortcut Reference (`F1`), and automatic Windows light/dark theme sync with manual toggle (`Ctrl+Shift+L`).

---

## Tech Stack

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell** | Tauri 2 (`src-tauri`), minimal `core:default` capabilities, strict CSP |
| **Database Core** | Rust (`crates/db-core`, `#![forbid(unsafe_code)]`), `mysql_async`, `tokio-postgres` + `postgres-native-tls`, `tiberius-ng` |
| **Credentials** | `keyring` v3 (`windows-native` / Windows Credential Manager), `secrecy` |
| **Frontend** | React 19, TypeScript (strict), Vite 6, Tailwind CSS v4, shadcn/ui, CodeMirror 6 (`MySQL`, `PostgreSQL`, `MSSQL`), TanStack Virtual, React Hook Form + Zod |
| **Tooling & QA** | `pnpm`, `bun`, `oxlint`, Vitest + Testing Library + `vitest-axe`, `cargo clippy`, `cargo-deny` |

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Enter` | Run selection or statement under cursor |
| `Esc` | Cancel running query (open dialogs take priority) |
| `Ctrl+T` | Open a new free query tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+B` | Toggle database explorer sidebar |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+N` | Open New Connection dialog |
| `Ctrl+L` | Focus SQL editor |
| `Ctrl+Shift+L` | Toggle light / dark theme |
| `F1` | Open Keyboard Shortcuts reference |

---

## Getting Started

### Prerequisites

- **Windows 10/11** (WebView2 runtime)
- **Rust** (`stable` toolchain, pinned in `rust-toolchain.toml`)
- **pnpm** (`12+`) and **Bun** (`1.5+`)
- **Docker Desktop** (for running local test databases and integration tests)

### Install & Run

```powershell
pnpm install
pnpm tauri dev
```

### Local Test Databases (Docker)

Starts pre-seeded **MySQL 8.4**, **PostgreSQL 17**, and **SQL Server 2022** containers with matching `users` (`NULL`, empty text, binary `0xDEADBEEF`) and `big_table` (1,500 rows) fixtures:

```powershell
./scripts/dev.ps1 up      # generates TLS certs (first run) and starts MySQL, PostgreSQL, and SQL Server
./scripts/dev.ps1 shell   # opens mysql CLI on rsql_test
./scripts/dev.ps1 reset   # drops volumes and recreates containers
./scripts/dev.ps1 down    # stops all containers
```

| Engine | Host & Port | Database | Credentials | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **MySQL 8.4** | `localhost:3307` | `rsql_test` | `rsql` / `rsql_pass` | TLS enabled; CA at `docker/mysql/certs/ca.pem` |
| **PostgreSQL 17** | `localhost:5433` | `rsql_test` | `rsql` / `rsql_pass` | Default schema `public` |
| **SQL Server 2022** | `localhost:1434` | `rsql_test` | `sa` / `Rsql_Pass123!` | Default schema `dbo` |

---

## Quality Gates & Testing

Run the complete Rust + Frontend verification suite:

```powershell
powershell -ExecutionPolicy Bypass -File ./scripts/check.ps1
```

Individual commands:

```powershell
pnpm lint          # oxlint --deny-warnings + tsc -b --noEmit
pnpm test          # Vitest + Testing Library + vitest-axe
pnpm build         # TypeScript + Vite production bundle
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Project Structure

```text
├── crates/db-core/     # Pure Rust database core (MySQL, PostgreSQL, SQL Server)
├── src-tauri/          # Thin Tauri 2 desktop shell, Credential Manager storage, IPC commands
├── src/                # React 19 + TypeScript UI (hooks/, components/, lib/, types/)
├── docker/             # Init SQL fixtures for MySQL, PostgreSQL, and SQL Server
├── scripts/            # dev.ps1 (Docker), gen-certs.ps1 (TLS), check.ps1 (all gates)
├── SPEC.md             # Product specification
└── AGENTS.md           # Engineering guidelines and architecture decisions
```

---

## Documentation

- Product specification: [SPEC.md](SPEC.md)
- Privacy & data handling (LGPD): [PRIVACY.md](PRIVACY.md)
- Security policy: [SECURITY.md](SECURITY.md)
- Architecture, conventions & ADRs: [AGENTS.md](AGENTS.md)
- Brand identity system: [.agents/skills/branding/SKILL.md](.agents/skills/branding/SKILL.md)
- License: [MIT](LICENSE)
