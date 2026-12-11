from __future__ import annotations
import hashlib, re, struct, subprocess, sys, tempfile
from pathlib import Path
ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/retro'))
sys.path.insert(0, str(ROOT / 'tests/kernel'))
from generate_r11_fixture import make_image
from verify_gui21_qemu import resolve_nasm

def main():
    out=Path(sys.argv[1]).resolve(); nasm=resolve_nasm(None)
    source=(ROOT/'fixtures/retro-gui22-app.asm').read_text()
    rows=[]; count=0; result=[]
    for lineno,line in enumerate(source.splitlines(),1):
        m=re.fullmatch(r'(\s*)(jc|jne) failed\s*',line)
        if not m:
            result.append(line); continue
        count+=1; label=f'.diag_ok_{count}'
        setcc={'jc':'setc','jne':'setnz'}[m.group(2)]
        result.extend([f'{m.group(1)}{setcc} byte [DATA_BASE + 212 + {count-1}]',
                       f'{m.group(1)}{m.group(2)} failed'])
        rows.append((count,lineno,line.strip()))
    with tempfile.TemporaryDirectory(prefix='protoos-gui22-flagtrace-') as temp:
        src=Path(temp)/'gui22-flagtrace.asm'; code=Path(temp)/'gui22.bin'
        src.write_text('\n'.join(result)+'\n')
        cmd=[nasm,'-f','bin','-Wall','-Werror','-DGUI22_NEGATIVE_MODE=0','-DGUI22_YIELD_COUNT=0','-DGUI22_TIMER_PREEMPT=1',str(src),'-o',str(code)]
        subprocess.run(cmd,check=True,capture_output=True,text=True)
        image=bytearray(make_image(code.read_bytes()))
    le=struct.unpack_from('<I',image,0x3c)[0]; payload=struct.unpack_from('<I',image,le+0x80)[0]
    data=memoryview(image)[payload+4096:payload+8192]
    struct.pack_into('<I',data,32,4); struct.pack_into('<I',data,176,0); struct.pack_into('<I',data,180,1)
    data[128:137]=b'TEST.TXT\0'; msg=b'GUI22 DPMI protected test pass$'; data[640:640+len(msg)]=msg
    out.parent.mkdir(parents=True,exist_ok=True); out.write_bytes(image)
    print('sha256='+hashlib.sha256(image).hexdigest()); print('instrumented_checks='+str(len(rows)))
    for n,line,op in rows: print(f'{n}: asm_line={line}: {op}')
    print('command='+' '.join(cmd))
if __name__=='__main__': main()


