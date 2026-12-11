# Hold Ctrl+Alt+C in this process for N seconds, so a recorder started meanwhile has to cope with
# the hotkey being unavailable.
#   powershell -File bench\hold-hotkey.ps1 -Seconds 20
param([int]$Seconds = 20)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Hotkey {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, uint key);
    [DllImport("user32.dll")]
    public static extern bool UnregisterHotKey(IntPtr window, int id);
}
"@
# MOD_CONTROL (0x2) | MOD_ALT (0x1) | MOD_NOREPEAT (0x4000); 'C' = 0x43
$ok = [Hotkey]::RegisterHotKey([IntPtr]::Zero, 99, 0x4003, 0x43)
if (-not $ok) { throw "could not take Ctrl+Alt+C: error $([ComponentModel.Win32Exception]::new([Runtime.InteropServices.Marshal]::GetLastWin32Error()).Message)" }
Write-Host "Ctrl+Alt+C is taken for $Seconds s"
Start-Sleep -Seconds $Seconds
[Hotkey]::UnregisterHotKey([IntPtr]::Zero, 99) | Out-Null
Write-Host "released"
