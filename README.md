# rSQL

Lightweight desktop client for MySQL. See [SPEC.md](SPEC.md).

## Test MySQL (Docker)

Requires Docker Desktop.

```powershell
./scripts/dev.ps1 up      # generates certificates (first run) and starts MySQL 8.4 on localhost:3307
./scripts/dev.ps1 shell   # mysql client
./scripts/dev.ps1 reset   # drops the volume and recreates
./scripts/dev.ps1 down
```

| Item | Value |
|---|---|
| Host / port | `localhost` / `3307` (override with `MYSQL_PORT` in `.env`) |
| Database | `rsql_test` |
| User / password | `rsql` / `rsql_pass` (root: `rsql_root`) |
| SSL | Enabled; CA at `docker/mysql/certs/ca.pem` |

Fixture tables: `users` (with `NULL`, empty and binary values) and `big_table` (1500 rows, for the 1000-row limit).
