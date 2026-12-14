# Crash-repair substitute test: start a recording with the Ctrl+Alt+R hotkey,
# force-kill Redal mid-recording, relaunch, and verify the cut-short file was
# repaired at startup (last_recording cleared, file decodes).
$ErrorActionPreference = 'Continue'
$exe = 'C:\RustyMedal\ObsLite\target\release\redal.exe'
$settings = 'C:\RustyMedal\ObsLite\target\release\settings.json'
$v = [Environment]::GetFolderPath('MyVideos')

Get-Process -Name redal -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2
Set-Content -Path $settings -Value '{"hide_from_capture": false}' -Encoding UTF8

$before = @(Get-ChildItem $v -Filter *.mp4 | Select-Object -ExpandProperty Name)
$r = Start-Process $exe -PassThru
Start-Sleep -Seconds 10

$ws = New-Object -ComObject WScript.Shell
$ws.SendKeys('^%r')  # Ctrl+Alt+R: start recording
Start-Sleep -Seconds 9

$recording = Get-ChildItem $v -Filter *.mp4 | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $recording) { 'FAIL: no recording file appeared'; exit 1 }
"recording started: $($recording.Name) size=$($recording.Length)"

Stop-Process -Id $r.Id -Force
Start-Sleep -Seconds 2
"redal force-killed; file size now: $((Get-Item $recording.FullName).Length)"

$r2 = Start-Process $exe -PassThru
Start-Sleep -Seconds 10
$cfg = Get-Content $settings -Raw | ConvertFrom-Json
"last_recording after relaunch: $($cfg.last_recording)"

$dur = ffprobe -v error -show_entries format=duration -of csv=p=0 $recording.FullName
ffmpeg -v error -i $recording.FullName -f null - 2>&1 | Out-Null
"repaired-file duration=$dur decode_exit=$LASTEXITCODE"
if ([string]::IsNullOrEmpty($cfg.last_recording) -and $LASTEXITCODE -eq 0 -and [double]$dur -gt 3) {
    'CRASH-REPAIR PASS'
} else {
    'CRASH-REPAIR FAIL'
}
Stop-Process -Id $r2.Id -Force -ErrorAction SilentlyContinue
