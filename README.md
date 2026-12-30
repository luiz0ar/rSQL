<div align="center">
  <img src="src/assets/rsql-logo-horizontal.png" alt="rSQL — Modern SQL IDE" width="380" />

  <p>
    <strong>MODERN SQL IDE</strong>
  </p>

  <p>
    A fast, lightweight, keyboard-first desktop SQL client built with Rust, Tauri 2, and React 19.<br />
    Native multi-engine support on Windows, macOS, and Linux — with zero telemetry and no Electron bloat.
  </p>

  <p>
    <a href="https://github.com/luiz0ar/rSQL/releases/latest">
      <img src="https://img.shields.io/github/v/release/luiz0ar/rSQL?label=Release&style=flat&color=6366F1&labelColor=0A0E1A" alt="Latest Release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-4F46E5?style=flat&labelColor=0A0E1A" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-6366F1?style=flat&labelColor=0A0E1A" alt="Supported Platforms: Windows, macOS, Linux" />
  </p>

  <p>
    <a href="#supported-databases">Databases</a> &middot;
    <a href="#download--install">Download</a> &middot;
    <a href="#features">Features</a> &middot;
    <a href="#keyboard-shortcuts">Shortcuts</a> &middot;
    <a href="#security--privacy">Security &amp; Privacy</a> &middot;
    <a href="#building-from-source">Build from Source</a>
  </p>
</div>

---

## Supported Databases

rSQL connects natively to the following relational databases using pure async Rust drivers:

| Database | Default Port | SQL Dialect | TLS / SSL | Query Cancellation |
| :--- | :---: | :--- | :--- | :--- |
| **MySQL 8+** | `3306` | CodeMirror MySQL | `native-tls` (cert + hostname verified) | Out-of-band `KILL QUERY` |
| **MariaDB** | `3306` | CodeMirror MariaSQL | `native-tls` (cert + hostname verified) | Out-of-band `KILL QUERY` |
| **PostgreSQL 17+** | `5432` | CodeMirror PostgreSQL | `postgres-native-tls` (cert + hostname verified) | Native `CancelToken` |
| **SQL Server (TDS 7.3+)** | `1433` | CodeMirror MSSQL | `native-tls` (cert + hostname verified) | Native TDS cancel / disconnect |

---

## Download & Install

Pre-built native installers are published on [**GitHub Releases**](https://github.com/luiz0ar/rSQL/releases/latest) with no Rust, Node, or runtime dependencies required.

| Platform | Architecture | Installer Formats | Notes |
| :--- | :--- | :--- | :--- |
| **Windows** | `x64` | `.exe` (NSIS), `.msi` | Requires Windows 10/11 (WebView2 runtime) |
| **macOS** | Apple Silicon (`aarch64`) & Intel (`x64`) | `.dmg` | Drag `rSQL.app` into `/Applications` |
| **Linux** | `x64` | `.AppImage`, `.deb`, `.rpm` | Requires WebKitGTK 4.1 & Secret Service keyring |

> **First-launch note (unsigned builds):** Open-source releases are currently unsigned.
> - **Windows:** If SmartScreen prompts, choose **More info → Run anyway**.
> - **macOS:** If Gatekeeper blocks first launch, right-click `rSQL.app` → **Open** (or run `xattr -cr /Applications/rSQL.app`).

---

## Features

- **Multi-Engine Native Rust Drivers** — Powered by native async Rust crates (`mysql_async`, `tokio-postgres`, `tiberius-ng`) with engine-specific CodeMirror 6 SQL dialects, identifier quoting, and default ports (see [Supported Databases](#supported-databases)).
- **Import from Third-Party Tools** — Migrate existing server configurations in seconds from **DBeaver**, **DataGrip**, **HeidiSQL**, **Beekeeper Studio**, **pgAdmin 4**, **MySQL Workbench**, or Connection URLs / `.env` via file upload or paste, with fail-fast engine validation and automatic duplicate detection.
- **Dual-Session Isolation** — Your active SQL session (transactions, temporary tables, session variables) is strictly isolated from a separate stateless metadata session used for schema browsing and table previews, so exploring tables never blocks or interferes with running queries.
- **Fast Virtualized Result Grid & Safe Truncation** — Smooth TanStack Virtual grid with resizable columns, dimmed `NULL` badges visually distinct from empty strings, uppercase `0x...` hex rendering for binary columns, automatic 1,000-row cap to keep memory bounded, and instant query cancellation (`Esc`).
- **Schema Explorer & Multi-Tab Workspace** — Collapsible, resizable sidebar to inspect databases/schemas, tables, views, row estimates, **Data** previews, and **Structure** views (columns, `PRI`/`UNI`/`MUL` keys, defaults, indexes) across simultaneous tabs alongside free SQL query tabs.
- **OS-Native Credential Storage & Strict TLS** — Connection metadata is stored locally without passwords; secrets live exclusively in your OS keychain (Windows Credential Manager, macOS Keychain, Linux Secret Service) and `secrecy::SecretString` in memory. Enabling **Use SSL** enforces certificate and hostname validation with zero plaintext fallback.
- **Zero Telemetry & Keyboard-First UX** — 100% offline-first desktop app with no analytics or external calls, a built-in Command Palette (`Ctrl+K`), Shortcut Reference (`F1`), and automatic OS light/dark theme sync (`Ctrl+Shift+L`).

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
| `F1` | Show keyboard shortcuts reference |

---

## Security & Privacy

rSQL is engineered to be **local-first, zero-telemetry, and secure by default**:

- **No external calls:** The only network connections rSQL opens are direct connections to the database servers you configure.
- **OS Keychain only:** Passwords are never written to `connections.json`, logs, or frontend state.
- **Memory-safe Rust core:** `#![forbid(unsafe_code)]`, minimal Tauri `core:default` capabilities, strict CSP (`default-src 'self'`), parameterized `information_schema` introspection, and single-statement execution validation.
- **One-click data wipe:** Press `Ctrl+K` → **Clear all local data...** to erase all saved connections, OS keychain credentials, and UI preferences.

Read our full policies in [**SECURITY.md**](SECURITY.md) and [**PRIVACY.md**](PRIVACY.md).

---

## Architecture

```text
├── crates/db-core/     # Pure Rust database engine core (MySQL, MariaDB, PostgreSQL, SQL Server)
├── src-tauri/          # Thin Tauri 2 desktop shell, OS keyring storage, third-party importers, IPC commands
├── src/                # React 19 + TypeScript UI (hooks/, components/, lib/, types/)
├── docker/             # Pre-seeded fixtures for MySQL 8.4, PostgreSQL 17, SQL Server 2022
├── scripts/            # dev.ps1 (Docker), gen-certs.ps1 (TLS), check.ps1 (all quality gates)
├── SPEC.md             # Product specification
└── AGENTS.md           # Engineering guidelines & Architecture Decision Records
```

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell** | Tauri 2 (`src-tauri`), minimal `core:default` capabilities, strict CSP |
| **Database Core** | Rust 2024 (`crates/db-core`), `mysql_async`, `tokio-postgres`, `tiberius-ng`, Tokio |
| **Secrets** | `keyring` v3 (`windows-native`, `apple-native`, `sync-secret-service`), `secrecy` |
| **Frontend** | React 19, TypeScript (strict), Vite 6, Tailwind CSS v4, shadcn/ui, CodeMirror 6, TanStack Virtual, React Hook Form + Zod |
| **Quality & CI** | `pnpm`, `bun`, `oxlint`, Vitest + Testing Library + `vitest-axe`, `cargo clippy`, `cargo-deny` |

---

## Building from Source

### Prerequisites

- **Rust** (`stable` toolchain, pinned in `rust-toolchain.toml`)
- **pnpm** (`12+`) and **Bun** (`1.5+`)
- **OS WebView dependencies:** Windows 10/11 (WebView2), macOS Xcode CLT, or Linux (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `libdbus-1-dev`)
- **Docker Desktop** (optional — required to run the local test databases and Rust integration tests)

### Install & Run

```powershell
pnpm install
pnpm tauri dev
```

### Local Test Databases (Docker)

Starts pre-seeded **MySQL 8.4**, **PostgreSQL 17**, and **SQL Server 2022** containers with matching `users` (`NULL`, empty string, binary `0xDEADBEEF`) and `big_table` (1,500 rows) fixtures:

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

### Verification & Quality Gates

Run the complete Rust + Frontend check suite:

```powershell
./scripts/check.ps1
```

Or run individual gates:

```powershell
pnpm lint                              # oxlint --deny-warnings + tsc -b --noEmit
pnpm test                              # Vitest + Testing Library + vitest-axe
pnpm build                             # TypeScript + Vite production bundle
cargo test --workspace                 # Rust unit + integration tests (requires Docker stack)
cargo clippy --workspace --all-targets -- -D warnings
```

---

## License

rSQL is open-source software licensed under the [**MIT License**](LICENSE).
