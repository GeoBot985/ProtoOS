import json,socket,sys,time,pathlib,datetime
port=int(sys.argv[1]); limit=float(sys.argv[2]); out=pathlib.Path(sys.argv[3]); screen=pathlib.Path(sys.argv[4]); mem=pathlib.Path(sys.argv[5])
started=time.monotonic(); deadline=started+limit; time.sleep(limit)
s=socket.create_connection(('127.0.0.1',port),timeout=8); f=s.makefile('rwb',buffering=0)
def read():
 while True:
  line=f.readline()
  if not line: raise EOFError('QMP closed')
  obj=json.loads(line)
  if 'event' not in obj:return obj
def cmd(name,args=None):
 f.write((json.dumps({'execute':name,'arguments':args or {}})+'\r\n').encode()); return read()
greeting=read(); cmd('qmp_capabilities')
results=[]
results.append(('screendump',cmd('human-monitor-command',{'command-line':f'screendump {screen}'})))
results.append(('info_registers',cmd('human-monitor-command',{'command-line':'info registers'})))
results.append(('memory_dump',cmd('human-monitor-command',{'command-line':f'pmemsave 0 1048576 {mem}'})))
results.append(('status',cmd('query-status')))
actual=time.monotonic()-started
cmd('quit')
obj={'event':'host_watchdog_expired','limit_seconds':limit,'watchdog_elapsed_seconds':actual,'utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'qmp_greeting':greeting,'captures':results}
out.write_text(json.dumps(obj,indent=2)+'\n',encoding='utf-8'); s.close()
