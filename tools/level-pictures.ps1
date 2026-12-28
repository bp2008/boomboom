# Makes assets\pictures\levels.jpg, the pictures of the levels to choose from, after their looks have changed.
# Needs a build with pictures: cargo build --release -p boomboom --features capture
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot\..")
. "$PSScriptRoot\test-window.ps1"
Set-TestWindow 1920 1080
$out = 'target\films\levels'
New-Item -ItemType Directory -Force $out | Out-Null
# At their usual time there would be little but darkness in the woods, and too much of it in the graveyard.
# The co-op levels begin in the dark, and say for a while what there is to do. What they are about is not always in their first stage.
$looks = @{ 7 = 'looks evening usual'; 8 = 'looks night clear'; 9 = 'looks usual usual' }
$stages = @{ 12 = 2 }
$lines = 0..28 | ForEach-Object {
    if ($looks[$_]) { $looks[$_] }
    # Those from the co-op levels have more of their own on a larger board.
    if ($_ -ge 20) { "start $_ 2 17 9 11"; "3 shot level$_"; return }
    if ($_ -lt 10) { "start $_ 2 13 7 11"; "0.6 shot level$_"; return }
    "start $_ 8 13 7 11"
    if ($stages[$_]) { "0.1 stage $($stages[$_])" }
    "9.3 shot level$_"
}
$lines | Set-Content "$out.txt"
$game = Start-Process target\release\boomboom.exe "--film $out.txt $out" -PassThru -WindowStyle Hidden
if (-not $game.WaitForExit(170000)) { $game.Kill(); throw 'It did not finish.' }
Add-Type -AssemblyName System.Drawing
# Two next to each other, as levels.rs expects. Below the bar with the health meters.
$sheet = New-Object Drawing.Bitmap 1248, 5040
$g = [Drawing.Graphics]::FromImage($sheet)
$g.InterpolationMode = 'HighQualityBicubic'
$g.PixelOffsetMode = 'HighQuality'
foreach ($i in 0..28) {
    $picture = [Drawing.Bitmap]::FromFile("$PWD\$out\level$i.png")
    $to = New-Object Drawing.Rectangle (($i % 2) * 624), ([math]::Floor($i / 2) * 336), 624, 336
    # What there is still to do is below the picture of a co-op level.
    if ($i -lt 10 -or $i -ge 20) { $g.DrawImage($picture, $to, 60, 100, 1800, 969, 'Pixel') } else { $g.DrawImage($picture, $to, 130, 108, 1660, 893, 'Pixel') }
    $picture.Dispose()
}
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$quality = New-Object Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 88L
$sheet.Save("$PWD\assets\pictures\levels.jpg", $jpeg, $quality)
'{0:N0} KB' -f ((Get-Item assets\pictures\levels.jpg).Length / 1KB)
