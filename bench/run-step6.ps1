# Step 6 Phase B harness: interleaved (counterbalanced) PresentMon passes per
# docs/ai/STEP-6-METHOD.md. Raw CSVs + sidecars land in bench/results/step6/ and are
# never edited by hand. Analysis: bench/analyze-step6.py.
param(
    [ValidateSet('cpu','gpu')][string]$SceneMode = 'cpu',
    [switch]$Exclusive,
    [string]$ConfigsCsv = '1,2,3,4',
    [int]$Passes = 5,
    [int]$Seed = 20261211
)
# NOTE: [int[]] parameters bind unreliably via `powershell -File` CLI args (a first
# Step 6 run collapsed all configs into one pass). Parse from CSV text instead and
# fail loudly if the result is degenerate.
$Configs = @($ConfigsCsv -split ',' | ForEach-Object { [int]$_.Trim() })
if ($Configs.Count -lt 1 -or $Configs | Where-Object { $_ -lt 1 -or $_ -gt 5 }) {
    throw "bad -ConfigsCsv '$ConfigsCsv' -> [$($Configs -join ',')]"
}
Write-Host "step6 harness: scene=$SceneMode exclusive=$Exclusive configs=[$($Configs -join ',')] passes=$Passes seed=$Seed"
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot\..

$results = 'bench\results\step6'
New-Item -ItemType Directory -Force $results, 'bench\step6clips' | Out-Null
$sceneExe = '.\bench\scene\target\release\scene.exe'
$probeExe = '.\target\release\probe.exe'
$presentMon = '.\tools\presentmon\PresentMon-2.6.1-x64.exe'

function Stop-Stale {
    Get-Process scene, probe -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    & logman stop PresentMon -ets 2>$null | Out-Null
}

function Get-EnvBlock {
    $hags = 'unknown'
    try { $hags = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction Stop).HwSchMode } catch {}
    $gameMode = 'unknown'; $gameBar = 'unknown'
    try {
        $gb = Get-ItemProperty 'HKCU:\Software\Microsoft\GameBar' -ErrorAction Stop
        $gameMode = $gb.AllowAutoGameMode; $gameBar = $gb.UseNexusForGameBarEnabled
    } catch {}
    $defender = 'unknown'
    try { $defender = (Get-MpPreference -ErrorAction Stop).DisableRealtimeMonitoring } catch {}
    $power = (powercfg /getactivescheme) -join ' '
    [ordered]@{
        commit = (git rev-parse HEAD).Trim()
        driver = (& nvidia-smi --query-gpu=driver_version --format=csv,noheader 2>$null | Select-Object -First 1)
        os_build = [Environment]::OSVersion.Version.Build
        hags_hwschedmode = $hags
        game_mode_allow = $gameMode
        game_bar_enabled = $gameBar
        defender_rtp_disabled = $defender
        power_scheme = $power
        vrr_gsync = 'operator-recorded: see gate report (no programmatic read on this build)'
        presentmon = '2.6.1'
        seed = $Seed
    }
}

$envBlock = Get-EnvBlock
$envBlock | ConvertTo-Json | Set-Content "$results\env.json"
"env captured: $($envBlock.commit) driver=$($envBlock.driver) build=$($envBlock.os_build)"

function Run-Pass([int]$cfg, [int]$round, [int]$position) {
    $exclTag = if ($Exclusive) { '-excl' } else { '' }
    $id = "s6-$SceneMode$exclTag-c$cfg-r$round"
    $pmCsv = "$results\$id.presentmon.csv"
    $sidecar = "$results\$id.json"
    $sceneArgs = @('--mode', $SceneMode, '--seconds', '175')
    if ($Exclusive) { $sceneArgs += '--exclusive' }
    Stop-Stale
    Start-Sleep -Seconds 1

    $scene = Start-Process $sceneExe -ArgumentList $sceneArgs -PassThru -RedirectStandardOutput "$results\$id.scene.log"
    Start-Sleep -Seconds 2
    $shell = New-Object -ComObject WScript.Shell
    $null = $shell.AppActivate($scene.Id)

    $redal = $null
    $redalLog = "$results\$id.redal.log"
    if ($cfg -eq 2 -or $cfg -in 4) {
        $redal = Start-Process $probeExe -ArgumentList @('record','--manual','--monitor','--seconds','175','--folder','bench\step6clips','--prefix',"s6c${cfg}r${round}") -PassThru -RedirectStandardOutput $redalLog -RedirectStandardError "$results\$id.redal.err"
    } elseif ($cfg -eq 3) {
        $redal = Start-Process $probeExe -ArgumentList @('record','--seconds','175','--folder','bench\step6clips') -PassThru -RedirectStandardOutput $redalLog -RedirectStandardError "$results\$id.redal.err"
    } elseif ($cfg -eq 5) {
        "config 5 (Medal) pass skipped by harness: requires medal pre-check marker (see bench/medal-precheck.ps1)" | Out-String | Set-Content "$results\$id.SKIPPED.txt"
        Stop-Process -Id $scene.Id -Force -ErrorAction SilentlyContinue
        return
    }

    $pmArgs = @('--process_name','scene.exe','--output_file',$pmCsv,'--no_console_stats','--stop_existing_session','--track_gpu_video','--timed','120','--terminate_after_timed','--delay','20')
    $pm = Start-Process $presentMon -ArgumentList $pmArgs -PassThru -WindowStyle Hidden

    # Foreground keeper: in the first CPU run, cfg3 passes lost foreground after Redal
    # launched and DWM stopped displaying scene presents (2.5% displayed). Re-activate
    # the scene window every 5 s if it lost foreground.
    $fgJob = Start-Job -ScriptBlock {
        param($scenePid)
        $shell = New-Object -ComObject WScript.Shell
        $sig = @'
using System;
using System.Runtime.InteropServices;
public static class Fg {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
}
'@
        Add-Type -TypeDefinition $sig
        while ($true) {
            $hwnd = [Fg]::GetForegroundWindow()
            $fgPid = 0
            [void][Fg]::GetWindowThreadProcessId($hwnd, [ref]$fgPid)
            if ($fgPid -ne $scenePid) { $null = $shell.AppActivate($scenePid) }
            Start-Sleep -Seconds 5
            if (-not (Get-Process -Id $scenePid -ErrorAction SilentlyContinue)) { break }
        }
    } -ArgumentList $scene.Id

    $nvCsv = "$results\$id.nvsmi.csv"
    $nvArgs = @('-l','1','--query-gpu=timestamp,utilization.gpu,utilization.encoder,power.draw,clocks.sm,temperature.gpu,memory.used','--format=csv','-f',$nvCsv)
    $nv = Start-Process nvidia-smi -ArgumentList $nvArgs -PassThru -WindowStyle Hidden

    $procCsv = "$results\$id.proc.csv"
    $procJob = $null
    if ($redal) {
        $procJob = Start-Job -ScriptBlock {
            param($targetPid, $path)
            $t0 = Get-Date
            $header = 'elapsed_s,cpu_s,ws_mb,private_mb,handles'
            $header | Set-Content $path
            while ($true) {
                $p = Get-Process -Id $targetPid -ErrorAction SilentlyContinue
                if (-not $p) { break }
                $e = ((Get-Date) - $t0).TotalSeconds
                "{0:N1},{1:N2},{2:N1},{3:N1},{4}" -f $e, $p.CPU, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), $p.HandleCount | Add-Content $path
                Start-Sleep -Seconds 2
            }
        } -ArgumentList $redal.Id, (Join-Path (Get-Location) $procCsv)
    }

    $started = Get-Date
    $saveOffsets = @()
    if ($cfg -eq 4) {
        foreach ($atSec in @(50, 70, 110)) {
            $wait = $atSec - ((Get-Date) - $started).TotalSeconds
            if ($wait -gt 0) { Start-Sleep -Seconds $wait }
            & $probeExe save | Out-Null
            $saveOffsets += [math]::Round(((Get-Date) - $started).TotalSeconds, 1)
            "save at offset $($saveOffsets[-1])s" | Add-Content "$results\$id.saves.log"
        }
    }

    Wait-Process -Id $pm.Id -Timeout 240 -ErrorAction SilentlyContinue
    Stop-Job $fgJob -ErrorAction SilentlyContinue
    Remove-Job $fgJob -Force -ErrorAction SilentlyContinue
    Stop-Process -Id $scene.Id -Force -ErrorAction SilentlyContinue
    if ($redal) { Stop-Process -Id $redal.Id -Force -ErrorAction SilentlyContinue }
    Stop-Process -Id $nv.Id -Force -ErrorAction SilentlyContinue
    if ($procJob) { Wait-Job $procJob -Timeout 10 | Out-Null; Remove-Job $procJob -Force -ErrorAction SilentlyContinue }
    Stop-Stale

    [ordered]@{
        id = $id; config = $cfg; round = $round; position = $position
        scene_mode = $SceneMode; exclusive = [bool]$Exclusive
        seed = $Seed; saves_offset_s = $saveOffsets
        redal_log = $redalLog
        started_at = $started.ToString('o')
    } | ConvertTo-Json | Set-Content $sidecar
    "pass done: $id (presentmon csv: $(if (Test-Path $pmCsv) { (Get-Item $pmCsv).Length } else { 'MISSING' }) bytes)"
}

# Counterbalanced order: rotate the config list by round (Latin square).
for ($round = 0; $round -lt $Passes; $round++) {
    $order = @()
    for ($i = 0; $i -lt $Configs.Count; $i++) { $order += $Configs[($i + $round) % $Configs.Count] }
    foreach ($cfg in $order) {
        Run-Pass -cfg $cfg -round $round -position $order.IndexOf($cfg)
    }
}
"all passes done"
