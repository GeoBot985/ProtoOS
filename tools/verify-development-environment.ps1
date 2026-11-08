[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$toolBins = @(
    (Join-Path $env:USERPROFILE '.cargo\bin'),
    (Join-Path $env:LOCALAPPDATA 'Programs\LLVM\bin'),
    (Join-Path $env:LOCALAPPDATA 'Programs\Ninja'),
    (Join-Path $env:LOCALAPPDATA 'Programs\GitHub CLI\bin'),
    'C:\Program Files\qemu'
)
$env:Path = (($toolBins | Where-Object { Test-Path -LiteralPath $_ }) + $env:Path) -join ';'
$vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'vswhere.exe was not found.' }
$vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or -not $vsRoot) { throw 'Visual Studio C++ x64 build tools were not found.' }
$vsDevCmd = Join-Path $vsRoot 'Common7\Tools\VsDevCmd.bat'
$envBatch = Join-Path $env:TEMP ("ProtoOS-VsEnvironment-" + [guid]::NewGuid().ToString('N') + '.cmd')
$envBatchBody = '@echo off' + [Environment]::NewLine + 'call "' + $vsDevCmd + '" -arch=x64 -host_arch=x64 >nul' + [Environment]::NewLine + 'set' + [Environment]::NewLine
[IO.File]::WriteAllText($envBatch, $envBatchBody)
$vsEnvironment = & $env:ComSpec /d /c $envBatch
$envExitCode = $LASTEXITCODE
$resolvedEnvBatch = [IO.Path]::GetFullPath($envBatch)
$resolvedTemp = [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
if ($resolvedEnvBatch.StartsWith($resolvedTemp, [StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolvedEnvBatch).StartsWith('ProtoOS-VsEnvironment-', [StringComparison]::Ordinal)) { Remove-Item -LiteralPath $resolvedEnvBatch -Force }
else { throw 'Refusing to remove unexpected VS environment capture path.' }
if ($envExitCode -ne 0) { throw 'VsDevCmd.bat failed.' }
foreach ($line in $vsEnvironment) {
    if ($line -match '^([^=]+)=(.*)$') {
        $envName = $matches[1]
        $envValue = $matches[2]
        Set-Item -Path "Env:$envName" -Value $envValue
    }
}
$env:Path = (($toolBins | Where-Object { Test-Path -LiteralPath $_ }) + $env:Path) -join ';'
$requiredCommands = 'rustup','rustc','cargo','cl','link','clang','lld-link','lldb','cmake','ninja','qemu-system-x86_64','qemu-system-aarch64','git','gh','python'
$resolved = @{}
foreach ($name in $requiredCommands) {
    $command = Get-Command $name -ErrorAction SilentlyContinue
    if (-not $command) { throw "Required command not found: $name" }
    $resolved[$name] = $command.Source
}
Write-Output "Host: $([Runtime.InteropServices.RuntimeInformation]::OSDescription) / $([Runtime.InteropServices.RuntimeInformation]::OSArchitecture)"
Write-Output "Rust: $(& $resolved['rustc'] -V)"
Write-Output "Cargo: $(& $resolved['cargo'] -V)"
Write-Output "MSVC compiler: $($resolved['cl'])"
Write-Output "MSVC linker: $($resolved['link'])"
Write-Output "Clang: $(& $resolved['clang'] --version | Select-Object -First 1)"
Write-Output "LLD: $(& $resolved['lld-link'] --version)"
Write-Output "LLDB: $(& $resolved['lldb'] --version | Select-Object -First 1)"
Write-Output "CMake: $(& $resolved['cmake'] --version | Select-Object -First 1)"
Write-Output "Ninja: $(& $resolved['ninja'] --version)"
Write-Output "QEMU x86-64: $(& $resolved['qemu-system-x86_64'] -version | Select-Object -First 1)"
Write-Output "QEMU ARM64: $(& $resolved['qemu-system-aarch64'] -version | Select-Object -First 1)"
Write-Output "Python: $(& $resolved['python'] --version 2>&1)"
Write-Output "Git: $(& $resolved['git'] --version)"
$authOutput = & $resolved['gh'] auth status --hostname github.com 2>&1
if ($LASTEXITCODE -ne 0) { throw 'GitHub CLI is not authenticated.' }
$loginLine = $authOutput | Where-Object { $_ -match 'Logged in to github.com account' } | Select-Object -First 1
if (-not $loginLine) { throw 'Authenticated GitHub account name was not reported.' }
Write-Output "GitHub CLI: $loginLine"
$remoteRef = & $resolved['git'] -C $repoRoot ls-remote origin refs/heads/main
if ($LASTEXITCODE -ne 0 -or -not $remoteRef) { throw 'GitHub remote main branch could not be read.' }
Write-Output 'GitHub remote: origin/main is reachable.'
$testRoot = Join-Path $env:TEMP ("ProtoOS-Environment-Check-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
try {
    $rustDir = Join-Path $testRoot 'rust-host'
    New-Item -ItemType Directory -Path (Join-Path $rustDir 'src') -Force | Out-Null
    $cargoToml = @('[package]','name = "protoos_host_check"','version = "0.1.0"','edition = "2021"','','[dependencies]') -join [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $rustDir 'Cargo.toml'), $cargoToml)
    $rustSource = @('#[test]','fn native_host_runtime_works() {','    assert_eq!(std::env::consts::ARCH, "x86_64");','}','fn main() {','    println!("ProtoOS native Rust host check passed");','}') -join [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $rustDir 'src\main.rs'), $rustSource)
    Push-Location $rustDir
    try {
        & $resolved['cargo'] test --offline
        if ($LASTEXITCODE -ne 0) { throw 'Native Rust host test failed.' }
        & $resolved['cargo'] run --offline
        if ($LASTEXITCODE -ne 0) { throw 'Native Rust host executable failed.' }
    }
    finally { Pop-Location }
    Write-Output 'Rust MSVC host test and executable: PASS.'
    $cSource = Join-Path $testRoot 'clang-link-check.c'
    $object = Join-Path $testRoot 'clang-link-check.obj'
    $nativeExe = Join-Path $testRoot 'clang-link-check.exe'
    [IO.File]::WriteAllText($cSource, 'int main(void) { return 0; }' + [Environment]::NewLine)
    & $resolved['clang'] --target=x86_64-pc-windows-msvc -c $cSource -o $object
    if ($LASTEXITCODE -ne 0) { throw 'Clang compile check failed.' }
    & $resolved['lld-link'] /entry:main /subsystem:console /nodefaultlib "/out:$nativeExe" $object
    if ($LASTEXITCODE -ne 0) { throw 'LLD link check failed.' }
    & $nativeExe
    if ($LASTEXITCODE -ne 0) { throw 'Clang/LLD executable check failed.' }
    Write-Output 'Clang compile, LLD link, native executable: PASS.'
    $msvcObject = Join-Path $testRoot 'msvc-check.obj'
    $msvcExe = Join-Path $testRoot 'msvc-check.exe'
    & $resolved['cl'] /nologo "/Fo:$msvcObject" "/Fe:$msvcExe" $cSource
    if ($LASTEXITCODE -ne 0) { throw 'MSVC compile/link check failed.' }
    & $msvcExe
    if ($LASTEXITCODE -ne 0) { throw 'MSVC native executable check failed.' }
    Write-Output 'MSVC compile, link.exe link, native executable: PASS.'
    $cmakeDir = Join-Path $testRoot 'cmake-ninja'
    New-Item -ItemType Directory -Path $cmakeDir | Out-Null
    $cmakeLists = @('cmake_minimum_required(VERSION 3.20)','project(protoos_environment_check C)','add_executable(protoos_environment_check main.c)') -join [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $cmakeDir 'CMakeLists.txt'), $cmakeLists)
    [IO.File]::WriteAllText((Join-Path $cmakeDir 'main.c'), 'int main(void) { return 0; }' + [Environment]::NewLine)
    $buildDir = Join-Path $testRoot 'cmake-build'
    & $resolved['cmake'] -S $cmakeDir -B $buildDir -G Ninja
    if ($LASTEXITCODE -ne 0) { throw 'CMake/Ninja configure check failed.' }
    & $resolved['cmake'] --build $buildDir
    if ($LASTEXITCODE -ne 0) { throw 'CMake/Ninja build check failed.' }
    & (Join-Path $buildDir 'protoos_environment_check.exe')
    if ($LASTEXITCODE -ne 0) { throw 'CMake/Ninja executable check failed.' }
    Write-Output 'CMake/Ninja MSVC configure, build, native executable: PASS.'
    foreach ($name in 'qemu-system-x86_64','qemu-system-aarch64') {
        $machineOutput = & $resolved[$name] -machine help 2>&1
        if ($LASTEXITCODE -ne 0 -or -not ($machineOutput -match 'Supported machines are:')) { throw "$name machine enumeration failed." }
        Write-Output "$name machine enumeration: PASS."
    }
    Write-Output 'Python installations:'
    & (Get-Command py.exe -ErrorAction Stop).Source -0p
    $wslOutput = & (Join-Path $env:SystemRoot 'System32\wsl.exe') --status 2>&1 | Out-String
    $wslText = $wslOutput.Replace([string][char]0, '')
    if ($wslText -match 'not installed') { Write-Output 'WSL: not installed (intentionally not enabled).' }
    else { Write-Output 'WSL: command present; inspect wsl --status output for distribution state.' }
    foreach ($debugger in 'windbg','cdb','gdb','lldb') {
        if (Get-Command $debugger -ErrorAction SilentlyContinue) { Write-Output ("Debugger {0}: available." -f $debugger) }
        else { Write-Output ("Debugger {0}: not on PATH." -f $debugger) }
    }
}
finally {
    if (Test-Path -LiteralPath $testRoot) {
        $resolvedTestRoot = [IO.Path]::GetFullPath($testRoot)
        $resolvedTempRoot = [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
        if ($resolvedTestRoot.StartsWith($resolvedTempRoot, [StringComparison]::OrdinalIgnoreCase) -and
            (Split-Path -Leaf $resolvedTestRoot).StartsWith('ProtoOS-Environment-Check-', [StringComparison]::Ordinal)) {
            Remove-Item -LiteralPath $resolvedTestRoot -Recurse -Force
        }
        else { throw "Refusing to remove unexpected temporary path: $resolvedTestRoot" }
    }
}
