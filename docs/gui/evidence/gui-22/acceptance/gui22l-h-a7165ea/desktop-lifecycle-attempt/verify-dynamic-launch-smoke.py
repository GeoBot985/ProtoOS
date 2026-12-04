import json, os, re, socket, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, str(Path('kernel/scripts').resolve()))
from protoos_native_toolchain import qemu_path, qemu_path_arg
root=Path.cwd(); ev=root/'docs/gui/evidence/gui-22/acceptance/gui22l-h-uncommitted'
image=root/'target/gui22l-h-build/artifacts/m01-bios.img'; app=ev/'gui22-desktop.fixture.le'; serial=ev/'dynamic.serial.log'
with socket.socket() as s: s.bind(('127.0.0.1',0)); port=s.getsockname()[1]
serial.unlink(missing_ok=True); qemu=qemu_path(); command=[qemu,'-machine','pc-i440fx-8.2','-accel','tcg,thread=single','-cpu','qemu64','-smp','1,maxcpus=1','-m','256M','-display','none','-vga','std','-monitor','none','-qmp',f'tcp:127.0.0.1:{port},server=on,wait=off','-serial',f'file:{qemu_path_arg(serial)}','-nic','none','-no-reboot','-snapshot','-drive',f'format=raw,file={qemu_path_arg(image)},if=ide','-fw_cfg',f'name=opt/org.protoos/application,file={qemu_path_arg(app)}']
(ev/'qemu-command.json').write_text(json.dumps(command,indent=2)+'\n')
out=(ev/'dynamic.qemu.stdout.log').open('wb'); err=(ev/'dynamic.qemu.stderr.log').open('wb'); proc=subprocess.Popen(command,stdout=out,stderr=err,cwd=root)
sock=None
try:
 deadline=time.monotonic()+45
 while time.monotonic()<deadline:
  text=serial.read_text(errors='replace') if serial.exists() else ''
  if 'GUI22|DESKTOP|DYNAMIC-LAUNCH|WAITING-FOR-USER|PASS' in text: break
  if proc.poll() is not None: raise RuntimeError(f'QEMU exited {proc.returncode}: {text[-3000:]}')
  time.sleep(.1)
 else: raise TimeoutError('desktop handoff did not become ready')
 sock=socket.create_connection(('127.0.0.1',port),timeout=10); sock.settimeout(5); buffer=b''
 def line():
  nonlocal_buffer=None
  global buffer
  while b'\n' not in buffer: buffer+=sock.recv(65536)
  raw,buffer=buffer.split(b'\n',1); return json.loads(raw)
 def cmd(name,args=None,i=1):
  global buffer
  sock.sendall((json.dumps({'execute':name,'arguments':args or {},'id':i})+'\r\n').encode())
  while True:
   result=line()
   if result.get('id')==i:
    if 'error' in result: raise RuntimeError(result['error'])
    return result
 line(); cmd('qmp_capabilities',i=1)
 pointer=[640,360]; req=10
 def pointer_state():
  text=serial.read_text(errors='replace')
  xs=re.findall(r'GUI22\|DESKTOP\|POINTER-STATE\|X\|([0-9a-f]+)',text)
  ys=re.findall(r'GUI22\|DESKTOP\|POINTER-STATE\|Y\|([0-9a-f]+)',text)
  count=min(len(xs),len(ys))
  return (int(xs[count-1],16),int(ys[count-1],16),count) if count else None
 def click(x,y,slow=False):
  global req,pointer
  observed=pointer_state()
  if observed: pointer[:]=[observed[0],observed[1]]
  dx=x-pointer[0]; dy=y-pointer[1]
  while dx or dy:
   # The PS/2 mouse reports signed 8-bit deltas; keep every QMP packet inside
   # that range so long cursor moves cannot wrap and miss title/menu controls.
   step=100
   sx=max(-step,min(step,dx)); sy=max(-step,min(step,dy)); events=[]
   if sx: events.append({'type':'rel','data':{'axis':'x','value':sx}})
   if sy: events.append({'type':'rel','data':{'axis':'y','value':sy}})
   cmd('input-send-event',{'events':events},req); req+=1; dx-=sx; dy-=sy
   time.sleep(.3 if slow else .18)
  # Allow the PS/2 queue to drain the final relative packet before the button
  # edge, especially while both protected contexts are consuming quanta.
  time.sleep(.8)
  time.sleep(.2)
  pointer[:]=[x,y]
  time.sleep(.2)
  cmd('input-send-event',{'events':[{'type':'btn','data':{'button':'left','down':True}}]},req); req+=1
  time.sleep(.2)
  cmd('input-send-event',{'events':[{'type':'btn','data':{'button':'left','down':False}}]},req); req+=1
  time.sleep(.2)
 def open_item(index,expected_marker=None):
  global req
  text=serial.read_text(errors='replace'); h=int(re.findall(r'GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)',text)[-1],16)
  opened_menu=False
  for _ in range(5):
   opens=text.count('GUI|START_MENU|OPEN|PASS')
   click(54,h-20)
   deadline=time.monotonic()+4
   while time.monotonic()<deadline:
    text=serial.read_text(errors='replace')
    if text.count('GUI|START_MENU|OPEN|PASS')>opens:
     opened_menu=True; break
    time.sleep(.05)
   if opened_menu: break
  if not opened_menu: raise RuntimeError('QMP did not open the desktop Start menu')
  opened=text.count('GUI|APP|OPENED|')
  menu_y=h-40-(12*30+14)
  for attempt in range(4):
   click(112,menu_y+6+index*30+20)
   deadline=time.monotonic()+4
   while time.monotonic()<deadline:
    text=serial.read_text(errors='replace')
    if text.count('GUI|APP|OPENED|')>opened: return
    if expected_marker and expected_marker in text: return
    time.sleep(.1)
  raise RuntimeError(f'Start menu item {index} did not create its desktop window')
 def key(qcode):
  global req
  cmd('input-send-event',{'events':[{'type':'key','data':{'key':{'type':'qcode','data':qcode},'down':True}}]},req); req+=1
  time.sleep(.35)
  cmd('input-send-event',{'events':[{'type':'key','data':{'key':{'type':'qcode','data':qcode},'down':False}}]},req); req+=1
  time.sleep(.2)
 def close_context1(expected_terminations):
  # Re-focus the protected owner window in case a rejected launch or taskbar
  # interaction changed the active z-order before close delivery.
  click(1035,300,slow=True)
  for x,y in [(1037,153),(1032,153),(1042,153),(1037,158)]:
   click(x,y,slow=True); time.sleep(.15)
   deadline=time.monotonic()+3
   while time.monotonic()<deadline:
    text=serial.read_text(errors='replace')
    if text.count('GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001')>=expected_terminations: return text
    time.sleep(.1)
  raise TimeoutError(f'context 1 close did not reclaim resources after {expected_terminations} requested terminations')
 def wait_context1_turn(previous_count):
  deadline=time.monotonic()+20
  while time.monotonic()<deadline:
   text=serial.read_text(errors='replace')
   values=[int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)',text)]
   if max(values,default=0)>previous_count: return text
   if proc.poll() is not None: raise RuntimeError(f'QEMU exited before context 1 resumed: {text[-2000:]}')
   time.sleep(.1)
  raise TimeoutError('reused context 1 did not resume under the desktop scheduler')
 # Open native applications while the first protected context is computing,
 # then launch the second DOS Lab and exercise keyboard input on that owner.
 for index in [11,1,2,7,11]: open_item(index)
 # Verify that a third simultaneous protected launch is rejected before
 # deliberately focusing a task window for keyboard routing.
 open_item(11,'GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS')
 deadline=time.monotonic()+8
 while time.monotonic()<deadline:
  text=serial.read_text(errors='replace')
  if 'GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS' in text: break
  time.sleep(.05)
 else: raise RuntimeError('third simultaneous protected application was not rejected')
 text=serial.read_text(errors='replace')
 context_windows=[int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|DYNAMIC-LAUNCH\|WINDOW\|([0-9a-f]+)',text)]
 if len(context_windows)<2: raise RuntimeError(f'expected two owner-bound protected windows, got {context_windows}')
 context1_window=context_windows[1]
 # Explicitly focus the second protected window before sending keyboard input;
 # launching a window does not guarantee that the compositor transferred focus.
 click(1035,300)
 time.sleep(.25)
 # Route keyboard input before the rejected third launch can change focus.
 routed=False
 for _ in range(3):
  key('a')
  deadline=time.monotonic()+2
  while time.monotonic()<deadline:
   text=serial.read_text(errors='replace')
   if f'GUI22|DESKTOP|KEYBOARD-ROUTE|WINDOW|{context1_window:016x}' in text and 'GUI22|DESKTOP|KEYBOARD-ROUTE|APPLICATION|000000000000000d' in text:
    routed=True; break
   time.sleep(.05)
  if routed: break
 if not routed: raise RuntimeError('keyboard input was not routed to a protected DOS Lab window')
 deadline=time.monotonic()+90
 while time.monotonic()<deadline:
  text=serial.read_text(errors='replace')
  switches=max([int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|INVOLUNTARY-SWITCHES\|([0-9a-f]+)',text)],default=0)
  if text.count('GUI22|DESKTOP|DYNAMIC-LAUNCH|PASS')>=2 and 'GUI22|DESKTOP|OUTPUT|CONTEXT|0000000000000000' in text and 'GUI22|DESKTOP|OUTPUT|CONTEXT|0000000000000001' in text and switches>=200:
   values={context:[int(v,16) for v in re.findall(fr'GUI22\|DESKTOP\|PROGRESS\|CONTEXT-{context}\|([0-9a-f]+)',text)] for context in (0,1)}
   if values[0] and values[1] and max(values[0])>0 and max(values[1])>0: break
  if proc.poll() is not None: raise RuntimeError(f'QEMU exited during launch: {text[-3000:]}')
  time.sleep(.1)
 else: raise TimeoutError('dynamic dual-context desktop acceptance failed: '+text[-3500:])
 text=serial.read_text(errors='replace')
 cmd('human-monitor-command',{'command-line':f'screendump {qemu_path_arg(ev/"dynamic-desktop.ppm")}'},req); req+=1
 def progress_max(context,content):
  values=[int(v,16) for v in re.findall(fr'GUI22\|DESKTOP\|PROGRESS\|CONTEXT-{context}\|([0-9a-f]+)',content)]
  return max(values,default=0)
 overlap={'timer_transitions':max([int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|INVOLUNTARY-SWITCHES\|([0-9a-f]+)',text)],default=0),'context0_progress_max':progress_max(0,text),'context1_progress_max':progress_max(1,text),'context0_involuntary_switches':max([int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|INVOLUNTARY-SWITCHES\|([0-9a-f]+)',text)],default=0)}
 if overlap['timer_transitions']<200 or not overlap['context0_progress_max'] or not overlap['context1_progress_max']:
  raise RuntimeError(f'protected contexts did not demonstrate overlapping timer-driven progress: {overlap}')
 app_ids=[int(v,16) for v in re.findall(r'GUI\|APP\|IDENTITY\|APPLICATION\|([0-9a-f]+)',text)]
 for required in (3,4,8,13):
  if required not in app_ids: raise RuntimeError(f'desktop application id {required} was not observed')
 (ev/'dynamic-launch.validation.json').write_text(json.dumps({'result':'PASS','launch_method':'QMP mouse clicks through Start menu','applications_opened':['DOS Compatibility Lab','Calculator','Text Editor','File Explorer','DOS Compatibility Lab','DOS Compatibility Lab (rejected third)'],'application_ids_observed':app_ids,'keyboard_routed_to_application_id':13,'overlap':overlap,'markers':{'dynamic_launch':text.count('GUI22|DESKTOP|DYNAMIC-LAUNCH|PASS'),'third_rejected':text.count('GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS'),'context0_output':text.count('GUI22|DESKTOP|OUTPUT|CONTEXT|0000000000000000'),'context1_output':text.count('GUI22|DESKTOP|OUTPUT|CONTEXT|0000000000000001'),'timer_returns':text.count('GUI22|DESKTOP|QUANTUM-RETURN|CONTEXT|')}},indent=2)+'\n')
 if os.environ.get('PROTOOS_GUI22_SMOKE_ONLY')=='1': raise SystemExit(0)
 # Keep the three native applications open behind the protected windows, then
 # force-terminate context 1 while context 0 continues.
 bounds=[int(v,16) for v in re.findall(r'GUI\|APP\|BOUNDS\|([0-9a-f]{16})',text)]
 if len(bounds)<5: raise RuntimeError(f'expected five retained desktop window bounds, got {bounds}')
 text=close_context1(1)
 previous_context1_turns=progress_max(1,text)
 open_item(11)
 deadline=time.monotonic()+30
 while time.monotonic()<deadline:
  text=serial.read_text(errors='replace')
  if 'GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS' in text and text.count('GUI22|DESKTOP|LIFETIME|')>=3: break
  if proc.poll() is not None: raise RuntimeError(f'QEMU exited during slot reuse: {text[-3000:]}')
  time.sleep(.1)
 else: raise TimeoutError('cleaned protected slot did not relaunch from the desktop: '+text[-2500:])
 text=wait_context1_turn(previous_context1_turns)
 (ev/'slot-reuse.validation.json').write_text(json.dumps({'result':'PASS','terminated_context':1,'surviving_context':0,'relaunch_method':'QMP Start menu click','lifetime_markers':text.count('GUI22|DESKTOP|LIFETIME|'),'reused_slot_marker':text.count('GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS')},indent=2)+'\n')
 for cycle in range(2,21):
  text=close_context1(cycle)
  if cycle<20:
   previous_context1_turns=progress_max(1,text)
   open_item(11)
   deadline=time.monotonic()+30
   while time.monotonic()<deadline:
    text=serial.read_text(errors='replace')
    if text.count('GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS')>=cycle and text.count('GUI22|DESKTOP|LIFETIME|')>=cycle+2: break
    if proc.poll() is not None: raise RuntimeError(f'QEMU exited during lifecycle cycle {cycle}: {text[-2000:]}')
    time.sleep(.1)
   else: raise TimeoutError(f'fresh context did not launch during lifecycle cycle {cycle}')
   text=wait_context1_turn(previous_context1_turns)
 (ev/'twenty-cycle.validation.json').write_text(json.dumps({'result':'PASS','desktop_boots':1,'completed_launch_termination_cycles':20,'context_slot_reused':1,'surviving_context':0,'lifetime_ids_observed':text.count('GUI22|DESKTOP|LIFETIME|'),'window_open_events':text.count('GUI|APP|OPENED|'),'window_close_events':text.count('GUI|WINDOW|CLOSED|'),'owner_zero_after_cleanup':text.count('GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000'),'resource_cleanup_passes':text.count('GUI22|RESOURCE|CLEANUP|PASS')},indent=2)+'\n')
 if text.count('GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000')<20:
  raise RuntimeError('task frame ownership did not return to zero for all twenty slot-reuse cycles')
 # Reclaim the surviving first context too, then verify the timer and GUI22
 # runtime quiesce without changing the ordinary desktop kernel loop.
 click(284,700)
 close0_before=text.count('GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000')
 for x,y in [(1005,121),(1000,120),(1010,120),(1005,125)]:
  click(x,y); time.sleep(.15)
  deadline=time.monotonic()+3
  while time.monotonic()<deadline:
   text=serial.read_text(errors='replace')
   if text.count('GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000')>close0_before: break
   time.sleep(.1)
  if text.count('GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000')>close0_before: break
 else: raise TimeoutError('closing the surviving protected context did not reclaim its resources')
 deadline=time.monotonic()+2
 while time.monotonic()<deadline:
  text=serial.read_text(errors='replace')
  if 'GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS' in text: break
  time.sleep(.05)
 if 'GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS' not in text: raise RuntimeError('desktop protected runtime did not report quiescence')
 transitions=max([int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|TIMER-IRQ-COUNT\|([0-9a-f]+)',text)],default=0)
 time.sleep(.5); final_text=serial.read_text(errors='replace')
 final_irq_count=max([int(v,16) for v in re.findall(r'GUI22\|DESKTOP\|TIMER-IRQ-COUNT\|([0-9a-f]+)',final_text)],default=0)
 if final_irq_count!=transitions: raise RuntimeError('protected timer activity continued after both contexts terminated')
 (ev/'desktop-quiescence.validation.json').write_text(json.dumps({'result':'PASS','both_contexts_terminated':True,'runtime_quiescent':True,'timer_interrupts_after_quiescence':final_irq_count-transitions,'owner_zero_after_cleanup':final_text.count('GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000')},indent=2)+'\n')
 print(text[-5500:])
finally:
 if sock:
  try: cmd('quit',i=req+100)
  except Exception: pass
  sock.close()
 try: proc.wait(timeout=10)
 except subprocess.TimeoutExpired:
  proc.terminate(); proc.wait(timeout=5)
 out.close(); err.close()
