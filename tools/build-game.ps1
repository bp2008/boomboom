# Builds the game for Windows as players get it. See build-game.cmd.
. "$PSScriptRoot\build.ps1"
Invoke-Build {
    'Building the game. The first time, this downloads the engine and takes a while.'
    # No Visual C++ runtime needed on the player's computer.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    Test-Notices 'BoomBoom'
    # The map lists where every function is. A short form of it goes into the game, for crash reports.
    $map = "$PWD\target\dist\boomboom.map"
    Invoke-Program cargo @('rustc', '--profile', 'dist', '--locked', '-p', 'boomboom', '--bin', 'boomboom', '--', '-C', "link-arg=/MAP:$map")
    Invoke-Program cargo @('run', '--release', '--locked', '-p', 'boomboom-symbols', '--', $map, 'target\dist\boomboom.exe')
    Publish-Windows 'target\dist\boomboom.exe' 'BoomBoom'
}
