<#
.SYNOPSIS
Builds the RimeFlow sync core for Windows and stages the DLLs next to the
Weasel binaries.
#>

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $root "packages\Cargo.toml"
$weaselOutput = Join-Path $root "clients\windows\output"
$weaselWin32Output = Join-Path $weaselOutput "Win32"

$targets = @(
  @{ Triple = "x86_64-pc-windows-msvc"; Destination = $weaselOutput },
  @{ Triple = "i686-pc-windows-msvc"; Destination = $weaselWin32Output }
)

if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
  throw "Sync core manifest was not found: $manifest"
}

$rustup = Get-Command "rustup.exe" -ErrorAction SilentlyContinue
if ($null -ne $rustup) {
  & $rustup.Source target add "x86_64-pc-windows-msvc" "i686-pc-windows-msvc"
  if ($LASTEXITCODE -ne 0) {
    throw "Unable to install the Windows Rust targets."
  }
}

foreach ($target in $targets) {
  cargo build `
    --manifest-path $manifest `
    --locked `
    --release `
    -p rimeflow-sync-core `
    --target $target.Triple
  if ($LASTEXITCODE -ne 0) {
    throw "Failed to build rimeflow-sync-core for $($target.Triple)."
  }

  $built = Join-Path $root "packages\target\$($target.Triple)\release\rimeflow_sync_core.dll"
  if (-not (Test-Path -LiteralPath $built -PathType Leaf)) {
    throw "Expected sync core library was not produced: $built"
  }
  if (-not (Test-Path -LiteralPath $target.Destination -PathType Container)) {
    New-Item -ItemType Directory -Force -Path $target.Destination | Out-Null
  }
  $destination = Join-Path $target.Destination "rimeflow_sync_core.dll"
  Copy-Item -LiteralPath $built -Destination $destination -Force
  $size = (Get-Item -LiteralPath $destination).Length
  Write-Host "Staged $($target.Triple) sync core: $destination ($size bytes)"
}
