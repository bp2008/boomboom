# Builds the relay server for Linux on Windows. See build-relay-linux.cmd. On Linux, build-relay-linux.sh
# does the same.
param([switch]$Arm)
. "$PSScriptRoot\build.ps1"
$arch = if ($Arm) { 'aarch64' } else { 'x86_64' }
Invoke-Build "boomboom-relay-linux-$arch.tar.gz" {
    $target = "$arch-unknown-linux-musl"
    if ((& rustup target list --installed) -notcontains $target) {
        "Rust's part for $target is missing. This downloads it once."
        Invoke-Program rustup @('target', 'add', $target)
    }
    # Rust brings a linker and everything else for this, so nothing for Linux has to be installed.
    Set-Item "env:CARGO_TARGET_$($target.ToUpper().Replace('-', '_'))_LINKER" 'rust-lld'
    $env:RUSTFLAGS = $null
    Test-Notices 'BoomBoom-Relay'
    Invoke-Program cargo @('build', '--profile', 'dist', '--locked', '-p', 'boomboom-relay', '--bin', 'boomboom-relay', '--target', $target)

    $name = "boomboom-relay-linux-$arch"
    $folder = "target/package/$name"
    New-Item -ItemType Directory -Force $folder | Out-Null
    # Linux wants to know which files are programs, and plain line ends. Windows files have neither.
    $entries = @('#mtree', "$name type=dir mode=0755 uid=0 gid=0 uname=root gname=root")
    foreach ($file in @(
            @('boomboom-relay', "target/$target/dist/boomboom-relay", '0755'),
            @('install.sh', 'crates/relay/linux/install.sh', '0755'),
            @('boomboom-relay.service', 'crates/relay/linux/boomboom-relay.service', '0644'),
            @('LICENSE.txt', 'LICENSE', '0644'),
            @('NOTICES.txt', 'licences/BoomBoom-Relay.txt', '0644'))) {
        $to = "$folder/$($file[0])"
        if ($file[0] -eq 'boomboom-relay') {
            Copy-Item $file[1] $to -Force
        } else {
            [IO.File]::WriteAllText("$PWD/$to", [IO.File]::ReadAllText("$PWD/$($file[1])").Replace("`r`n", "`n"))
        }
        $entries += "$name/$($file[0]) type=file mode=$($file[2]) uid=0 gid=0 uname=root gname=root contents=$to"
    }
    [IO.File]::WriteAllText("$PWD/$folder.mtree", ($entries -join "`n") + "`n")
    Invoke-Program "$env:SystemRoot\System32\tar.exe" @('--format=ustar', '-czf', "dist/$name.tar.gz", "@$folder.mtree")
    $sum = (Get-FileHash "dist/$name.tar.gz" -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText("$PWD/dist/$name.tar.gz.sha256", "$sum  $name.tar.gz`n")
    "`ndist\$name.tar.gz has the server and its installer ({0:N0} KB)." -f ((Get-Item "dist\$name.tar.gz").Length / 1KB)
    'Copy it to the Linux computer, then:'
    "    tar -xzf $name.tar.gz && cd $name && sudo ./install.sh"
}
