#!/usr/bin/env python3
"""Five native process diagnostic workflows with physical input and original pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u82-tcg');base=u.base
portal=u.portal
ROOT=Path(__file__).resolve().parents[1]
MODULES=['process_compare','process_journal','process_report','process_suite','process_suite_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u83-tcg.py','tools/check-u83-host.py','tools/check-u83-stack.py','kernel/tests/r01a-host/fixtures/u83_processes.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u83-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'process-diagnostics-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U83',scenario='native-process-diagnostics',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U83' or d.get('scenario')!='native-process-diagnostics' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U83 requires the five current workflows and all observer/model sources')
 u.validate(dict(d,lane='U82',scenario='native-structured-editing'),run)
def exercise(session,records):
 from PIL import Image
 import u71_physical_input as physical
 import re
 session.expect(b'[CONSOLE] wide-integer selfcheck PASS cases=8',0,180)
 session.expect(b'[DESKTOP] report complete',0,180)
 run=Path(session.log.name).parent;qmp=portal.u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];colours=portal.palette(0);batches=[]
 def wait(marker,start,seconds=180):
  at=session.expect(marker,start,seconds);session.expect(b'[DESKTOP] report complete',at,seconds);return at
 def tap(key,modifiers=()):
  start=len(session.data)
  for m in modifiers:qmp.key(m,True)
  qmp.tap(key)
  for m in reversed(modifiers):qmp.key(m,False)
  return start
 def move(x,y):
  while position!=[x,y]:
   dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
   qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]});position[0]+=dx;position[1]+=dy
   session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(),start,30)
 def click(x,y):
  move(x,y);start=len(session.data)
  for down in [True,False]:qmp.request('input-send-event',{'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
  return start
 def text(value,marker):
  previous=0
  for end,keys,cost in physical.batches(value):
   start=len(session.data)
   for key,shifted in keys:
    if shifted:qmp.key('shift',True)
    qmp.tap(key)
    if shifted:qmp.key('shift',False)
   wait(marker(end),start);batches.append({'logical_characters':end-previous,'shifted_characters':sum(int(s)for _,s in keys),'set2_bytes_upper_bound':cost});previous=end
 def app(key):
  start=tap(key);wait(b'[SUITE] space=1 panel=0',start);return start
 def tool(query,mode,already=False,star=False):
  start=tap('esc')if already else tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query=',start)
  text(query,lambda n:f'[WORKBENCH] mode=0 query={query[:n]} selected=0'.encode())
  if star:
   start=tap('d',('ctrl',));wait(b'[COMMAND_INDEX] capacity=128 favorites_hi=4',start)
  start=tap('ret');wait(f'[WORKBENCH] mode={mode} query='.encode(),start)
 def mask(font,x,y,value,ink='ink',bg='paper'):return(font,x,y,value,colours[ink],colours[bg])
 def title(value):return mask('ui-sans',128,118,value)
 def capture(name,masks):
  move(779,420);move(780,420);portal.u57.capture(qmp,run,records,name,position,[],colours)
  frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
  for font,x,y,value,ink,bg in masks:
   portal.u57.verify_text(frame,font,x,y,value,ink,bg);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=bg))
  records[-1].update(suite_glyphs_verified=verified,palette=colours)
 def query_pid(pid):
  value=f'pid:{pid}';text(value,lambda n:f' input={value[:n]} error='.encode())
 try:
  app('f7');text('keep',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  app('f4');response=portal.u55.u54.u53.u51.checked_command(session,records,'run --background hello',r'job %(\d+) pid=(\d+) background')
  job,pid=map(int,re.search(r'job %(\d+) pid=(\d+) background',response).groups())
  start=app('f3');wait(b'[PROCESS_DIAG] ready=1',start)
  tool('inspetor',68);query_pid(pid);start=tap('ret');wait(f' detail=1 selected={pid} input=pid:{pid} error=none'.encode(),start)
  capture('process-inspector',[title('Processos: inspetor detalhado'),mask('ui-sans',280,242,'hello'),mask('ui-sans',280,274,str(pid)),mask('ui-sans',280,306,'Ativo')])
  start=click(268,416);wait(b'[WORKBENCH] mode=70 query=',start);wait(b' watch=1 alerts=0',start)
  capture('watching-live',[title('Processos: acompanhamento'),mask('ui-sans',136,246,'hello','paper','accent'),mask('ui-sans',136,264,'Ativo','paper','accent'),mask('ui-sans',472,264,'Sem alerta','paper','accent')])
  start=click(400,472);wait(b'[WORKBENCH] mode=69 query=',start)
  start=click(134,416);wait(b' base=1 watch=1 alerts=0',start)
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,f'kill {pid}',rf'killed pid={pid}')
  app('f3');start=click(658,114);wait(b' base=1 watch=1 alerts=1',start)
  tool('processos comp',69);start=click(268,416);wait(b' compared=1 changes=',start)
  query_pid(pid)
  capture('process-differences',[title('Processos: comparar capturas'),mask('ui-sans',136,246,'hello','paper','accent'),mask('ui-sans',136,264,'Ativo','paper','accent'),mask('ui-sans',332,264,'Interrompido','paper','accent')])
  start=click(400,416);wait(b'[WORKBENCH] mode=70 query=',start)
  capture('watching-alert',[title('Processos: acompanhamento'),mask('ui-sans',136,264,'Interrompido','paper','accent'),mask('ui-sans',472,264,'Alerta','paper','accent')])
  tool('alteracoes',71,True);query_pid(pid)
  capture('process-history',[title('Processos: historico de alteracoes'),mask('ui-sans',136,246,'hello','paper','accent'),mask('ui-sans',136,264,'Ativo','paper','accent'),mask('ui-sans',332,264,'Interrompido','paper','accent')])
  start=click(400,472);wait(b'[WORKBENCH] mode=72 query=',start)
  start=tap('down');wait(b'[WORKBENCH] mode=72 query= selected=1',start);query_pid(pid)
  start=click(134,416);wait(b' plan=1',start)
  capture('diagnostic-preview',[title('Processos: relatorios de diagnostico'),mask('ui-sans',136,232,'VERIDIAN PROCESSOS 1'),mask('ui-sans',136,250,'Pagina de processos filtrada'),mask('ui-sans',136,322,f'pid={pid} Interrompido codigo=0 nome=hello')])
  start=click(268,416);wait(b'status=Relatorio copiado para uma nova nota.',start)
  start=app('f7');wait(b'[NOTEBOOK] active=1 documents=2',start)
  capture('diagnostic-note',[mask('terminal-mono',64,212,'VERIDIAN PROCESSOS 1'),mask('terminal-mono',64,228,'Pagina de processos filtrada'),mask('terminal-mono',64,292,f'pid={pid} Interrompido codigo=0 nome=hello')])
  start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start);wait(b'[NOTES] visible bytes=4 cursor=4',start)
  capture('original-note',[mask('terminal-mono',64,212,'keep')])
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,f'wait -t 1s %{job}',rf'wait pid={pid} killed code=0')
  portal.u55.u54.u53.u51.checked_command(session,records,'echo Processes-ok',[r'\nProcesses-ok\n'])
  records.append({'native_process_diagnostics_complete':True,'implementation_groups':5,'owned_background_pid':pid,'owned_job':job,'inspector_live_identity':True,'pinned_reference':True,'killed_only_owned_test_job':True,'observed_transition':'Ativo > Interrompido','watch_alert':True,'journal_transition':True,'paged_sealed_report':True,'exported_new_note':True,'original_note_preserved':'keep','acknowledged_owned_child':True,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3, light theme. Manual complete PM LIST observations. No CPU/memory utilization claim. RAM/session only.'})
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=portal.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U83',description=__doc__,validate_image=validate,session_type=portal.prompt.Session)
