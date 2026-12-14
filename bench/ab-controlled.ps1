# Controlled-scene perf A/B + fullscreen capture substitute test.
# Fixed scene: ffplay looping testsrc2 (2560x1440@60) fullscreen on the primary
# display, identical for every variant. Redal CPU % is measured over a 45 s
# steady window after an 18 s warm-up.
$ErrorActionPreference = 'Continue'
$exe = 'C:\RustyMedal\ObsLite\target\release\redal.exe'
$settings = 'C:\RustyMedal\ObsLite\target\release\settings.json'
$scene = 'C:\Users\Me\AppData\Local\Temp\opencode\scene.mp4'
$v = [Environment]::GetFolderPath('MyVideos')

if (-not (Test-Path $scene)) {
    ffmpeg -v error -y -f lavfi -i "testsrc2=size=2560x1440:rate=60:duration=12" -c:v libx264 -preset veryfast -crf 18 $scene
}
function Stop-All { Get-Process -Name redal, ffplay -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 3 }
function Start-Scene { Start-Process ffplay -ArgumentList '-hide_banner','-loop','0','-fs',$scene -PassThru }

# --- 1. Fullscreen capture substitute (defaults) ---
Stop-All
Set-Content $settings -Value '{"hide_from_capture": false}' -Encoding UTF8
$before = @(Get-ChildItem $v -Filter *.mp4 | Select-Object -ExpandProperty Name)
$f = Start-Scene; Start-Sleep -Seconds 3
$r = Start-Process $exe -PassThru; Start-Sleep -Seconds 16
$ws = New-Object -ComObject WScript.Shell; $ws.SendKeys('^%b')
Start-Sleep -Seconds 7
$saved = Get-ChildItem $v -Filter *.mp4 | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTime | Select-Object -Last 1
if ($saved) {
    $dur = ffprobe -v error -show_entries format=duration -of csv=p=0 $saved.FullName
    $first = ffprobe -v error -select_streams v:0 -show_entries packet=flags -of csv=p=0 -read_intervals '%+#1' $saved.FullName
    ffmpeg -v error -i $saved.FullName -f null - 2>&1 | Out-Null; $dec = $LASTEXITCODE
    ffmpeg -v error -y -ss 5 -i $saved.FullName -frames:v 1 -vf scale=640:360 "$env:TEMP\opencode\fs-frame.png"
    Add-Type -AssemblyName System.Drawing
    $b = New-Object System.Drawing.Bitmap("$env:TEMP\opencode\fs-frame.png")
    $sum = 0.0; $sq = 0.0; $n = 0
    for ($y = 0; $y -lt $b.Height; $y += 4) { for ($x = 0; $x -lt $b.Width; $x += 4) { $c = $b.GetPixel($x, $y); $l = 0.299*$c.R + 0.587*$c.G + 0.114*$c.B; $sum += $l; $sq += $l*$l; $n++ } }
    $b.Dispose()
    $mean = $sum / $n; $sd = [math]::Sqrt($sq / $n - $mean * $mean)
    "FULLSCREEN: file=$($saved.Name) dur=$dur first=$first decode=$dec mean_luma=$([math]::Round($mean,1)) stdev=$([math]::Round($sd,1))"
    if ($dec -eq 0 -and $mean -gt 10 -and $sd -gt 15 -and $first -match 'K') { 'FULLSCREEN CAPTURE PASS' } else { 'FULLSCREEN CAPTURE FAIL' }
} else { 'FULLSCREEN CAPTURE FAIL (no replay saved)' }
Stop-All

# --- 2. Controlled A/B ---
$variants = @(
    @{ Name = 'A defaults native60 clip-on';  Json = '{"hide_from_capture": false}' },
    @{ Name = 'C P1080 60 clip-on';           Json = '{"hide_from_capture": false, "resolution": "P1080"}' },
    @{ Name = 'B native30 clip-on';           Json = '{"hide_from_capture": false, "fps": 30}' },
    @{ Name = 'G P1080 30 clip-on';           Json = '{"hide_from_capture": false, "resolution": "P1080", "fps": 30}' },
    @{ Name = 'H P1080 30 clip-off';          Json = '{"hide_from_capture": false, "resolution": "P1080", "fps": 30, "auto_clip_enabled": false}' }
)
foreach ($vnt in $variants) {
    Stop-All
    Set-Content $settings -Value $vnt.Json -Encoding UTF8
    $r = Start-Process $exe -PassThru
    $f = Start-Scene
    Start-Sleep -Seconds 18
    $r.Refresh(); $c0 = $r.CPU; $t0 = Get-Date
    Start-Sleep -Seconds 45
    $r.Refresh(); $pct = ($r.CPU - $c0) / ((Get-Date) - $t0).TotalSeconds * 100
    "{0}: cpu={1:N2}% ws={2:N0}MB handles={3}" -f $vnt.Name, $pct, ($r.WorkingSet64 / 1MB), $r.HandleCount
    Stop-Process -Id $r.Id -Force -ErrorAction SilentlyContinue
    Stop-Process -Id $f.Id -Force -ErrorAction SilentlyContinue
}
Stop-All
Set-Content $settings -Value '{"hide_from_capture": false}' -Encoding UTF8
'AB-CONTROLLED DONE'
