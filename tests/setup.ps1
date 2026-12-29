# Installs, uses and removes Binge the way Windows does it. Meant for a throw-away machine.
#   tests/setup.ps1 -Setup <setup file> -Name <product name> -Class <class of its videos> -Clip <a short video>
param([string]$Setup, [string]$Name = 'Binge', [string]$Class = 'Binge.Video', [string]$Clip)
$ErrorActionPreference = 'Stop'
$script:failed = 0
function Check([string]$What, [scriptblock]$Test) {
  try { $r = & $Test; if ($r -eq $false) { throw 'not so' }; Write-Host "ok    $What$(if ($r -is [string]) { ": $r" })" }
  catch { $script:failed++; Write-Host "FAIL  ${What}: $_" }
}
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class OpenWith {
  [ComImport, Guid("973810ae-9599-4b88-9e4d-6ee98c9552da"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnum { [PreserveSig] int Next(int n, out IHandler h, out int got); }
  [ComImport, Guid("F04061AC-1659-4a3f-A954-775AA57FC083"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IHandler { void GetName([MarshalAs(UnmanagedType.LPWStr)] out string s); void GetUIName([MarshalAs(UnmanagedType.LPWStr)] out string s); }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)] static extern void SHAssocEnumHandlers(string ext, int filter, out IEnum list);
  public static string[] For(string ext) { IEnum e; SHAssocEnumHandlers(ext, 0, out e); var all = new List<string>(); IHandler h; int got; while (e.Next(1, out h, out got) == 0 && got == 1) { string s; h.GetUIName(out s); all.Add(s); } return all.ToArray(); }
}
'@
$usual = { (Get-ItemProperty "Registry::HKEY_CLASSES_ROOT\.mkv" -ErrorAction SilentlyContinue).'(default)' }
$before = & $usual
$dir = Join-Path $env:LOCALAPPDATA $Name
$exe = Join-Path $dir "$Name.exe"
$types = 'mkv mp4 avi mov ts webm wmv'.Split(' ')

Check 'installs without questions or an administrator' { $p = Start-Process $Setup '/S' -Wait -PassThru; if ($p.ExitCode) { throw "exit $($p.ExitCode)" }; Test-Path $exe }
Check 'everything it needs is there' { (Test-Path "$dir\libmpv-2.dll") -and (Get-ChildItem "$dir\fonts\*.ttf").Count -ge 20 }
Check 'it is in the Start menu' { [bool](Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter "$Name.lnk") }
Check 'Windows offers it under Open with' { foreach ($t in $types) { if ([OpenWith]::For(".$t") -notcontains $Name) { throw ".$t offers: $([OpenWith]::For(".$t") -join ', ')" } }; $types -join ' ' }
Check 'it is in the list for Default apps' { $c = (Get-ItemProperty HKCU:\Software\RegisteredApplications).$Name; $a = Get-ItemProperty "HKCU:\$c\FileAssociations"; ($a.'.mkv' -eq $Class) -and ((Get-ItemProperty "HKCU:\$c").ApplicationName -eq $Name) }
Check 'the usual player stays the usual player' { (& $usual) -eq $before }

$folder = Join-Path $env:TEMP ('My films ' + [char]0x0641 + [char]0x06CC + [char]0x0644 + [char]0x0645)
New-Item -ItemType Directory -Force $folder | Out-Null
$film = Join-Path $folder 'A film (2015) & more.mkv'
Copy-Item $Clip $film
$env:BINGE_DATA = Join-Path $env:TEMP 'binge-data'; $env:PARDEH_DATA = $env:BINGE_DATA
$env:BINGE_MPV_LOG = Join-Path $env:TEMP 'mpv.log'; $env:PARDEH_MPV_LOG = $env:BINGE_MPV_LOG
Check 'a video opened through Windows plays' {
  $info = New-Object System.Diagnostics.ProcessStartInfo $film
  $command = (Get-ItemProperty "Registry::HKEY_CLASSES_ROOT\$Class\shell\open\command").'(default)'
  if ($command -ne "`"$exe`" `"%1`"") { throw "command $command" }
  # What Explorer does with this command.
  $p = Start-Process $exe "`"$film`"" -PassThru
  for ($i = 0; $i -lt 60; $i++) { Start-Sleep -Milliseconds 500; if ((Test-Path $env:BINGE_MPV_LOG) -and (Select-String -Path $env:BINGE_MPV_LOG -SimpleMatch 'starting video playback', 'first video frame' -Quiet)) { break } }
  $log = Get-Content $env:BINGE_MPV_LOG -Raw -Encoding UTF8
  $played = $log -match 'first video frame|starting video playback|playback restart complete'
  $p.CloseMainWindow() | Out-Null
  if (-not $p.WaitForExit(9000)) { $p.Kill(); throw 'it did not close' }
  if (-not $log.Contains($film)) { throw 'the file name did not arrive whole' }
  if (-not $played) { throw ($log.Substring([Math]::Max(0, $log.Length - 1500))) }
}
Check 'installing over it works' { $p = Start-Process $Setup '/S' -Wait -PassThru; ($p.ExitCode -eq 0) -and ([OpenWith]::For('.mkv') -contains $Name) }
Check 'it can be removed' { $u = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Name").UninstallString.Trim('"'); Start-Process $u '/S' -Wait; for ($i = 0; $i -lt 40 -and (Test-Path $exe); $i++) { Start-Sleep -Milliseconds 500 }; -not (Test-Path $exe) }
Check 'nothing of it stays in Windows' {
  Start-Sleep 1
  $left = @("HKCU:\Software\Classes\$Class", "HKCU:\Software\Classes\Applications\$Name.exe", "HKCU:\Software\$Name\Capabilities") | Where-Object { Test-Path $_ }
  if ((Get-ItemProperty HKCU:\Software\RegisteredApplications -ErrorAction SilentlyContinue).$Name) { $left += 'RegisteredApplications' }
  if ((Get-Item HKCU:\Software\Classes\.mkv\OpenWithProgids -ErrorAction SilentlyContinue).Property -contains $Class) { $left += '.mkv' }
  if ($left) { throw ($left -join ', ') }
}
Check 'the usual player is still the usual player' { (& $usual) -eq $before }
Write-Host $(if ($script:failed) { "$script:failed failed" } else { 'all passed' })
exit [int]($script:failed -gt 0)
