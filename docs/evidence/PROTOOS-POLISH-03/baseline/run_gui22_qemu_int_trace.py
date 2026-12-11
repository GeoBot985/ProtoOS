import importlib.util
import subprocess
import sys
from pathlib import Path
root = Path(r'C:\Users\Geo\Documents\Codex\ProtoOS')
sys.path.insert(0, str(root / 'tests/kernel'))
script = root / 'tests/kernel/verify_gui22_desktop_lifecycle.py'
spec = importlib.util.spec_from_file_location('gui22_lifecycle', script)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
original_popen = subprocess.Popen
def traced_popen(command, *args, **kwargs):
    command = list(command)
    if command and str(command[0]).lower().endswith('qemu-system-x86_64.exe'):
        command[1:1] = ['-d', 'int', '-D', str(root / 'docs/evidence/PROTOOS-POLISH-03/baseline/gui22-qemu-int-trace.qemu-int.log')]
    return original_popen(command, *args, **kwargs)
subprocess.Popen = traced_popen
sys.argv = [str(script), '--label', 'gui22-qemu-int-trace', '--evidence-dir', 'docs/evidence/PROTOOS-POLISH-03/baseline', '--build-image', str(Path.home() / 'AppData/Local/ProtoOS/polish03-baseline/artifacts/m01-bios.img')]
raise SystemExit(mod.main())
