$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot 'icons'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

function New-IconPng([int]$size, [string]$out) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    $pad = [float]($size * 0.03)
    $w = [float]($size - 2 * $pad)
    $r = [float]($size * 0.23)
    $d = 2 * $r
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc($pad, $pad, $d, $d, 180, 90)
    $path.AddArc($pad + $w - $d, $pad, $d, $d, 270, 90)
    $path.AddArc($pad + $w - $d, $pad + $w - $d, $d, $d, 0, 90)
    $path.AddArc($pad, $pad + $w - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $p1 = New-Object System.Drawing.PointF(0, 0)
    $p2 = New-Object System.Drawing.PointF($size, $size)
    $lg = New-Object System.Drawing.Drawing2D.LinearGradientBrush($p1, $p2, [System.Drawing.Color]::FromArgb(255, 108, 132, 255), [System.Drawing.Color]::FromArgb(255, 48, 73, 216))
    $g.FillPath($lg, $path)

    $s = [float]($size / 48.0)
    $white = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::White)
    $blue = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 48, 73, 216))

    $earL = [System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF((9.0 * $s), (7.5 * $s))),
        (New-Object System.Drawing.PointF((20.5 * $s), (15.2 * $s))),
        (New-Object System.Drawing.PointF((11.2 * $s), (22.0 * $s)))
    )
    $g.FillPolygon($white, $earL)
    $earR = [System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF((39.0 * $s), (7.5 * $s))),
        (New-Object System.Drawing.PointF((27.5 * $s), (15.2 * $s))),
        (New-Object System.Drawing.PointF((36.8 * $s), (22.0 * $s)))
    )
    $g.FillPolygon($white, $earR)
    $g.FillEllipse($white, [float](9.0 * $s), [float](13.5 * $s), [float](30.0 * $s), [float](28.5 * $s))

    $eye = [float](2.4 * $s)
    $g.FillEllipse($blue, [float](18.2 * $s - $eye), [float](26.6 * $s - $eye), [float](2 * $eye), [float](2 * $eye))
    $g.FillEllipse($blue, [float](29.8 * $s - $eye), [float](26.6 * $s - $eye), [float](2 * $eye), [float](2 * $eye))
    $nose = [System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF((24.0 * $s), (30.4 * $s))),
        (New-Object System.Drawing.PointF((26.2 * $s), (32.4 * $s))),
        (New-Object System.Drawing.PointF((21.8 * $s), (32.4 * $s)))
    )
    $g.FillPolygon($blue, $nose)

    $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
}

function Write-Ico([string]$out, [object[]]$entries) {
    $imgs = @()
    foreach ($e in $entries) {
        $sz = [int]$e[0]
        $bytes = [System.IO.File]::ReadAllBytes([string]$e[1])
        $imgs += ,@($sz, $bytes)
    }
    $fs = [System.IO.File]::Create($out)
    $bw = New-Object System.IO.BinaryWriter($fs)
    $bw.Write([UInt16]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]$imgs.Count)
    $offset = 6 + 16 * $imgs.Count
    foreach ($img in $imgs) {
        $sz = [int]$img[0]
        $data = [byte[]]$img[1]
        $b = 0
        if ($sz -lt 256) { $b = $sz }
        $bw.Write([Byte]$b)
        $bw.Write([Byte]$b)
        $bw.Write([Byte]0)
        $bw.Write([Byte]0)
        $bw.Write([UInt16]1)
        $bw.Write([UInt16]32)
        $bw.Write([UInt32]$data.Length)
        $bw.Write([UInt32]$offset)
        $offset += $data.Length
    }
    foreach ($img in $imgs) {
        $data = [byte[]]$img[1]
        $bw.Write($data)
    }
    $bw.Close()
    $fs.Close()
}

New-IconPng 32  (Join-Path $outDir '32x32.png')
New-IconPng 48  (Join-Path $outDir '48x48.png')
New-IconPng 128 (Join-Path $outDir '128x128.png')
New-IconPng 256 (Join-Path $outDir '128x128@2x.png')
New-IconPng 256 (Join-Path $outDir 'icon.png')
New-IconPng 256 (Join-Path $outDir 'icon-256.png')

Write-Ico (Join-Path $outDir 'icon.ico') @(
    @(32, (Join-Path $outDir '32x32.png')),
    @(48, (Join-Path $outDir '48x48.png')),
    @(256, (Join-Path $outDir 'icon-256.png'))
)

Remove-Item (Join-Path $outDir '48x48.png') -ErrorAction SilentlyContinue
Remove-Item (Join-Path $outDir 'icon-256.png') -ErrorAction SilentlyContinue
Write-Host 'icons generated in' $outDir
