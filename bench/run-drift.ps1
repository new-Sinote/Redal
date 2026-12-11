# Step 6 Phase D: QPC-driven flash+beep generator + 600 s Redal recording.
# Offline analysis afterwards: python bench/analyze-flash.py <clip>
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot\..

Get-Process probe, flashsrc, scene -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force bench\step6drift | Out-Null
Remove-Item bench\step6drift\* -Force -ErrorAction SilentlyContinue

$gen = Start-Process .\bench\flashsrc\target\release\flashsrc.exe -ArgumentList "--seconds","330" -PassThru -RedirectStandardOutput bench\step6drift\flashsrc.log
Start-Sleep -Seconds 3
# Foreground the fullscreen generator so its flashes are the captured content.
$shell = New-Object -ComObject WScript.Shell
$null = $shell.AppActivate($gen.Id)

$rec = Start-Process .\target\release\probe.exe -ArgumentList @('record','--manual','--monitor','--seconds','315','--folder','bench\step6drift','--prefix','drift') -PassThru -RedirectStandardOutput bench\step6drift\recorder.log -RedirectStandardError bench\step6drift\recorder.err
Start-Sleep -Seconds 290
& .\target\release\probe.exe save
"save exit: $LASTEXITCODE"
Wait-Process -Id $rec.Id -Timeout 60 -ErrorAction SilentlyContinue
Stop-Process -Id $gen.Id -Force -ErrorAction SilentlyContinue
"drift run done"
Get-ChildItem bench\step6drift\*.mp4 | Select-Object Name, Length
