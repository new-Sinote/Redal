# Sample one process while it records, so a long session has evidence and not impressions.
#   powershell -File bench\sample-session.ps1 -ProcessId 1234 -Seconds 1800 -Interval 30 -Csv out.csv
param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [int]$Seconds = 1800,
    [int]$Interval = 30,
    [string]$Csv = "bench\results\step3\session.csv"
)

$ErrorActionPreference = "Stop"
$start = Get-Date
$end = $start.AddSeconds($Seconds)
$previousCpu = $null
$previousAt = $null
$first = $null
$last = $null
$rows = @()

while ((Get-Date) -lt $end) {
    $process = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
    if (-not $process) { break }
    $now = Get-Date
    $cpu = $process.TotalProcessorTime.TotalSeconds
    $cpuPercent = if ($null -ne $previousCpu) {
        [math]::Round(($cpu - $previousCpu) / ($now - $previousAt).TotalSeconds * 100, 1)
    } else { $null }
    $previousCpu = $cpu
    $previousAt = $now

    $encode = $null
    $gpuMemory = $null
    # GPU instance names carry a luid, so they must be matched, not named exactly.
    try {
        $samples = (Get-Counter "\GPU Engine(*)\Utilization Percentage" -ErrorAction Stop).CounterSamples |
            Where-Object { $_.InstanceName -like "pid_${ProcessId}_*engtype_VideoEncode" }
        if ($samples) { $encode = ($samples | Measure-Object CookedValue -Sum).Sum }
    } catch { }
    try {
        $samples = (Get-Counter "\GPU Process Memory(*)\Dedicated Usage" -ErrorAction Stop).CounterSamples |
            Where-Object { $_.InstanceName -like "pid_${ProcessId}_*" }
        if ($samples) { $gpuMemory = ($samples | Measure-Object CookedValue -Sum).Sum }
    } catch { }

    # Per-thread CPU makes the difference between "our loop" and "the whole process" visible.
    $threads = $process.Threads | Sort-Object TotalProcessorTime -Descending | Select-Object -First 3
    $topThreads = ($threads | ForEach-Object { "{0}:{1:N1}s" -f $_.Id, $_.TotalProcessorTime.TotalSeconds }) -join " "

    $row = [pscustomobject]@{
        Time      = $now.ToString("HH:mm:ss")
        ElapsedS  = [int]($now - $start).TotalSeconds
        WorkingMB = [math]::Round($process.WorkingSet64 / 1MB, 1)
        PrivateMB = [math]::Round($process.PrivateMemorySize64 / 1MB, 1)
        PeakMB    = [math]::Round($process.PeakWorkingSet64 / 1MB, 1)
        CpuSec    = [math]::Round($cpu, 1)
        CpuPct    = $cpuPercent
        EncodePct = if ($null -ne $encode) { [math]::Round($encode, 1) } else { $null }
        GpuDedMB  = if ($null -ne $gpuMemory) { [math]::Round($gpuMemory / 1MB, 1) } else { $null }
        Handles   = $process.HandleCount
        Threads   = $process.Threads.Count
        TopThreads = $topThreads
    }
    if (-not $first) { $first = $row }
    $last = $row
    $rows += $row
    if (@($rows).Count % 4 -eq 1) {
        $row | Select-Object Time, ElapsedS, WorkingMB, CpuPct, EncodePct, GpuDedMB, Handles, Threads |
            Format-Table -AutoSize | Out-String -Stream | ForEach-Object { if ($_ -ne "") { Write-Host $_ } }
    }
    Start-Sleep -Seconds $Interval
}

$rows | Export-Csv -NoTypeInformation -Path $Csv
if ($first) {
    $steady = $rows | Where-Object { $_.ElapsedS -ge 120 }
    Write-Host ("sampled {0} points over {1} s" -f @($rows).Count, $last.ElapsedS)
    Write-Host ("working set first {0} MB, steady mean {1} MB, peak {2} MB" -f $first.WorkingMB,
        [math]::Round(($steady | Measure-Object WorkingMB -Average).Average, 1), $last.PeakMB)
    Write-Host ("cpu first {0} %, steady mean {1} % of one core" -f $first.CpuPct,
        [math]::Round(($steady | Where-Object { $null -ne $_.CpuPct } | Measure-Object CpuPct -Average).Average, 2))
    Write-Host ("gpu encode steady mean {0} %, peak {1} %" -f
        [math]::Round(($steady | Where-Object { $null -ne $_.EncodePct } | Measure-Object EncodePct -Average).Average, 1),
        [math]::Round(($rows | Where-Object { $null -ne $_.EncodePct } | Measure-Object EncodePct -Maximum).Maximum, 1))
    Write-Host ("handles first {0}, last {1} (delta {2}); gpu memory first {3} MB, last {4} MB" -f
        $first.Handles, $last.Handles, ($last.Handles - $first.Handles), $first.GpuDedMB, $last.GpuDedMB)
    Write-Host ("threads at end: {0}; top threads {1}" -f $last.Threads, $last.TopThreads)
}
