$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$extraPaths = @(
  (Join-Path $env:USERPROFILE '.cargo\bin'),
  (Join-Path $env:LOCALAPPDATA 'pnpm\bin'),
  (Join-Path $env:USERPROFILE '.bun\bin')
)
foreach ($p in $extraPaths) {
  if ((Test-Path $p) -and ($env:Path -notlike "*$p*")) {
    $env:Path = "$p;$env:Path"
  }
}

Write-Host '==> cargo fmt --all --check'
cargo fmt --all --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '==> cargo clippy --workspace --all-targets -- -D warnings'
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '==> cargo test --workspace'
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (Get-Command cargo-audit -ErrorAction SilentlyContinue) {
  Write-Host '==> cargo audit'
  cargo audit
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
  Write-Host '[SKIP] cargo-audit is not installed'
}

if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
  Write-Host '==> cargo deny check'
  cargo deny check
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
  Write-Host '[SKIP] cargo-deny is not installed'
}

if (Test-Path 'package.json') {
  Write-Host '==> pnpm lint'
  pnpm lint
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

  Write-Host '==> pnpm test'
  pnpm test
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

  Write-Host '==> pnpm build'
  pnpm build
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
