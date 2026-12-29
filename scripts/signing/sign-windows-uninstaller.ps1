#Requires -Version 5.1
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$Path,

  [string]$ExpectedThumbprint = $env:RIMEFLOW_SIGNING_THUMBPRINT,
  [string]$PfxPath = $env:RIMEFLOW_SIGNING_PFX,
  [string]$PassphraseFile = $env:RIMEFLOW_SIGNING_PASSPHRASE_FILE,
  [string]$SigntoolPath = $env:RIMEFLOW_SIGNING_SIGNTOOL
)

$ErrorActionPreference = "Stop"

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

  throw "signtool.exe was not found. Install the Windows SDK or set RIMEFLOW_SIGNING_SIGNTOOL."
}

function Read-PlainPassphrase {
  if ($PassphraseFile) {
    if (-not (Test-Path -LiteralPath $PassphraseFile -PathType Leaf)) {
      throw "Passphrase file was not found: $PassphraseFile"
    }
    $plain = [System.IO.File]::ReadAllText($PassphraseFile).TrimEnd("`r", "`n")
    if (-not $plain) {
      throw "Refusing to use an empty PFX passphrase."
    }
    return $plain
  }
  if ($env:RIMEFLOW_SIGNING_PASSPHRASE) {
    return $env:RIMEFLOW_SIGNING_PASSPHRASE
  }
  throw "Provide -PassphraseFile or RIMEFLOW_SIGNING_PASSPHRASE."
}

if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
  throw "Uninstaller was not found: $Path"
}

$thumbprint = ($ExpectedThumbprint -replace "[^0-9A-Fa-f]", "").ToUpperInvariant()
if ($thumbprint.Length -ne 40) {
  throw "Expected a 40-character SHA-1 certificate thumbprint for uninstaller signing."
}

$tool = Resolve-Signtool -RequestedPath $SigntoolPath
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
    if (-not $PfxPath -or -not (Test-Path -LiteralPath $PfxPath -PathType Leaf)) {
      throw "The RimeFlow signing certificate is neither in Cert:\CurrentUser\My nor available via RIMEFLOW_SIGNING_PFX."
    }
    $securePassword = ConvertTo-SecureString (Read-PlainPassphrase) -AsPlainText -Force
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

  & $tool sign /fd SHA256 /sha1 $thumbprint $Path | Out-Host
  if ($LASTEXITCODE -ne 0) {
    throw "signtool failed for NSIS uninstaller with exit code $LASTEXITCODE."
  }

  $signature = Get-AuthenticodeSignature -LiteralPath $Path
  if ($signature.SignatureType -ne "Authenticode" -or $null -eq $signature.SignerCertificate) {
    throw "NSIS uninstaller is not Authenticode-signed after signing: $Path"
  }
  if ($signature.SignerCertificate.Thumbprint.ToUpperInvariant() -ne $thumbprint) {
    throw "Unexpected signer certificate on NSIS uninstaller."
  }
  if ($signature.Status -notin @("Valid", "UnknownError", "NotTrusted")) {
    throw "Unexpected signature status $($signature.Status) for NSIS uninstaller."
  }
  Write-Output "Signed NSIS uninstaller: $Path ($thumbprint)"
} finally {
  if ($importedCertificate) {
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
