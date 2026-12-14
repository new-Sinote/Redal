# Synthetic Valorant killfeed substitute for detector testing (no Valorant needed).
# Draws a topmost borderless window in the top-right screen corner mimicking the
# in-game killfeed geometry (Segra/Clipit constants at 1080p, scaled by screen height):
#   FeedWidth 800, FeedTop 76, RowTop 96, RowHeight 39, 5 rows, entries live ~5 s,
#   new entries appended at bottom, older move up.
# Kill row: yellow border on killer portrait (left), red victim name box (right).
# Death row: yellow border on victim portrait (right), teal name box.
# Timeline (ace scenario): our kills at 2,6,11,17,24 s, our death at 33 s.
param([switch]$LaunchOnly)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$scale = $screen.Height / 1080.0
$W = [int](800 * $scale); $feedTop = [int](76 * $scale); $rowTop0 = [int](96 * $scale); $rowH = [int](39 * $scale)
$winH = [int](300 * $scale)

$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'; $form.TopMost = $true; $form.ShowInTaskbar = $false
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point(($screen.Width - $W), 0)
$form.Size = New-Object System.Drawing.Size($W, $winH)
$form.BackColor = [System.Drawing.Color]::Black
# (DoubleBuffered is protected on Form in .NET Framework; skip it.)

$script:entries = @()  # each: @{ Kind='kill'|'death'; Born=[datetime]; Killer; Victim; Weapon }
$script:t0 = Get-Date
$script:plan = @(
    @{ At = 2;  Kind = 'kill';  Killer = 'Me';     Victim = 'Victim1'; Weapon = 'Vandal' }
    @{ At = 6;  Kind = 'kill';  Killer = 'Me';     Victim = 'Victim2'; Weapon = 'Vandal' }
    @{ At = 11; Kind = 'kill';  Killer = 'Me';     Victim = 'Victim3'; Weapon = 'Sheriff' }
    @{ At = 17; Kind = 'kill';  Killer = 'Me';     Victim = 'Victim4'; Weapon = 'Vandal' }
    @{ At = 24; Kind = 'kill';  Killer = 'Me';     Victim = 'Victim5'; Weapon = 'Operator' }
    @{ At = 33; Kind = 'death'; Killer = 'Enemy1'; Victim = 'Me';      Weapon = 'Phantom' }
)
$script:fired = @{}
$script:font = New-Object System.Drawing.Font('Segoe UI', [float](9 * $scale))
$fontBold = New-Object System.Drawing.Font('Segoe UI', [float](9 * $scale), [System.Drawing.FontStyle]::Bold)
$yellowPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(238, 222, 96), [float](3 * $scale))
$portraitBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(40, 40, 48))

$form.Add_Paint({
    param($s, $e)
    $g = $e.Graphics
    $now = Get-Date
    $elapsed = ($now - $script:t0).TotalSeconds
    foreach ($p in $script:plan) {
        if ($elapsed -ge $p.At -and -not $script:fired[$p.At]) {
            $script:fired[$p.At] = $true
            $script:entries += @{ Kind = $p.Kind; Born = $now; Killer = $p.Killer; Victim = $p.Victim; Weapon = $p.Weapon }
        }
    }
    $script:entries = @($script:entries | Where-Object { ($now - $_.Born).TotalSeconds -lt 5.0 })
    for ($i = 0; $i -lt $script:entries.Count -and $i -lt 5; $i++) {
        $en = $script:entries[$i]
        $top = $rowTop0 + $i * $rowH
        $rowW = $W; $rowHpx = $rowH - [int](4 * $scale)
        $bg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(28, 28, 34))
        $g.FillRectangle($bg, 0, $top, $rowW, $rowHpx); $bg.Dispose()
        $portraitW = [int](54 * $scale)
        # Killer portrait (left cell, offset from right ~ (260+54)*scale at 1080p units)
        $killerX = $rowW - [int](314 * $scale) - $portraitW
        $g.FillRectangle($portraitBrush, $killerX, $top, $portraitW, $rowHpx)
        $g.DrawString($en.Killer, $script:font, [System.Drawing.Brushes]::White, $killerX + $portraitW + 6, $top + 4)
        # Weapon text (center)
        $g.DrawString($en.Weapon, $script:font, [System.Drawing.Brushes]::LightGray, $rowW - [int](240 * $scale), $top + 4)
        # Victim portrait (far right)
        $victimX = $rowW - $portraitW
        $g.FillRectangle($portraitBrush, $victimX, $top, $portraitW, $rowHpx)
        # Victim name box (134..80 px from right at 1080p)
        $boxW = [int](54 * $scale); $boxX = $rowW - [int](134 * $scale)
        $boxColor = if ($en.Kind -eq 'kill') { [System.Drawing.Color]::FromArgb(196, 48, 48) } else { [System.Drawing.Color]::FromArgb(0, 152, 152) }
        $boxBrush = New-Object System.Drawing.SolidBrush($boxColor)
        $g.FillRectangle($boxBrush, $boxX, $top, $boxW, $rowHpx); $boxBrush.Dispose()
        $g.DrawString($en.Victim, $fontBold, [System.Drawing.Brushes]::White, $boxX + 4, $top + 4)
        # Yellow border: killer portrait for kill, victim portrait for death
        if ($en.Kind -eq 'kill') {
            $g.DrawRectangle($yellowPen, $killerX, $top, $portraitW, $rowHpx)
        } else {
            $g.DrawRectangle($yellowPen, $victimX, $top, $portraitW, $rowHpx)
        }
    }
})
$form.Add_Shown({
    $timer = New-Object System.Windows.Forms.Timer
    $timer.Interval = 100
    $timer.Add_Tick({ $form.Invalidate() })
    $timer.Start()
    if (-not $LaunchOnly) {
        $closeTimer = New-Object System.Windows.Forms.Timer
        $closeTimer.Interval = 42000
        $closeTimer.Add_Tick({ $form.Close() })
        $closeTimer.Start()
    }
})
[void]$form.ShowDialog()
