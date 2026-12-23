# What the build scripts have in common. They dot-source this and hand their work to Invoke-Build.
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")

# Runs a program and stops if it fails. Not everything on stderr is an error, cargo reports its progress there.
function Invoke-Program([string]$Program, [string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $($Arguments[0]) failed. The reason is further up." }
}

function Invoke-Build([scriptblock]$Work) {
    $result = 0
    $time = [Diagnostics.Stopwatch]::StartNew()
    try {
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            # Just installed, and this window doesn't know yet.
            $env:PATH += ";$env:USERPROFILE\.cargo\bin"
            if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
                throw 'Rust is missing. Install it from https://rustup.rs, together with the C++ build tools it asks for, and start this again.'
            }
        }
        New-Item -ItemType Directory -Force dist | Out-Null
        & $Work
        "`nDone in {0:N0} min {1:N0} s." -f [math]::Floor($time.Elapsed.TotalMinutes), $time.Elapsed.Seconds
    } catch {
        Write-Host "`n$_" -ForegroundColor Red
        $result = 1
    }
    # Started with a double click, the window would close before anybody can read it.
    $me = Get-CimInstance Win32_Process -Filter "ProcessId=$PID"
    $cmd = Get-CimInstance Win32_Process -Filter "ProcessId=$($me.ParentProcessId)"
    if ($cmd.Name -eq 'cmd.exe' -and (Get-Process -Id $cmd.ParentProcessId -ErrorAction SilentlyContinue).Name -eq 'explorer') {
        Read-Host 'Press Enter to close this window' | Out-Null
    }
    exit $result
}

# Stops if the licences in a program are not those of what is in it.
function Test-Notices([string]$Name) {
    Invoke-Program cargo @('run', '--release', '--locked', '-p', 'boomboom-notices', '--', 'check', $Name)
}

# Copies a finished program to dist, and packs it with the licences.
function Publish-Windows([string]$From, [string]$Name) {
    try { Copy-Item $From "dist\$Name.exe" -Force } catch { throw "dist\$Name.exe can't be replaced. Is it still running?" }
    $folder = "target\package\$Name"
    New-Item -ItemType Directory -Force $folder | Out-Null
    Copy-Item $From "$folder\$Name.exe" -Force
    Copy-Item LICENSE "$folder\LICENSE.txt" -Force
    Copy-Item "licences\$Name.txt" "$folder\NOTICES.txt" -Force
    Compress-Archive -Path $folder -DestinationPath "dist\$Name-windows.zip" -Force
    "`ndist\$Name.exe is all that is needed to run it ({0:N1} MB)." -f ((Get-Item "dist\$Name.exe").Length / 1MB)
    "dist\$Name-windows.zip is the same with the licences, for downloads ({0:N1} MB)." -f ((Get-Item "dist\$Name-windows.zip").Length / 1MB)
}
