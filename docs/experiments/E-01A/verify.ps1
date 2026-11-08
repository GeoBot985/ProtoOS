[CmdletBinding()]
param([switch]$RunWine)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$envScript = Join-Path $repo 'tools\verify-development-environment.ps1'
# Reuse the project's VsDevCmd.bat environment capture and installed tool paths.
. $envScript
$src = Join-Path $PSScriptRoot 'minimal_win64.c'
$out = Join-Path $env:TEMP 'ProtoOS-E01A-test'
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out 'e01a.exe'
$obj = Join-Path $out 'e01a.obj'
$cl = Get-Command cl.exe -ErrorAction Stop
$dumpbin = Get-Command dumpbin.exe -ErrorAction Stop
& $cl.Source /nologo /O1 /GS- /Zl "/Fo$obj" $src /link /NODEFAULTLIB /ENTRY:main /SUBSYSTEM:CONSOLE "/OUT:$exe" kernel32.lib
if ($LASTEXITCODE) { throw "Build failed: $LASTEXITCODE" }
$imports = & $dumpbin.Source /imports $exe
if ($LASTEXITCODE) { throw 'Import inspection failed.' }
$imports
if ($RunWine) {
  $wine = Get-Command wine.exe -ErrorAction SilentlyContinue
  if (-not $wine) { throw 'NOT AVAILABLE: Wine runtime missing. WSL is not enabled by this script.' }
  & $wine.Source $exe
} else { & $exe }
if ($LASTEXITCODE) { throw "Execution failed: $LASTEXITCODE" }
Write-Output "Executable: $exe"
Write-Output 'Build, import inspection, and selected execution: PASS.'
