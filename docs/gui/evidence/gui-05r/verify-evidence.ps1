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
foreach ($line in Get-Content -LiteralPath $manifest) {
    if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw "Malformed manifest entry: $line" }
    $expected = $Matches[1]
    $relative = $Matches[2]
    if ($entries.ContainsKey($relative)) { throw "Duplicate manifest entry: $relative" }
    $path = Join-Path $root ($relative.Replace('/', '\'))
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Manifest path missing: $relative" }
    $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) { throw "Checksum mismatch: $relative" }
    $entries[$relative] = $true
}
if ($entries.Count -ne $files.Count) { throw "Manifest has $($entries.Count) files, evidence tree has $($files.Count)." }
Write-Output "PASS: $($entries.Count) evidence files match SHA256SUMS.txt"
