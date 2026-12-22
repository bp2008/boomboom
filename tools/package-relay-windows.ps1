# Builds the relay server for Windows: one exe, zipped with the licence, in target\windows.
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")
# No Visual C++ runtime needed.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
$ErrorActionPreference = 'Continue' # cargo reports progress on stderr
& cargo build --profile dist --locked -p boomboom-relay --bin boomboom-relay
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$ErrorActionPreference = 'Stop'
$out = 'target\windows\BoomBoom Relay'
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item 'target\dist\boomboom-relay.exe' $out
Copy-Item 'LICENSE' "$out\LICENSE.txt"
Compress-Archive -Path $out -DestinationPath 'target\windows\BoomBoom-Relay-windows.zip' -Force
'{0:N0} KB exe in target\windows' -f ((Get-Item "$out\boomboom-relay.exe").Length / 1KB)
