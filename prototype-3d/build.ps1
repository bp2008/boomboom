# Builds the prototype. By default includes DLSS, which needs three things outside this repo (paths below).
# Usage:  .\build.ps1 [-NoDlss] [-Dist] [-Run] [game arguments]
param(
    [switch]$NoDlss,
    [switch]$Dist,
    [switch]$Run,
    [string]$SdkRoot = "$env:USERPROFILE\Source\SDKs",
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$GameArgs
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$cargoProfile = if ($Dist) { 'dist' } else { 'release' }
$cargoArgs = @('build', '--profile', $cargoProfile)
if (-not $NoDlss) {
    $env:DLSS_SDK = Join-Path $SdkRoot 'DLSS-310.9.16'
    $env:VULKAN_SDK = Join-Path $SdkRoot 'Vulkan-Headers-1.4.370'
    $env:LIBCLANG_PATH = Join-Path $SdkRoot 'libclang-18.1.1\clang\native'
    foreach ($p in $env:DLSS_SDK, $env:VULKAN_SDK, $env:LIBCLANG_PATH) {
        if (-not (Test-Path $p)) { throw "Missing $p. See README.md, or build with -NoDlss." }
    }
    $cargoArgs += @('--features', 'dlss')
}
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = Join-Path $PSScriptRoot "target\$cargoProfile"
if (-not $NoDlss) {
    Copy-Item "$env:DLSS_SDK\lib\Windows_x86_64\rel\nvngx_dlss*.dll" $out -Force
}
if ($Run) { & "$out\boomboom-prototype-3d.exe" @GameArgs }
