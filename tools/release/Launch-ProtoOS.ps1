$ErrorActionPreference = 'Stop'

$image = Join-Path $PSScriptRoot 'ProtoOS.img'
if (-not (Test-Path -LiteralPath $image -PathType Leaf)) {
    Write-Error "ProtoOS image is missing: $image"
    exit 2
}

$qemuCandidates = @()
$qemuHome = [Environment]::GetEnvironmentVariable('QEMU_HOME')
if ($qemuHome) {
    $qemuCandidates += Join-Path $qemuHome 'qemu-system-x86_64.exe'
    $qemuCandidates += Join-Path $qemuHome 'bin\qemu-system-x86_64.exe'
}
$onPath = Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue
if ($onPath) { $qemuCandidates += $onPath.Source }
if ($env:ProgramFiles) {
    $qemuCandidates += Join-Path $env:ProgramFiles 'qemu\qemu-system-x86_64.exe'
}
$qemu = $qemuCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if (-not $qemu) {
    Write-Error 'Compatible QEMU was not found. Install QEMU for Windows with GTK display support, add qemu-system-x86_64.exe to PATH, or set QEMU_HOME.'
    exit 3
}

$qemuArgs = @(
    '-machine', 'pc-i440fx-8.2',
    '-accel', 'tcg,thread=single',
    '-cpu', 'qemu64',
    '-smp', '1,maxcpus=1',
    '-m', '256M',
    '-display', 'gtk',
    '-monitor', 'none',
    '-serial', 'stdio',
    '-nic', 'none',
    '-no-reboot',
    '-snapshot',
    '-drive', "format=raw,file=$image,if=ide"
)

Write-Host "Starting ProtoOS from $image"
Write-Host 'Close the QEMU window to stop the preview.'
& $qemu @qemuArgs
exit $LASTEXITCODE
