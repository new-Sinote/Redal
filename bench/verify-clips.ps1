# Verify every clip in a folder against the Step 3 save contract.
#
#   powershell -File bench\verify-clips.ps1 -Folder bench\results\step3\clips -MinSeconds 30 -MaxSeconds 31.5
#
# Contract per clip: first video frame is a keyframe, duration inside the documented ring window,
# and a full decode with zero errors. Exit code is the number of clips that failed.
param(
    [Parameter(Mandatory = $true)][string]$Folder,
    [double]$MinSeconds = 30.0,
    [double]$MaxSeconds = 31.5,
    [string]$Tools = "C:\Users\Me\AppData\Local\Microsoft\WinGet\Links",
    [string]$Csv
)

$ErrorActionPreference = "Stop"
$ffprobe = Join-Path $Tools "ffprobe.exe"
$ffmpeg = Join-Path $Tools "ffmpeg.exe"
if (-not (Test-Path $ffprobe)) { throw "ffprobe not found at $ffprobe" }
if (-not (Test-Path $ffmpeg)) { throw "ffmpeg not found at $ffmpeg" }

$clips = Get-ChildItem -Path $Folder -Filter *.mp4 | Sort-Object Name
if ($clips.Count -eq 0) { throw "no clips in $Folder" }

$rows = foreach ($clip in $clips) {
    $probe = & $ffprobe -v error -select_streams v:0 -show_entries `
        "stream=codec_name,width,height,r_frame_rate,nb_frames:format=duration" `
        -of default=nw=1 $clip.FullName
    $first = (& $ffprobe -v error -select_streams v:0 -show_entries frame=key_frame `
            -read_intervals "%+#1" -of csv=p=0 $clip.FullName | Select-Object -First 1)
    $duration = [double](($probe | Where-Object { $_ -like "duration=*" }) -replace "duration=", "")
    $frames = ($probe | Where-Object { $_ -like "nb_frames=*" }) -replace "nb_frames=", ""

    # Full decode: any decoder error makes ffmpeg exit non-zero.
    & $ffmpeg -v error -xerror -i $clip.FullName -f null - 2>&1 | Out-Null
    $decode = $LASTEXITCODE

    $okKey = ($first.Trim() -eq "1")
    $okLength = ($duration -ge $MinSeconds -and $duration -le $MaxSeconds)
    $okDecode = ($decode -eq 0)

    [pscustomobject]@{
        Clip       = $clip.Name
        FirstKey   = $okKey
        DurationS  = [math]::Round($duration, 3)
        LengthOk   = $okLength
        Frames     = $frames
        DecodeExit = $decode
        DecodeOk   = $okDecode
        Pass       = ($okKey -and $okLength -and $okDecode)
    }
}

$rows | Format-Table -AutoSize

$failed = $rows | Where-Object { -not $_.Pass }
$min = ($rows | Measure-Object DurationS -Minimum).Minimum
$max = ($rows | Measure-Object DurationS -Maximum).Maximum
Write-Host ("clips {0}  pass {1}  fail {2}  duration {3:N3}-{4:N3} s" -f `
        @($rows).Count, (@($rows).Count - @($failed).Count), @($failed).Count, $min, $max)

if ($Csv) { $rows | Export-Csv -NoTypeInformation -Path $Csv }

exit $failed.Count
