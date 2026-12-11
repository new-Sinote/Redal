# Step 4 drift run: 10-minute record of the flash620 source, saving at ~40 s and ~590 s.
# Comparing flash/beep offsets between the two clips measures A/V drift over the session.
$ErrorActionPreference = "Continue"
Set-Location $PSScriptRoot\..

Get-Process probe, ffplay -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force bench\step4drift | Out-Null
Remove-Item bench\step4drift\* -Force -ErrorAction SilentlyContinue

$ff = Start-Process ffplay -ArgumentList "-window_title DriftRun -hide_banner -loglevel error target\flash620.mp4" -PassThru
Start-Sleep -Seconds 2
$rec = Start-Process .\target\release\probe.exe -ArgumentList "record --window DriftRun --seconds 615 --folder bench\step4drift" -PassThru -RedirectStandardOutput bench\step4drift-rec.log -RedirectStandardError bench\step4drift-rec.err

# CPU/WS sampler while recording.
$samplePath = "bench\step4drift-sample.csv"
"elapsed_s,cpu_s,ws_mb" | Set-Content $samplePath
$recStart = Get-Date
while (-not $rec.HasExited) {
    Start-Sleep -Seconds 15
    $elapsed = ((Get-Date) - $recStart).TotalSeconds
    $proc = Get-Process -Id $rec.Id -ErrorAction SilentlyContinue
    if ($proc) {
        "{0:N0},{1:N2},{2:N1}" -f $elapsed, $proc.CPU, ($proc.WorkingSet64 / 1MB) | Add-Content $samplePath
    }
    if ($elapsed -ge 40 -and -not (Test-Path bench\step4drift\.saved-early)) {
        .\target\release\probe.exe save | Out-Null
        New-Item bench\step4drift\.saved-early -ItemType File | Out-Null
    }
    if ($elapsed -ge 590 -and -not (Test-Path bench\step4drift\.saved-late)) {
        .\target\release\probe.exe save | Out-Null
        New-Item bench\step4drift\.saved-late -ItemType File | Out-Null
    }
}
Stop-Process -Id $ff.Id -Force -ErrorAction SilentlyContinue
"drift run done"
Get-ChildItem bench\step4drift\*.mp4 | Select-Object Name, Length
