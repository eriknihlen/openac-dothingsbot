# Format, lint, test, and build the plugin for WebAssembly, then assemble
# the plugin folder (plugin.json, the .wasm and the shipped resources) in
# target/package. Run before every commit. Builds at low priority (two
# jobs, below-normal priority): other builds may be running.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '2' }
try { (Get-Process -Id $PID).PriorityClass = 'BelowNormal' } catch { }
function Run([string]$what) {
    Invoke-Expression $what
    if ($LASTEXITCODE -ne 0) { throw "failed: $what" }
}
Run 'cargo fmt --all --check'
Run 'cargo clippy --workspace --all-targets -- -D warnings'
Run 'cargo test --workspace'
Run 'cargo build -p dothingsbot --release --target wasm32-unknown-unknown'
$package = Join-Path 'target' 'package'
if (Test-Path $package) { Remove-Item -Recurse -Force $package }
New-Item -ItemType Directory -Force $package | Out-Null
Copy-Item 'plugin.json' $package
Copy-Item 'target/wasm32-unknown-unknown/release/dothingsbot.wasm' $package
Copy-Item -Recurse 'package/*' $package
Write-Output 'plugin folder: target/package (plugin.json, dothingsbot.wasm, Resources, recipes)'
