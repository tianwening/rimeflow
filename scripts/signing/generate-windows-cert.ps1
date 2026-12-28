param(
  [string]$Subject = "CN=RimeFlow Development Signing, O=RimeFlow",
  [string]$OutputDir = (Join-Path $HOME ".config\rimeflow\signing\windows"),
  [int]$Years = 5,
  [System.Security.SecureString]$PfxPassword = $null
)

$ErrorActionPreference = "Stop"

if ($null -eq $PfxPassword) {
  if ($env:RIMEFLOW_SIGNING_PASSPHRASE) {
    $PfxPassword = ConvertTo-SecureString $env:RIMEFLOW_SIGNING_PASSPHRASE -AsPlainText -Force
  } else {
    $PfxPassword = Read-Host -AsSecureString "PFX passphrase"
  }
}

if ($PfxPassword.Length -eq 0) {
  throw "Refusing to create an unencrypted signing key."
}

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

$cert = New-SelfSignedCertificate `
  -Type CodeSigningCert `
  -Subject $Subject `
  -FriendlyName "RimeFlow Development Signing" `
  -CertStoreLocation "Cert:\CurrentUser\My" `
  -KeyExportPolicy Exportable `
  -KeyAlgorithm RSA `
  -KeyLength 3072 `
  -HashAlgorithm SHA256 `
  -NotAfter (Get-Date).AddYears($Years)

$pfxPath = Join-Path $OutputDir "rimeflow-windows-signing.pfx"
$cerPath = Join-Path $OutputDir "rimeflow-windows-signing.cer"

Export-PfxCertificate -Cert $cert -FilePath $pfxPath -Password $PfxPassword | Out-Null
Export-Certificate -Cert $cert -FilePath $cerPath | Out-Null

$acl = Get-Acl $pfxPath
$acl.SetAccessRuleProtection($true, $false)
$rule = New-Object System.Security.AccessControl.FileSystemAccessRule(
  [System.Security.Principal.WindowsIdentity]::GetCurrent().Name,
  "FullControl",
  "Allow"
)
$acl.SetAccessRule($rule)
Set-Acl -Path $pfxPath -AclObject $acl

Write-Host "Created stable self-signed Windows code signing certificate."
Write-Host "Subject:     $($cert.Subject)"
Write-Host "Thumbprint:  $($cert.Thumbprint)"
Write-Host "Certificate: $cerPath"
Write-Host "PKCS#12:     $pfxPath"
Write-Host ""
Write-Host "This certificate is stable across rebuilds. It is not a commercial CA"
Write-Host "certificate, so SmartScreen may still warn until users trust the"
Write-Host "certificate locally. Never commit the PFX file or its passphrase."
