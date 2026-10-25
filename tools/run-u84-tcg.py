#!/usr/bin/env python3
"""Five native view-organisation workflows, observed through physical input and pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u83-tcg');base=u.base;portal=u.portal
ROOT=Path(__file__).resolve().parents[1]
MODULES=['view_arrangement','arrangement_history','layout_exchange','arrangement_suite','arrangement_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u84-tcg.py','tools/check-u84-host.py','tools/check-u84-stack.py','tools/check-u84-resources.py','kernel/tests/r01a-host/fixtures/u84_arrangements.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u84-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'arrangement-stack-budget.json')],check=True)
 with (run/'arrangement-resource-survey.json').open('w')as f:subprocess.run([sys.executable,str(ROOT/'tools/check-u84-resources.py')],stdout=f,check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U84',scenario='native-view-organisation',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U84'or d.get('scenario')!='native-view-organisation'or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U84 requires the five source-bound view workflows')
 if d['console_band']!=[1140,1340]or d['console_demand']>200:raise ValueError('U84 requires its disjoint200-slot preparation reserve')
 u.validate(dict(d,lane='U83',scenario='native-process-diagnostics'),run)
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
 def query(value):text(value,lambda n:f' input={value[:n]}'.encode())
 def applied(start,version):
  wait(b'status=Plano aplicado; modelos das aplicacoes preservados.',start);wait(f' version={version} records='.encode(),start)
 def undo(version,redo=False):
  start=click(400,472);wait(b'[WORKBENCH] mode=76 query=',start)
  start=click(400 if redo else 134,416);wait(f' plan={6 if redo else 5} version='.encode(),start)
  start=click(556,472);applied(start,version)
 try:
  app('f7');text('keep',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode());app('f1')
  tool('gestor de vistas',73);query('Notas');start=click(268,416);wait(b' plan=1 version=0',start)
  capture('manager-preview',[title('Ambiente: gestor de vistas'),mask('ui-sans',136,246,'Notas','paper','accent'),mask('ui-sans',136,264,'Aberta','paper','accent'),mask('ui-sans',332,264,'Minimizada','paper','accent')])
  start=click(556,472);applied(start,1);wait(b'[VIEW] app=7 space=1 state=2',start)
  undo(2)
  tool('mover vistas',74,True);query('Notas');start=tap('spc');wait(b' mask=32 dest=1 plan=0',start)
  start=click(400,416);wait(b' mask=32 dest=2 plan=0',start)
  start=click(134,416);wait(b' plan=2 version=2',start)
  start=click(556,472);applied(start,3);wait(b'[VIEW] app=7 space=2 state=1',start)
  capture('batch-applied',[title('Ambiente: mover vistas em lote'),mask('ui-sans',136,246,'Notas','paper','accent'),mask('ui-sans',340,246,'Aberta','paper','accent'),mask('ui-sans',204,264,'2','paper','accent')])
  undo(4)
  tool('planos de foco',75,True);query('Ajuda');start=click(556,416);wait(b' mask=0 dest=2 plan=0',start)
  start=tap('spc');wait(b' mask=8 dest=2 plan=0',start)
  start=click(134,416);wait(b' plan=3 version=4',start)
  start=click(556,472);applied(start,5);wait(b'[VIEW] app=7 space=1 state=2',start)
  start=click(268,472);wait(b' input=',start)
  capture('focus-applied',[title('Ambiente: planos de foco'),mask('ui-sans',136,246,'Terminal','paper','accent'),mask('ui-sans',340,246,'Minimizada','paper','accent')])
  undo(6)
  start=click(400,416);wait(b' plan=6 version=6',start)
  start=click(556,472);applied(start,7)
  capture('history-redo',[title('Ambiente: historico de disposicoes'),mask('ui-sans',224,238,'Foco'),mask('ui-sans',136,256,'Aplicada')])
  start=click(400,472);wait(b'[WORKBENCH] mode=77 query=',start)
  start=click(134,416);wait(b'status=Layout exportado para uma nova nota.',start)
  capture('layout-export-preview',[title('Ambiente: layouts portateis'),mask('ui-sans',136,232,'VERIDIAN-LAYOUT 1'),mask('ui-sans',136,250,'space=1'),mask('ui-sans',136,268,'visible=4')])
  start=app('f7');wait(b'[NOTEBOOK] active=1 documents=2',start)
  capture('portable-note',[mask('terminal-mono',64,212,'VERIDIAN-LAYOUT 1'),mask('terminal-mono',64,228,'space=1'),mask('terminal-mono',64,244,'visible=4'),mask('terminal-mono',64,340,'view=6,1,2,0')])
  tool('layouts portateis',77);query('Notas');start=click(268,416);wait(b' plan=4 version=7',start)
  capture('layout-import-preview',[title('Ambiente: layouts portateis'),mask('ui-sans',136,246,'Notas','paper','accent'),mask('ui-sans',136,264,'Aberta','paper','accent'),mask('ui-sans',332,264,'Minimizada','paper','accent')])
  start=click(556,472);applied(start,8);wait(b'[VIEW] app=7 space=1 state=2',start)
  start=app('f7');wait(b'[NOTEBOOK] active=1 documents=2',start)
  start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start);wait(b'[NOTES] visible bytes=4 cursor=4',start)
  capture('original-note',[mask('terminal-mono',64,212,'keep')])
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,'echo Arrangements-ok',[r'\nArrangements-ok\n'])
  records.append(dict(native_view_organisation_complete=True,implementation_groups=5,manager_minimized=True,batch_destination=2,batch_notes_open=True,focus_notes_and_terminal_minimized=True,undo_redo_verified=True,applied_history_version=8,exported_new_note=True,imported_sealed_note=True,original_note_preserved='keep',physical_input_batch_limit=4,set2_bytes_upper_bound=12,input_batches=batches,report_complete_pacing=True,scope='QEMU TCG CPUmax smp1 Bochs800x600 icount3, light theme. Session placement only; application models and note text preserved. No cross-boot persistence.'))
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=portal.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U84',description=__doc__,validate_image=validate,session_type=portal.prompt.Session)
