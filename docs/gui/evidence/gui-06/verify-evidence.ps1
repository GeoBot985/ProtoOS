param([switch]$Generate)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$manifest = Join-Path $root 'SHA256SUMS.txt'
$files = @(Get-ChildItem $root -Recurse -File | Where-Object { $_.FullName -ne $manifest } | Sort-Object FullName)
if ($Generate) {
    $rows = foreach ($file in $files) {
        $relative = [System.IO.Path]::GetRelativePath($root, $file.FullName).Replace('\', '/')
        $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $relative"
    }
    $rows | Set-Content -LiteralPath $manifest -Encoding utf8
}
if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) { throw 'SHA256SUMS.txt is missing.' }
$entries = @{}
$rootPrefix = [System.IO.Path]::GetFullPath($root).TrimEnd('\') + '\'
foreach ($line in Get-Content -LiteralPath $manifest) {
    if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw "Malformed manifest entry: $line" }
    $expected = $Matches[1]
    $relative = $Matches[2]
    if ($relative.StartsWith('/') -or $relative.Contains('\') -or $relative -match '(^|/)\.\.(?:/|$)') {
        throw "Manifest path is not a safe relative path: $relative"
    }
    if ($entries.ContainsKey($relative)) { throw "Duplicate manifest entry: $relative" }
    $path = Join-Path $root ($relative.Replace('/', '\'))
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Manifest path missing: $relative" }
    $full = [System.IO.Path]::GetFullPath($path)
    if (-not $full.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Manifest path escapes evidence root: $relative"
    }
    $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) { throw "Checksum mismatch: $relative" }
    $entries[$relative] = $true
}
if ($entries.Count -ne $files.Count) { throw "Manifest has $($entries.Count) files, evidence tree has $($files.Count)." }
Write-Output "PASS: $($entries.Count) evidence files match SHA256SUMS.txt"
