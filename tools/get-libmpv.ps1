# Fetches the libmpv build Binge is tested with, checks it, and puts it where the build expects it.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$name = 'mpv-dev-x86_64-20261210-git-afd386480c.7z'
$hash = '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5'
$target = Join-Path $PSScriptRoot '..\src-tauri\mpv'
$work = Join-Path ([IO.Path]::GetTempPath()) ("binge-libmpv-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $work, $target | Out-Null
try {
    $archive = Join-Path $work $name
    Invoke-WebRequest "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/$name" -OutFile $archive -UseBasicParsing
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $hash) { throw 'The download does not match its checksum. Nothing was installed.' }
    # Windows 11 can unpack 7z itself; otherwise 7-Zip is needed.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $work libmpv-2.dll
    if ($LASTEXITCODE -ne 0) { & 7z e $archive "-o$work" libmpv-2.dll -y | Out-Null }
    if (-not (Test-Path (Join-Path $work 'libmpv-2.dll'))) { throw 'The archive could not be unpacked. Install 7-Zip and run this again.' }
    Copy-Item (Join-Path $work 'libmpv-2.dll') $target -Force
    'libmpv-2.dll is in src-tauri\mpv'
} finally {
    Remove-Item $work -Recurse -Force
}
