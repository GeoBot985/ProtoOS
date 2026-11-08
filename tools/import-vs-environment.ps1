[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'vswhere.exe was not found.' }
$vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or -not $vsRoot) { throw 'Visual Studio C++ x64 build tools were not found.' }
$vsDevCmd = Join-Path $vsRoot 'Common7\Tools\VsDevCmd.bat'
$capture = Join-Path $env:TEMP ("ProtoOS-VsEnvironment-" + [guid]::NewGuid().ToString('N') + '.cmd')
[IO.File]::WriteAllText($capture, '@echo off' + "`r`n" + 'call "' + $vsDevCmd + '" -arch=x64 -host_arch=x64 >nul' + "`r`n" + 'set' + "`r`n")
$lines = & $env:ComSpec /d /c $capture
$code = $LASTEXITCODE
Remove-Item -LiteralPath $capture -Force
if ($code -ne 0) { throw 'VsDevCmd.bat failed.' }
foreach ($line in $lines) { if ($line -match '^([^=]+)=(.*)$') { Set-Item "Env:$($matches[1])" $matches[2] } }
$llvm = Join-Path $env:LOCALAPPDATA 'Programs\LLVM\bin'
if (Test-Path $llvm) { $env:Path = "$llvm;$env:Path" }
