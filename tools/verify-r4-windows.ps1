param(
    [string]$EvidenceRoot = (Join-Path $env:LOCALAPPDATA 'ProtoOS\evidence\r4-windows'),
    [string]$CacheRoot = (Join-Path $env:LOCALAPPDATA 'ProtoOS\cache\r4-windows'),
    [string]$Msys2Root = (Join-Path $env:LOCALAPPDATA 'ProtoOS\tools\msys64')
)

$ErrorActionPreference = 'Stop'
$Repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $Repo

function Invoke-Logged {
    param([string]$Name, [string]$Executable, [string[]]$Arguments, [string]$Log)
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Log) | Out-Null
    "COMMAND: $Executable $($Arguments -join ' ')" | Tee-Object -FilePath $Log
    & $Executable @Arguments 2>&1 | Tee-Object -FilePath $Log -Append
    $Code = $LASTEXITCODE
    "EXIT_CODE: $Code" | Tee-Object -FilePath $Log -Append
    if ($Code -ne 0) { throw "$Name failed with exit code $Code; see $Log" }
}

$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:PROTOOS_M01_SOURCE_SHA = (& git rev-parse HEAD).Trim()
Remove-Item Env:S01_RAMDISK_PATH -ErrorAction SilentlyContinue
$env:M01_CACHE_DIR = Join-Path $CacheRoot 'kernel'
$env:CARGO_TARGET_DIR = Join-Path $CacheRoot 'cargo-target'
$env:M04_CACHE_DIR = Join-Path $CacheRoot 'm04'
$env:M04_ARTIFACT_DIR = Join-Path $env:M04_CACHE_DIR 'artifacts\apps'
$env:R4_OUTPUT_DIR = Join-Path $CacheRoot 'specimens\positive'
$env:R4_EVIDENCE_DIR = Join-Path $CacheRoot 'r4-evidence'
$env:R3_OUTPUT_DIR = Join-Path $CacheRoot 'r3-specimen'
$env:R3_EVIDENCE_DIR = Join-Path $CacheRoot 'r3-evidence'
$env:R3_BOUNDARY_OUTPUT_DIR = Join-Path $CacheRoot 'r3-boundary-specimen'
$env:R3_BOUNDARY_EVIDENCE_DIR = Join-Path $CacheRoot 'r3-boundary-evidence'
$env:S01_FAT_TOOLS = $Msys2Root
$env:S01_FIXTURE_DIR = Join-Path $CacheRoot 's01-fixtures'

$LlvmRoot = if ($env:PROTOOS_LLVM_ROOT) { $env:PROTOOS_LLVM_ROOT } else { Join-Path $env:LOCALAPPDATA 'Programs\LLVM\bin' }
$NasmRoot = if ($env:PROTOOS_NASM_ROOT) { $env:PROTOOS_NASM_ROOT } else { Join-Path $env:LOCALAPPDATA 'ProtoOS\tools\nasm-2.16.01' }
$env:PATH = $LlvmRoot + ';' + $NasmRoot + ';' + $env:PATH
$Git = (Get-Command git).Source
$Python = (Get-Command python).Source
$Rustc = (Get-Command rustc).Source
$Cargo = (Get-Command cargo).Source
$NasM = (Get-Command nasm).Source
$Clang = (Get-Command clang).Source
$Lld = (Get-Command ld.lld).Source
$ReadObj = (Get-Command llvm-readobj).Source
$Rustfmt = (Get-Command rustfmt).Source
$Rustup = (Get-Command rustup).Source
$Qemu = (Get-Command qemu-system-x86_64).Source
$Bash = Join-Path $Msys2Root 'usr\bin\bash.exe'
if (-not (Test-Path (Join-Path $Msys2Root 'usr\bin\mkfs.fat.exe')) -or
    -not (Test-Path (Join-Path $Msys2Root 'ucrt64\bin\mcopy.exe')) -or -not (Test-Path $Bash)) {
    throw "Install the pinned MSYS2 dosfstools and UCRT64 mtools packages under $Msys2Root before running S-01 fixture tests."
}
$env:PATH = (Join-Path $Msys2Root 'ucrt64\bin') + ';' + (Join-Path $Msys2Root 'usr\bin') + ';' + $env:PATH

$Sha = $env:PROTOOS_M01_SOURCE_SHA
$Evidence = Join-Path $EvidenceRoot $Sha
New-Item -ItemType Directory -Force -Path $Evidence | Out-Null
$InitialStatus = (& git status --porcelain | Out-String).Trim()
if ($InitialStatus) { throw 'Run from a clean source worktree so evidence is attributable to HEAD.' }
$Os = Get-CimInstance -ClassName Win32_OperatingSystem

$ToolRows = @(
    @{ Name = 'Git'; Path = $Git; Version = (& $Git --version | Select-Object -First 1) },
    @{ Name = 'Python'; Path = $Python; Version = (& $Python --version 2>&1 | Select-Object -First 1) },
    @{ Name = 'Rustc'; Path = $Rustc; Version = (& $Rustc --version --verbose | Out-String).Trim() },
    @{ Name = 'Cargo'; Path = $Cargo; Version = (& $Cargo --version | Select-Object -First 1) },
    @{ Name = 'Rustfmt'; Path = $Rustfmt; Version = (& $Rustfmt --version | Select-Object -First 1) },
    @{ Name = 'NASM'; Path = $NasM; Version = (& $NasM -v | Select-Object -First 1) },
    @{ Name = 'Clang'; Path = $Clang; Version = (& $Clang --version | Select-Object -First 1) },
    @{ Name = 'LLD'; Path = $Lld; Version = (& $Lld --version | Select-Object -First 1) },
    @{ Name = 'LLVM readobj'; Path = $ReadObj; Version = (& $ReadObj --version | Select-Object -First 1) },
    @{ Name = 'QEMU'; Path = $Qemu; Version = (& $Qemu --version | Select-Object -First 1) },
    @{ Name = 'mkfs.fat'; Path = (Join-Path $Msys2Root 'usr\bin\mkfs.fat.exe'); Version = (& $Bash -lc 'pacman -Q dosfstools' | Select-Object -First 1) },
    @{ Name = 'mcopy'; Path = (Join-Path $Msys2Root 'ucrt64\bin\mcopy.exe'); Version = (& $Bash -lc 'pacman -Q mingw-w64-ucrt-x86_64-mtools' | Select-Object -First 1) }
)
foreach ($Tool in $ToolRows) { $Tool.SHA256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $Tool.Path).Hash }
$Versions = @($ToolRows | ForEach-Object { $_.Version }) -join "`n"
if ($Versions -notmatch 'rustc 1\.102\.0-nightly' -or
    $Versions -notmatch 'NASM version 2\.16\.01' -or
    $Versions -notmatch 'clang version 23\.1\.5' -or
    $Versions -notmatch 'LLD 23\.1\.5' -or
    $Versions -notmatch 'QEMU emulator version 11\.1\.0' -or
    $Versions -notmatch 'dosfstools 4\.2-1' -or
    $Versions -notmatch 'mtools 4\.0\.50-1') {
    throw "One or more pinned native tool versions are unavailable or mismatched:`n$Versions"
}
$InstalledTargets = & $Rustup target list --installed --toolchain nightly-2026-11-08
if ($InstalledTargets -notcontains 'x86_64-unknown-none') { throw 'Pinned Rust target x86_64-unknown-none is not installed.' }
$InstalledComponents = & $Rustup component list --installed --toolchain nightly-2026-11-08
foreach ($Component in @('rust-src', 'llvm-tools-preview', 'rustfmt')) {
    $ComponentPrefix = if ($Component -eq 'llvm-tools-preview') { 'llvm-tools' } else { $Component }
    if (-not ($InstalledComponents -contains $Component -or
              $InstalledComponents -match "^$([regex]::Escape($ComponentPrefix))-")) {
        throw "Pinned Rust component missing: $Component"
    }
}
$ToolRows += @{ Name = 'Rustup'; Path = $Rustup; Version = (& $Rustup --version | Select-Object -First 1); SHA256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $Rustup).Hash }
$ToolRows | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $Evidence 'toolchain.json')
@{
    source_sha = $Sha
    host = @{ caption = $Os.Caption; version = $Os.Version; build = $Os.BuildNumber }
    architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    process_architecture = [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
    rust_toolchain = 'nightly-2026-11-08'
    rust_targets = @($InstalledTargets)
    rust_components = @($InstalledComponents | Where-Object { $_ -match '^(rust-src|llvm-tools-preview|rustfmt)-' })
    execution = 'Native Windows / QEMU 11.1 experimental acceptance evidence'
} | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $Evidence 'environment.json')
git rev-parse HEAD | Set-Content -Encoding ascii (Join-Path $Evidence 'source-sha.txt')
git status --porcelain | Set-Content -Encoding ascii (Join-Path $Evidence 'initial-git-status.txt')

$RustFiles = @(Get-ChildItem kernel/core/src, pe32/src -Recurse -Filter '*.rs' | ForEach-Object { $_.FullName })
Invoke-Logged 'Rust formatting' $Rustfmt (@('--edition', '2024', '--check') + $RustFiles) (Join-Path $Evidence 'rustfmt.log')
Invoke-Logged 'Python syntax checks' $Python @('-m', 'py_compile', 'kernel/scripts/build.py', 'kernel/scripts/build_r3_fixture.py', 'kernel/scripts/build_r3_entry_boundary.py', 'kernel/scripts/build_r4_specimen.py', 'kernel/scripts/protoos_native_toolchain.py', 'kernel/scripts/build_m04_apps_windows.py', 'kernel/scripts/verify_r2_qemu.py', 'kernel/scripts/verify_r3_qemu.py', 'kernel/scripts/verify_r3_entry_boundary.py', 'kernel/scripts/verify_r4_qemu.py', 'kernel/scripts/verify_s01_g0.py', 'kernel/scripts/verify_s01_qemu.py', 'kernel/scripts/verify_m03.py', 'kernel/scripts/verify_m04.py', 'kernel/scripts/verify_m04_rollback.py', 'fat/scripts/generate_fixtures.py') (Join-Path $Evidence 'python-syntax.log')

Invoke-Logged 'PE32 host tests' $Cargo @('test', '--manifest-path', 'pe32/Cargo.toml') (Join-Path $Evidence 'pe32-host-tests.log')
Invoke-Logged 'PE32 no-std target' $Cargo @('check', '--manifest-path', 'pe32/Cargo.toml', '--target', 'x86_64-unknown-none', '--no-default-features') (Join-Path $Evidence 'pe32-no-std-check.log')
Invoke-Logged 'R4 validator controls' $Python @('kernel/scripts/test_verify_r4_qemu.py') (Join-Path $Evidence 'r4-validator-controls.log')
foreach ($Layout in @('positive', 'order', 'iat-location')) {
    $env:R4_OUTPUT_DIR = Join-Path $CacheRoot "specimens\$Layout"
    Invoke-Logged "R4 fixture $Layout" $Python @('kernel/scripts/build_r4_specimen.py', '--mode', $Layout) (Join-Path $Evidence "r4-fixture-$Layout.log")
}
Invoke-Logged 'R4 QEMU suite' $Python @('kernel/scripts/verify_r4_qemu.py', '--suite', 'all', '--runs-per-mode', '3', '--timeout', '30', '--evidence-dir', (Join-Path $Evidence 'r4-qemu')) (Join-Path $Evidence 'r4-qemu-suite.log')

foreach ($Mode in @('r2-positive', 'r2-fault-read', 'r2-fault-write', 'r2-invalid-selector', 'r2-invalid-entry', 'r2-wrong-result')) {
    Invoke-Logged "R2 build $Mode" $Python @('kernel/scripts/build.py', '--mode', $Mode) (Join-Path $Evidence "r2-$Mode-build.log")
    Invoke-Logged "R2 QEMU $Mode" $Python @('kernel/scripts/verify_r2_qemu.py', '--mode', $Mode, '--runs', '3') (Join-Path $Evidence "r2-$Mode-qemu.log")
}
Invoke-Logged 'R3 validator controls' $Python @('kernel/scripts/test_verify_r3_qemu.py') (Join-Path $Evidence 'r3-validator-controls.log')
Invoke-Logged 'R3 specimen build' $Python @('kernel/scripts/build_r3_fixture.py') (Join-Path $Evidence 'r3-specimen-build.log')
Invoke-Logged 'R3 QEMU suite' $Python @('kernel/scripts/verify_r3_qemu.py', '--suite', 'all', '--runs-per-mode', '3', '--timeout', '30', '--evidence-dir', (Join-Path $Evidence 'r3-qemu')) (Join-Path $Evidence 'r3-qemu-suite.log')
Invoke-Logged 'R3 boundary fixture controls' $Python @('kernel/scripts/test_build_r3_entry_boundary.py') (Join-Path $Evidence 'r3-boundary-fixture-controls.log')
Invoke-Logged 'R3 boundary validator controls' $Python @('kernel/scripts/test_verify_r3_entry_boundary.py') (Join-Path $Evidence 'r3-boundary-validator-controls.log')
Invoke-Logged 'R3 boundary suite' $Python @('kernel/scripts/verify_r3_entry_boundary.py', '--runs', '3', '--timeout', '30', '--evidence-dir', (Join-Path $Evidence 'r3-entry-boundary')) (Join-Path $Evidence 'r3-entry-boundary-suite.log')

Invoke-Logged 'M01 baseline build' $Python @('kernel/scripts/build.py', '--mode', 'baseline') (Join-Path $Evidence 'm01-build.log')
Invoke-Logged 'M01 QEMU' $Python @('kernel/scripts/run_qemu.py', '--runs', '3', '--timeout', '20') (Join-Path $Evidence 'm01-qemu.log')
Invoke-Logged 'M02 verification' $Python @('kernel/scripts/verify_m02.py') (Join-Path $Evidence 'm02-validation.log')
Invoke-Logged 'M02 host test compile' $Rustc @('--edition', '2024', '--test', 'kernel/tests/m02_frames_host.rs', '-o', (Join-Path $CacheRoot 'm02-frame-host-tests.exe')) (Join-Path $Evidence 'm02-host-test-compile.log')
Invoke-Logged 'M02 host tests' (Join-Path $CacheRoot 'm02-frame-host-tests.exe') @() (Join-Path $Evidence 'm02-host-tests.log')
Invoke-Logged 'M03 QEMU' $Python @('kernel/scripts/verify_m03.py', '--runs-per-mode', '3', '--timeout', '20') (Join-Path $Evidence 'm03-validation.log')
Invoke-Logged 'M04 app builds' $Python @('kernel/scripts/build_m04_apps_windows.py') (Join-Path $Evidence 'm04-application-build.log')
Invoke-Logged 'M04 validator controls' $Python @('kernel/scripts/test_verify_m04.py') (Join-Path $Evidence 'm04-validator-controls.log')
$env:M01_CACHE_DIR = Join-Path $env:M04_CACHE_DIR 'kernel-build'
Invoke-Logged 'M04 build' $Python @('kernel/scripts/build.py', '--mode', 'm04') (Join-Path $Evidence 'm04-build.log')
Invoke-Logged 'M04 QEMU' $Python @('kernel/scripts/verify_m04.py', '--runs', '3', '--timeout', '20') (Join-Path $Evidence 'm04-native.log')
Invoke-Logged 'M04 rollback' $Python @('kernel/scripts/verify_m04_rollback.py') (Join-Path $Evidence 'm04-rollback.log')
$env:M01_CACHE_DIR = Join-Path $CacheRoot 'kernel'
Invoke-Logged 'Python validator tests' $Python @('-m', 'unittest', 'discover', '-s', 'kernel/tests', '-v') (Join-Path $Evidence 'python-validator-tests.log')

Invoke-Logged 'S01 fixture generation' $Python @('fat/scripts/generate_fixtures.py') (Join-Path $Evidence 's01-fixture-generation.log')
Invoke-Logged 'S01 G0 QEMU' $Python @('kernel/scripts/verify_s01_g0.py') (Join-Path $Evidence 's01-g0.log')
Invoke-Logged 'S01 validator controls' $Python @('kernel/scripts/test_verify_s01_qemu.py') (Join-Path $Evidence 's01-validator-controls.log')
Invoke-Logged 'S01 FAT QEMU' $Python @('kernel/scripts/verify_s01_qemu.py') (Join-Path $Evidence 's01-qemu.log')
Invoke-Logged 'S01 host tests' $Cargo @('test', '--manifest-path', 'fat/Cargo.toml', '--locked') (Join-Path $Evidence 's01-host-tests.log')
Invoke-Logged 'S01 no-std check' $Cargo @('check', '--manifest-path', 'fat/Cargo.toml', '--locked', '--target', 'x86_64-unknown-none') (Join-Path $Evidence 's01-no-std-check.log')

foreach ($Path in @('AGENTS.md', 'docs/FOUNDING_CHARTER.md', 'docs/ARCHITECTURE_DECISIONS.md', 'docs/OPEN_QUESTIONS.md', 'docs/DEVELOPMENT_PLAN.md', 'docs/INDEPENDENT_REVIEW.md')) {
    if (-not (Test-Path $Path) -or (Get-Item $Path).Length -eq 0) { throw "Required governance document missing or empty: $Path" }
}
$ConflictMarkers = Select-String -Path @('AGENTS.md', 'docs/*.md') -Pattern '^<{7} |^={7}$|^>{7} ' -AllMatches
if ($ConflictMarkers) { $ConflictMarkers | Format-Table Path,LineNumber,Line -AutoSize; throw 'Documentation conflict markers found.' }
Invoke-Logged 'Diff whitespace check' $Git @('diff', '--check') (Join-Path $Evidence 'git-diff-check.log')
$FinalStatus = (& git status --porcelain | Out-String).Trim()
if ($FinalStatus) { throw 'Worktree changed during verification; final source evidence is not clean.' }

Write-Host "PASS: native Windows/QEMU 11.1 matrix completed for $Sha. Evidence: $Evidence"
