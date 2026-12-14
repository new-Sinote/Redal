# Per-app audio substitute test: ffplay loops a sine tone; Redal is configured
# with system audio OFF and app_audio=ffplay.exe, so any tone in the saved
# replay can only have come through the per-process loopback lane.
$ErrorActionPreference = 'Continue'
$exe = 'C:\RustyMedal\ObsLite\target\release\redal.exe'
$settings = 'C:\RustyMedal\ObsLite\target\release\settings.json'
$v = [Environment]::GetFolderPath('MyVideos')
$tone = 'C:\Users\Me\AppData\Local\Temp\opencode\tone440.wav'

Get-Process -Name redal, ffplay -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2
if (-not (Test-Path $tone)) {
    ffmpeg -v error -y -f lavfi -i "sine=frequency=440:duration=60" -ar 48000 $tone
}
Set-Content -Path $settings -Value '{"hide_from_capture": false, "system_audio": false, "mic": false, "app_audio": "ffplay.exe", "auto_clip_enabled": false}' -Encoding UTF8

$before = @(Get-ChildItem $v -Filter *.mp4 | Select-Object -ExpandProperty Name)
# No -nodisp: Redal lists audio apps by titled window, so ffplay needs its window.
$f = Start-Process ffplay -ArgumentList '-hide_banner','-loop','0',$tone -PassThru
Start-Sleep -Seconds 3
$r = Start-Process $exe -PassThru
Start-Sleep -Seconds 12

$ws = New-Object -ComObject WScript.Shell
$ws.SendKeys('^%b')  # Ctrl+Alt+B: save replay
Start-Sleep -Seconds 6

$saved = Get-ChildItem $v -Filter *.mp4 | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $saved) { 'FAIL: no replay saved'; exit 1 }
"saved: $($saved.Name)"
ffprobe -v error -show_entries stream=codec_type,codec_name -of csv $saved.FullName
$stats = ffmpeg -v info -i $saved.FullName -map 0:a -af volumedetect -f null - 2>&1 | Select-String 'mean_volume|max_volume'
$stats
# Verdict: parse mean_volume directly (well above the silence floor).
$line = "$stats" | Where-Object { $_ -match 'mean_volume' } | Select-Object -First 1
if ($line -match 'mean_volume:\s*(-?[\d.]+) dB' -and [double]$matches[1] -gt -45) {
    'PER-APP AUDIO PASS (tone present with system audio off)'
} else {
    'PER-APP AUDIO FAIL (no tone measured)'
}
Stop-Process -Id $r.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $f.Id -Force -ErrorAction SilentlyContinue
# Restore plain settings for the next test.
Set-Content -Path $settings -Value '{"hide_from_capture": false}' -Encoding UTF8
