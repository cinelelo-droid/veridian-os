#!/usr/bin/env python3
"""Five native desktop personalization surfaces with physical input and original pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u79-tcg');base=u.base
ROOT=Path(__file__).resolve().parents[1]
MODULES=['desktop_style','style_exchange','personalization','personalization_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u80-tcg.py','tools/check-u80-host.py','tools/check-u80-stack.py','kernel/tests/r01a-host/fixtures/u80_personalization.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u80-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'desktop-personalization-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U80',scenario='native-desktop-personalization',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U80' or d.get('scenario')!='native-desktop-personalization' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U80 requires the five current workflows and all observer/model sources')
 u.validate(dict(d,lane='U79',scenario='native-file-workflows'),run)
def exercise(session,records):
 from PIL import Image
 import u71_physical_input as physical
 session.expect(b'[CONSOLE] wide-integer selfcheck PASS cases=8',0,180)
 session.expect(b'[DESKTOP] report complete',0,180)
 run=Path(session.log.name).parent;qmp=u.u.u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];colours=u.u.palette(0);batches=[]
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
  move(779,420);move(780,420);u.u.u57.capture(qmp,run,records,name,position,[],colours)
  frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
  for font,x,y,value,ink,bg in masks:
   u.u.u57.verify_text(frame,font,x,y,value,ink,bg);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=bg))
  records[-1].update(suite_glyphs_verified=verified,palette=colours)
 try:
  app('f7');text('keep',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  start=click(452,12);wait(b'[WORKBENCH] mode=56 query= selected=0',start)
  capture('control-centre',[title('Ambiente: centro de controlos'),mask('ui-sans',136,218,'Tema claro / escuro','paper','accent'),mask('ui-sans',490,218,'Claro','paper','accent')])
  start=click(134,416);wait(b'[WORKBENCH] mode=53 query= selected=0',start)
  start=tap('down');wait(b'[WORKBENCH] mode=53 query= selected=1',start)
  start=click(134,416);wait(b'[STYLE] revision=0 wall=0 draft=1 custom=0',start)
  start=tap('ret');wait(b'[STYLE] revision=1 wall=1 draft=1 custom=0',start)
  capture('wallpaper-ocean',[title('Ambiente: fundos da secretaria'),mask('ui-sans',136,258,'Oceano','paper','accent'),mask('ui-sans',490,258,'Rascunho','paper','accent')])
  tool('dock',54,True)
  start=tap('down');wait(b'[WORKBENCH] mode=54 query= selected=1',start)
  start=tap('spc');wait(b'[STYLE] revision=1 wall=1 draft=1 custom=0',start)
  start=click(400,416);wait(b'[WORKBENCH] mode=54 query= selected=2',start)
  start=tap('ret');wait(b'[STYLE] revision=2 wall=1 draft=1 custom=0 dock=4,3,1,6,7,12,0,',start)
  capture('dock-custom',[title('Ambiente: organizar o Dock'),mask('ui-sans',136,298,'Ficheiros','paper','accent'),mask('ui-sans',490,298,'Oculto','paper','accent')])
  # Six visible slots, Notes at index four: click the actual rearranged Dock.
  start=click(532,548);wait(b'[NOTES] visible bytes=4 cursor=4',start)
  text('!',lambda n:b'[NOTES] visible bytes=5 cursor=5')
  capture('dock-opens-notes',[mask('terminal-mono',64,212,'keep!')])
  tool('pessoal',55)
  start=click(268,416);wait(b'[STYLE] revision=2 wall=1 draft=1 custom=0',start)
  start=tap('ret');wait(b'[STYLE] revision=3 wall=1 draft=1 custom=1',start)
  colours['accent']=(22,68,181);colours['menu']=colours['paper']
  capture('custom-theme',[title('Ambiente: editor de tema pessoal'),mask('ui-sans',136,218,'Fundo','paper','accent'),mask('ui-sans',530,218,'FDFDFF','paper','accent')])
  tool('estilo',57,True)
  start=click(134,416);wait(b'[NOTEBOOK] active=1 documents=2',start)
  start=click(268,416);wait(b' captured=1',start)
  capture('style-import-preview',[title('Ambiente: configuracao de estilo'),mask('ui-sans',490,218,'Oceano','paper','accent'),mask('ui-sans',490,258,'Pessoal','ink','menu'),mask('ui-sans',128,444,'Nota validada; reve a captura antes de aplicar.')])
  # Undo live appearance, then apply the still-sealed exported configuration.
  start=click(400,472);wait(b'[STYLE] revision=4 wall=1 draft=1 custom=0',start)
  colours=u.u.palette(0)
  capture('style-reverted',[title('Ambiente: configuracao de estilo')])
  start=click(400,416);wait(b'[STYLE] revision=5 wall=1 draft=1 custom=1 dock=4,3,1,6,7,12,0, captured=0',start)
  colours['accent']=(22,68,181);colours['menu']=colours['paper']
  capture('style-imported',[title('Ambiente: configuracao de estilo'),mask('ui-sans',128,444,'Configuracao importada e aplicada.')])
  app('f4');u.u.u55.u54.u53.u51.checked_command(session,records,'echo Style-ok',[r'\nStyle-ok\n'])
  records.append({'native_desktop_personalization_complete':True,'implementation_groups':5,'wallpaper':1,'visible_dock':[4,3,1,6,7,12],'physically_opened_reordered_notes':True,'notes_bytes':'keep!','custom_theme':True,'exported_new_note':True,'sealed_import_after_revert':True,'final_style_revision':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3. Style and exported note remain in RAM/session. Host tests cover invalid/stale imports, saturation, both themes and accessibility priority.'})
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=u.u.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U80',description=__doc__,validate_image=validate,session_type=u.u.prompt.Session)
