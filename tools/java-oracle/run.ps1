# Replays crates/rules/tests/java_games.txt with the original Java rules and rewrites its checksums.
# Needs a JDK, and desktop\build\libs\desktop-1.0.jar (from BUILD_JAR.bat) for the libGDX classes.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$out = "$root\target\java-oracle"
$jar = "$root\desktop\build\libs\desktop-1.0.jar"
$games = "$root\crates\rules\tests\java_games.txt"
New-Item -ItemType Directory -Force $out | Out-Null
$sources = @("$PSScriptRoot\Oracle.java") + (Get-ChildItem -Recurse "$root\core\src" -Filter *.java).FullName
# javac prints harmless notes to stderr, which must not count as failures.
$ErrorActionPreference = 'Continue'
& javac -nowarn '-XDignore.symbol.file' -encoding UTF-8 -d $out -cp $jar $sources
if ($LASTEXITCODE -ne 0) { throw 'Could not compile the Java sources.' }
$lines = & java -cp "$out;$jar" Oracle $games
if ($LASTEXITCODE -ne 0) { throw 'The Java game failed.' }
[IO.File]::WriteAllText($games, ($lines -join "`n") + "`n")
"Wrote $($lines.Count) games."
