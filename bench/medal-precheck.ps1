# Step 6 config-5 pre-checks (method §4): can Medal capture the custom scene at all,
# what settings does it actually deliver (ffprobe), and what capture method/processes
# are involved. Timeboxed; writes findings to bench/medal-precheck.log.
$ErrorActionPreference = "Continue"
Set-Location $PSScriptRoot\..

function Send-Key([int]$vk) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Keys {
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    public static void Tap(int vk) {
        keybd_event((byte)vk, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(80);
        keybd_event((byte)vk, 0, 2, UIntPtr.Zero);
    }
}
"@
    [Keys]::Tap($vk)
}

$log = "bench\medal-precheck.log"
"=== Medal pre-check $(Get-Date -Format o) ===" | Set-Content $log

$medalExe = "$env:LOCALAPPDATA\Medal\current\Medal.exe"
if (-not (Test-Path $medalExe)) { "Medal.exe not found at $medalExe" | Add-Content $log; throw "no medal" }

$before = Get-Date
$medal = Start-Process $medalExe -PassThru
"launched Medal pid=$($medal.Id)" | Add-Content $log
Start-Sleep -Seconds 20
Get-Process | Where-Object { $_.ProcessName -match 'Medal' } | ForEach-Object {
    "proc: $($_.ProcessName) pid=$($_.Id) wsMB=$([math]::Round($_.WorkingSet64/1MB,0))" | Add-Content $log
}

$scene = Start-Process .\bench\scene\target\release\scene.exe -ArgumentList "--mode gpu --seconds 35" -PassThru -RedirectStandardOutput bench\medal-scene.log
Start-Sleep -Seconds 3
$shell = New-Object -ComObject WScript.Shell
$null = $shell.AppActivate($scene.Id)
Start-Sleep -Seconds 8
Get-Process | Where-Object { $_.ProcessName -match 'Medal' } | ForEach-Object {
    $mods = try { ($_.Modules | Where-Object { $_.ModuleName -match 'capture|duplication|dxgi|game' } | Select-Object -ExpandProperty ModuleName) -join ',' } catch { '(modules unavailable)' }
    "proc-detail: $($_.ProcessName) pid=$($_.Id) modules=$mods" | Add-Content $log
}
"F8 clip hotkey..." | Add-Content $log
Send-Key 0x77   # F8
Start-Sleep -Seconds 12

$clips = @()
foreach ($root in @("$env:USERPROFILE\Videos\Medal", "$env:LOCALAPPDATA\Medal")) {
    if (Test-Path $root) {
        $clips += Get-ChildItem $root -Recurse -Filter *.mp4 -ErrorAction SilentlyContinue |
            Where-Object { $_.LastWriteTime -gt $before }
    }
}
if ($clips.Count -eq 0) {
    "no new Medal clip produced (custom scene NOT captured)" | Add-Content $log
} else {
    foreach ($clip in $clips) {
        "clip: $($clip.FullName) ($($clip.Length) bytes)" | Add-Content $log
        ffprobe -v error -show_entries stream=codec_type,codec_name,profile,width,height,avg_frame_rate,bit_rate,sample_rate,channels -of default=noprint_wrappers=1 $clip.FullName 2>&1 |
            ForEach-Object { "ffprobe: $_" } | Add-Content $log
    }
}
Stop-Process -Id $scene.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $medal.Id -Force -ErrorAction SilentlyContinue
Get-Content $log
