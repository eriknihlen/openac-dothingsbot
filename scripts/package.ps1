# Build the release package: run check.ps1 first (it builds target/package).
# Copies the plugin folder, adds the licences (as .txt: a plugin package
# ships only allowed file types), and packs it with OpenAC's plugincheck:
#   pwsh scripts/package.ps1 <out folder> [plugincheck path]
# Writes <out>/openac.dothingsbot-<version>.zip, its .sha256 and plugin.json.
param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$PluginCheck = 'plugincheck'
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot '..'
$package = Join-Path $root 'target/package'
if (-not (Test-Path (Join-Path $package 'dothingsbot.wasm'))) {
    throw 'target/package is missing: run scripts/check.ps1 first'
}
$staging = Join-Path ([System.IO.Path]::GetTempPath()) ("dothingsbot-package-" + [guid]::NewGuid())
Copy-Item -Recurse $package $staging
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $staging 'LICENSE.txt')
Copy-Item (Join-Path $root 'LICENSE-LGPL-2.1') (Join-Path $staging 'LICENSE-LGPL-2.1.txt')
Copy-Item (Join-Path $root 'NOTICE.md') (Join-Path $staging 'NOTICE.md')
New-Item -ItemType Directory -Force $Out | Out-Null
try {
    & $PluginCheck pack $staging $Out
    if ($LASTEXITCODE -ne 0) { throw 'plugincheck pack failed' }
    $zip = Get-ChildItem $Out -Filter 'openac.dothingsbot-*.zip' | Sort-Object LastWriteTime | Select-Object -Last 1
    & $PluginCheck $zip.FullName
    if ($LASTEXITCODE -ne 0) { throw 'plugincheck refused the package' }
} finally {
    Remove-Item -Recurse -Force $staging
}
