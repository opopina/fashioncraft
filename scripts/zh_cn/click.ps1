# Brings a process's main window to the front, clicks at a point of the window (in pixels from
# its top-left corner) and, if -Keys is given, types those keys into it.
#   powershell -NoProfile -ExecutionPolicy Bypass -File click.ps1 -Process fashioncraft -X 45 -Y 56
#   powershell -NoProfile -ExecutionPolicy Bypass -File click.ps1 -Process fashioncraft -Keys "{ESC}"
param(
    [Parameter(Mandatory = $true)][string]$Process,
    [int]$X = -1,
    [int]$Y = -1,
    [string]$Keys = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[void][Win]::SetProcessDPIAware()
$found = Get-Process -Name $Process | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $found) { throw "no window for a process named $Process" }
$hwnd = $found.MainWindowHandle
[void][Win]::ShowWindow($hwnd, 9)
[void][Win]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 500
if ($X -ge 0 -and $Y -ge 0) {
    $rect = New-Object Win+RECT
    [void][Win]::GetWindowRect($hwnd, [ref]$rect)
    [void][Win]::SetCursorPos($rect.Left + $X, $rect.Top + $Y)
    Start-Sleep -Milliseconds 150
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)   # left button down
    [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)   # left button up
    Write-Output "clicked window point $X,$Y (screen $($rect.Left + $X),$($rect.Top + $Y))"
}
if ($Keys) {
    Start-Sleep -Milliseconds 300
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
    Write-Output "sent keys $Keys"
}
