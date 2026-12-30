# Privacy & Data Handling Notice

**Last Updated:** December 2026  
**Applicable Framework:** Privacy by Design & Brazilian LGPD (*Lei nº 13.709/2018*)

---

## 1. Local-Only Architecture & Zero Telemetry

**rSQL** is a **100% local desktop application** for Windows, macOS, and Linux.

- rSQL does **not** collect telemetry, analytics, crash reports, or usage metrics.
- rSQL does **not** connect to external servers, CDNs, update beacons, or third-party APIs.
- The only network connections rSQL opens are direct TCP/TLS connections to the database servers that **you** explicitly configure and connect to.

---

## 2. Local Data Storage Inventory

| Data Category | Storage Location | Protection | Retention |
| :--- | :--- | :--- | :--- |
| **Connection metadata** (`id`, `engine`, `name`, `host`, `port`, `user`, `database`, `useSsl`) | OS app config directory (`com.rsql.app/connections.json`):<br>• **Windows:** `%APPDATA%\com.rsql.app\connections.json`<br>• **macOS:** `~/Library/Application Support/com.rsql.app/connections.json`<br>• **Linux:** `$XDG_CONFIG_HOME/com.rsql.app/connections.json` (or `~/.config/com.rsql.app/connections.json`) | OS user-profile file permissions; **never contains passwords** | Kept until you delete the connection or clear all local data |
| **Database passwords** | OS-native keychain (service `com.rsql.app`):<br>• **Windows:** Windows Credential Manager<br>• **macOS:** macOS Keychain<br>• **Linux:** Secret Service (GNOME Keyring / KWallet) | OS-encrypted credential vault; wrapped in `secrecy::SecretString` in memory; never returned to the UI or logged | Deleted immediately when you delete a connection or clear all local data |
| **SQL queries & query results** | In-memory only (process RAM) | Bounded to 1,000 rows per query; never written to disk or logs | Cleared when switching connections (results & table tabs), deleting the active connection, closing tabs, or exiting rSQL |
| **Theme preference** (`light` / `dark`) | WebView `localStorage` (`rsql.theme`) | Non-personal UI preference | Removed via `Ctrl+K → Use system theme` or `Clear all local data` |

---

## 3. Transport Security

- When **Use SSL** is enabled, rSQL validates both the server certificate and hostname with **no fallback to plaintext**.
- When connecting to remote (non-localhost) servers containing personal or sensitive data, enabling **Use SSL** is strongly recommended. rSQL displays an inline warning in the connection dialog and a `TLS` / `Unencrypted` indicator in the status bar.

---

## 4. Deleting Your Local Data

You can erase all locally stored data at any time:

1. **In-App (Recommended):** Press `Ctrl+K` → **Clear all local data...** and confirm. This deletes every saved password from your OS keychain, removes `connections.json`, closes active sessions, resets `localStorage`, and clears all open tabs.
2. **Manual Deletion:**
   - Remove `connections.json` from the OS app config directory listed in Section 2.
   - Remove entries under service `com.rsql.app` from your OS credential manager (**Windows Credential Manager → Generic Credentials**, **macOS Keychain Access**, or your **Linux Secret Service** keyring manager).

---

## 5. Responsibility for Connected Databases

rSQL acts solely as a local database client. When connecting to databases that store personal data of third parties, the user or organization operating those databases remains responsible for access control, legal basis, and retention policies on the database server.

---

## Related Documentation

- [README.md](README.md) — Product overview, installation, and architecture
- [SECURITY.md](SECURITY.md) — Security policy and vulnerability reporting
