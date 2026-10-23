#!/usr/bin/env python3
"""Five native file workflows through the existing readers and mutation worker."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u78-tcg');base=u.base
ROOT=Path(__file__).resolve().parents[1]
MODULES=['recent_documents','file_jobs','file_workflows','file_workflows_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u79-tcg.py','tools/check-u79-host.py','tools/check-u79-stack.py','kernel/tests/r01a-host/fixtures/u79_file_workflows.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u79-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'file-workflows-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U79',scenario='native-file-workflows',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U79' or d.get('scenario')!='native-file-workflows' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U79 requires the five current workflows and all observer/model sources')
 u.validate(dict(d,lane='U78',scenario='native-desktop-portal'),run)
def exercise(session,records):
 from PIL import Image
 import u71_physical_input as physical
 session.expect(b'[CONSOLE] wide-integer selfcheck PASS cases=8',0,180)
 session.expect(b'[DESKTOP] report complete',0,180)
 run=Path(session.log.name).parent;qmp=u.u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];colours=u.palette(0);batches=[]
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
 def tool(query,mode,already=False):
  start=tap('esc')if already else tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query=',start)
  text(query,lambda n:f'[WORKBENCH] mode=0 query={query[:n]} selected=0'.encode())
  start=tap('ret');wait(f'[WORKBENCH] mode={mode} query='.encode(),start)
 def mask(font,x,y,value,ink='ink',bg='paper'):return(font,x,y,value,colours[ink],colours[bg])
 def title(value):return mask('ui-sans',128,118,value)
 def capture(name,masks):
  move(779,420);move(780,420);u.u57.capture(qmp,run,records,name,position,[],colours)
  frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
  for font,x,y,value,ink,bg in masks:
   u.u57.verify_text(frame,font,x,y,value,ink,bg);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=bg))
  records[-1].update(suite_glyphs_verified=verified,palette=colours)
 try:
  app('f7');text('a',lambda n:b'[NOTES] visible bytes=1 cursor=1')
  start=tap('t',('ctrl',));wait(b'[NOTES] visible bytes=0 cursor=0',start)
  text('b',lambda n:b'[NOTES] visible bytes=1 cursor=1')
  tool('guardar copias',50)
  capture('save-all-plan',[title('Notas: guardar copias de todas'),mask('ui-sans',136,172,'notas','paper','accent')])
  start=tap('ret');wait(b'[WORKBENCH] mode=52 query=',start)
  capture('jobs-ready',[title('Sistema: operacoes de ficheiros'),mask('ui-sans',136,212,'notas-1.txt','paper','accent'),mask('ui-sans',532,212,'Por iniciar','paper','accent')])
  start=tap('ret');wait(b'[JOBS] count=2 active=0 paused=0 running=0 done=2 failed=0 waiting=0',start,240)
  capture('notes-saved',[title('Sistema: operacoes de ficheiros'),mask('ui-sans',532,212,'Concluido','paper','accent'),mask('ui-sans',532,258,'Concluido','ink','menu')])
  tool('guardar copias',50,True);start=tap('ret');wait(b'[WORKBENCH] mode=52 query=',start)
  start=tap('ret');wait(b'[JOBS] count=2 active=0 paused=0 running=0 done=0 failed=1 waiting=1',start,240)
  capture('existing-destination',[title('Sistema: operacoes de ficheiros'),mask('ui-sans',532,212,'Falhou','paper','accent'),mask('ui-sans',136,230,'exists','paper','accent')])
  start=tap('ret');wait(b'[JOBS] count=2 active=0 paused=0 running=0 done=0 failed=2 waiting=0',start,240)
  app('f2');start=click(60,200);wait(b'[FILES] visible root=tmp: entries=2 status=ready',start,240)
  tool('copiar varios',51)
  start=tap('spc');wait(b'[FILEFLOW] recent=2 filter=0 marked=1',start)
  start=tap('down');wait(b'[WORKBENCH] mode=51 query= selected=1',start)
  start=tap('spc');wait(b'[FILEFLOW] recent=2 filter=0 marked=2',start)
  capture('copy-selection',[title('Ficheiros: copiar varios'),mask('ui-sans',212,230,'Selecionado','ink','menu'),mask('ui-sans',212,276,'Selecionado','paper','accent')])
  start=tap('ret');wait(b'[WORKBENCH] mode=52 query=',start)
  start=tap('ret');wait(b'[JOBS] count=2 active=0 paused=0 running=0 done=2 failed=0 waiting=0',start,240)
  capture('copies-complete',[title('Sistema: operacoes de ficheiros'),mask('ui-sans',532,212,'Concluido','paper','accent'),mask('ui-sans',532,258,'Concluido','ink','menu')])
  tool('biblioteca recente',49,True)
  text('c-notas-1',lambda n:f'[WORKBENCH] mode=49 query={"c-notas-1"[:n]} selected=0'.encode())
  start=click(134,416);wait(b'[FILEFLOW] recent=4 filter=0 marked=2',start)
  start=click(268,416);wait(b'[FILEFLOW] recent=4 filter=0 marked=2',start)
  capture('document-library',[title('Documentos: biblioteca recente'),mask('ui-sans',136,212,'c-notas-1.txt','paper','accent'),mask('ui-sans',192,230,'Markdown','paper','accent'),mask('ui-sans',534,212,'Fixo','paper','accent')])
  start=tap('ret');wait(b'[FILES] preview name=c-notas-1.txt bytes=1 captured=1 page=0 mode=text status=ready',start,240)
  start=click(50,344);wait(b'[WORKBENCH] mode=48 query= selected=1',start)
  capture('open-with',[title('Ficheiros: abrir com'),mask('ui-sans',136,172,'c-notas-1.txt','ink','menu'),mask('ui-sans',136,258,'Markdown','paper','accent')])
  start=tap('ret');wait(b'[WORKBENCH] mode=5 query=',start)
  wait(b'[NOTES] visible bytes=1 cursor=0',start)
  capture('opened-markdown',[title('Notas: pre-visualizar Markdown'),mask('terminal-mono',176,210,'a')])
  app('f4');u.u55.u54.u53.u51.checked_command(session,records,'echo Files-ok',[r'\nFiles-ok\n'])
  records.append({'native_file_workflows_complete':True,'implementation_groups':5,'saved':['tmp:notas-1.txt','tmp:notas-2.txt'],'copied':['tmp:c-notas-1.txt','tmp:c-notas-2.txt'],'existing_destinations_refused':2,'automatic_retry':False,'fresh_reread':'tmp:c-notas-1.txt','opened_reader':'Markdown','opened_bytes':'a','physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3. Files and metadata remain in RAM/session. Host models cover pause/cancel while a request is admitted.'})
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=u.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U79',description=__doc__,validate_image=validate,session_type=u.prompt.Session)
