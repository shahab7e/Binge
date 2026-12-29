# Makes the key that new versions are signed with, once, and puts its public half in the
# app. The private half stays in your user folder; keep a copy of it and of its password
# somewhere safe, because copies already installed take no other key.
#
#   powershell -ExecutionPolicy Bypass -File tools\make-update-key.ps1
param([string]$Key = "$HOME\.tauri\binge-update.key")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot

if (-not (Test-Path $Key)) {
  New-Item -ItemType Directory -Force (Split-Path $Key) | Out-Null
  Push-Location $root
  try {
    Write-Host "It asks for a password, twice. Nothing shows while you type it; that is normal. Press Enter after each."
    npx tauri signer generate -w $Key
    if ($LASTEXITCODE -ne 0) { throw "No key was made." }
  } finally { Pop-Location }
}

$public = (Get-Content "$Key.pub" -Raw).Trim()
$config = Join-Path $root "src-tauri\tauri.conf.json"
$text = [IO.File]::ReadAllText($config)
$pattern = '("pubkey"\s*:\s*")[^"]*(")'
if ($text -notmatch $pattern) { throw "tauri.conf.json has no pubkey line." }
[IO.File]::WriteAllText($config, [regex]::Replace($text, $pattern, "`${1}$public`${2}"))

Write-Host ""
Write-Host "Done. The public key is in src-tauri\tauri.conf.json."
Write-Host "The private key is in $Key - never share it or put it in the repository."
