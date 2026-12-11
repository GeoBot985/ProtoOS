#!/usr/bin/env python3
"""Generate the repository-owned protected-mode GUI-22 integration specimen."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/retro"))
from generate_r11_fixture import make_image  # noqa: E402

SOURCE = ROOT / "fixtures/retro-gui22-app.asm"

def main() -> int:
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path,required=True)
    parser.add_argument("--nasm",required=True)
    parser.add_argument("--negative-mode",type=int,choices=(0,1,2,3,4),default=0)
    parser.add_argument("--yield-count",type=int,choices=range(0,101),default=0)
    parser.add_argument("--preemption-kind",type=int,choices=(0,1,2,3),default=0)
    parser.add_argument("--user-fault-kind",type=int,choices=(0,1,2),default=0,
                        help="test-only GUI-22 kind-2 fault: 1=out-of-image RIP, 2=invalid user RSP")
    parser.add_argument("--budget-exhaustion",action="store_true",
                        help="issue recoverable DPMI requests until the bounded terminal request")
    parser.add_argument("--cpu-state-test",action="store_true",
                        help="capture the actual initial x87/SSE state and kernel return state")
    args=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="protoos-gui22-") as temp:
        code_path=Path(temp)/"gui22.bin"
        command=[args.nasm,"-f","bin","-Wall","-Werror",f"-DGUI22_NEGATIVE_MODE={args.negative_mode}",f"-DGUI22_YIELD_COUNT={args.yield_count}",f"-DGUI22_TIMER_PREEMPT={int(args.preemption_kind != 0)}",f"-DGUI22_USER_FAULT_KIND={args.user_fault_kind}",f"-DGUI22_BUDGET_EXHAUSTION={int(args.budget_exhaustion)}",f"-DGUI22_CPU_STATE_TEST={int(args.cpu_state_test)}",str(SOURCE),"-o",str(code_path)]
        built=subprocess.run(command,check=True,capture_output=True,text=True)
        code=code_path.read_bytes()
    image=bytearray(make_image(code))
    le=int.from_bytes(image[0x3c:0x40],"little")
    payload=int.from_bytes(image[le+0x80:le+0x84],"little")
    data=memoryview(image)[payload+4096:payload+8192]
    scenario=4 if args.negative_mode==0 else (6 if args.negative_mode==2 else 5)
    struct.pack_into("<I",data,32,scenario)
    struct.pack_into("<I",data,176,args.yield_count)
    struct.pack_into("<I",data,180,args.preemption_kind)
    if args.cpu_state_test:
        struct.pack_into("<I",data,224,0x53544154)
    data[128:137]=b"TEST.TXT\0"
    message=b"GUI22 DPMI protected test pass$"
    data[640:640+len(message)]=message
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_bytes(image)
    digest=hashlib.sha256(image).hexdigest()
    print("COMMAND: "+" ".join(command))
    print(f"code_bytes={len(code)}\nfixture_bytes={len(image)}\nfixture_sha256={digest}")
    print(built.stdout+built.stderr,end="")
    return 0

if __name__=="__main__":
    raise SystemExit(main())
