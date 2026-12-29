# Writes latest.json, the file installed copies read to learn of a new version. It goes
# into the release next to the setup file. The setup must have been built with
# tools\updater.conf.json and a signing key, which leaves a .sig file beside it.
param(
  [Parameter(Mandatory)][string]$Setup,
  # Where the setup file will be downloaded from.
  [Parameter(Mandatory)][string]$Url,
  [string]$Out = "latest.json",
  # Read from tauri.conf.json unless given.
  [string]$Version
)
$ErrorActionPreference = "Stop"
$config = Join-Path (Split-Path $PSScriptRoot) "src-tauri\tauri.conf.json"
if (-not $Version) { $Version = (Get-Content $config -Raw | ConvertFrom-Json).version }
$signature = (Get-Content "$Setup.sig" -Raw).Trim()
$json = @{ version = $version; platforms = @{ "windows-x86_64" = @{ signature = $signature; url = $Url } } } | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out), $json)
Write-Host "latest.json for $version written to $Out"
