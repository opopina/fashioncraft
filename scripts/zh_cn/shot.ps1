# Saves a picture of the main window of a process, to see an interface as it is drawn.
#   powershell -NoProfile -ExecutionPolicy Bypass -File shot.ps1 -Process fashioncraft -Out window.png
param(
    [Parameter(Mandatory = $true)][string]$Process,
    [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Window {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[void][Window]::SetProcessDPIAware()
$found = Get-Process -Name $Process | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $found) { throw "no window for a process named $Process" }
$hwnd = $found.MainWindowHandle
[void][Window]::ShowWindow($hwnd, 9)   # restore, in case it is minimised
[void][Window]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 700
$rect = New-Object Window+RECT
[void][Window]::GetWindowRect($hwnd, [ref]$rect)
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -le 0 -or $height -le 0) { throw "window has no size: $($rect.Left),$($rect.Top) $($rect.Right),$($rect.Bottom)" }
$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
Write-Output "$width x $height at $($rect.Left),$($rect.Top) -> $Out"
