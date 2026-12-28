# Builds the game for Windows as players get it. See build-game.cmd.
. "$PSScriptRoot\build.ps1"
Invoke-Build 'BoomBoom.exe' {
    'Building the game. The first time, this downloads the engine and takes a while.'
    # No Visual C++ runtime needed on the player's computer.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    Test-Notices 'BoomBoom'
    # Told from here, or every look at the repository with git would make cargo build the game again.
    $commit = if (Get-Command git -ErrorAction SilentlyContinue) { & git rev-parse --short=10 HEAD }
    if ($commit) {
        $changes = & git --no-optional-locks status --porcelain --untracked-files=no
        $env:BOOMBOOM_BUILD = $commit + $(if ($changes) { ' with changes' })
    }
    # The map lists where every function is. A short form of it goes into the game, for crash reports.
    $map = "$PWD\target\dist\boomboom.map"
    # Optimizing everything together ("lto") takes longest. Rust's own linker does the same as the compiler
    # would, but keeps what it has done, and next time only does what has changed. More threads than this
    # get in each other's way.
    $threads = [math]::Min(14, [Environment]::ProcessorCount)
    $linking = @('lto=off', 'linker-plugin-lto=yes', 'linker=rust-lld', "link-arg=/lldltocache:$PWD\target\dist\lto-cache",
        'link-arg=/lldltocachepolicy:prune_after=720h:cache_size_bytes=2g', "link-arg=/opt:lldltojobs=$threads", "link-arg=/MAP:$map")
    Invoke-Program cargo (@('rustc', '--profile', 'dist', '--locked', '-p', 'boomboom', '--bin', 'boomboom', '--') + ($linking | ForEach-Object { '-C', $_ }))
    # Unchanged since the last time, it has its list already.
    if (-not (Test-Same 'target\dist\boomboom.exe' 'target\package\BoomBoom\BoomBoom.exe')) {
        Invoke-Program cargo @('run', '--release', '--locked', '-p', 'boomboom-symbols', '--', $map, 'target\dist\boomboom.exe')
    }
    Publish-Windows 'target\dist\boomboom.exe' 'BoomBoom'
}
