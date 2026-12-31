[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$WeaselRoot,

  [string]$ExpectedThumbprint,

  [string]$PfxPath,

  [string]$PassphraseFile,

  [string]$SigntoolPath,

  [string]$ReportPath,

  [string]$WinSparkleKeyFile,

  [string]$ExpectedEdDsaPublicKey,

  [string]$AppcastPath,

  [string]$ReleaseTag,

  [string]$Repository = "tianwening/rimeflow",

  [switch]$ReleaseBuild
)

$ErrorActionPreference = "Stop"

function Get-WeaselBuildInfo {
  param(
    [Parameter(Mandatory = $true)][string]$Root,
    [switch]$UseReleaseBuild
  )

  $buildScript = Join-Path $Root "build.bat"
  $contents = Get-Content -LiteralPath $buildScript -Raw

  function Get-VersionPart {
    param([string]$Name)
    $match = [regex]::Match($contents, "(?m)^if not defined $Name set $Name=(\d+)\s*$")
    if (-not $match.Success) {
      throw "Unable to read $Name from $buildScript."
    }
    return $match.Groups[1].Value
  }

  $major = Get-VersionPart -Name "VERSION_MAJOR"
  $minor = Get-VersionPart -Name "VERSION_MINOR"
  $patch = Get-VersionPart -Name "VERSION_PATCH"
  $version = "$major.$minor.$patch"
  $build = 0

  if ($UseReleaseBuild) {
    return [pscustomobject]@{
      version = $version
      build = 0
      file_version = "$version.0"
      product_version = "$version.0"
    }
  }

  $git = Get-Command "git.exe" -ErrorAction SilentlyContinue
  if ($null -eq $git) {
    throw "git.exe is required to derive the non-release Weasel build number."
  }

  $tags = @(& $git.Source -C $Root tag --sort=-creatordate)
  if ($LASTEXITCODE -ne 0) {
    throw "Unable to list Weasel tags."
  }
  $lastTag = $tags | Where-Object { $_ -match [regex]::Escape($version) } | Select-Object -First 1
  if ($lastTag) {
    $count = (& $git.Source -C $Root rev-list "$lastTag..HEAD" --count).Trim()
    if ($LASTEXITCODE -ne 0) {
      throw "Unable to count commits after $lastTag."
    }
    $build = [int]$count
  }
  $shortCommit = (& $git.Source -C $Root rev-parse --short HEAD).Trim()
  if ($LASTEXITCODE -ne 0) {
    throw "Unable to read the Weasel commit id."
  }
  $productVersion = if ($lastTag) {
    "$version.$build.$shortCommit"
  } else {
    "$version.$build"
  }

  return [pscustomobject]@{
    version = $version
    build = $build
    file_version = "$version.$build"
    product_version = $productVersion
  }
}

function Resolve-Makensis {
  $default = Join-Path ${env:ProgramFiles(x86)} "NSIS\Bin\makensis.exe"
  if (Test-Path -LiteralPath $default -PathType Leaf) {
    return $default
  }
  $command = Get-Command "makensis.exe" -ErrorAction SilentlyContinue
  if ($null -ne $command) {
    return $command.Source
  }
  throw "makensis.exe was not found. Install NSIS or add it to PATH."
}

function Write-JsonFile {
  param(
    [Parameter(Mandatory = $true)][string]$Path,
    [Parameter(Mandatory = $true)]$Value
  )

  $directory = Split-Path -Parent $Path
  if ($directory -and -not (Test-Path -LiteralPath $directory)) {
    New-Item -ItemType Directory -Force -Path $directory | Out-Null
  }
  [System.IO.File]::WriteAllText(
    $Path,
    ($Value | ConvertTo-Json -Depth 8) + "`n",
    (New-Object System.Text.UTF8Encoding($false))
  )
}

$root = (Resolve-Path -LiteralPath $WeaselRoot).Path
if ($ReportPath) {
  $ReportPath = [System.IO.Path]::GetFullPath($ReportPath)
}
$outputRoot = Join-Path $root "output"
if (-not (Test-Path -LiteralPath $outputRoot -PathType Container)) {
  throw "Weasel output directory was not found: $outputRoot"
}
$rimeflowBuild = if ($env:RIMEFLOW_BUILD -eq "1") { "1" } else { "0" }
$makensis = Resolve-Makensis
if ($rimeflowBuild -eq "1") {
  & (Join-Path $root "scripts\verify-rimeflow-identity.ps1") -OutputDirectory $outputRoot -Makensis $makensis -RequireArm64
}

$buildInfo = Get-WeaselBuildInfo -Root $root -UseReleaseBuild:$ReleaseBuild
$signingEnabled = -not [string]::IsNullOrWhiteSpace($ExpectedThumbprint)

$temporaryReportDir = $null
$binaryReportPath = $null
$installerReportPath = $null
if ($signingEnabled) {
  $signScript = Join-Path $PSScriptRoot "signing\sign-windows-artifacts.ps1"
  if (-not (Test-Path -LiteralPath $signScript -PathType Leaf)) {
    throw "Signing script was not found: $signScript"
  }

  if ($ReportPath) {
    $temporaryReportDir = Join-Path (Split-Path -Parent $ReportPath) "windows-signing-reports"
    New-Item -ItemType Directory -Force -Path $temporaryReportDir | Out-Null
    $binaryReportPath = Join-Path $temporaryReportDir "binaries.json"
    $installerReportPath = Join-Path $temporaryReportDir "installer.json"
  }

  $signArgs = @{
    Stage = "binaries"
    OutputRoot = $outputRoot
    ExpectedThumbprint = $ExpectedThumbprint
  }
  if ($PfxPath) { $signArgs.PfxPath = $PfxPath }
  if ($PassphraseFile) { $signArgs.PassphraseFile = $PassphraseFile }
  if ($SigntoolPath) { $signArgs.SigntoolPath = $SigntoolPath }
  if ($binaryReportPath) { $signArgs.ReportPath = $binaryReportPath }

  & $signScript @signArgs
  if ($LASTEXITCODE -ne 0) {
    throw "Signing Weasel binaries failed with exit code $LASTEXITCODE."
  }
}

$uninstallerSignScript = $null
$savedSigningEnv = @{}
if ($signingEnabled) {
  $uninstallerSignScript = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "signing\sign-windows-uninstaller.ps1")).Path
  $savedSigningEnv = @{
    RIMEFLOW_SIGNING_THUMBPRINT = $env:RIMEFLOW_SIGNING_THUMBPRINT
    RIMEFLOW_SIGNING_PFX = $env:RIMEFLOW_SIGNING_PFX
    RIMEFLOW_SIGNING_PASSPHRASE_FILE = $env:RIMEFLOW_SIGNING_PASSPHRASE_FILE
    RIMEFLOW_SIGNING_SIGNTOOL = $env:RIMEFLOW_SIGNING_SIGNTOOL
    RIMEFLOW_SIGNING_PASSPHRASE = $env:RIMEFLOW_SIGNING_PASSPHRASE
  }
  $env:RIMEFLOW_SIGNING_THUMBPRINT = $ExpectedThumbprint
  if ($PfxPath) { $env:RIMEFLOW_SIGNING_PFX = (Resolve-Path -LiteralPath $PfxPath).Path }
  if ($PassphraseFile) { $env:RIMEFLOW_SIGNING_PASSPHRASE_FILE = (Resolve-Path -LiteralPath $PassphraseFile).Path }
  if ($SigntoolPath) { $env:RIMEFLOW_SIGNING_SIGNTOOL = (Resolve-Path -LiteralPath $SigntoolPath).Path }
}

Push-Location -LiteralPath $root
try {
  $makensisArgs = @(
    "/DWEASEL_VERSION=$($buildInfo.version)",
    "/DWEASEL_BUILD=$($buildInfo.build)",
    "/DPRODUCT_VERSION=$($buildInfo.product_version)",
    "/DRIMEFLOW_BUILD=$rimeflowBuild",
    "output\install.nsi"
  )
  if ($uninstallerSignScript) {
    $makensisArgs = @("/DRIMEFLOW_UNINSTALLER_SIGN_SCRIPT=$uninstallerSignScript") + $makensisArgs
  }
  & $makensis @makensisArgs
  if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE."
  }
} finally {
  Pop-Location
  if ($signingEnabled) {
    foreach ($name in $savedSigningEnv.Keys) {
      if ($null -eq $savedSigningEnv[$name]) {
        Remove-Item -Path "Env:$name" -ErrorAction SilentlyContinue
      } else {
        Set-Item -Path "Env:$name" -Value $savedSigningEnv[$name]
      }
    }
  }
}

$installer = Join-Path $outputRoot "archives\weasel-$($buildInfo.product_version)-installer.exe"
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
  throw "Expected installer was not created: $installer"
}
if ($rimeflowBuild -eq "1" -and
    (Get-Item -LiteralPath $installer).VersionInfo.ProductName -ne "RimeFlow") {
  throw "The packaged installer does not declare the isolated RimeFlow product identity."
}

if ($signingEnabled) {
  $signArgs = @{
    Stage = "installer"
    OutputRoot = $outputRoot
    InstallerPath = $installer
    ExpectedThumbprint = $ExpectedThumbprint
  }
  if ($PfxPath) { $signArgs.PfxPath = $PfxPath }
  if ($PassphraseFile) { $signArgs.PassphraseFile = $PassphraseFile }
  if ($SigntoolPath) { $signArgs.SigntoolPath = $SigntoolPath }
  if ($installerReportPath) { $signArgs.ReportPath = $installerReportPath }

  & $signScript @signArgs
}

$installerSize = (Get-Item -LiteralPath $installer).Length
$installerSha256 = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
$installerSha256Path = "$installer.sha256"
[System.IO.File]::WriteAllText(
  $installerSha256Path,
  "$installerSha256  $(Split-Path -Leaf $installer)`n",
  (New-Object System.Text.UTF8Encoding($false))
)

$generatedAppcastPath = $null
if (-not [string]::IsNullOrWhiteSpace($WinSparkleKeyFile)) {
  if (-not (Test-Path -LiteralPath $WinSparkleKeyFile -PathType Leaf)) {
    throw "WinSparkle EdDSA key file was not found: $WinSparkleKeyFile"
  }
  $signUpdateScript = Join-Path $PSScriptRoot "signing\sign-winsparkle-update.mjs"
  if (-not (Test-Path -LiteralPath $signUpdateScript -PathType Leaf)) {
    throw "WinSparkle signing script was not found: $signUpdateScript"
  }
  $node = Get-Command "node" -ErrorAction SilentlyContinue
  if ($null -eq $node) {
    throw "node is required to sign the Windows WinSparkle appcast."
  }

  if (-not [string]::IsNullOrWhiteSpace($ExpectedEdDsaPublicKey)) {
    $derivedPubkey = (& $node.Source $signUpdateScript --print-pubkey --key-file $WinSparkleKeyFile).Trim()
    if ($LASTEXITCODE -ne 0) {
      throw "Failed to derive WinSparkle EdDSA public key."
    }
    if ($derivedPubkey -ne $ExpectedEdDsaPublicKey.Trim()) {
      throw "WinSparkle EdDSA key file does not match the pinned public key."
    }
  }

  $tag = $ReleaseTag
  if ([string]::IsNullOrWhiteSpace($tag)) {
    if ($env:GITHUB_REF_TYPE -eq "tag" -and -not [string]::IsNullOrWhiteSpace($env:GITHUB_REF_NAME)) {
      $tag = $env:GITHUB_REF_NAME
    } else {
      $tag = "v$($buildInfo.version)"
    }
  }
  if ([string]::IsNullOrWhiteSpace($AppcastPath)) {
    $AppcastPath = Join-Path (Split-Path -Parent $installer) "windows-appcast.xml"
  } else {
    $AppcastPath = [System.IO.Path]::GetFullPath($AppcastPath)
  }

  $installerName = Split-Path -Leaf $installer
  $downloadUrl = "https://github.com/$Repository/releases/download/$tag/$installerName"
  & $node.Source $signUpdateScript `
    --sign `
    --key-file $WinSparkleKeyFile `
    --file $installer `
    --out-appcast $AppcastPath `
    --version $buildInfo.file_version `
    --short-version $buildInfo.product_version `
    --download-url $downloadUrl `
    --appcast-url "https://github.com/$Repository/releases/latest/download/windows-appcast.xml" `
    --title "流韵输入法 Windows $($buildInfo.product_version)"
  if ($LASTEXITCODE -ne 0) {
    throw "Failed to sign Windows WinSparkle appcast."
  }
  $generatedAppcastPath = $AppcastPath
}

$summary = [pscustomobject]@{
  weasel_version = $buildInfo.version
  weasel_build = $buildInfo.build
  file_version = $buildInfo.file_version
  product_version = $buildInfo.product_version
  installer_path = $installer
  installer_sha256_path = $installerSha256Path
  installer_size_bytes = $installerSize
  installer_sha256 = $installerSha256
  appcast_path = $generatedAppcastPath
  signing_enabled = $signingEnabled
  expected_thumbprint = $ExpectedThumbprint
  binary_sign_report = $binaryReportPath
  installer_sign_report = $installerReportPath
}

if ($ReportPath) {
  Write-JsonFile -Path $ReportPath -Value $summary
}

$summary | Format-List
