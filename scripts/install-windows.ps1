#Requires -Version 5.1
[CmdletBinding()]
param(
  [string]$Tag = "latest",
  [string]$Installer,
  [string]$Repository = "tianwening/rimeflow",
  [string]$ExpectedThumbprint = "495491888456310D5F086EE86472320A28D8508E",
  [switch]$DryRun,
  [switch]$Silent
)

$ErrorActionPreference = "Stop"

function Verify-Sha256 {
  param(
    [Parameter(Mandatory = $true)][string]$FilePath,
    [Parameter(Mandatory = $true)][string]$ChecksumPath
  )

  $firstLine = Get-Content -LiteralPath $ChecksumPath -TotalCount 1
  if ($firstLine -notmatch '^([0-9a-fA-F]{64})\b') {
    throw "Invalid SHA-256 checksum file: $ChecksumPath"
  }
  $expected = $Matches[1].ToLowerInvariant()
  $actual = (Get-FileHash -LiteralPath $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -ne $expected) {
    throw "SHA-256 mismatch for $FilePath (expected $expected, got $actual)"
  }
  Write-Host "SHA-256 verified: $actual"
}

function Verify-InstallerSignature {
  param(
    [Parameter(Mandatory = $true)][string]$FilePath,
    [Parameter(Mandatory = $true)][string]$Thumbprint
  )

  $sig = Get-AuthenticodeSignature -LiteralPath $FilePath
  if ($sig.SignatureType -ne "Authenticode" -or $null -eq $sig.SignerCertificate) {
    throw "Installer is not Authenticode-signed: $FilePath"
  }
  $actualThumbprint = $sig.SignerCertificate.Thumbprint.ToUpperInvariant()
  if ($actualThumbprint -ne $Thumbprint.ToUpperInvariant()) {
    throw "Unexpected signer certificate thumbprint: $actualThumbprint (expected $Thumbprint)"
  }
  if ($sig.Status -notin @("Valid", "UnknownError", "NotTrusted")) {
    throw "Unexpected signature status $($sig.Status): $FilePath"
  }
  if ($sig.Status -ne "Valid") {
    Write-Warning "Certificate status is '$($sig.Status)' (expected for RimeFlow self-signed cert unless manually trusted)."
  }
  Write-Host "Authenticode signer verified: $actualThumbprint"
}

$tempDir = $null
try {
  $installerPath = $null
  $checksumPath = $null

  if (-not [string]::IsNullOrWhiteSpace($Installer)) {
    if (-not (Test-Path -LiteralPath $Installer -PathType Leaf)) {
      throw "Installer not found: $Installer"
    }
    $installerPath = (Resolve-Path -LiteralPath $Installer).Path
    $sidecar = "$installerPath.sha256"
    if (Test-Path -LiteralPath $sidecar -PathType Leaf) {
      $checksumPath = $sidecar
    } else {
      Write-Warning "No sidecar checksum found at $sidecar; skipping SHA-256 check."
    }
  } else {
    if ($Tag -eq "latest") {
      $apiUrl = "https://api.github.com/repos/$Repository/releases/latest"
    } else {
      if ($Tag -notmatch '^[A-Za-z0-9._-]+$') {
        throw "Invalid release tag: $Tag"
      }
      $normalizedTag = if ($Tag.StartsWith("v")) { $Tag } else { "v$Tag" }
      $apiUrl = "https://api.github.com/repos/$Repository/releases/tags/$normalizedTag"
    }

    $headers = @{
      "Accept" = "application/vnd.github+json"
      "User-Agent" = "rimeflow-install-windows"
    }
    $release = Invoke-RestMethod -Uri $apiUrl -Headers $headers
    $exeAsset = $release.assets | Where-Object { $_.name -match '^weasel-.*-installer\.exe$' } | Select-Object -First 1
    if ($null -eq $exeAsset) {
      throw "No Windows installer asset found in release $($release.tag_name)."
    }
    $shaAsset = $release.assets | Where-Object { $_.name -eq "$($exeAsset.name).sha256" } | Select-Object -First 1
    if ($null -eq $shaAsset) {
      throw "No SHA-256 checksum asset found for $($exeAsset.name) in release $($release.tag_name)."
    }

    $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("rimeflow-win-update-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tempDir | Out-Null
    $installerPath = Join-Path $tempDir $exeAsset.name
    $checksumPath = Join-Path $tempDir $shaAsset.name

    Write-Host "Downloading $($exeAsset.name) from $($release.tag_name)..."
    Invoke-WebRequest -Uri $exeAsset.browser_download_url -OutFile $installerPath -UseBasicParsing
    Invoke-WebRequest -Uri $shaAsset.browser_download_url -OutFile $checksumPath -UseBasicParsing
  }

  if ($null -ne $checksumPath) {
    Verify-Sha256 -FilePath $installerPath -ChecksumPath $checksumPath
  }
  Verify-InstallerSignature -FilePath $installerPath -Thumbprint $ExpectedThumbprint
  if ((Get-Item -LiteralPath $installerPath).VersionInfo.ProductName -ne "RimeFlow") {
    throw "This package uses the legacy Weasel identity. An isolated RimeFlow package is required."
  }

  if ($DryRun) {
    Write-Host "Dry run complete: $installerPath"
    exit 0
  }

  $principal = New-Object Security.Principal.WindowsPrincipal(
    [Security.Principal.WindowsIdentity]::GetCurrent()
  )
  if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Installation requires an elevated PowerShell window (Run as Administrator)."
  }

  $argList = if ($Silent) { @("/S", "/NORESTART") } else { @() }
  Write-Host "Launching installer: $installerPath"
  $startInfo = New-Object System.Diagnostics.ProcessStartInfo
  $startInfo.FileName = $installerPath
  $startInfo.Arguments = ($argList -join " ")
  $startInfo.WorkingDirectory = Split-Path -Parent $installerPath
  $startInfo.UseShellExecute = $false
  $startInfo.CreateNoWindow = $true
  $proc = [System.Diagnostics.Process]::Start($startInfo)
  if (-not $proc.WaitForExit(300000)) {
    $proc.Kill()
    throw "Installer timed out: $installerPath"
  }
  if ($proc.ExitCode -ne 0) {
    throw "Installer exited with code $($proc.ExitCode)."
  }
  Write-Host "RimeFlow installation completed."
} finally {
  if ($null -ne $tempDir) {
    foreach ($fileName in @($installerPath, $checksumPath)) {
      if ($fileName -and (Test-Path -LiteralPath $fileName -PathType Leaf)) {
        Remove-Item -LiteralPath $fileName -Force
      }
    }
  }
}
