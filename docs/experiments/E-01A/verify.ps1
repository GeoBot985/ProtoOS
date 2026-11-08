[CmdletBinding()]
param([switch]$RunWine)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
. (Join-Path $repo 'tools\import-vs-environment.ps1')
$csv = Join-Path $repo 'docs/experiments/E-01A-WINE-DEPENDENCIES.csv'
$python = Get-Command python.exe -ErrorAction Stop
& $python.Source -c "import csv,sys; rows=list(csv.reader(open(sys.argv[1],newline='',encoding='utf-8-sig'))); assert rows and len(rows[0])==10 and all(len(r)==10 for r in rows), [(i+1,len(r)) for i,r in enumerate(rows) if len(r)!=10]; print('CSV schema PASS:',len(rows)-1,'rows, 10 columns')" $csv
if ($LASTEXITCODE) { throw 'CSV schema validation failed.' }
$src = Join-Path $PSScriptRoot 'minimal_win64.c'
$out = Join-Path $env:TEMP 'ProtoOS-E01A-test'
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out 'e01a.exe'; $obj = Join-Path $out 'e01a.obj'
$cl = Get-Command cl.exe -ErrorAction Stop; $dumpbin = Get-Command dumpbin.exe -ErrorAction Stop
& $cl.Source /nologo /O1 /GS- /Zl "/Fo$obj" $src /link /NODEFAULTLIB /ENTRY:main /SUBSYSTEM:CONSOLE "/OUT:$exe" kernel32.lib
if ($LASTEXITCODE) { throw "Build failed: $LASTEXITCODE" }
$imports = & $dumpbin.Source /imports $exe
if ($LASTEXITCODE) { throw 'dumpbin failed.' }
$txt = $imports -join "`n"; $expected = 'GetStdHandle','WriteFile','VirtualAlloc','VirtualFree','QueryPerformanceCounter','QueryPerformanceFrequency','ExitProcess'
$dlls = @([regex]::Matches($txt,'(?im)^\s*([A-Z0-9_.-]+\.dll)\s*$') | ForEach-Object {$_.Groups[1].Value})
if ($dlls.Count -ne 1 -or $dlls[0] -ne 'KERNEL32.dll') { throw "Unexpected imported DLLs: $($dlls -join ',')" }
$actualImports = @([regex]::Matches($txt,'(?m)^\s+\d+\s+([A-Za-z_][A-Za-z0-9_]*)\s*$') | ForEach-Object {$_.Groups[1].Value} | Sort-Object -Unique)
$expectedSorted = @($expected | Sort-Object -Unique)
if (Compare-Object $expectedSorted $actualImports) { throw "Import function set mismatch. Expected: $($expectedSorted -join ','); actual: $($actualImports -join ',')" }
if ($RunWine) { $wine=Get-Command wine.exe -ErrorAction SilentlyContinue; if(!$wine){throw 'Wine runtime unavailable.'}; $run=& $wine.Source $exe 2>&1 } else { $run=& $exe 2>&1 }
$code=$LASTEXITCODE; $actual=($run|Out-String).Trim(); $want='E-01A: stdout, allocation, timing, exit'
if ($code -ne 0) { throw "Execution exit code $code" }; if ($actual -ne $want) { throw "Unexpected stdout: [$actual]" }
$log=Join-Path $out 'verification.txt'
@("CSV schema: PASS","Imported DLLs: $($dlls -join ',')","Imported functions: $($expected -join ',')","Stdout: $actual","Exit code: $code","Assertions: PASS") | Set-Content -Encoding utf8 $log
Get-Content $log
