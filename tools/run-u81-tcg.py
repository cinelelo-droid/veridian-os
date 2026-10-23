#!/usr/bin/env python3
"""Five native terminal workflows with physical input and original pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u80-tcg');base=u.base
portal=u.u.u
ROOT=Path(__file__).resolve().parents[1]
MODULES=['terminal_memory','terminal_reader','terminal_suite','terminal_suite_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u81-tcg.py','tools/check-u81-host.py','tools/check-u81-stack.py','kernel/tests/r01a-host/fixtures/u81_terminal.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u81-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'terminal-workflows-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U81',scenario='native-terminal-workflows',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U81' or d.get('scenario')!='native-terminal-workflows' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U81 requires the five current workflows and all observer/model sources')
 u.validate(dict(d,lane='U80',scenario='native-desktop-personalization'),run)
def exercise(session,records):
 from PIL import Image
 import u71_physical_input as physical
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
 def tool(query,mode,already=False):
  start=tap('esc')if already else tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query=',start)
  text(query,lambda n:f'[WORKBENCH] mode=0 query={query[:n]} selected=0'.encode())
  start=tap('ret');wait(f'[WORKBENCH] mode={mode} query='.encode(),start)
 def mask(font,x,y,value,ink='ink',bg='paper'):return(font,x,y,value,colours[ink],colours[bg])
 def title(value):return mask('ui-sans',128,118,value)
 def capture(name,masks):
  move(779,420);move(780,420);portal.u57.capture(qmp,run,records,name,position,[],colours)
  frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
  for font,x,y,value,ink,bg in masks:
   portal.u57.verify_text(frame,font,x,y,value,ink,bg);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=bg))
  records[-1].update(suite_glyphs_verified=verified,palette=colours)
 try:
  app('f7');text('keep',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,'echo u81',[r'\nu81\n'])
  tool('comandos',58)
  wait(b'[TERMINAL_FLOW] history=1 saved=0 marks=0 capture=0 staged=0',0)
  capture('command-history',[title('Terminal: historico de comandos'),mask('ui-sans',136,214,'echo u81','paper','accent')])
  start=click(268,416);wait(b'[TERMINAL_FLOW] history=1 saved=1 marks=0 capture=0 staged=0',start)
  start=click(400,472);wait(b'[WORKBENCH] mode=59 query=',start)
  capture('saved-commands',[title('Terminal: biblioteca de comandos'),mask('ui-sans',136,246,'echo u81','paper','accent'),mask('ui-sans',136,264,'echo u81','paper','accent')])
  tool('compor',60,True)
  argument='u81; ok';text(argument,lambda n:f'[TERMINAL_INPUT] text={argument[:n]} value= ready=0'.encode())
  start=click(134,416);wait(b"[TERMINAL_INPUT] text=u81; ok value=echo 'u81; ok' ready=1",start)
  capture('literal-composer',[title('Terminal: compor comandos'),mask('ui-sans',136,214,'echo','paper','accent'),mask('ui-sans',128,378,"echo 'u81; ok'")])
  start=click(400,416);wait(b'[TERMINAL_FLOW] history=1 saved=2 marks=0 capture=0 staged=0',start)
  start=click(554,472);wait(b'[TERMINAL_FLOW] history=1 saved=2 marks=0 capture=0 staged=1',start)
  # Staging does not press Enter: history still has only the seed command.
  before_enter=len(session.data);start=tap('ret');session.expect(b'u81; ok',start,180);session.expect(b'veridian> ',start,180)
  response=session.data[before_enter:].decode(errors='replace').replace('\r','');assert '\nu81; ok\n' in response,response
  app('f4');wait(b'[TERMINAL_FLOW] history=2 saved=2 marks=0 capture=0 staged=1',start)
  tool('capturar',61)
  wait(b'[TERMINAL_FLOW] history=2 saved=2 marks=0 capture=1 staged=1',start)
  capture('output-capture',[title('Terminal: capturar saida'),mask('ui-sans',136,208,"veridian> echo 'u81; ok'"),mask('ui-sans',136,226,'u81; ok'),mask('ui-sans',136,244,'veridian>')])
  start=click(400,416);wait(b'[TERMINAL_FLOW] history=2 saved=2 marks=1 capture=1 staged=1',start)
  start=click(268,416);wait(b'[WORKBENCH] mode=61 query= selected=0 value=none result= status=Captura copiada para uma nova nota.',start)
  capture('capture-new-note',[title('Terminal: capturar saida'),mask('ui-sans',128,444,'Captura copiada para uma nova nota.')])
  tool('marc',62,True)
  capture('output-bookmark',[title('Terminal: marcadores de saida'),mask('ui-sans',136,214,'Captura','paper','accent'),mask('ui-sans',136,232,"veridian> echo 'u81; ok'",'paper','accent')])
  start=tap('ret');wait(b'[TERMINAL_FLOW] history=2 saved=2 marks=1 capture=1 staged=1',start)
  start=app('f7');wait(b'[NOTEBOOK] active=1 documents=2',start);capture('captured-note',[mask('terminal-mono',64,212,"veridian> echo 'u81; ok'")])
  start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start)
  capture('original-note',[mask('terminal-mono',64,212,'keep')])
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,'echo Terminal-ok',[r'\nTerminal-ok\n'])
  records.append({'native_terminal_workflows_complete':True,'implementation_groups':5,'history_after_explicit_enter':2,'saved_commands':2,'staged_without_enter':1,'literal_argument_output':'u81; ok','captured_new_note':True,'original_note_preserved':'keep','bookmark_jump':True,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3. RAM/session only. Host tests cover stale identities/captures, capacity, batch refusals and both themes.'})
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=portal.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U81',description=__doc__,validate_image=validate,session_type=portal.prompt.Session)
