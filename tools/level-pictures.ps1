# Makes assets\pictures\levels.jpg, the pictures of the levels to choose from, after their looks have changed.
# Needs a build with pictures: cargo build --release -p boomboom --features capture
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")
. "$PSScriptRoot\test-window.ps1"
Set-TestWindow 1920 1080
$out = 'target\films\levels'
New-Item -ItemType Directory -Force $out | Out-Null
$lines = 0..6 | ForEach-Object { "start $_ 2 13 7 11"; "0.6 shot level$_" }
$lines | Set-Content "$out.txt"
$game = Start-Process target\release\boomboom.exe "--film $out.txt $out" -PassThru -WindowStyle Hidden
if (-not $game.WaitForExit(60000)) { $game.Kill(); throw 'It did not finish.' }
Add-Type -AssemblyName System.Drawing
# Two next to each other, as levels.rs expects. Below the bar with the health meters.
$sheet = New-Object Drawing.Bitmap 1248, 1344
$g = [Drawing.Graphics]::FromImage($sheet)
$g.InterpolationMode = 'HighQualityBicubic'
$g.PixelOffsetMode = 'HighQuality'
foreach ($i in 0..6) {
    $picture = [Drawing.Bitmap]::FromFile("$PWD\$out\level$i.png")
    $to = New-Object Drawing.Rectangle (($i % 2) * 624), ([math]::Floor($i / 2) * 336), 624, 336
    $g.DrawImage($picture, $to, 60, 100, 1800, 969, 'Pixel')
    $picture.Dispose()
}
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$quality = New-Object Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 88L
$sheet.Save("$PWD\assets\pictures\levels.jpg", $jpeg, $quality)
'{0:N0} KB' -f ((Get-Item assets\pictures\levels.jpg).Length / 1KB)
