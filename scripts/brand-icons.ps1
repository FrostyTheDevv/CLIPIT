$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot
$assets = Join-Path $root 'crates\app\assets'
$sourcePath = Join-Path $assets 'brand\veiled-clipit-icon.png'
$source = [System.Drawing.Bitmap]::FromFile($sourcePath)
$rendered = @{}
function Save-IconPng([int]$Size, [string]$Path) {
    $bitmap = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.Clear([System.Drawing.Color]::Transparent)
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $margin = [Math]::Max(0, [Math]::Round($Size * 0.025))
    $graphics.DrawImage($source, $margin, $margin, $Size - 2 * $margin, $Size - 2 * $margin)
    $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $rendered[$Size] = $Path
}
try {
    foreach ($size in @(16, 22, 24, 32, 48, 64, 96, 128, 192, 256)) {
        $path = Join-Path $assets "glyph-icon\$size.png"
        $null = Save-IconPng $size $path
    }
    foreach ($size in @(16, 20, 24, 28, 32, 40, 48, 64)) {
        $dir = Join-Path $assets 'tray'
        $glyph = Join-Path $dir "glyph-$size.png"
        $null = Save-IconPng $size $glyph
        foreach ($state in @(
            [pscustomobject]@{ Name = 'clipping'; Color = '#3DD68C' },
            [pscustomobject]@{ Name = 'recording'; Color = '#FF5050' },
            [pscustomobject]@{ Name = 'streaming'; Color = '#A970FF' }
        )) {
            $bitmap = [System.Drawing.Bitmap]::FromFile($glyph)
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $diameter = [Math]::Max(4, [Math]::Round($size * 0.27))
            $x = $size - $diameter - [Math]::Max(1, [Math]::Round($size * 0.04))
            $y = [Math]::Max(1, [Math]::Round($size * 0.04))
            $brush = New-Object System.Drawing.SolidBrush([System.Drawing.ColorTranslator]::FromHtml($state.Color))
            $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 7, 16, 31), [Math]::Max(1, $size / 16))
            $graphics.FillEllipse($brush, $x, $y, $diameter, $diameter)
            $graphics.DrawEllipse($pen, $x, $y, $diameter, $diameter)
            $bitmap.Save((Join-Path $dir "$($state.Name)-$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
            $pen.Dispose(); $brush.Dispose(); $graphics.Dispose(); $bitmap.Dispose()
        }
    }
    $icon1024 = Join-Path $assets 'icon-1024.png'
    $null = Save-IconPng 1024 $icon1024
    $null = Save-IconPng 512 (Join-Path $assets 'brand\512.png')
    $null = Save-IconPng 256 (Join-Path $assets 'glyph.png')
    $null = Save-IconPng 36 (Join-Path $assets 'tray-mac.png')
    $sizes = @(16, 32, 48, 64, 128, 256)
    $frames = New-Object 'System.Collections.Generic.List[byte[]]'
    foreach ($size in $sizes) {
        $bitmap = [System.Drawing.Bitmap]::FromFile($rendered[$size])
        $memory = New-Object System.IO.MemoryStream
        $writer = New-Object System.IO.BinaryWriter($memory)
        $writer.Write([UInt32]40); $writer.Write([int]$size); $writer.Write([int]($size * 2))
        $writer.Write([UInt16]1); $writer.Write([UInt16]32); $writer.Write([UInt32]0)
        $writer.Write([UInt32]($size * $size * 4)); $writer.Write([int]0); $writer.Write([int]0)
        $writer.Write([UInt32]0); $writer.Write([UInt32]0)
        for ($y = $size - 1; $y -ge 0; $y--) {
            for ($x = 0; $x -lt $size; $x++) {
                $pixel = $bitmap.GetPixel($x, $y)
                $writer.Write($pixel.B); $writer.Write($pixel.G); $writer.Write($pixel.R); $writer.Write($pixel.A)
            }
        }
        $maskRow = [int]([Math]::Ceiling($size / 32.0) * 4)
        $writer.Write((New-Object byte[] ($maskRow * $size)))
        $writer.Flush()
        $bytes = $memory.ToArray()
        $writer.Dispose(); $memory.Dispose(); $bitmap.Dispose()
        $frames.Add($bytes)
    }
    $icoPath = Join-Path $assets 'icon.ico'
    $stream = [System.IO.File]::Create($icoPath)
    $writer = New-Object System.IO.BinaryWriter($stream)
    $writer.Write([UInt16]0); $writer.Write([UInt16]1); $writer.Write([UInt16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $dim = if ($sizes[$i] -eq 256) { [byte]0 } else { [byte]$sizes[$i] }
        $writer.Write($dim); $writer.Write($dim); $writer.Write([byte]0); $writer.Write([byte]0)
        $writer.Write([UInt16]1); $writer.Write([UInt16]32); $writer.Write([UInt32]$frames[$i].Length); $writer.Write([UInt32]$offset)
        $offset += $frames[$i].Length
    }
    foreach ($frame in $frames) { $writer.Write($frame) }
    $writer.Dispose(); $stream.Dispose()
    $chunks = @(@('icp4',16), @('icp5',32), @('icp6',64), @('ic07',128), @('ic08',256), @('ic09',512), @('ic10',1024))
    $icnsPath = Join-Path $assets 'clipit.icns'
    $stream = [System.IO.File]::Create($icnsPath)
    $writer = New-Object System.IO.BinaryWriter($stream)
    $writer.Write([System.Text.Encoding]::ASCII.GetBytes('icns'))
    $total = 8
    foreach ($chunk in $chunks) { $total += 8 + ([System.IO.File]::ReadAllBytes($rendered[[int]$chunk[1]]).Length) }
    $writer.Write([System.Net.IPAddress]::HostToNetworkOrder([int]$total))
    foreach ($chunk in $chunks) {
        $bytes = [System.IO.File]::ReadAllBytes($rendered[[int]$chunk[1]])
        $writer.Write([System.Text.Encoding]::ASCII.GetBytes([string]$chunk[0]))
        $writer.Write([System.Net.IPAddress]::HostToNetworkOrder([int](8 + $bytes.Length)))
        $writer.Write($bytes)
    }
    $writer.Dispose(); $stream.Dispose()
} finally {
    $source.Dispose()
}
