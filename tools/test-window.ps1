# Dot-source this before starting a test. It has windows open on the largest second monitor, if there
# is one, through the BOOMBOOM_WINDOW variable. They never take the focus.
Add-Type -Namespace BoomBoom -Name Dpi -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr v);'
[void][BoomBoom.Dpi]::SetProcessDpiAwarenessContext([IntPtr]-4) # real pixels, not scaled ones
Add-Type -AssemblyName System.Windows.Forms
$screen = [Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Primary }, { -$_.Bounds.Width * $_.Bounds.Height } | Select-Object -First 1
function Set-TestWindow([int]$Width = 1920, [int]$Height = 1080) {
    $env:BOOMBOOM_WINDOW = "$($screen.Bounds.X),$($screen.Bounds.Y),$Width,$Height"
}
Set-TestWindow
