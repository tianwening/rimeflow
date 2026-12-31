#Requires -Version 5.1
[CmdletBinding()]
param(
  [switch]$DryRun,
  [switch]$Yes
)

$ErrorActionPreference = "Stop"
$uninstallKeys = @(
  "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\RimeFlow",
  "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\RimeFlow"
)

function Get-UninstallRecord {
  foreach ($path in $uninstallKeys) {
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

  $programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
  $expectedRoot = Join-Path $programFiles "RimeFlow\input-method"
  if ($Record.InstallLocation -ne $expectedRoot) {
    throw "The RimeFlow uninstall record does not match its dedicated installation directory."
  }
  $candidate = Join-Path $expectedRoot "uninstall.exe"
  if (-not (Test-Path -LiteralPath $candidate -PathType Leaf) -or
      (Get-Item -LiteralPath $candidate).VersionInfo.ProductName -ne "RimeFlow") {
    throw "Unable to locate an isolated RimeFlow uninstaller."
  }
  return $candidate
}

$record = Get-UninstallRecord
if ($null -eq $record) {
  Write-Host "No isolated RimeFlow installation found. The Weasel uninstall record was left alone."
  exit 0
}

$uninstaller = Get-UninstallerPath -Record $record
$installRoot = Split-Path -Parent $uninstaller
$userData = if (Test-Path -LiteralPath "HKCU:\Software\Rime\RimeFlow") {
  $configured = (Get-ItemProperty -LiteralPath "HKCU:\Software\Rime\RimeFlow").RimeUserDir
  if ($configured) { $configured } else { Join-Path $env:APPDATA "RimeFlow" }
} else {
  Join-Path $env:APPDATA "RimeFlow"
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
  $reply = Read-Host "Uninstall RimeFlow? User data will be kept. [y/N]"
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
  $receiptExists = $null -ne (Get-UninstallRecord)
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
