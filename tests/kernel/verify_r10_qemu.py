#!/usr/bin/env python3
"""Run the R10 synthetic image and parser-negative controls in native QEMU."""
from __future__ import annotations
import hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path
os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version

ROOT=(Path(__file__).resolve().parents[2] / "kernel"); REPO=ROOT.parent
FIXTURE=REPO/"specimens/retro-r10/synthetic.le"; NAME="opt/org.protoos/application"; EXIT=33

def sha(p:Path)->str:return hashlib.sha256(p.read_bytes()).hexdigest()
def mutate(name:str, raw:bytes)->tuple[bytes,str|None]:
    b=bytearray(raw); h=int.from_bytes(b[0x3c:0x40],"little"); rec=h+int.from_bytes(b[h+0x6c:h+0x70],"little"); ot=h+int.from_bytes(b[h+0x40:h+0x44],"little")
    if name=="bad-signature": b[h:h+2]=b"LX"
    elif name=="truncated": return raw[:-1],"BOUNDS"
    elif name=="object-reference": b[rec+4]=3
    elif name=="object-overlap": b[ot+24+4:ot+24+8]=b[ot+4:ot+8]
    elif name=="relocation-destination": b[rec+2:rec+4]=(0x7fff).to_bytes(2,"little")
    elif name=="relocation-target": b[rec+5:rec+9]=(0x3000).to_bytes(4,"little")
    elif name=="offset16": b[rec]=5
    elif name=="allocation-limit": b[ot:ot+4]=(0x10000).to_bytes(4,"little")
    elif name=="non-executable-entry": b[ot+8:ot+12]=(3).to_bytes(4,"little")
    errors={"bad-signature":"SIGNATURE","object-reference":"RELOCATION-TARGET","object-overlap":"OVERLAP","relocation-destination":"RELOCATION-DESTINATION","relocation-target":"RELOCATION-TARGET","offset16":"OFFSET16-UNSUPPORTED","allocation-limit":"LIMIT","non-executable-entry":"ENTRY"}
    return bytes(b),errors.get(name)

def run_qemu(qemu:str,image:Path,payload:Path,stem:str,evidence:Path,timeout:int)->dict:
    serial=evidence/f"{stem}.serial.log"; out=evidence/f"{stem}.qemu.stdout.log"; err=evidence/f"{stem}.qemu.stderr.log"
    cmd=[qemu,"-machine","pc-i440fx-8.2","-accel","tcg,thread=single","-cpu","qemu64","-smp","1,maxcpus=1","-m","256M","-display","none","-monitor","none","-serial",f"file:{serial}","-nic","none","-no-reboot","-device","isa-debug-exit,iobase=0xf4,iosize=0x04","-drive",f"format=raw,file={image},if=ide","-fw_cfg",f"name={NAME},file={payload}"]
    start=time.perf_counter_ns()
    try:r=subprocess.run(cmd,capture_output=True,timeout=timeout,check=False); code=r.returncode; timed=False; stdout=r.stdout; stderr=r.stderr
    except subprocess.TimeoutExpired as e:code=None;timed=True;stdout=e.stdout or b"";stderr=e.stderr or b""
    out.write_bytes(stdout if isinstance(stdout,bytes) else stdout.encode());err.write_bytes(stderr if isinstance(stderr,bytes) else stderr.encode())
    text=serial.read_text(errors="replace") if serial.exists() else ""
    return {"command":cmd,"exit_code":code,"timed_out":timed,"elapsed_ns":time.perf_counter_ns()-start,"serial":text,"serial_path":str(serial),"serial_sha256":sha(serial) if serial.exists() else None,"stdout_path":str(out),"stdout_sha256":sha(out),"stderr_path":str(err),"stderr_sha256":sha(err)}

def main()->None:
    import argparse
    p=argparse.ArgumentParser();p.add_argument("--source-sha",required=True);p.add_argument("--evidence-dir",type=Path,required=True);p.add_argument("--timeout",type=int,default=60);a=p.parse_args()
    ev=a.evidence_dir.resolve();ev.mkdir(parents=True,exist_ok=True);cache=Path(os.environ.get("M01_CACHE_DIR",Path.home()/".cache/protoos-m01"));cache.mkdir(parents=True,exist_ok=True)
    q=qemu_path();qv=verify_qemu_version(qemu_version(q)); generated=subprocess.run([sys.executable,str(REPO/"tools/retro/generate_r10_fixture.py")],capture_output=True,text=True,check=True); raw=FIXTURE.read_bytes()
    (ev/"fixture-generation.log").write_text(generated.stdout+generated.stderr,encoding="utf-8")
    if not raw.startswith(b"MZ") or len(raw)<400:raise SystemExit("generated fixture invalid")
    env=os.environ.copy();env["PROTOOS_M01_SOURCE_SHA"]=a.source_sha;env["M01_CACHE_DIR"]=str(cache)
    buildcmd=[sys.executable,str(ROOT/"scripts/build.py"),"--mode","r10"]
    b=subprocess.run(buildcmd,cwd=ROOT,env=env,capture_output=True,text=True);(ev/"r10.build.stdout.log").write_text(b.stdout,encoding="utf-8");(ev/"r10.build.stderr.log").write_text(b.stderr,encoding="utf-8")
    if b.returncode:raise SystemExit(f"R10 build failed ({b.returncode}); see build logs")
    meta=json.loads((cache/"artifacts/build-result.json").read_text());image=Path(meta["artifact"])
    results=[]
    positive=run_qemu(q,image,FIXTURE,"positive",ev,a.timeout); serial=positive["serial"]
    markers=["R10|START","R10|LE|SUPPORTED-SUBSET|PASS","R10|OBJECTS|ALLOCATED|PASS","R10|COPY|INITIALIZED|PASS","R10|ZERO-FILL|PASS","R10|RELOCATIONS|APPLIED|PASS","R10|MAPPING|PRIVATE-USER-RANGE|PASS","R10|PERMISSIONS|CODE-RX-DATA-RW-NX|PASS","R10|RELOCATIONS|VERIFIED|PASS","R10|ENTRY|VALIDATED-NOT-EXECUTED|PASS","R10|APP|EXECUTION|NOT-STARTED","R10|CLEANUP|NO-LEAK|PASS","R10|RESULT|PASS"]
    positive_ok=not positive["timed_out"] and positive["exit_code"]==EXIT and all(serial.count(m)==1 for m in markers) and serial.index("R10|START")<serial.index("R10|RESULT|PASS") and "R10|FAIL|" not in serial
    results.append({"case":"positive","pass":positive_ok,**positive})
    (ev/"positive.fixture.bin").write_bytes(raw)
    if not positive_ok:raise SystemExit("R10 positive QEMU acceptance failed")
    for name in ("bad-signature","truncated","object-reference","object-overlap","relocation-destination","relocation-target","offset16","allocation-limit","non-executable-entry"):
        data,expected=mutate(name,raw);spec=ev/f"{name}.fixture.bin";spec.write_bytes(data)
        result=run_qemu(q,image,spec,name,ev,a.timeout);text=result["serial"]
        marker=f"R10|ERROR|{expected}"
        ok=not result["timed_out"] and result["exit_code"]==EXIT and text.count(marker)==1 and text.count("R10|REJECT|NO-ALLOCATION|PASS")==1 and text.count("R10|RESULT|PASS")==1 and "R10|FAIL|" not in text and "R10|OBJECTS|COUNT|" not in text
        results.append({"case":name,"expected_error":expected,"pass":ok,**result})
        if not ok:raise SystemExit(f"R10 {name} negative control failed; expected {marker}; serial={text!r}")
    failcmd=[sys.executable,str(ROOT/"scripts/build.py"),"--mode","r10-fail-after-acquire"]
    fb=subprocess.run(failcmd,cwd=ROOT,env=env,capture_output=True,text=True);(ev/"cleanup.build.stdout.log").write_text(fb.stdout,encoding="utf-8");(ev/"cleanup.build.stderr.log").write_text(fb.stderr,encoding="utf-8")
    if fb.returncode:raise SystemExit("R10 cleanup injection build failed")
    fmeta=json.loads((cache/"artifacts/build-result.json").read_text());fimage=Path(fmeta["artifact"])
    cleanup=run_qemu(q,fimage,FIXTURE,"cleanup",ev,a.timeout); ct=cleanup["serial"]
    cleanup_ok=not cleanup["timed_out"] and cleanup["exit_code"]==EXIT and ct.count("R10|NEGATIVE|CLEANUP|NO-LEAK|PASS")==1 and ct.count("R10|RESULT|PASS")==1 and "R10|FAIL|" not in ct
    results.append({"case":"mapped-cleanup","pass":cleanup_ok,**cleanup})
    summary={"schema":"protoos-r10-qemu-v1","source_sha":a.source_sha,"environment":"native Windows / QEMU 11.1 experimental acceptance evidence","qemu_version":qv,"fixture_sha256":hashlib.sha256(raw).hexdigest(),"positive_image_sha256":meta["artifact_sha256"],"cleanup_image_sha256":fmeta["artifact_sha256"],"result":"PASS" if all(r["pass"] for r in results) else "FAIL","results":results}
    (ev/"summary.json").write_text(json.dumps(summary,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    if not cleanup_ok:raise SystemExit("R10 mapped cleanup acceptance failed")
    print(f"R10 QEMU suite: PASS; {len(results)} cases; QEMU {qv}; evidence {ev}")

if __name__=="__main__":main()
