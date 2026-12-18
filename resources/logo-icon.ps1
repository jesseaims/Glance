# Genera l'icona di Glance da logo.jpg: tutta l'immagine in un quadrato con angoli arrotondati,
# uguale a ogni misura (tray, barra delle applicazioni, finestra).
# Uso: powershell -ExecutionPolicy Bypass -File resources/logo-icon.ps1
Add-Type -AssemblyName System.Drawing

$root = Split-Path $PSScriptRoot -Parent
$src = [System.Drawing.Image]::FromFile((Join-Path $root "logo.jpg"))

function New-RoundedRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function New-Icon([int]$s, [System.Drawing.Rectangle]$crop) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    $path = New-RoundedRect 0 0 $s $s ($s * 0.22)
    $g.SetClip($path)
    $g.DrawImage($src, (New-Object System.Drawing.Rectangle 0, 0, $s, $s), $crop, [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose()
    return $bmp
}

# Il quadrato più grande che sta nell'immagine, centrato: si vede tutto il logo.
$side = [Math]::Min($src.Width, $src.Height)
$full = New-Object System.Drawing.Rectangle ([int](($src.Width - $side) / 2)), ([int](($src.Height - $side) / 2)), $side, $side

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$pngs = @()
foreach ($s in $sizes) {
    $bmp = New-Icon $s $full
    if ($s -eq 256) { $bmp.Save((Join-Path $PSScriptRoot "glance-256.png"), [System.Drawing.Imaging.ImageFormat]::Png) }
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $pngs += , @($s, $ms.ToArray())
    $bmp.Dispose()
}
# Logo grande per la finestra impostazioni.
$big = New-Icon 512 $full
$big.Save((Join-Path $PSScriptRoot "logo-512.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$big.Dispose()
$src.Dispose()

# Impacchetta i PNG in un file .ico (voci PNG, supportate da Windows Vista in poi).
$out = Join-Path $PSScriptRoot "glance.ico"
$fs = [System.IO.File]::Create($out)
$bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$pngs.Count)
$offset = 6 + 16 * $pngs.Count
foreach ($p in $pngs) {
    $s = $p[0]; $data = $p[1]
    $dimByte = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([Byte]$dimByte); $bw.Write([Byte]$dimByte); $bw.Write([Byte]0); $bw.Write([Byte]0)
    $bw.Write([UInt16]1); $bw.Write([UInt16]32)
    $bw.Write([UInt32]$data.Length); $bw.Write([UInt32]$offset)
    $offset += $data.Length
}
foreach ($p in $pngs) { $bw.Write([byte[]]$p[1]) }
$bw.Close()
Write-Output "Scritto $out"
