[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [ValidateSet("binaries", "installer", "all")]
  [string]$Stage = "all",

  [Parameter(Mandatory = $true)]
  [string]$OutputRoot,

  [Parameter(Mandatory = $true)]
  [string]$ExpectedThumbprint,

  [string]$InstallerPath,

  [string]$PfxPath,

  [string]$PassphraseFile,

  [System.Security.SecureString]$PfxPassword,

  [string]$SigntoolPath,

  [string]$ReportPath
)

$ErrorActionPreference = "Stop"

function Normalize-Thumbprint {
  param([Parameter(Mandatory = $true)][string]$Value)

  $normalized = ($Value -replace "[^0-9A-Fa-f]", "").ToUpperInvariant()
  if ($normalized.Length -ne 40) {
    throw "Expected a 40-character SHA-1 certificate thumbprint."
  }
  return $normalized
}

function Resolve-Signtool {
  param([string]$RequestedPath)

  if ($RequestedPath) {
    if (-not (Test-Path -LiteralPath $RequestedPath -PathType Leaf)) {
      throw "signtool.exe was not found at $RequestedPath."
    }
    return (Resolve-Path -LiteralPath $RequestedPath).Path
  }

  $command = Get-Command "signtool.exe" -ErrorAction SilentlyContinue
  if ($null -ne $command) {
    return $command.Source
  }

  $kitsRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
  if (Test-Path -LiteralPath $kitsRoot) {
    $candidate = Get-ChildItem -LiteralPath $kitsRoot -Directory |
      Sort-Object Name -Descending |
      ForEach-Object {
        $tool = Join-Path $_.FullName "x64\signtool.exe"
        if (Test-Path -LiteralPath $tool -PathType Leaf) {
          Get-Item -LiteralPath $tool
        }
      } |
      Select-Object -First 1
    if ($null -ne $candidate) {
      return $candidate.FullName
    }
  }

  throw "signtool.exe was not found. Install the Windows SDK or pass -SigntoolPath."
}

function Read-SigningPassword {
  if ($null -ne $PfxPassword) {
    return $PfxPassword
  }
  if ($PassphraseFile) {
    if (-not (Test-Path -LiteralPath $PassphraseFile -PathType Leaf)) {
      throw "Passphrase file was not found: $PassphraseFile"
    }
    $plain = [System.IO.File]::ReadAllText($PassphraseFile).TrimEnd("`r", "`n")
    if (-not $plain) {
      throw "Refusing to use an empty PFX passphrase."
    }
    return (ConvertTo-SecureString $plain -AsPlainText -Force)
  }
  if ($env:RIMEFLOW_SIGNING_PASSPHRASE) {
    return (ConvertTo-SecureString $env:RIMEFLOW_SIGNING_PASSPHRASE -AsPlainText -Force)
  }
  throw "Provide -PfxPassword, -PassphraseFile, or RIMEFLOW_SIGNING_PASSPHRASE."
}

function Get-Sha256 {
  param([Parameter(Mandatory = $true)][string]$Path)
  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Assert-Signature {
  param(
    [Parameter(Mandatory = $true)][string]$Path,
    [Parameter(Mandatory = $true)][string]$Thumbprint
  )

  $signature = Get-AuthenticodeSignature -LiteralPath $Path
  if ($signature.SignatureType -ne "Authenticode") {
    throw "File is not Authenticode-signed: $Path"
  }
  if ($null -eq $signature.SignerCertificate) {
    throw "No signer certificate is present: $Path"
  }
  if ($signature.SignerCertificate.Thumbprint.ToUpperInvariant() -ne $Thumbprint) {
    throw "Unexpected signer certificate on $Path."
  }
  if ($signature.Status -notin @("Valid", "UnknownError", "NotTrusted")) {
    throw "Signature status is $($signature.Status) for $Path."
  }
  return $signature
}

function Get-SigningTargets {
  param(
    [Parameter(Mandatory = $true)][string]$Root,
    [Parameter(Mandatory = $true)][ValidateSet("binaries", "installer", "all")][string]$RequestedStage,
    [string]$ExplicitInstallerPath
  )

  $targets = @()
  if ($RequestedStage -in @("binaries", "all")) {
    $coreNames = @(
      "WeaselServer.exe",
      "WeaselDeployer.exe",
      "WeaselSetup.exe",
      "weasel.dll",
      "weaselx64.dll"
    )
    foreach ($name in $coreNames) {
      $path = Join-Path $Root $name
      if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Required Weasel build output is missing: $path"
      }
      $targets += $path
    }

    foreach ($name in @("weaselARM.dll", "weaselARM64.dll", "weaselARM64X.dll")) {
      $path = Join-Path $Root $name
      if (Test-Path -LiteralPath $path -PathType Leaf) {
        $targets += $path
      }
    }

    $win32Root = Join-Path $Root "Win32"
    if (Test-Path -LiteralPath $win32Root -PathType Container) {
      foreach ($name in @("WeaselServer.exe", "WeaselDeployer.exe")) {
        $path = Join-Path $win32Root $name
        if (Test-Path -LiteralPath $path -PathType Leaf) {
          $targets += $path
        }
      }
      $win32SyncCore = Join-Path $win32Root "rimeflow_sync_core.dll"
      if (Test-Path -LiteralPath $win32SyncCore -PathType Leaf) {
        $targets += $win32SyncCore
      }
    }

    $syncCore = Join-Path $Root "rimeflow_sync_core.dll"
    if (Test-Path -LiteralPath $syncCore -PathType Leaf) {
      $targets += $syncCore
    }
  }

  if ($RequestedStage -in @("installer", "all")) {
    if ($ExplicitInstallerPath) {
      if (-not (Test-Path -LiteralPath $ExplicitInstallerPath -PathType Leaf)) {
        throw "Installer was not found: $ExplicitInstallerPath"
      }
      $targets += (Resolve-Path -LiteralPath $ExplicitInstallerPath).Path
    } else {
      $archivesRoot = Join-Path $Root "archives"
      if (-not (Test-Path -LiteralPath $archivesRoot -PathType Container)) {
        throw "Installer output directory was not found: $archivesRoot"
      }
      $installers = @(Get-ChildItem -LiteralPath $archivesRoot -Filter "weasel-*-installer.exe" -File)
      if ($installers.Count -ne 1) {
        throw "Expected exactly one Weasel installer in $archivesRoot; found $($installers.Count)."
      }
      $targets += $installers[0].FullName
    }
  }

  return $targets
}

$thumbprint = Normalize-Thumbprint -Value $ExpectedThumbprint
$resolvedRoot = (Resolve-Path -LiteralPath $OutputRoot).Path
$tool = Resolve-Signtool -RequestedPath $SigntoolPath
$targets = @(Get-SigningTargets -Root $resolvedRoot -RequestedStage $Stage -ExplicitInstallerPath $InstallerPath)

if ($targets.Count -eq 0) {
  throw "No signing targets were selected."
}

$certificate = $null
$importedCertificate = $false

$store = New-Object System.Security.Cryptography.X509Certificates.X509Store(
  "My",
  [System.Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser
)
$store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadOnly)
try {
  $existing = $store.Certificates.Find(
    [System.Security.Cryptography.X509Certificates.X509FindType]::FindByThumbprint,
    $thumbprint,
    $false
  )
  if ($existing.Count -gt 0) {
    $certificate = $existing[0]
  }
} finally {
  $store.Close()
}

try {
  if ($null -eq $certificate) {
    if (-not $PfxPath) {
      throw "Certificate $thumbprint is not in Cert:\CurrentUser\My and no -PfxPath was provided."
    }
    if (-not (Test-Path -LiteralPath $PfxPath -PathType Leaf)) {
      throw "PFX file was not found: $PfxPath"
    }
    $securePassword = Read-SigningPassword
    $imported = Import-PfxCertificate `
      -FilePath $PfxPath `
      -CertStoreLocation "Cert:\CurrentUser\My" `
      -Password $securePassword
    if ($imported.Thumbprint.ToUpperInvariant() -ne $thumbprint) {
      throw "The PFX certificate does not match the pinned signing thumbprint."
    }
    $certificate = $imported
    $importedCertificate = $true
  }

  if (-not $certificate.HasPrivateKey) {
    throw "Signing certificate $thumbprint has no usable private key."
  }

  $results = @()
  foreach ($target in $targets) {
    $before = Get-Sha256 -Path $target
    & $tool sign /fd SHA256 /sha1 $thumbprint $target | Out-Host
    if ($LASTEXITCODE -ne 0) {
      throw "signtool failed for $target with exit code $LASTEXITCODE."
    }

    $signature = Assert-Signature -Path $target -Thumbprint $thumbprint
    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
      $certificateSha256 = [System.BitConverter]::ToString(
        $sha256.ComputeHash($signature.SignerCertificate.RawData)
      ).Replace("-", "")
    } finally {
      $sha256.Dispose()
    }
    $relative = $target.Substring($resolvedRoot.Length).TrimStart("\")
    $results += [pscustomobject]@{
      path = $target
      relative_path = $relative
      sha256_before = $before
      sha256_after = Get-Sha256 -Path $target
      signer_subject = $signature.SignerCertificate.Subject
      signer_sha1 = $signature.SignerCertificate.Thumbprint
      signer_sha256 = $certificateSha256
      authenticode_status = $signature.Status
      signature_type = $signature.SignatureType.ToString()
    }
  }

  $report = [pscustomobject]@{
    stage = $Stage
    signtool = $tool
    signer_thumbprint = $thumbprint
    artifacts = $results
  }

  if ($ReportPath) {
    $reportDir = Split-Path -Parent $ReportPath
    if ($reportDir -and -not (Test-Path -LiteralPath $reportDir)) {
      New-Item -ItemType Directory -Force -Path $reportDir | Out-Null
    }
    $json = $report | ConvertTo-Json -Depth 6
    [System.IO.File]::WriteAllText(
      $ReportPath,
      $json + "`n",
      (New-Object System.Text.UTF8Encoding($false))
    )
  }

  $results | Format-Table relative_path, sha256_after, signer_sha1, authenticode_status -AutoSize
}
finally {
  if ($importedCertificate -and $null -ne $certificate) {
    $cleanupStore = New-Object System.Security.Cryptography.X509Certificates.X509Store(
      "My",
      [System.Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser
    )
    $cleanupStore.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
    try {
      $matches = $cleanupStore.Certificates.Find(
        [System.Security.Cryptography.X509Certificates.X509FindType]::FindByThumbprint,
        $thumbprint,
        $false
      )
      foreach ($match in $matches) {
        $cleanupStore.Remove($match)
      }
    } finally {
      $cleanupStore.Close()
    }
  }
}
