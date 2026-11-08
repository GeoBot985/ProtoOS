from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parent


def _wsl_path(path: Path) -> str:
    resolved = str(path.resolve())
    if len(resolved) < 3 or resolved[1:3] != ":\\":
        raise RuntimeError(f"WSL assembly needs a drive-letter path, got {resolved}")
    return f"/mnt/{resolved[0].lower()}/{resolved[3:].replace(chr(92), '/') }"


def _assemble(source: Path, target: Path) -> None:
    configured = os.environ.get("NASM_EXE")
    nasm = configured or shutil.which("nasm")
    if nasm:
        version = subprocess.check_output([nasm, "-v"], text=True).strip()
        subprocess.run([nasm, "-f", "bin", str(source), "-o", str(target)], check=True)
    else:
        version = subprocess.check_output(["wsl.exe", "-d", "Ubuntu-24.04", "--", "nasm", "-v"], text=True).strip()
        subprocess.run(
            ["wsl.exe", "-d", "Ubuntu-24.04", "--", "nasm", "-f", "bin", _wsl_path(source), "-o", _wsl_path(target)],
            check=True,
        )
    print(f"Built {target.name} with {version}")


if __name__ == "__main__":
    for source in sorted((ROOT / "examples").glob("*.asm")):
        target = source.with_suffix(".com")
        _assemble(source, target)
