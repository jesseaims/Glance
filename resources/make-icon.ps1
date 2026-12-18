# Genera resources/glance.ico: un quadrato scuro arrotondato con tre barre (le righe dell'overlay).
# Uso: powershell -ExecutionPolicy Bypass -File resources/make-icon.ps1 [-Accent "#RRGGBB"]
param([string]$Accent = "#5B8CFF")

Add-Type -AssemblyName System.Drawing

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

$accentColor = [System.Drawing.ColorTranslator]::FromHtml($Accent)
$bg = [System.Drawing.Color]::FromArgb(255, 17, 18, 20)
$dim = [System.Drawing.Color]::FromArgb(255, 92, 98, 108)
$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$pngs = @()

foreach ($s in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.Clear([System.Drawing.Color]::Transparent)

    $pad = [Math]::Max(0.5, $s * 0.03)
    $body = New-RoundedRect $pad $pad ($s - 2 * $pad) ($s - 2 * $pad) ($s * 0.22)
    $g.FillPath((New-Object System.Drawing.SolidBrush $bg), $body)

    # Tre barre: la seconda in colore accento, le altre attenuate.
    $barH = [Math]::Max(2.0, $s * 0.12)
    $gap = $s * 0.085
    $left = $s * 0.22
    $total = 3 * $barH + 2 * $gap
    $top = ($s - $total) / 2
    $lengths = 0.56, 0.38, 0.47
    for ($i = 0; $i -lt 3; $i++) {
        $color = if ($i -eq 1) { $accentColor } else { $dim }
        $w = $s * $lengths[$i]
        $y = $top + $i * ($barH + $gap)
        $bar = New-RoundedRect $left $y $w $barH ($barH / 2)
        $g.FillPath((New-Object System.Drawing.SolidBrush $color), $bar)
    }
    $g.Dispose()
    if ($s -eq 256) { $bmp.Save((Join-Path $PSScriptRoot "glance-256.png"), [System.Drawing.Imaging.ImageFormat]::Png) }
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $pngs += , @($s, $ms.ToArray())
    $bmp.Dispose()
}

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
