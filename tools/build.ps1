# What the build scripts have in common. They dot-source this and hand their work to Invoke-Build.
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")

# Runs a program and stops if it fails. Not everything on stderr is an error, cargo reports its progress there.
function Invoke-Program([string]$Program, [string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $($Arguments[0]) failed. The reason is further up." }
}

# The result in three lines that nobody can miss. Colours: green is good, yellow is for you to do, red is bad.
function Show-Banner([string]$Color, [string[]]$Lines) {
    $width = 80
    # There is no window if the output goes to a file.
    try { if ([Console]::WindowWidth -gt 20) { $width = [math]::Min([Console]::WindowWidth - 1, 110) } } catch { }
    $text = if ($Color -eq 'DarkRed') { 'White' } else { 'Black' }
    Write-Host ''
    foreach ($line in $Lines) {
        $line = "  $line"
        if ($line.Length -gt $width) { $line = $line.Substring(0, $width - 3) + '...' }
        Write-Host $line.PadRight($width) -ForegroundColor $text -BackgroundColor $Color
    }
    Write-Host ''
}

function Invoke-Build([string]$Name, [scriptblock]$Work) {
    $result = 0
    $script:InUse = $null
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
        $banner = @('Green', 'SUCCESS', "$Name is ready in the folder dist.")
    } catch {
        $result = 1
        if ($script:InUse) {
            $banner = @('Yellow', 'BUILT, BUT NOT COPIED', "$script:InUse is in use. Close it and run this again.")
        } else {
            Write-Host "`n$_" -ForegroundColor Red
            $banner = @('DarkRed', 'FAILED', "$Name was not built. The reason is further up.")
        }
    }
    $took = 'It took {0} min {1} s.' -f [math]::Floor($time.Elapsed.TotalMinutes), $time.Elapsed.Seconds
    Show-Banner $banner[0] @($banner[1], $banner[2], $took)
    # Started with a double click, the window would close before anybody can read it.
    $me = Get-CimInstance Win32_Process -Filter "ProcessId=$PID"
    $cmd = Get-CimInstance Win32_Process -Filter "ProcessId=$($me.ParentProcessId)"
    if ($cmd.Name -eq 'cmd.exe' -and (Get-Process -Id $cmd.ParentProcessId -ErrorAction SilentlyContinue).Name -eq 'explorer') {
        Write-Host 'Press any key to close this window.'
        # Not those pressed during the build.
        $Host.UI.RawUI.FlushInputBuffer()
        $Host.UI.RawUI.ReadKey('NoEcho,IncludeKeyDown') | Out-Null
    }
    exit $result
}

# Stops if the licences in a program are not those of what is in it.
function Test-Notices([string]$Name) {
    Invoke-Program cargo @('run', '--release', '--locked', '-p', 'boomboom-notices', '--', 'check', $Name)
}

# Whether both are the same version of a file. Copying keeps the time.
function Test-Same([string]$One, [string]$Other) {
    if (-not ((Test-Path $One) -and (Test-Path $Other))) { return $false }
    $a, $b = (Get-Item $One), (Get-Item $Other)
    $a.Length -eq $b.Length -and $a.LastWriteTimeUtc -eq $b.LastWriteTimeUtc
}

# Copies a finished file to dist, where the last one may be running.
function Copy-ToDist([string]$From, [string]$Name) {
    if (Test-Same $From "dist\$Name") { return }
    try {
        Copy-Item $From "dist\$Name" -Force
    } catch [IO.IOException], [UnauthorizedAccessException] {
        # Only if that is the reason, and not a full disk.
        try { [IO.File]::Open("$PWD\dist\$Name", 'Open', 'ReadWrite', 'None').Close() } catch { $script:InUse = "dist\$Name" }
        throw
    }
}

# Packs a finished program with the licences, and copies both to dist. Everything is made in target first,
# so if the last one is still running, only the copying is left for the next time.
function Publish-Windows([string]$From, [string]$Name) {
    $folder = "target\package\$Name"
    $zip = "target\package\$Name-windows.zip"
    if (-not ((Test-Same $From "$folder\$Name.exe") -and (Test-Same LICENSE "$folder\LICENSE.txt") -and (Test-Same "licences\$Name.txt" "$folder\NOTICES.txt") -and (Test-Path $zip))) {
        if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
        if (Test-Path $zip) { Remove-Item $zip -Force }
        New-Item -ItemType Directory -Force $folder | Out-Null
        Copy-Item LICENSE "$folder\LICENSE.txt"
        Copy-Item "licences\$Name.txt" "$folder\NOTICES.txt"
        if ($Name -eq 'BoomBoom') { Copy-Item assets\fonts\Menu-LICENSE.txt "$folder\LICENSE of the font Fira Sans.txt" }
        Copy-Item $From "$folder\$Name.exe"
        # Under another name until it is whole.
        $part = $zip.Replace('.zip', '-part.zip')
        Invoke-Program "$env:SystemRoot\System32\tar.exe" @('-a', '-cf', $part, '-C', 'target\package', $Name)
        Move-Item $part $zip -Force
    }
    Copy-ToDist "$folder\$Name.exe" "$Name.exe"
    Copy-ToDist $zip "$Name-windows.zip"
    "`ndist\$Name.exe is all that is needed to run it ({0:N1} MB)." -f ((Get-Item "dist\$Name.exe").Length / 1MB)
    "dist\$Name-windows.zip is the same with the licences, for downloads ({0:N1} MB)." -f ((Get-Item "dist\$Name-windows.zip").Length / 1MB)
}
