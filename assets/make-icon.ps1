# Draws this app's icon and writes, next to this script:
#   app.ico            the app icon: multi-size PNG-in-ICO, transparent background
#   store-logo.png     the Store's 1:1 logo, 1080 px, on a flat cream square
#   icon-preview.png   the icon at 256 px, to look at
#   icon-preview-32.png  the icon at 32 px, to check it still reads when small
#   icon-64.rgba       the window icon, read by src/app.rs at compile time
#
#   pwsh -NoProfile -File assets/make-icon.ps1
#
# The mark: a bookworm looking out of a closed book, with the bookmark ribbon
# below (the app keeps your place). No tile, so it is not another open-book
# glyph on a square. Sizes of 24 px and under get bigger features.

Add-Type -AssemblyName System.Drawing

function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $d = [math]::Min($r * 2, [math]::Min($w, $h))
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}

function Hex([string]$h) { [System.Drawing.ColorTranslator]::FromHtml($h) }

# Draws on a 1000 x 1000 design grid.
function Draw-Mark($g, [bool]$small) {
    $ink = Hex '#14332A'
    function Brush($c) { [System.Drawing.SolidBrush]::new((Hex $c)) }
    function Box($c, $x, $y, $w, $h, $r) { $path = New-RoundRect $x $y $w $h $r; $g.FillPath((Brush $c), $path); $path.Dispose() }
    function Dot($c, $cx, $cy, $rx, $ry) { $g.FillEllipse((Brush $c), [single]($cx - $rx), [single]($cy - $ry), [single](2 * $rx), [single](2 * $ry)) }
    function Line($w) { $p = [System.Drawing.Pen]::new($ink, [single]$w); $p.StartCap = 'Round'; $p.EndCap = 'Round'; $p }

    # Ribbon, behind the book.
    $ribbon = [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(220, 780), [System.Drawing.PointF]::new(420, 780),
        [System.Drawing.PointF]::new(420, 1000), [System.Drawing.PointF]::new(320, 935),
        [System.Drawing.PointF]::new(220, 1000))
    $g.FillPolygon((Brush '#F2B13B'), $ribbon)

    # Back cover, page block, front cover, spine.
    Box '#7E2A1C' 120 80 780 800 80
    Box '#F3EAD8' 180 110 690 738 45
    Box '#C8472D' 100 10 740 800 85
    Box '#9C3421' 100 10 130 800 65

    # The hole the worm comes out of.
    Dot '#4A160E' 540 690 230 85

    # Body, then head: each with a dark rim so it holds on the red.
    $rim = if ($small) { 46 } else { 24 }
    foreach ($seg in @(@(555, 615, 140), @(575, 510, 140))) {
        Dot '#14332A' $seg[0] $seg[1] ($seg[2] + $rim) ($seg[2] + $rim)
        Dot '#A9D08E' $seg[0] $seg[1] $seg[2] $seg[2]
    }
    # Front lip of the hole, over the bottom of the body.
    $lip = [System.Drawing.Pen]::new((Hex '#E0765A'), [single]34)
    $lip.StartCap = 'Round'; $lip.EndCap = 'Round'
    $g.DrawArc($lip, [single]310, [single]605, [single]460, [single]170, [single]12, [single]156)

    if (-not $small) {
        $pen = Line 30
        $g.DrawBezier($pen, 470, 180, 450, 110, 420, 80, 370, 80)
        $g.DrawBezier($pen, 600, 180, 620, 110, 650, 80, 700, 80)
        Dot '#14332A' 370 80 34 34
        Dot '#14332A' 700 80 34 34
    }
    Dot '#14332A' 535 360 (235 + $rim) (225 + $rim)
    Dot '#B9DC9C' 535 360 235 225

    # Eyes, in round reading glasses.
    $er = if ($small) { 112 } else { 98 }
    foreach ($ex in $(if ($small) { 420, 660 } else { 432, 648 })) {
        Dot '#FFFFFF' $ex 330 $er $er
        if (-not $small) { $g.DrawEllipse((Line 24), [single]($ex - $er), [single](330 - $er), [single](2 * $er), [single](2 * $er)) }
        $pr = if ($small) { 62 } else { 44 }
        Dot '#14332A' ($ex + 8) 342 $pr $pr
        if (-not $small) { Dot '#FFFFFF' ($ex + 24) 324 15 15 }
    }
    if (-not $small) { $g.DrawArc((Line 26), [single]465, [single]400, [single]150, [single]110, [single]25, [single]130) }
}

function New-IconBitmap([int]$size, [bool]$logo, [bool]$small) {
    $bmp = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    # The Store logo is full-bleed and cropped tightly, so the mark sits smaller.
    if ($logo) { $g.Clear((Hex '#F3EAD8')); $span = 0.70 } else { $g.Clear([System.Drawing.Color]::Transparent); $span = 0.98 }
    $origin = $size * (1 - $span) / 2
    $g.TranslateTransform([single]$origin, [single]$origin)
    $g.ScaleTransform([single]($size * $span / 1000), [single]($size * $span / 1000))
    Draw-Mark $g $small
    $g.Dispose()
    $bmp
}

function Get-Scaled([int]$size) {
    # Draw large and scale down so small sizes stay smooth.
    $big = New-IconBitmap ([math]::Max($size * 4, 256)) $false ($size -le 24)
    $small = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.DrawImage($big, 0, 0, $size, $size)
    $g.Dispose(); $big.Dispose()
    $small
}

function Get-PngBytes($bmp) {
    $ms = [IO.MemoryStream]::new()
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    , $ms.ToArray()
}

$out = $PSScriptRoot
$png = [System.Drawing.Imaging.ImageFormat]::Png

$logo = New-IconBitmap 1080 $true $false
$logo.Save((Join-Path $out 'store-logo.png'), $png); $logo.Dispose()
foreach ($preview in @(@(256, 'icon-preview.png'), @(32, 'icon-preview-32.png'))) {
    $bmp = Get-Scaled $preview[0]
    $bmp.Save((Join-Path $out $preview[1]), $png); $bmp.Dispose()
}

# The window's own icon (title bar and taskbar), compiled into the exe as raw
# RGBA: 64 x 64, four bytes a pixel.
$win = Get-Scaled 64
$rgba = [byte[]]::new(64 * 64 * 4)
for ($y = 0; $y -lt 64; $y++) {
    for ($x = 0; $x -lt 64; $x++) {
        $c = $win.GetPixel($x, $y); $i = ($y * 64 + $x) * 4
        $rgba[$i] = $c.R; $rgba[$i + 1] = $c.G; $rgba[$i + 2] = $c.B; $rgba[$i + 3] = $c.A
    }
}
$win.Dispose()
[IO.File]::WriteAllBytes((Join-Path $out 'icon-64.rgba'), $rgba)

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($size in $sizes) {
    $bmp = Get-Scaled $size
    $bytes = Get-PngBytes $bmp
    $bmp.Dispose()
    , $bytes
}
$stream = [IO.MemoryStream]::new()
$w = [IO.BinaryWriter]::new($stream)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($bytes in $images) { $w.Write($bytes) }
$w.Flush()
[IO.File]::WriteAllBytes((Join-Path $out 'app.ico'), $stream.ToArray())
Write-Host "Wrote app.ico, store-logo.png, icon-preview.png and icon-preview-32.png to $out"
