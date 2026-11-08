param([switch]$Interactive)

$ErrorActionPreference = 'Stop'
$python = Join-Path $PSScriptRoot '.venv\Scripts\python.exe'
if (-not (Test-Path -LiteralPath $python)) {
    throw 'Create .venv and install requirements.txt plus the project editable package first. See README.md.'
}

Push-Location $PSScriptRoot
try {
    & $python build_example.py
    if ($LASTEXITCODE -ne 0) { throw "NASM build failed with exit code $LASTEXITCODE" }

    # Unicorn uses Windows first-chance access violations to manage reserved code
    # pages. Pytest's faulthandler reports those expected events noisily.
    & $python -m pytest -q --tb=short -p no:faulthandler
    if ($LASTEXITCODE -ne 0) { throw "Tests failed with exit code $LASTEXITCODE" }

    if ($Interactive) {
        & $python -m dos_host run examples\hello.com
        if ($LASTEXITCODE -ne 0) { throw "Interactive guest returned exit code $LASTEXITCODE" }
    }
}
finally {
    Pop-Location
}
