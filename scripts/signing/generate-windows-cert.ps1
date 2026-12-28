param(
  [string]$Subject = "CN=RimeFlow Stable Signing, O=RimeFlow",
  [string]$OutputDir = (Join-Path $HOME ".config\rimeflow\signing\windows"),
  [int]$Years = 20,
  [System.Security.SecureString]$PfxPassword = $null
)

$ErrorActionPreference = "Stop"

$pfxPath = Join-Path $OutputDir "rimeflow-windows-signing.pfx"
$cerPath = Join-Path $OutputDir "rimeflow-windows-signing.cer"
$passPath = Join-Path $OutputDir "rimeflow-windows-signing.pfx.passphrase"

foreach ($path in @($pfxPath, $cerPath, $passPath)) {
  if (Test-Path -LiteralPath $path) {
    throw "Refusing to overwrite existing signing material in $OutputDir. Back up and move the existing files before generating a new certificate."
  }
}

$generatedPassphrase = $null
if ($null -eq $PfxPassword) {
  if ($env:RIMEFLOW_SIGNING_PASSPHRASE) {
    $PfxPassword = ConvertTo-SecureString $env:RIMEFLOW_SIGNING_PASSPHRASE -AsPlainText -Force
  } else {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try {
      $rng.GetBytes($bytes)
    } finally {
      $rng.Dispose()
    }
    $generatedPassphrase = [Convert]::ToBase64String($bytes)
    $PfxPassword = ConvertTo-SecureString $generatedPassphrase -AsPlainText -Force
  }
}

if ($PfxPassword.Length -eq 0) {
  throw "Refusing to create an unencrypted signing key."
}

function Protect-SecretFile {
  param([Parameter(Mandatory = $true)][string]$Path)

  $acl = Get-Acl -LiteralPath $Path
  $acl.SetAccessRuleProtection($true, $false)
  $rule = New-Object System.Security.AccessControl.FileSystemAccessRule(
    [System.Security.Principal.WindowsIdentity]::GetCurrent().Name,
    "FullControl",
    "Allow"
  )
  $acl.SetAccessRule($rule)
  Set-Acl -LiteralPath $Path -AclObject $acl
}

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

$cert = New-SelfSignedCertificate `
  -Type CodeSigningCert `
  -Subject $Subject `
  -FriendlyName "RimeFlow Stable Signing" `
  -CertStoreLocation "Cert:\CurrentUser\My" `
  -KeyExportPolicy Exportable `
  -KeyAlgorithm RSA `
  -KeyLength 3072 `
  -HashAlgorithm SHA256 `
  -KeyUsage DigitalSignature `
  -KeyUsageProperty Sign `
  -NotAfter (Get-Date).AddYears($Years)

Export-PfxCertificate -Cert $cert -FilePath $pfxPath -Password $PfxPassword | Out-Null
Export-Certificate -Cert $cert -FilePath $cerPath | Out-Null

Protect-SecretFile -Path $pfxPath

if ($null -ne $generatedPassphrase) {
  $utf8 = New-Object System.Text.UTF8Encoding($false)
  [System.IO.File]::WriteAllText($passPath, $generatedPassphrase + "`n", $utf8)
  Protect-SecretFile -Path $passPath
}

$sha256 = [System.Security.Cryptography.SHA256]::Create()
try {
  $certSha256 = ([System.BitConverter]::ToString($sha256.ComputeHash($cert.RawData))).Replace("-", "")
} finally {
  $sha256.Dispose()
}

Write-Host "Created RimeFlow stable self-signed Windows code signing certificate."
Write-Host "Subject:     $($cert.Subject)"
Write-Host "SHA-1:       $($cert.Thumbprint)"
Write-Host "SHA-256:     $certSha256"
Write-Host "Certificate: $cerPath"
Write-Host "PKCS#12:     $pfxPath"
if ($null -ne $generatedPassphrase) {
  Write-Host "Passphrase:  $passPath"
}
Write-Host ""
Write-Host "This certificate is stable across rebuilds. It is not a commercial CA"
Write-Host "certificate, so SmartScreen may still warn until users trust the"
Write-Host "certificate locally. Back up the PFX and passphrase offline; losing or"
Write-Host "replacing them changes the publisher identity. Never commit either file."
