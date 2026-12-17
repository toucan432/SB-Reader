param([string]$OutDir, [string]$IconPng)
Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = 'Stop'

# Palette (matches the app + icon)
$bgTop    = [Drawing.Color]::FromArgb(255, 24, 27, 34)
$bgBottom = [Drawing.Color]::FromArgb(255, 12, 14, 18)
$green    = [Drawing.Color]::FromArgb(255, 34, 197, 94)
$cyan     = [Drawing.Color]::FromArgb(255, 6, 182, 212)
$blue     = [Drawing.Color]::FromArgb(255, 59, 130, 246)
$white    = [Drawing.Color]::FromArgb(255, 245, 247, 250)
$muted    = [Drawing.Color]::FromArgb(255, 148, 160, 178)
$line     = [Drawing.Color]::FromArgb(255, 44, 50, 62)

$icon = [Drawing.Image]::FromFile($IconPng)

function New-Canvas($w, $h) {
    $bmp = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    return $bmp, $g
}

function Fill-Gradient($g, $rect, $c1, $c2, $angle) {
    $b = New-Object Drawing.Drawing2D.LinearGradientBrush $rect, $c1, $c2, $angle
    $g.FillRectangle($b, $rect); $b.Dispose()
}

function Fill-AccentBar($g, $x, $y, $w, $h) {
    $rect = New-Object Drawing.RectangleF $x, $y, $w, $h
    $b = New-Object Drawing.Drawing2D.LinearGradientBrush $rect, $green, $blue, 0
    $blend = New-Object Drawing.Drawing2D.ColorBlend 3
    $blend.Colors = @($green, $cyan, $blue); $blend.Positions = @(0.0, 0.5, 1.0)
    $b.InterpolationColors = $blend
    $g.FillRectangle($b, $rect); $b.Dispose()
}

function Draw-Centered($g, $text, $font, $color, $cx, $y) {
    $sz = $g.MeasureString($text, $font)
    $br = New-Object Drawing.SolidBrush $color
    $g.DrawString($text, $font, $br, [float]($cx - $sz.Width / 2), [float]$y); $br.Dispose()
}

function Draw-Icon($g, $x, $y, $size) {
    # soft glow behind the icon
    for ($i = 6; $i -ge 1; $i--) {
        $a = 10 - $i
        $br = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($a, 34, 197, 94))
        $g.FillEllipse($br, [float]($x - $i * 3), [float]($y - $i * 3), [float]($size + $i * 6), [float]($size + $i * 6)); $br.Dispose()
    }
    $g.DrawImage($icon, [float]$x, [float]$y, [float]$size, [float]$size)
}

# Dark brand panel used by the MSI welcome dialog (left 164px) and the NSIS sidebar
function Draw-Panel($g, $w, $h) {
    Fill-Gradient $g (New-Object Drawing.Rectangle 0, 0, $w, $h) $bgTop $bgBottom 90
    Fill-AccentBar $g 0 0 $w 4
    $cx = $w / 2
    Draw-Icon $g ($cx - 38) 34 76

    $fTitle = New-Object Drawing.Font 'Segoe UI', 15, ([Drawing.FontStyle]::Bold), ([Drawing.GraphicsUnit]::Pixel)
    $fSub   = New-Object Drawing.Font 'Segoe UI', 10.5, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
    $fPill  = New-Object Drawing.Font 'Segoe UI', 9, ([Drawing.FontStyle]::Bold), ([Drawing.GraphicsUnit]::Pixel)
    $fItem  = New-Object Drawing.Font 'Segoe UI', 10.5, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)

    Draw-Centered $g 'SB-Reader' $fTitle $white $cx 122
    Draw-Centered $g 'Battery & Device Diagnostics' $fSub $muted $cx 143

    # outlined pill
    $pill = 'SAMSUNG  ' + [char]0x00B7 + '  PIXEL'
    $ps = $g.MeasureString($pill, $fPill)
    $pw = $ps.Width + 16; $ph = 18; $px = $cx - $pw / 2; $py = 164
    $path = New-Object Drawing.Drawing2D.GraphicsPath
    $r = 9
    $path.AddArc([float]$px, [float]$py, $r * 2, $r * 2, 180, 90)
    $path.AddArc([float]($px + $pw - $r * 2), [float]$py, $r * 2, $r * 2, 270, 90)
    $path.AddArc([float]($px + $pw - $r * 2), [float]($py + $ph - $r * 2), $r * 2, $r * 2, 0, 90)
    $path.AddArc([float]$px, [float]($py + $ph - $r * 2), $r * 2, $r * 2, 90, 90)
    $path.CloseFigure()
    $fill = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(40, 34, 197, 94))
    $g.FillPath($fill, $path)
    $pen = New-Object Drawing.Pen ([Drawing.Color]::FromArgb(200, 34, 197, 94)), 1
    $g.DrawPath($pen, $path)
    Draw-Centered $g $pill $fPill $green $cx ($py + 3)

    # divider
    $lp = New-Object Drawing.Pen $line, 1
    $g.DrawLine($lp, 18, 196, $w - 18, 196)

    $items = '1-second Live monitor', 'Battery health grading', 'Wireless ADB pairing', 'Bundled ADB engine'
    $y = 208
    foreach ($it in $items) {
        $dot = New-Object Drawing.SolidBrush $green
        $g.FillEllipse($dot, 20, [float]($y + 5), 5, 5); $dot.Dispose()
        $br = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 210, 216, 226))
        $g.DrawString($it, $fItem, $br, 31, [float]$y); $br.Dispose()
        $y += 19
    }
}

function Save-Bmp($bmp, $name) {
    $p = Join-Path $OutDir $name
    $bmp.Save($p, [Drawing.Imaging.ImageFormat]::Bmp)
    Write-Host "wrote $name ($($bmp.Width)x$($bmp.Height))"
}

# ---- MSI welcome/finish dialog: 493x312 (WiX draws its text on the white right side)
$bmp, $g = New-Canvas 493 312
$g.Clear([Drawing.Color]::White)
# very light wash on the right so it isn't flat white, still high contrast for black text
Fill-Gradient $g (New-Object Drawing.Rectangle 164, 0, 329, 312) ([Drawing.Color]::FromArgb(255, 255, 255, 255)) ([Drawing.Color]::FromArgb(255, 244, 247, 250)) 90
$pb, $pg = New-Canvas 164 312
Draw-Panel $pg 164 312
$g.DrawImage($pb, 0, 0)
Fill-AccentBar $g 164 0 329 4
Save-Bmp $bmp 'wix-dialog.bmp'

# ---- NSIS sidebar: 164x314
$bmp, $g = New-Canvas 164 314
Draw-Panel $g 164 314
Save-Bmp $bmp 'nsis-sidebar.bmp'

# ---- MSI top banner: 493x58 (WiX draws title/description in black on the left)
$bmp, $g = New-Canvas 493 58
$g.Clear([Drawing.Color]::White)
Fill-Gradient $g (New-Object Drawing.Rectangle 300, 0, 193, 58) ([Drawing.Color]::FromArgb(255, 255, 255, 255)) ([Drawing.Color]::FromArgb(255, 238, 244, 248)) 0
Fill-AccentBar $g 0 55 493 3
$g.DrawImage($icon, 444, 9, 38, 38)
Save-Bmp $bmp 'wix-banner.bmp'

# ---- NSIS header: 150x57
$bmp, $g = New-Canvas 150 57
$g.Clear([Drawing.Color]::White)
$g.DrawImage($icon, 8, 11, 34, 34)
$fT = New-Object Drawing.Font 'Segoe UI', 14, ([Drawing.FontStyle]::Bold), ([Drawing.GraphicsUnit]::Pixel)
$fS = New-Object Drawing.Font 'Segoe UI', 10.5, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
$g.DrawString('SB-Reader', $fT, (New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 17, 24, 39))), 48, 11)
$g.DrawString('Battery Diagnostics', $fS, (New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 107, 114, 128))), 49, 30)
Fill-AccentBar $g 0 54 150 3
Save-Bmp $bmp 'nsis-header.bmp'

$icon.Dispose()
