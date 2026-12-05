# Writes the golden files of crates/dothingsbot/tests/golden by running
# DoThingsBot's own writer code (references/dothingsbot at fb678d5) under
# Windows PowerShell 5.1 (.NET Framework 4.x, the framework the original
# ran on) with Newtonsoft.Json 11.0.2, as the original shipped.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\golden\run.ps1 `
#       -Source <path to the dothingsbot clone>
param(
    [Parameter(Mandatory = $true)][string]$Source,
    [string]$Newtonsoft = "$env:USERPROFILE\.nuget\packages\newtonsoft.json\11.0.2\lib\net45\Newtonsoft.Json.dll"
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$out = Join-Path $here '..\..\crates\dothingsbot\tests\golden'
$out = [System.IO.Path]::GetFullPath($out)
New-Item -ItemType Directory -Force $out | Out-Null
$work = Join-Path ([System.IO.Path]::GetTempPath()) 'dothingsbot-golden'

function Read-Source([string]$relative) {
    [System.IO.File]::ReadAllText((Join-Path $Source $relative))
}

# The original sources, adapted only where the C# 5 compiler of Windows
# PowerShell needs it (an inline `out int` declaration) or a Decal type is
# referenced (Config's world lookups, removed: they do not write files).
$settingsFile = (Read-Source 'MagTools\Shared\Settings\SettingsFile.cs') -replace 'int\.TryParse\(childNode\.InnerText, out int value\)', 'int.TryParse(childNode.InnerText, out value)' -replace 'List<int> returnVals = new List<int>\(\);', 'List<int> returnVals = new List<int>(); int value;'
$setting = Read-Source 'MagTools\Shared\Settings\Setting.cs'
$configLines = (Read-Source 'Config.cs') -split "`n"
# Lines 174-253: HasInfinite*, InfiniteDyeColors, GetWanted* (world and
# profile lookups); lines 1-3 and 11: the Decal, Newtonsoft and Spells usings.
$config = ($configLines | Select-Object -Index (@(3..9) + @(11..172) + @(253..($configLines.Length - 1)))) -join "`n"
$portalGem = Read-Source 'Lib\PortalGem.cs'
$playerData = Read-Source 'PlayerData.cs'
$harness = [System.IO.File]::ReadAllText((Join-Path $here 'Harness.cs'))

$provider = New-Object Microsoft.CSharp.CSharpCodeProvider
$parameters = New-Object System.CodeDom.Compiler.CompilerParameters
$parameters.GenerateInMemory = $true
$parameters.ReferencedAssemblies.AddRange(@("System.dll", "System.Xml.dll", "System.Core.dll", $Newtonsoft))
[System.Reflection.Assembly]::LoadFrom($Newtonsoft) | Out-Null
$sources = [string[]]@($harness, $settingsFile, $setting, $config, $portalGem, $playerData)
$result = $provider.CompileAssemblyFromSource($parameters, $sources)
if ($result.Errors.HasErrors) {
    $result.Errors | ForEach-Object { Write-Error -ErrorAction Continue $_.ToString() }
    throw "the harness did not compile"
}
$result.CompiledAssembly.GetType("DoThingsBot.Golden").GetMethod("Run").Invoke($null, [object[]]@([string]$out, [string]$work)) | Out-Null
Write-Output "golden files written to $out"
