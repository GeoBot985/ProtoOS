$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path
$outputPath = Join-Path $PSScriptRoot 'host-verification.txt'
$checks = @(
    @{ label = 'cargo fmt --manifest-path gui/Cargo.toml -- --check'; exe = 'cargo'; args = @('fmt', '--manifest-path', 'gui/Cargo.toml', '--', '--check') },
    @{ label = 'cargo test --manifest-path gui/Cargo.toml --locked'; exe = 'cargo'; args = @('test', '--manifest-path', 'gui/Cargo.toml', '--locked') },
    @{ label = 'cargo check --manifest-path gui/Cargo.toml --locked --no-default-features'; exe = 'cargo'; args = @('check', '--manifest-path', 'gui/Cargo.toml', '--locked', '--no-default-features') },
    @{ label = 'cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none'; exe = 'cargo'; args = @('+nightly-2026-11-08', 'check', '--manifest-path', 'gui/Cargo.toml', '--locked', '--no-default-features', '--target', 'x86_64-unknown-none') },
    @{ label = "python -m unittest discover -s kernel/scripts -p 'test_verify_gui_qemu.py' -v"; exe = 'python'; args = @('-m', 'unittest', 'discover', '-s', 'kernel/scripts', '-p', 'test_verify_gui_qemu.py', '-v') },
    @{ label = 'python -m py_compile kernel/scripts/verify_gui_qemu.py kernel/scripts/test_verify_gui_qemu.py'; exe = 'python'; args = @('-m', 'py_compile', 'kernel/scripts/verify_gui_qemu.py', 'kernel/scripts/test_verify_gui_qemu.py') },
    @{ label = 'git diff --check'; exe = 'git'; args = @('diff', '--check') }
)
$lines = [System.Collections.Generic.List[string]]::new()
$lines.Add("ProtoOS GUI-05 focused host verification")
$lines.Add("Source: $(git -C $repo rev-parse HEAD)")
$lines.Add("PowerShell: $($PSVersionTable.PSVersion)")
$lines.Add("Working directory: $repo")
Push-Location $repo
try {
    foreach ($check in $checks) {
        $lines.Add('')
        $lines.Add("> $($check.label)")
        $captured = & $check.exe @($check.args) 2>&1
        $code = $LASTEXITCODE
        foreach ($line in $captured) { $lines.Add([string]$line) }
        $lines.Add("EXIT_CODE=$code")
        if ($code -ne 0) { throw "Verification failed: $($check.label), exit $code" }
    }
    $lines.Add('')
    $lines.Add('> Local documentation-integrity equivalent: required foundation files and conflict-marker scan')
    $required = @('AGENTS.md', 'docs/FOUNDING_CHARTER.md', 'docs/ARCHITECTURE_DECISIONS.md', 'docs/OPEN_QUESTIONS.md', 'docs/DEVELOPMENT_PLAN.md', 'docs/INDEPENDENT_REVIEW.md')
    foreach ($relative in $required) {
        $path = Join-Path $repo $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -eq 0) {
            throw "Missing or empty required project document: $relative"
        }
    }
    $documents = @((Join-Path $repo 'AGENTS.md')) + @(Get-ChildItem (Join-Path $repo 'docs') -Filter '*.md' -File | ForEach-Object FullName)
    $conflicts = Select-String -Path $documents -Pattern '^<{7} |^={7}$|^>{7} ' -ErrorAction SilentlyContinue
    if ($conflicts) { throw "Potential merge conflict marker found: $($conflicts[0].Path):$($conflicts[0].LineNumber)" }
    $lines.Add('Required documents present and nonempty; no conflict markers found.')
    $lines.Add('RESULT=PASS')
} finally {
    Pop-Location
}
$lines | Set-Content -LiteralPath $outputPath -Encoding utf8
Write-Output "PASS: all $($checks.Count) focused host checks; transcript: $outputPath"
