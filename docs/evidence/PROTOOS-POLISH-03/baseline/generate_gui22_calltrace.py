from __future__ import annotations
import hashlib, re, struct, subprocess, sys, tempfile
from pathlib import Path
ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/retro'))
sys.path.insert(0, str(ROOT / 'tests/kernel'))
from generate_r11_fixture import make_image
from verify_gui21_qemu import resolve_nasm

def main():
    out = Path(sys.argv[1]).resolve()
    nasm = resolve_nasm(None)
    source = (ROOT / 'fixtures/retro-gui22-app.asm').read_text()
    pattern = re.compile(r'^(\s*)int (DPMI|DOS)\s*$', re.M)
    calls=[]
    def mark(match):
        calls.append(match.group(2))
        return f'{match.group(1)}inc dword [DATA_BASE + 208] ; diagnostic service-call ordinal {len(calls)}' + chr(10) + match.group(0)
    instrumented = pattern.sub(mark, source)
    with tempfile.TemporaryDirectory(prefix='protoos-gui22-calltrace-') as temp:
        src=Path(temp)/'gui22-calltrace.asm'; code=Path(temp)/'gui22.bin'
        src.write_text(instrumented)
        cmd=[nasm,'-f','bin','-Wall','-Werror','-DGUI22_NEGATIVE_MODE=0','-DGUI22_YIELD_COUNT=0','-DGUI22_TIMER_PREEMPT=1',str(src),'-o',str(code)]
        subprocess.run(cmd,check=True,capture_output=True,text=True)
        image=bytearray(make_image(code.read_bytes()))
    le=struct.unpack_from('<I',image,0x3c)[0]
    payload=struct.unpack_from('<I',image,le+0x80)[0]
    data=memoryview(image)[payload+4096:payload+8192]
    struct.pack_into('<I',data,32,4); struct.pack_into('<I',data,176,0); struct.pack_into('<I',data,180,1)
    data[128:137]=b'TEST.TXT\0'; msg=b'GUI22 DPMI protected test pass$'; data[640:640+len(msg)]=msg
    out.parent.mkdir(parents=True,exist_ok=True); out.write_bytes(image)
    print('sha256='+hashlib.sha256(image).hexdigest())
    for n,kind in enumerate(calls,1): print(f'{n}: INT {kind}')
    print('command='+' '.join(cmd))
if __name__=='__main__': main()
