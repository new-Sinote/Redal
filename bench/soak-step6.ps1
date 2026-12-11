# Step 6 Phase C soak: 3 h continuous recording with sampling + periodic saves.
# Analysis: bench/analyze-soak.py (OLS slope + 95% CI per series).
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot\..

Get-Process probe, scene -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force bench\step6soak | Out-Null
Remove-Item bench\step6soak\* -Force -ErrorAction SilentlyContinue

$scene = Start-Process .\bench\scene\target\release\scene.exe -ArgumentList "--mode","cpu","--seconds","11400" -PassThru -RedirectStandardOutput bench\step6soak\scene.log
Start-Sleep -Seconds 2
$shell = New-Object -ComObject WScript.Shell
$null = $shell.AppActivate($scene.Id)

$rec = Start-Process .\target\release\probe.exe -ArgumentList @('record','--manual','--monitor','--seconds','10900','--folder','bench\step6soak','--prefix','soak') -PassThru -RedirectStandardOutput bench\step6soak\recorder.log -RedirectStandardError bench\step6soak\recorder.err
Start-Sleep -Seconds 3
$probePid = (Get-Process probe | Select-Object -First 1).Id
"soak: recorder pid=$probePid scene pid=$($scene.Id)" | Set-Content bench\step6soak\soak.log

$sampleCsv = Join-Path (Get-Location) 'bench\step6soak\samples.csv'
$sampler = Start-Job -ScriptBlock {
    param($targetPid, $path)
    'elapsed_s,cpu_s,ws_mb,private_mb,handles,gpu_mem_mb' | Set-Content $path
    $t0 = Get-Date
    while ($true) {
        $p = Get-Process -Id $targetPid -ErrorAction SilentlyContinue
        if (-not $p) { break }
        $gpuMem = 0
        try {
            $line = & nvidia-smi --query-compute-apps=pid,used_memory --format=csv,noheader 2>$null |
                Where-Object { $_ -match "^\s*$targetPid," } | Select-Object -First 1
            if ($line -match '(\d+)\s*MiB') { $gpuMem = [int]$Matches[1] }
        } catch {}
        $e = ((Get-Date) - $t0).TotalSeconds
        "{0:N0},{1:N2},{2:N1},{3:N1},{4},{5}" -f $e, $p.CPU, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), $p.HandleCount, $gpuMem | Add-Content $path
        Start-Sleep -Seconds 30
    }
} -ArgumentList $probePid, $sampleCsv

$started = Get-Date
$nextSave = 600
while (((Get-Date) - $started).TotalSeconds -lt 10800) {
    $elapsed = ((Get-Date) - $started).TotalSeconds
    if ($elapsed -ge $nextSave) {
        & .\target\release\probe.exe save | Out-Null
        "save at ${elapsed}s" | Add-Content bench\step6soak\soak.log
        $nextSave += 600
    }
    if ($rec.HasExited) { break }
    Start-Sleep -Seconds 20
}
Wait-Process -Id $rec.Id -Timeout 60 -ErrorAction SilentlyContinue
Stop-Process -Id $scene.Id -Force -ErrorAction SilentlyContinue
Wait-Job $sampler -Timeout 20 | Out-Null
Remove-Job $sampler -Force -ErrorAction SilentlyContinue
"soak done"
