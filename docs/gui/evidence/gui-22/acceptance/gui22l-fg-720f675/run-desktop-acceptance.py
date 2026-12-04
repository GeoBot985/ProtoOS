import json, os, re, shutil, socket, struct, subprocess, sys, time, zlib
from pathlib import Path
sys.path.insert(0, str(Path('kernel/scripts').resolve()))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version, qemu_path_arg
from verify_gui21_qemu import resolve_nasm
root=Path.cwd(); ev=root/'docs/gui/evidence/gui-22/acceptance/gui22l-fg-720f675'; ev.mkdir(parents=True,exist_ok=True); (ev/'fixtures').mkdir(exist_ok=True)

def convert_ppm_to_png(source, destination):
 data=source.read_bytes()
 match=re.match(rb'P6\s+(\d+)\s+(\d+)\s+255\s',data)
 if not match: raise RuntimeError('QEMU screen capture is not a P6/255 PPM')
 width,height=map(int,match.groups()); pixels=data[match.end():]
 if len(pixels)!=width*height*3: raise RuntimeError('QEMU screen capture dimensions do not match its payload')
 def chunk(kind,payload): return struct.pack('>I',len(payload))+kind+payload+struct.pack('>I',zlib.crc32(kind+payload)&0xffffffff)
 rows=b''.join(b'\0'+pixels[y*width*3:(y+1)*width*3] for y in range(height))
 png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',width,height,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(rows,9))+chunk(b'IEND',b'')
 destination.write_bytes(png)
env=os.environ.copy(); env.update(PROTOOS_NATIVE_WINDOWS='1', RUSTUP_TOOLCHAIN='nightly-2026-11-08', PROTOOS_M01_SOURCE_SHA='720f675af0554e9641ac00ac5abb7ae0576ae2cf', M01_CACHE_DIR=str(root/'target/gui22l-fg-build'))
qemu=qemu_path(); ver=verify_qemu_version(qemu_version(qemu)); nasm=resolve_nasm(None)
for name, cmd in [('fat', [sys.executable,'tools/retro/generate_gui21_fat.py','--output',str(ev/'fixtures/gui21-fat16.img'),'--manifest',str(ev/'fixtures/gui21-fat16.json')]), ('fixture',[sys.executable,'tools/retro/generate_gui22_fixture.py','--output',str(ev/'fixtures/gui22-desktop.fixture.le'),'--nasm',nasm,'--preemption-kind','3'])]:
 p=subprocess.run(cmd,cwd=root,env=env,capture_output=True,text=True); (ev/f'{name}-generation.stdout.log').write_text(p.stdout); (ev/f'{name}-generation.stderr.log').write_text(p.stderr)
 if p.returncode: raise SystemExit(f'{name} generation failed: {p.stderr}')
image=Path(env['M01_CACHE_DIR'])/'artifacts/m01-bios.img'; shutil.copy2(image,ev/'m01-bios.img')
serial=ev/'desktop.serial.log'; out=ev/'desktop.qemu.stdout.log'; err=ev/'desktop.qemu.stderr.log'
with socket.socket() as s: s.bind(('127.0.0.1',0)); port=s.getsockname()[1]
command=[qemu,'-machine','pc-i440fx-8.2','-accel','tcg,thread=single','-cpu','qemu64','-smp','1,maxcpus=1','-m','256M','-display','none','-vga','std','-monitor','none','-qmp',f'tcp:127.0.0.1:{port},server=on,wait=off','-serial',f'file:{qemu_path_arg(serial)}','-nic','none','-no-reboot','-snapshot','-device','isa-debug-exit,iobase=0xf4,iosize=0x04','-drive',f'format=raw,file={qemu_path_arg(image)},if=ide','-drive',f'format=raw,file={qemu_path_arg(ev/"fixtures/gui21-fat16.img")},if=ide','-fw_cfg','name=opt/org.protoos/application,file='+qemu_path_arg(ev/'fixtures/gui22-desktop.fixture.le')]
(ev/'qemu-command.json').write_text(json.dumps(command,indent=2)+'\n'); (ev/'qemu-version.txt').write_text(ver+'\n'); (ev/'nasm-path.txt').write_text(nasm+'\n')
with out.open('wb') as so, err.open('wb') as se:
 proc=subprocess.Popen(command,cwd=root,env=env,stdout=so,stderr=se)
 sock=None
 try:
  deadline=time.monotonic()+35
  while time.monotonic()<deadline:
   if serial.exists():
    txt=serial.read_text(errors='replace')
    if 'GUI22|DESKTOP|BOUNDS|HEIGHT|' in txt and 'GUI22|DESKTOP|OUTPUT|BYTES|' in txt: break
   if proc.poll() is not None: raise RuntimeError(f'QEMU exited {proc.returncode} before windows/output')
   time.sleep(.1)
  else: raise TimeoutError('desktop windows/output did not become ready')
  sock=socket.create_connection(('127.0.0.1',port),timeout=10); sock.settimeout(5); buf=b''
  def line():
   nonlocal_dummy=None
   global buf
   while b'\n' not in buf: buf+=sock.recv(65536)
   a,buf=buf.split(b'\n',1); return json.loads(a)
  greet=line()
  def cmdq(name,args=None,i=1):
   global buf
   v={'execute':name,'id':i}
   if args:v['arguments']=args
   sock.sendall(json.dumps(v).encode()+b'\r\n')
   while True:
    a=line()
    if a.get('id')==i:
     if 'error' in a: raise RuntimeError(a['error'])
     return a
  cmdq('qmp_capabilities',i=1)
  txt=serial.read_text(errors='replace')
  # Each bounds field is emitted in context/x/y/width/height order.
  vals=[int(x,16) for x in re.findall(r'GUI22\|DESKTOP\|BOUNDS\|(?:CONTEXT|X|Y|WIDTH|HEIGHT)\|([0-9a-f]{16})',txt)]
  if len(vals)<10: raise RuntimeError(f'incomplete bounds: {vals}; serial_tail={txt[-1000:]!r}')
  bounds={}
  for j in range(0,10,5):
   c,x,y,w,h=vals[j:j+5]; bounds[c]=(x,y,w,h)
  (ev/'window-bounds.json').write_text(json.dumps(bounds,indent=2)+'\n')
  cmdq('human-monitor-command',{'command-line':f'screendump {qemu_path_arg(ev/"desktop-windows.ppm")}'},i=50)
  convert_ppm_to_png(ev/'desktop-windows.ppm',ev/'desktop-windows.png')
  def qmp_events(events,i): return cmdq('input-send-event',{'events':events},i)
  pointer=[640,360]
  def click(x,y,base=10):
   global pointer
   dx=x-pointer[0]; dy=y-pointer[1]; i=base
   while dx or dy:
    sx=max(-80,min(80,dx)); sy=max(-80,min(80,dy))
    events=[]
    if sx: events.append({'type':'rel','data':{'axis':'x','value':sx}})
    if sy: events.append({'type':'rel','data':{'axis':'y','value':sy}})
    qmp_events(events,i); i+=1; dx-=sx; dy-=sy
   qmp_events([{'type':'btn','data':{'button':'left','down':True}}],i); i+=1
   qmp_events([{'type':'btn','data':{'button':'left','down':False}}],i)
   pointer[:]=[x,y]
  # Topmost window closes first; verify ownership and timer-side cleanup after each click.
  for c, base in [(1,100),(0,200)]:
   x,y,w,h=bounds[c]; target=(x+w-15,y+13)
   click(*target,base=base)
   deadline=time.monotonic()+12
   while time.monotonic()<deadline:
    txt=serial.read_text(errors='replace')
    if txt.count('GUI22|DESKTOP|OWNER-CLOSE|WINDOW|')>= (2 if c==0 else 1) and f'GUI22|CONTEXT|KERNEL-TERMINATED|{c:016x}' in txt: break
    if proc.poll() is not None: raise RuntimeError(f'QEMU exited {proc.returncode} during close {c}')
    time.sleep(.1)
   else: raise TimeoutError(f'close of context {c} not handled; tail={txt[-2500:]}')
  deadline=time.monotonic()+12
  while time.monotonic()<deadline:
   txt=serial.read_text(errors='replace')
   if 'GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS' in txt: break
   time.sleep(.1)
  else: raise TimeoutError('runtime did not quiesce')
  # Preserve the full observed transcript before stopping QEMU.
  (ev/'desktop.validation.json').write_text(json.dumps({'source_sha':env['PROTOOS_M01_SOURCE_SHA'],'qemu_version':ver,'nasm':nasm,'qemu_command':command,'bounds':bounds,'context_close_order':[1,0],'result':'PASS'},indent=2)+'\n')
  print(txt[-6000:])
 finally:
  if sock:
   try: cmdq('quit',i=500)
   except Exception: pass
   sock.close()
  try: proc.wait(timeout=5)
  except subprocess.TimeoutExpired: proc.kill(); proc.wait()
print('RESULT PASS')




