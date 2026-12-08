#!/usr/bin/env pwsh
param(
    [string]$RamdiskPath = (Join-Path $PSScriptRoot '..\..\docs\audit\remediation\rem-02-evidence\gui22-accepted\fat-volume.img'),
    [string]$CachePath = (Join-Path $env:LOCALAPPDATA 'ProtoOS\desktop'),
    [ValidateRange(1024, 65535)]
    [int]$QmpPort = 59666
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$ramdisk = (Resolve-Path $RamdiskPath).Path
$manifestPath = Join-Path (Split-Path $ramdisk -Parent) 'fat-volume-manifest.json'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "FAT image manifest not found: $manifestPath"
}

$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$actualRamdiskHash = (Get-FileHash -LiteralPath $ramdisk -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualRamdiskHash -ne $manifest.image_sha256) {
    throw "FAT image SHA-256 does not match its manifest: $ramdisk"
}

$sourceSha = (& git -C $repo rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceSha -notmatch '^[0-9a-f]{40}$') {
    throw 'Unable to determine the current Git commit SHA.'
}

$CachePath = [System.IO.Path]::GetFullPath($CachePath)
$artifacts = Join-Path $CachePath 'artifacts'
$target = Join-Path $CachePath 'cargo-target'
$logs = Join-Path $CachePath 'logs'
New-Item -ItemType Directory -Force -Path $CachePath, $artifacts, $target, $logs | Out-Null

$env:PROTOOS_M01_SOURCE_SHA = $sourceSha
$env:M01_CACHE_DIR = $CachePath
$env:CARGO_TARGET_DIR = $target
$env:S01_RAMDISK_PATH = $ramdisk

Push-Location $repo
try {
    & python kernel/scripts/build.py --mode gui
    if ($LASTEXITCODE -ne 0) { throw "ProtoOS desktop build failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

$buildResultPath = Join-Path $artifacts 'build-result.json'
$buildResult = Get-Content -LiteralPath $buildResultPath -Raw | ConvertFrom-Json
if ($buildResult.source_sha -ne $sourceSha -or $buildResult.mode -ne 'gui' -or
    $buildResult.ramdisk_sha256 -ne $actualRamdiskHash -or
    ($buildResult.effective_build_features -join ',') -ne 'kernel/gui') {
    throw 'Build metadata does not match the requested source, GUI profile or FAT image.'
}

$qemu = Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue
if (-not $qemu) {
    $fallback = Join-Path $env:ProgramFiles 'qemu\qemu-system-x86_64.exe'
    if (Test-Path -LiteralPath $fallback -PathType Leaf) {
        $qemuPath = $fallback
    } else {
        throw 'QEMU was not found on PATH or under Program Files\qemu.'
    }
} else {
    $qemuPath = $qemu.Source
}

$timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$serialLog = Join-Path $logs "desktop-$timestamp.serial.log"
$qemuArgs = @(
    '-machine', 'pc-i440fx-8.2',
    '-accel', 'tcg,thread=single',
    '-cpu', 'qemu64',
    '-smp', '1,maxcpus=1',
    '-m', '256M',
    '-display', 'gtk',
    '-monitor', 'none',
    '-qmp', "tcp:127.0.0.1:$QmpPort,server=on,wait=off",
    '-serial', "file:$serialLog",
    '-nic', 'none',
    '-no-reboot',
    '-snapshot',
    '-drive', "format=raw,file=$(Join-Path $artifacts 'm01-bios.img'),if=ide"
)

Write-Host "ProtoOS source: $sourceSha"
Write-Host "FAT image SHA-256: $actualRamdiskHash"
Write-Host "Serial log: $serialLog"
Write-Host 'Starting the GUI build in QEMU. Close the QEMU window to stop the desktop.'
& $qemuPath @qemuArgs
if ($LASTEXITCODE -ne 0) { throw "QEMU exited with code $LASTEXITCODE" }
