[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$WeaselRoot,

  [string]$ExpectedThumbprint,

  [string]$PfxPath,

  [string]$PassphraseFile,

  [string]$SigntoolPath,

  [string]$ReportPath,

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

$buildInfo = Get-WeaselBuildInfo -Root $root -UseReleaseBuild:$ReleaseBuild
$makensis = Resolve-Makensis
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
}

Push-Location -LiteralPath $root
try {
  & $makensis `
    "/DWEASEL_VERSION=$($buildInfo.version)" `
    "/DWEASEL_BUILD=$($buildInfo.build)" `
    "/DPRODUCT_VERSION=$($buildInfo.product_version)" `
    "output\install.nsi"
  if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE."
  }
} finally {
  Pop-Location
}

$installer = Join-Path $outputRoot "archives\weasel-$($buildInfo.product_version)-installer.exe"
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
  throw "Expected installer was not created: $installer"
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

$summary = [pscustomobject]@{
  weasel_version = $buildInfo.version
  weasel_build = $buildInfo.build
  product_version = $buildInfo.product_version
  installer_path = $installer
  installer_size_bytes = (Get-Item -LiteralPath $installer).Length
  installer_sha256 = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
  signing_enabled = $signingEnabled
  expected_thumbprint = $ExpectedThumbprint
  binary_sign_report = $binaryReportPath
  installer_sign_report = $installerReportPath
}

if ($ReportPath) {
  Write-JsonFile -Path $ReportPath -Value $summary
}

$summary | Format-List
