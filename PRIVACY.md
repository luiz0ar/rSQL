# Privacy & Data Handling Notice — rSQL

**Last Updated:** December 2026  
**Applicable Framework:** Privacy by Design & Brazilian LGPD (*Lei nº 13.709/2018*)

## 1. Local-Only Architecture & Zero Telemetry

rSQL is a **100% local desktop application** for Windows.

- rSQL does **not** collect telemetry, analytics, crash reports, or usage metrics.
- rSQL does **not** connect to any external servers, CDNs, or third-party APIs.
- The only network connections rSQL opens are direct TCP/TLS connections to the database servers that **you** explicitly configure and connect to.

## 2. Local Data Storage Inventory

| Data Category | Storage Location | Protection | Retention |
| :--- | :--- | :--- | :--- |
| **Connection metadata** (`id`, `engine`, `name`, `host`, `port`, `user`, `database`, `useSsl`) | `%APPDATA%\com.rsql.app\connections.json` | OS user-profile permissions; **never contains passwords** | Kept until you delete the connection or clear all local data |
| **Database passwords** | Windows Credential Manager (service `com.rsql.app`) | OS DPAPI-backed credential vault; held in memory via `secrecy::SecretString`; never returned to the UI or logged | Deleted immediately when you delete a connection or clear all local data |
| **SQL queries & query results** | In-memory only (process RAM) | Bounded to 1,000 rows per query; never written to disk or logs | Cleared when switching connections (results & table tabs), deleting the active connection, closing tabs, or exiting rSQL |
| **Theme preference** (`light` / `dark`) | WebView2 `localStorage` (`rsql.theme`) | Non-personal UI preference | Removed via `Ctrl+K → Use system theme` or `Clear all local data` |

## 3. Transport Security

- When **Use SSL** is enabled, rSQL validates both the server certificate and hostname with **no fallback to plaintext**.
- When connecting to remote (non-localhost) servers containing personal or sensitive data, enabling **Use SSL** is strongly recommended. rSQL displays an inline warning in the connection dialog and a `TLS` / `Unencrypted` indicator in the status bar.

## 4. Deleting Your Local Data

You can erase all locally stored data at any time:

1. **In-App (Recommended):** Press `Ctrl+K` → **Clear all local data...** and confirm. This deletes every saved password from Windows Credential Manager, removes `connections.json`, clears active sessions, resets `localStorage`, and clears all open tabs.
2. **Manual Deletion:**
   - Delete `%APPDATA%\com.rsql.app\connections.json`.
   - Open **Windows Credential Manager → Windows Credentials → Generic Credentials** and remove entries prefixed with `com.rsql.app`.

## 5. Responsibility for Connected Databases

rSQL acts solely as a local client tool. When connecting to databases that store personal data of third parties, the user/organization operating those databases remains responsible for access control, legal basis, and retention policies on the database server.
