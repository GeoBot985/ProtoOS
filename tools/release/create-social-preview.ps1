param(
    [string]$OutputPath = (Join-Path $PSScriptRoot '..\..\docs\assets\protoos-social-preview.png'),
    [string]$ScreenshotPath = (Join-Path $PSScriptRoot '..\..\docs\screenshots\multiple-native-windows.png')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$output = [IO.Path]::GetFullPath($OutputPath)
$screenshot = [IO.Path]::GetFullPath($ScreenshotPath)
if (-not (Test-Path -LiteralPath $screenshot -PathType Leaf)) {
    throw "Genuine QEMU screenshot not found: $screenshot"
}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $output) | Out-Null

$bitmap = [Drawing.Bitmap]::new(1280, 640)
$graphics = [Drawing.Graphics]::FromImage($bitmap)
$graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$graphics.Clear([Drawing.Color]::FromArgb(18, 48, 74))
$white = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(244, 249, 253))
$blue = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(169, 199, 222))
$amber = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(242, 162, 58))
$titleFont = [Drawing.Font]::new('Segoe UI', 46, [Drawing.FontStyle]::Bold)
$taglineFont = [Drawing.Font]::new('Segoe UI', 20, [Drawing.FontStyle]::Regular)
$microFont = [Drawing.Font]::new('Segoe UI', 13, [Drawing.FontStyle]::Bold)
$image = [Drawing.Image]::FromFile($screenshot)
$path = [Drawing.Drawing2D.GraphicsPath]::new()
$path.AddArc(614, 108, 28, 28, 180, 90)
$path.AddArc(1214, 108, 28, 28, 270, 90)
$path.AddArc(1214, 445, 28, 28, 0, 90)
$path.AddArc(614, 445, 28, 28, 90, 90)
$path.CloseFigure()
$clip = [Drawing.Region]::new($path)

try {
    $graphics.FillRectangle($amber, 58, 86, 7, 136)
    $graphics.DrawString('ProtoOS', $titleFont, $white, 86, 88)
    $graphics.DrawString('A real operating system,', $taglineFont, $blue, 87, 174)
    $graphics.DrawString('small enough to understand.', $taglineFont, $blue, 87, 206)
    $graphics.DrawString('RUST-FIRST  ·  QEMU EDUCATIONAL PREVIEW', $microFont, $amber, 89, 276)
    $graphics.DrawString('Kernel  /  Desktop  /  DOS research', $taglineFont, $white, 87, 324)
    $graphics.Clip = $clip
    $graphics.DrawImage($image, 610, 104, 630, 354)
    $graphics.ResetClip()
    $graphics.DrawRectangle([Drawing.Pen]::new([Drawing.Color]::FromArgb(91, 138, 173), 2), 610, 104, 630, 354)
    $graphics.DrawString('PROTOOS v0.1.0  ·  1280 × 720 QEMU CAPTURE', $microFont, $blue, 654, 490)
    $bitmap.Save($output, [Drawing.Imaging.ImageFormat]::Png)
} finally {
    $clip.Dispose(); $path.Dispose(); $image.Dispose(); $bitmap.Dispose(); $graphics.Dispose()
    $white.Dispose(); $blue.Dispose(); $amber.Dispose()
    $titleFont.Dispose(); $taglineFont.Dispose(); $microFont.Dispose()
}
Write-Host "Wrote $output"
