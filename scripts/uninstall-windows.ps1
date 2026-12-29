#Requires -Version 5.1
[CmdletBinding()]
param(
  [switch]$DryRun,
  [switch]$Yes
)

$ErrorActionPreference = "Stop"

function Get-UninstallRecord {
  $paths = @(
    "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Weasel",
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Weasel"
  )
  foreach ($path in $paths) {
    if (Test-Path -LiteralPath $path) {
      $record = Get-ItemProperty -LiteralPath $path
      if ($record.UninstallString) {
        return $record
      }
    }
  }
  return $null
}

function Get-UninstallerPath {
  param([Parameter(Mandatory = $true)]$Record)

  if ($Record.InstallLocation) {
    $candidate = Join-Path $Record.InstallLocation "uninstall.exe"
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
      return $candidate
    }
  }

  $command = [string]$Record.UninstallString
  if ($command -match '^\s*"([^"]+)"') {
    $candidate = $Matches[1]
  } else {
    $candidate = ($command -split '\s+', 2)[0]
  }
  if (Test-Path -LiteralPath $candidate -PathType Leaf) {
    return $candidate
  }

  foreach ($root in @(
      "HKLM:\SOFTWARE\Rime\Weasel",
      "HKLM:\SOFTWARE\WOW6432Node\Rime\Weasel")) {
    if (Test-Path -LiteralPath $root) {
      $weaselRoot = (Get-ItemProperty -LiteralPath $root).WeaselRoot
      if ($weaselRoot) {
        $candidate = Join-Path $weaselRoot "uninstall.exe"
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
          return $candidate
        }
      }
    }
  }
  throw "Unable to locate the installed Weasel uninstaller."
}

$record = Get-UninstallRecord
if ($null -eq $record) {
  Write-Host "Weasel is not installed; nothing to remove."
  exit 0
}

$uninstaller = Get-UninstallerPath -Record $record
$installRoot = Split-Path -Parent $uninstaller
$userData = if (Test-Path -LiteralPath "HKCU:\Software\Rime\Weasel") {
  $configured = (Get-ItemProperty -LiteralPath "HKCU:\Software\Rime\Weasel").RimeUserDir
  if ($configured) { $configured } else { Join-Path $env:APPDATA "Rime" }
} else {
  Join-Path $env:APPDATA "Rime"
}

Write-Host "Uninstaller: $uninstaller"
Write-Host "User data kept: $userData"

if ($DryRun) {
  Write-Host "Dry run: would run the installed uninstaller with /S /NORESTART."
  exit 0
}

$principal = New-Object Security.Principal.WindowsPrincipal(
  [Security.Principal.WindowsIdentity]::GetCurrent()
)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
  throw "Uninstall requires an elevated PowerShell window (Run as Administrator)."
}

if (-not $Yes) {
  $reply = Read-Host "Uninstall Weasel/current RimeFlow Weasel package? User data will be kept. [y/N]"
  if ($reply -notmatch '^(?i:y|yes)$') {
    Write-Host "Cancelled."
    exit 1
  }
}

$startInfo = New-Object System.Diagnostics.ProcessStartInfo
$startInfo.FileName = $uninstaller
$startInfo.Arguments = "/S /NORESTART"
$startInfo.WorkingDirectory = $installRoot
$startInfo.UseShellExecute = $false
$startInfo.CreateNoWindow = $true
$process = [System.Diagnostics.Process]::Start($startInfo)
if (-not $process.WaitForExit(30000)) {
  $process.Kill()
  throw "Uninstaller timed out: $uninstaller"
}
if ($process.ExitCode -ne 0) {
  throw "Uninstaller exited with code $($process.ExitCode)."
}

$deadline = (Get-Date).AddSeconds(180)
$completed = $false
while ((Get-Date) -lt $deadline) {
  $rootExists = Test-Path -LiteralPath $installRoot
  $receiptExists = (
    (Test-Path -LiteralPath "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Weasel") -or
    (Test-Path -LiteralPath "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Weasel")
  )
  if (-not $rootExists -and -not $receiptExists) {
    $completed = $true
    break
  }
  Start-Sleep -Milliseconds 500
}
if (-not $completed) {
  throw "Uninstall did not finish within 180 seconds for $installRoot."
}
Start-Sleep -Seconds 2

Write-Host "Uninstall completed. User data under $userData was left untouched."
