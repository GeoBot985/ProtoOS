param([switch]$RunWine)
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'minimal_win64.c'
$out = Join-Path $env:TEMP 'ProtoOS-E01A-test'
New-Item -ItemType Directory -Force $out | Out-Null
$cl = Get-Command cl.exe -ErrorAction SilentlyContinue
$dumpbin = Get-Command dumpbin.exe -ErrorAction SilentlyContinue
if (-not $cl -or -not $dumpbin) { throw 'NOT AVAILABLE: cl.exe, MSVC linker, Windows SDK and dumpbin.exe are required.' }
$exe = Join-Path $out 'e01a.exe'
$obj = Join-Path $out 'e01a.obj'
& $cl.Source /nologo /O1 /GS- /Zl "/Fo$obj" $src /link /NODEFAULTLIB /ENTRY:main /SUBSYSTEM:CONSOLE "/OUT:$exe" kernel32.lib
if ($LASTEXITCODE) { throw "Build failed: $LASTEXITCODE" }
& $dumpbin.Source /imports $exe
if ($LASTEXITCODE) { throw 'Import inspection failed.' }
if ($RunWine) {
  $wine = Get-Command wine.exe -ErrorAction SilentlyContinue
  if (-not $wine) { throw 'NOT AVAILABLE: Wine executable not present on PATH.' }
  & $wine.Source $exe
} else { & $exe }
if ($LASTEXITCODE) { throw "Execution failed: $LASTEXITCODE" }
