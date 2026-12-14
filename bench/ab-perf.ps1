# Perf A/B: 60 s steady CPU window per variant (15 s warm-up), same desktop.
$ErrorActionPreference = 'Continue'
$exe = 'C:\RustyMedal\ObsLite\target\release\redal.exe'
$settings = 'C:\RustyMedal\ObsLite\target\release\settings.json'

$variants = @(
    @{ Name = 'A defaults (60fps native, autoclip on)'; Json = '{"hide_from_capture": false}' },
    @{ Name = 'B fps30';                                Json = '{"hide_from_capture": false, "fps": 30}' },
    @{ Name = 'C 1080p60';                              Json = '{"hide_from_capture": false, "resolution": "P1080"}' },
    @{ Name = 'D autoclip off';                         Json = '{"hide_from_capture": false, "auto_clip_enabled": false}' },
    @{ Name = 'E 1080p30 + autoclip off';               Json = '{"hide_from_capture": false, "resolution": "P1080", "fps": 30, "auto_clip_enabled": false}' }
)

foreach ($v in $variants) {
    Get-Process -Name redal -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 3
    Set-Content -Path $settings -Value $v.Json -Encoding UTF8
    $r = Start-Process $exe -PassThru
    Start-Sleep -Seconds 15
    $r.Refresh(); $c0 = $r.CPU; $t0 = Get-Date
    Start-Sleep -Seconds 60
    $r.Refresh(); $c1 = $r.CPU; $t1 = Get-Date
    $pct = ($c1 - $c0) / ($t1 - $t0).TotalSeconds * 100
    "{0}: cpu={1:N2}% of one core, ws={2:N0} MB, handles={3}" -f $v.Name, $pct, ($r.WorkingSet64 / 1MB), $r.HandleCount
    Stop-Process -Id $r.Id -Force -ErrorAction SilentlyContinue
}
Set-Content -Path $settings -Value '{"hide_from_capture": false}' -Encoding UTF8
'AB DONE'
