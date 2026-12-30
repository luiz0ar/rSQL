# Security Policy

## Supported Versions

Security fixes are applied to the latest release on the `main` branch.

## Reporting a Vulnerability

If you discover a security vulnerability in **rSQL** (such as credential leakage, TLS validation bypass, SQL injection in metadata introspection, or Tauri IPC/CSP issues), please **do not** open a public GitHub issue.

Instead, report it privately using **GitHub Security Advisories**:
- Go to the repository's **Security → Advisories → Report a vulnerability** page on GitHub.

Please include:
- A clear description of the issue and potential impact.
- Steps to reproduce or a minimal proof of concept.
- Affected version and operating system.

We will acknowledge receipt and work on a fix promptly before coordinated public disclosure.

## Security Architecture

- **Zero Telemetry & Offline-First:** rSQL makes no external network calls except direct database connections configured by the user.
- **OS-Native Secret Storage:** Database passwords are stored exclusively in the OS keychain (Windows Credential Manager, macOS Keychain, Linux Secret Service) and `secrecy::SecretString` in memory — never in plaintext JSON, logs, or frontend state.
- **Strict TLS:** Enabling **Use SSL** validates certificates and hostnames without silent fallback to plaintext.
- **Minimal Tauri Surface:** Restrictive CSP (`default-src 'self'`) and minimal `core:default` capabilities; `#![forbid(unsafe_code)]` across Rust crates.
