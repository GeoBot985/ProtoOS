param(
    [Parameter(Mandatory = $true)]
    [string]$OutputPath,
    [string]$QemuExe = 'C:\Program Files\qemu\qemu-system-x86_64.exe',
    [string]$FixturePath = (Join-Path $PSScriptRoot '..\..\docs\evidence\PROTOOS-POLISH-04\final\gui07-fixture\gui07-fat16.img')
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$output = [IO.Path]::GetFullPath($OutputPath)
$license = Join-Path $repo 'LICENSE'
$notices = Join-Path $repo 'kernel\THIRD_PARTY_NOTICES.md'
$fixture = (Resolve-Path $FixturePath).Path

if (-not (Test-Path -LiteralPath $license -PathType Leaf)) {
    throw 'Release blocked: root LICENSE is absent.'
}
if (-not (Test-Path -LiteralPath $notices -PathType Leaf)) {
    throw 'Release blocked: third-party notices are absent.'
}
$licenseBundle = Join-Path $repo 'docs\release\THIRD_PARTY_LICENSES'
if (-not (Test-Path -LiteralPath $licenseBundle -PathType Container)) {
    throw 'Release blocked: the third-party license-text bundle is absent.'
}
$licenseTexts = @(Get-ChildItem -LiteralPath $licenseBundle -File -Recurse |
    Where-Object { $_.Extension -eq '.txt' })
if ($licenseTexts.Count -ne 69) {
    throw "Release blocked: expected 69 indexed third-party license texts, found $($licenseTexts.Count)."
}
$index = Get-Content -LiteralPath (Join-Path $licenseBundle 'INDEX.md') -Raw
foreach ($licenseText in $licenseTexts) {
    if (-not $index.Contains($licenseText.Name)) {
        throw "Release blocked: license text is not indexed: $($licenseText.Name)"
    }
}
if (-not (Test-Path -LiteralPath $QemuExe -PathType Leaf)) {
    throw "The tested QEMU executable was not found: $QemuExe"
}
if (Test-Path -LiteralPath $output) {
    throw "Output already exists; choose a new archive path: $output"
}
if ([IO.Path]::GetExtension($output) -ne '.zip') {
    throw 'OutputPath must end in .zip.'
}
$checksumPath = "$output.sha256"
if (Test-Path -LiteralPath $checksumPath) {
    throw "Checksum sidecar already exists: $checksumPath"
}
$outputParent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $outputParent -PathType Container)) {
    New-Item -ItemType Directory -Path $outputParent | Out-Null
}

$manifest = Join-Path (Split-Path $fixture -Parent) 'manifest.json'
if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    throw 'The selected demo fixture has no adjacent manifest.'
}
$fixtureManifest = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
$fixtureHash = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
if ($fixtureHash -ne $fixtureManifest.image_sha256) {
    throw 'The fixture hash does not match its manifest.'
}

$sourceSha = (& git -C $repo rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceSha -notmatch '^[0-9a-f]{40}$') {
    throw 'Unable to determine the source revision.'
}
$workingTree = (& git -C $repo status --porcelain | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw 'Unable to determine whether the checkout is clean.'
}
if ($workingTree) {
    throw 'Build and package from a clean checkout.'
}

$cache = Join-Path $env:LOCALAPPDATA 'ProtoOS\release-v0.1.0'
New-Item -ItemType Directory -Force -Path $cache | Out-Null
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:PROTOOS_M01_SOURCE_SHA = $sourceSha
$env:S01_RAMDISK_PATH = $fixture
$env:M01_CACHE_DIR = $cache
$env:CARGO_TARGET_DIR = Join-Path $cache 'cargo-target'
Push-Location $repo
try {
    & python tools/kernel/build.py --mode gui
    if ($LASTEXITCODE -ne 0) { throw "GUI build failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }

$buildResult = Get-Content -LiteralPath (Join-Path $cache 'artifacts\build-result.json') -Raw | ConvertFrom-Json
if ($buildResult.source_sha -ne $sourceSha -or $buildResult.mode -ne 'gui' -or
    $buildResult.ramdisk_sha256 -ne $fixtureHash -or
    ($buildResult.effective_build_features -join ',') -ne 'kernel/gui') {
    throw 'Build result does not identify the requested release source, GUI profile and demo fixture.'
}

$staging = Join-Path $env:TEMP ("ProtoOS-v0.1.0-package-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $staging | Out-Null
try {
    Copy-Item -LiteralPath (Join-Path $cache 'artifacts\m01-bios.img') -Destination (Join-Path $staging 'ProtoOS.img')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Launch-ProtoOS.cmd') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Launch-ProtoOS.ps1') -Destination $staging
    Copy-Item -LiteralPath $license -Destination $staging
    Copy-Item -LiteralPath $notices -Destination (Join-Path $staging 'THIRD_PARTY_NOTICES.md')
    Copy-Item -LiteralPath (Join-Path $repo 'docs\release\RELEASE-NOTES-v0.1.0.md') -Destination (Join-Path $staging 'README.txt')
    Copy-Item -LiteralPath $licenseBundle -Destination (Join-Path $staging 'THIRD_PARTY_LICENSES') -Recurse
    $releaseImageHash = (Get-FileHash -LiteralPath (Join-Path $staging 'ProtoOS.img') -Algorithm SHA256).Hash.ToLowerInvariant()
    @("$releaseImageHash  ProtoOS.img") | Set-Content -LiteralPath (Join-Path $staging 'SHA256SUMS.txt') -Encoding ascii
    Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $output -CompressionLevel Optimal
    $archiveHash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
    @("$archiveHash  $(Split-Path -Leaf $output)") | Set-Content -LiteralPath $checksumPath -Encoding ascii
} finally {
    Remove-Item -LiteralPath $staging -Recurse -Force
}

Write-Host "Source revision: $sourceSha"
Write-Host "Fixture SHA-256: $fixtureHash"
Write-Host "Package archive: $output"
Write-Host "Package SHA-256: $archiveHash"
Write-Host "Checksum sidecar: $checksumPath"
