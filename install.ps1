# Per-user standalone install and opt-in daily updates. See INSTALL.md.
[CmdletBinding()]
param(
  [switch]$Source,
  [switch]$AutoUpdate,
  [switch]$Check,
  [switch]$DisableAutoUpdate
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$release = 'https://github.com/Ag3nt47/Local-A.I.-Super-Harness/releases'
$root = Join-Path $env:LOCALAPPDATA 'Lash'
$bin = Join-Path $root 'bin'
$target = Join-Path $bin 'lash.exe'
$updater = Join-Path $root 'update.ps1'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$taskName = "LASH-Update-$sid"

if ($DisableAutoUpdate) {
  if (Get-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue) {
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false
  }
  if (Test-Path -LiteralPath $updater) { Remove-Item -LiteralPath $updater }
  Write-Host 'Automatic updates disabled. The installed executable was left in place.'
  return
}

function Get-LashVersion([string]$Path) {
  $line = & $Path --version
  if ($LASTEXITCODE -ne 0 -or $line -cnotmatch '^lash ([0-9]+\.[0-9]+\.[0-9]+)$') {
    throw "Unexpected executable at $Path."
  }
  return [version]$Matches[1]
}

function Get-LashRelease([string]$Destination) {
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  $manifest = Join-Path $tmp 'SHA256SUMS'
  try {
    Invoke-WebRequest "$release/latest/download/SHA256SUMS" -UseBasicParsing -TimeoutSec 30 -OutFile $manifest
  } catch {
    throw 'No accessible release. Use -Source from a checkout to build locally.'
  }
  $entry = @(Get-Content -LiteralPath $manifest | Where-Object { $_ -match '-windows-x86_64\.exe$' })
  if ($entry.Count -ne 1 -or $entry[0] -cnotmatch '^([0-9a-f]{64}) +lash-([0-9]+\.[0-9]+\.[0-9]+)-windows-x86_64\.exe$') {
    throw 'Missing or invalid release checksum.'
  }
  $expected = $Matches[1]
  $version = [version]$Matches[2]
  if ((Test-Path -LiteralPath $target) -and (Get-LashVersion $target) -ge $version) {
    Write-Host 'SwitchBlade is current or newer.'
    return
  }
  if ($Check) {
    Write-Host "lash $version is available. Install it with: lash update"
    return
  }
  $file = "lash-$version-windows-x86_64.exe"
  Invoke-WebRequest "$release/download/v$version/$file" -UseBasicParsing -TimeoutSec 180 -OutFile $Destination
  if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $expected) {
    throw 'Release checksum mismatch. Nothing installed.'
  }
  if ((Get-LashVersion $Destination) -ne $version) { throw 'Unexpected executable version.' }
}

New-Item -ItemType Directory -Force -Path $bin | Out-Null
# A program that updates itself cannot delete its old copy while it runs.
Get-ChildItem -LiteralPath $bin -Directory | Where-Object { $_.Name -match '^[0-9a-f]{32}$' } |
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
$tmp = Join-Path $bin ([Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  $new = Join-Path $tmp 'lash.exe'
  if ($Source) {
    Push-Location -LiteralPath $PSScriptRoot
    try {
      cargo build --release --locked --target-dir target
      if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed.' }
      Copy-Item -LiteralPath 'target\release\lash.exe' -Destination $new
      Get-LashVersion $new | Out-Null
    } finally {
      Pop-Location
    }
  } else {
    Get-LashRelease $new
  }
  if (Test-Path -LiteralPath $new) {
    if (Test-Path -LiteralPath $target) {
      [IO.File]::Replace($new, $target, (Join-Path $tmp 'previous.exe'))
    } else {
      [IO.File]::Move($new, $target)
    }
    Write-Host "Installed lash $(Get-LashVersion $target) at $target"
  }
} finally {
  Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($AutoUpdate) {
  Copy-Item -LiteralPath $PSCommandPath -Destination $updater -Force
  $powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
  $action = New-ScheduledTaskAction -Execute $powershell -Argument "-NoProfile -NonInteractive -File `"$updater`""
  $trigger = New-ScheduledTaskTrigger -Daily -At '12:00'
  $settings = New-ScheduledTaskSettingsSet -StartWhenAvailable
  $principal = New-ScheduledTaskPrincipal -UserId $sid -LogonType Interactive -RunLevel Limited
  Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force | Out-Null
  Write-Host 'Daily automatic updates enabled.'
}
