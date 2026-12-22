# Draws the scenes in scenes.txt with the original Java game and with the new one, and compares them.
# Pictures end up in target\scenes. Needs the same things as run.ps1.
# The Java pictures are kept, and only drawn again with -Java, for when the scenes change.
param([switch]$Java)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
. "$root\tools\test-window.ps1"
$classes = "$root\target\java-oracle"
$scenes = "$root\target\scenes"
$jar = "$root\desktop\build\libs\desktop-1.0.jar"
New-Item -ItemType Directory -Force $classes, $scenes | Out-Null
$ErrorActionPreference = 'Continue' # these programs write harmless notes to stderr
& cargo build --release -p boomboom --features capture
if ($LASTEXITCODE -ne 0) { throw 'Could not build the game.' }
$running = @()
if ($Java -or -not (Test-Path "$scenes\java\main.png")) {
    $sources = @("$PSScriptRoot\Oracle.java", "$PSScriptRoot\Scenes.java") + (Get-ChildItem -Recurse "$root\core\src" -Filter *.java).FullName
    & javac -nowarn '-XDignore.symbol.file' -encoding UTF-8 -d $classes -cp $jar $sources
    if ($LASTEXITCODE -ne 0) { throw 'Could not compile the Java sources.' }
    $running += Start-Process java -PassThru -NoNewWindow -WorkingDirectory $scenes -ArgumentList `
        "-Dsun.java2d.uiScale=1 -cp `"$classes;$jar`" Scenes draw `"$PSScriptRoot\scenes.txt`" `"$root\crates\rules\tests\java_games.txt`" `"$scenes\java`""
}
# "exact" has hard pixel edges everywhere like the original. "rust" is what players see.
foreach ($look in 'exact', 'rust') {
    $env:BOOMBOOM_EXACT = if ($look -eq 'exact') { '1' } else { $null }
    $running += Start-Process "$root\target\release\boomboom.exe" -PassThru -ArgumentList `
        "--capture `"$PSScriptRoot\scenes.txt`" `"$scenes\$look`""
}
foreach ($p in $running) {
    if (-not $p.WaitForExit(90000)) { $p.Kill(); throw "$($p.Path) did not finish." }
}
foreach ($look in 'exact', 'rust') {
    "--- $look"
    & java -cp "$classes;$jar" Scenes compare "$scenes\java" "$scenes\$look" "$scenes\difference-$look"
}
