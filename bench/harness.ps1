<#
  Redal benchmark harness (dev tooling, never shipped).

  Records, for one process name, over a wall-clock window:
    - PresentMon frame timing (CSV, one file per run)
    - our process CPU seconds, working set, private bytes, thread count
    - whole-GPU utilisation, video-encoder utilisation and memory (nvidia-smi)

  Output: bench/results/<label>-<stamp>.samples.csv  and  .presentmon.csv

  Usage:
    .\bench\harness.ps1 -Label idle-source -ProcessName ffplay  -Seconds 30
    .\bench\harness.ps1 -Label clip-ref    -ProcessName probe   -Seconds 300
    .\bench\harness.ps1 -Label long-run    -ProcessName probe   -Seconds 0   # until Ctrl+C

  Rows are appended and flushed one at a time, so a long session that is killed
  still leaves every sample it took on disk.
#>
param(
    [Parameter(Mandatory = $true)][string]$Label,
    [Parameter(Mandatory = $true)][string]$ProcessName,
    [int]$Seconds = 300,
    [int]$SampleMs = 1000,
    [string]$PresentMon = '',
    [switch]$NoPresentMon
)

$ErrorActionPreference = 'Stop'
# $PSScriptRoot is not reliable inside a parameter default; resolve it here.
if (-not $PresentMon) {
    $PresentMon = Join-Path $PSScriptRoot '..\tools\presentmon\PresentMon-2.6.1-x64.exe'
}
$processName = [IO.Path]::GetFileNameWithoutExtension($ProcessName)
$results = Join-Path $PSScriptRoot 'results'
New-Item -ItemType Directory -Force $results | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$samples = Join-Path $results "$Label-$stamp.samples.csv"
$trace = Join-Path $results "$Label-$stamp.presentmon.csv"
$utf8 = New-Object Text.UTF8Encoding($false)

function Get-Target {
    Get-Process -Name $processName -ErrorAction SilentlyContinue
}

function Get-Gpu {
    # One row per GPU; this machine has exactly one, so take the first.
    $line = & nvidia-smi --query-gpu=utilization.gpu,utilization.encoder,memory.used --format=csv,noheader,nounits 2>$null |
        Select-Object -First 1
    if (-not $line) { return $null }
    $parts = ($line -split ',') | ForEach-Object { $_.Trim() }
    if ($parts.Count -lt 3) { return $null }
    [pscustomobject]@{ gpu = [int]$parts[0]; encoder = [int]$parts[1]; mem_mb = [int]$parts[2] }
}

$target = Get-Target
if (-not $target) { throw "process '$processName' is not running; start it first" }

"harness   : label=$Label process=$processName pid=$(($target | ForEach-Object { $_.Id }) -join ',')"
"window    : $(if ($Seconds -gt 0) { "$Seconds s" } else { 'until Ctrl+C (long session)' }), sampling every $SampleMs ms"
"samples   : $samples"

$collected = -join @(
    "timestamp_iso,elapsed_s,cpu_seconds,cpu_pct_one_core,working_set_mb,",
    "private_mb,threads,gpu_util_pct,gpu_encoder_pct,gpu_mem_mb`r`n"
)
[IO.File]::WriteAllText($samples, $collected, $utf8)

$presentMonProc = $null
if (-not $NoPresentMon) {
    if (-not (Test-Path $PresentMon)) {
        Write-Warning "PresentMon not found at $PresentMon; continuing without frame timing"
    } else {
        $args = @(
            '--process_name', $processName,
            '--output_file', $trace,
            '--no_console_stats',
            '--stop_existing_session',
            '--track_gpu_video'
        )
        if ($Seconds -gt 0) { $args += @('--timed', "$Seconds", '--terminate_after_timed') }
        $presentMonProc = Start-Process -FilePath $PresentMon -ArgumentList $args -PassThru -WindowStyle Hidden
        "presentmon: pid $($presentMonProc.Id) -> $trace"
    }
}

$started = Get-Date
$previousCpu = $null
$previousAt = $null
$cpuSum = 0.0; $cpuPeak = 0.0; $ramPeak = 0.0; $encSum = 0.0; $encPeak = 0.0; $ticks = 0
$stopwatch = [Diagnostics.Stopwatch]::StartNew()

try {
    while ($true) {
        $elapsed = $stopwatch.Elapsed.TotalSeconds
        if ($Seconds -gt 0 -and $elapsed -ge $Seconds) { break }

        $procs = Get-Target
        if ($procs) {
            $cpu = ($procs | Measure-Object -Property CPU -Sum).Sum
            $workingSet = ($procs | Measure-Object -Property WorkingSet64 -Sum).Sum / 1MB
            $private = ($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB
            $threads = ($procs | ForEach-Object { $_.Threads.Count } | Measure-Object -Sum).Sum
            $pct = ''
            if ($null -ne $previousCpu -and $null -ne $previousAt) {
                # Real interval between samples, not the requested one: a busy sample slips.
                $deltaWall = ($stopwatch.Elapsed - $previousAt).TotalSeconds
                if ($deltaWall -le 0) { $deltaWall = 0.001 }
                $pct = [Math]::Round(($cpu - $previousCpu) / $deltaWall * 100.0, 1)
                $cpuSum += [double]$pct
                if ([double]$pct -gt $cpuPeak) { $cpuPeak = [double]$pct }
            }
            $previousCpu = $cpu
            $previousAt = $stopwatch.Elapsed
            if ($workingSet -gt $ramPeak) { $ramPeak = $workingSet }
        } else {
            $cpu = ''; $workingSet = ''; $private = ''; $threads = ''; $pct = ''
        }

        $gpu = Get-Gpu
        if ($gpu) {
            $encSum += $gpu.encoder
            if ($gpu.encoder -gt $encPeak) { $encPeak = $gpu.encoder }
        }
        $ticks++

        $row = [pscustomobject]@{
            timestamp_iso      = (Get-Date).ToString('o')
            elapsed_s          = [Math]::Round($elapsed, 3)
            cpu_seconds        = if ($cpu -eq '') { '' } else { [Math]::Round($cpu, 2) }
            cpu_pct_one_core   = $pct
            working_set_mb     = if ($workingSet -eq '') { '' } else { [Math]::Round($workingSet, 1) }
            private_mb         = if ($private -eq '') { '' } else { [Math]::Round($private, 1) }
            threads            = $threads
            gpu_util_pct       = if ($gpu) { $gpu.gpu } else { '' }
            gpu_encoder_pct    = if ($gpu) { $gpu.encoder } else { '' }
            gpu_mem_mb         = if ($gpu) { $gpu.mem_mb } else { '' }
        }
        # Append + flush per sample: a killed long session keeps every row it took.
        [IO.File]::AppendAllText($samples, (($row | ConvertTo-Csv -NoTypeInformation)[1] + "`r`n"), $utf8)

        Start-Sleep -Milliseconds $SampleMs
    }
}
finally {
    $stopwatch.Stop()
    if ($presentMonProc -and -not $presentMonProc.HasExited) {
        Stop-Process -Id $presentMonProc.Id -Force -ErrorAction SilentlyContinue
    }
}

$meanCpu = if ($ticks -gt 1) { [Math]::Round($cpuSum / ($ticks - 1), 1) } else { 0 }
$meanEnc = if ($ticks -gt 0) { [Math]::Round($encSum / $ticks, 1) } else { 0 }
""
"=== summary ==="
"duration       : $([Math]::Round($stopwatch.Elapsed.TotalSeconds, 1)) s over $ticks samples"
"cpu % of core  : mean $meanCpu, peak $cpuPeak"
"working set MB : peak $([Math]::Round($ramPeak, 1))"
"gpu encoder %  : mean $meanEnc, peak $encPeak"
"samples csv    : $samples"
if (Test-Path $trace) { "presentmon csv : $trace" }
