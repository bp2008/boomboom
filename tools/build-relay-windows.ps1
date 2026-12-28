# Builds the relay server for Windows. See build-relay-windows.cmd.
. "$PSScriptRoot\build.ps1"
Invoke-Build 'BoomBoom-Relay.exe' {
    # No Visual C++ runtime needed.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    Test-Notices 'BoomBoom-Relay'
    Invoke-Program cargo @('build', '--profile', 'dist', '--locked', '-p', 'boomboom-relay', '--bin', 'boomboom-relay')
    Publish-Windows 'target\dist\boomboom-relay.exe' 'BoomBoom-Relay'
}
