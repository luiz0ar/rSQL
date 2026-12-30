param([Parameter(Mandatory)][ValidateSet('up', 'down', 'reset', 'logs', 'shell')][string]$Cmd)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

switch ($Cmd) {
  'up' {
    if (-not (Test-Path docker/mysql/certs/ca.pem)) { & "$PSScriptRoot/gen-certs.ps1" }
    docker compose up -d --wait mysql postgres mssql
  }
  'down'  { docker compose down }
  'reset' { docker compose down -v }
  'logs'  { docker compose logs -f mysql }
  'shell' { docker compose exec mysql mysql -ursql -prsql_pass rsql_test }
}
