# Report the integrity/elevation state of processes, so a hotkey test can prove which side of
# the UIPI boundary each one ran on.
#
#   powershell -File bench\check-elevation.ps1 -Name ffplay,probe
param([string[]]$Name = @("probe", "ffplay"))

$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Token {
    [DllImport("advapi32.dll", SetLastError = true)]
    static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)]
    static extern bool GetTokenInformation(IntPtr token, int cls, out uint info, uint len, out uint ret);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);
    public static string Elevation(int pid) {
        IntPtr process = OpenProcess(0x1000, false, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if (process == IntPtr.Zero) return "open-failed";
        IntPtr token;
        if (!OpenProcessToken(process, 0x0008, out token)) { CloseHandle(process); return "token-failed"; }
        uint info, ret;
        string result = GetTokenInformation(token, 20, out info, 4, out ret) ? (info != 0 ? "elevated" : "not-elevated") : "query-failed";
        CloseHandle(token);
        CloseHandle(process);
        return result;
    }
}
"@

$rows = foreach ($process in Get-Process -Name $Name -ErrorAction SilentlyContinue) {
    [pscustomobject]@{
        Name      = $process.ProcessName
        Id        = $process.Id
        Elevation = [Token]::Elevation($process.Id)
        Title     = $process.MainWindowTitle
    }
}
$rows | Format-Table -AutoSize
