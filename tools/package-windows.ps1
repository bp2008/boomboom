# Builds the game as it would be given to players: one exe, zipped with the licence, in target\windows.
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")
# No Visual C++ runtime needed on the player's computer.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
$ErrorActionPreference = 'Continue' # cargo reports progress on stderr
# The map lists where every function is. A short form of it goes into the game, for crash reports.
$map = "$PWD\target\dist\boomboom.map"
& cargo rustc --profile dist -p boomboom --bin boomboom --locked -- -C "link-arg=/MAP:$map"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& cargo run --release -p boomboom-symbols --locked -- $map target\dist\boomboom.exe
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$ErrorActionPreference = 'Stop'
$out = 'target\windows\BoomBoom'
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item 'target\dist\boomboom.exe' "$out\BoomBoom.exe"
Copy-Item 'LICENSE' "$out\LICENSE.txt"
Compress-Archive -Path $out -DestinationPath 'target\windows\BoomBoom-windows.zip' -Force
'{0:N1} MB exe, {1:N1} MB zip in target\windows' -f ((Get-Item "$out\BoomBoom.exe").Length / 1MB), ((Get-Item 'target\windows\BoomBoom-windows.zip').Length / 1MB)
