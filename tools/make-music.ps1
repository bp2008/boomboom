# Writes the songs of crates/music as MP3 files into assets/music/library. Needs Rust and Windows, whose own
# encoder makes the MP3 files. The game takes the ones it plays from there.
# With -Only "feast-*" just those.
param([string]$Out = "$PSScriptRoot\..\assets\music\library", [string]$Only = '*')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$wavs = "$root\target\music"
New-Item -ItemType Directory -Force $wavs, $Out | Out-Null
$Out = (Resolve-Path $Out).Path
cargo build --release --manifest-path "$root\Cargo.toml" -p boomboom-music
if ($LASTEXITCODE) { exit 1 }
$tool = "$root\target\release\boomboom-music.exe"
$lines = & $tool write $wavs
if ($LASTEXITCODE) { exit 1 }

# PowerShell knows nothing of tasks that Windows finishes later.
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Media.Transcoding.MediaTranscoder, Windows.Media, ContentType = WindowsRuntime]
[void][Windows.Media.MediaProperties.MediaEncodingProfile, Windows.Media, ContentType = WindowsRuntime]
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$asTasks = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 }
function Wait-Result($Operation, [type]$Type) {
    $make = $asTasks | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }
    $make.MakeGenericMethod($Type).Invoke($null, @($Operation)).GetAwaiter().GetResult()
}
function Wait-Progress($Action) {
    $make = $asTasks | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncActionWithProgress`1' }
    [void]$make.MakeGenericMethod([double]).Invoke($null, @($Action)).GetAwaiter().GetResult()
}
$folder = Wait-Result ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync($wavs)) ([Windows.Storage.StorageFolder])
foreach ($line in $lines) {
    if ($line -notmatch '^(\S+) (\d+) samples') { $line; continue }
    $name, $samples = $Matches[1], $Matches[2]
    if ($name -notlike $Only) { continue }
    $from = Wait-Result ([Windows.Storage.StorageFile]::GetFileFromPathAsync("$wavs\$name.wav")) ([Windows.Storage.StorageFile])
    $to = Wait-Result ($folder.CreateFileAsync("$name.raw.mp3", [Windows.Storage.CreationCollisionOption]::ReplaceExisting)) ([Windows.Storage.StorageFile])
    $kind = [Windows.Media.MediaProperties.MediaEncodingProfile]::CreateMp3([Windows.Media.MediaProperties.AudioEncodingQuality]::High)
    $kind.Audio = [Windows.Media.MediaProperties.AudioEncodingProperties]::CreateMp3(44100, 2, 160000)
    $ready = Wait-Result ((New-Object Windows.Media.Transcoding.MediaTranscoder).PrepareFileTranscodeAsync($from, $to, $kind)) ([Windows.Media.Transcoding.PrepareTranscodeResult])
    if (-not $ready.CanTranscode) { throw "$name can't be encoded: $($ready.FailureReason)" }
    Wait-Progress $ready.TranscodeAsync()
    & $tool glue "$wavs\$name.raw.mp3" "$Out\$name.mp3" $samples
    if ($LASTEXITCODE) { exit 1 }
    $line
}
