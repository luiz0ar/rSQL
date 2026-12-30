# Security Policy

Security is a foundational design goal of **rSQL**. Because a SQL client handles privileged credentials and sensitive query data, rSQL is built local-first with minimal attack surface and zero external telemetry.

---

## Supported Versions

Security fixes are applied to the latest release on the `main` branch.

| Version | Supported |
| :--- | :---: |
| Latest release (`main`) | Yes |
| Older releases | No |

---

## Reporting a Vulnerability

If you discover a security vulnerability in **rSQL** — such as credential leakage, TLS validation bypass, SQL injection in metadata introspection, or Tauri IPC / CSP issues — please **do not** open a public GitHub issue.

Instead, report it privately via **GitHub Security Advisories**:

- Open [**Report a vulnerability**](https://github.com/luiz0ar/rSQL/security/advisories/new) on GitHub (`Security → Advisories → Report a vulnerability`).

Please include:
- A clear description of the vulnerability and its potential impact.
- Step-by-step reproduction instructions or a minimal proof of concept.
- Affected rSQL version, operating system, and database engine (if applicable).

We will acknowledge receipt promptly and coordinate a fix before public disclosure.

---

## Security Architecture

- **Zero Telemetry & Offline-First:** rSQL makes no outbound network requests except direct connections to the database servers explicitly configured by the user.
- **OS-Native Credential Storage:** Database passwords are stored exclusively in the operating system's native credential vault via `keyring` v3:
  - **Windows:** Windows Credential Manager (`windows-native`)
  - **macOS:** macOS Keychain (`apple-native`)
  - **Linux:** Secret Service (`sync-secret-service`, e.g., GNOME Keyring / KWallet)
  
  In memory, secrets are wrapped in `secrecy::SecretString` and are never written to `connections.json`, returned to the frontend UI, or emitted in logs.
- **Strict Transport Security (TLS):** Enabling **Use SSL** (`SslMode::Required`) validates both the server certificate and hostname across MySQL, PostgreSQL, and SQL Server, with no silent fallback to plaintext.
- **Safe Query & Introspection Handling:** Schema explorer queries use parameterized `information_schema` introspection, and user query execution enforces single-statement validation before dispatch.
- **Minimal Desktop Surface:** Rust crates enforce `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, and `expect_used = "deny"`. The Tauri 2 shell grants only minimal `core:default` capabilities and applies a strict Content Security Policy (`default-src 'self'`).

---

## Related Documentation

- [README.md](README.md) — Product overview, installation, and architecture
- [PRIVACY.md](PRIVACY.md) — Privacy & local data handling notice (LGPD)
