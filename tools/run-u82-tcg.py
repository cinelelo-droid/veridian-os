#!/usr/bin/env python3
"""Five native structured editing workflows with physical input and original pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u81-tcg');base=u.base
portal=u.portal
ROOT=Path(__file__).resolve().parents[1]
MODULES=['block_edit','delimiter_scan','note_marks','editing_suite','editing_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u82-tcg.py','tools/check-u82-host.py','tools/check-u82-stack.py','kernel/tests/r01a-host/fixtures/u82_editing.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u82-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'structured-editing-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U82',scenario='native-structured-editing',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U82' or d.get('scenario')!='native-structured-editing' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U82 requires the five current workflows and all observer/model sources')
 u.validate(dict(d,lane='U81',scenario='native-terminal-workflows'),run)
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
 def input_range(value):
  text(value,lambda n:f' input={value[:n]} value='.encode())
 def prepare(option,applied):
  start=click(134,416);wait(f'[EDITING] ready=1 analyzed=0 option={option} pairs=0 marks=0 applied={applied}'.encode(),start)
 def apply_note(length,cursor):
  start=click(268,416);wait(f'[NOTES] visible bytes={length} cursor={cursor}'.encode(),start)
 try:
  app('f7');seed='alpha\nbeta\ngamma';text(seed,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  tool('indent',63);input_range('1 3');start=tap('down');wait(b'[EDITING] ready=0 analyzed=0 option=1',start);prepare(1,0)
  capture('indent-preview',[title('Notas: indentar blocos'),mask('ui-sans',136,232,'    alpha'),mask('ui-sans',136,250,'    beta'),mask('ui-sans',136,268,'    gamma')])
  apply_note(28,28)
  start=tap('z',('ctrl',));wait(b'[NOTES] visible bytes=16 cursor=16',start)
  start=tap('y',('ctrl',));wait(b'[NOTES] visible bytes=28 cursor=28',start)
  capture('indented-note',[mask('terminal-mono',64,212,'    alpha'),mask('terminal-mono',64,228,'    beta')])
  tool('reorg',64);input_range('2 2');prepare(0,1)
  capture('reorder-preview',[title('Notas: reorganizar linhas'),mask('ui-sans',136,232,'    beta'),mask('ui-sans',136,250,'    alpha')])
  apply_note(28,9)
  tool('coment',65);input_range('1 3');prepare(0,2)
  capture('comment-preview',[title('Notas: comentarios de codigo'),mask('ui-sans',136,232,'    # beta'),mask('ui-sans',136,250,'    # alpha')])
  apply_note(34,34)
  start=tap('z',('ctrl',));wait(b'[NOTES] visible bytes=28 cursor=9',start)
  start=tap('y',('ctrl',));wait(b'[NOTES] visible bytes=34 cursor=34',start)
  capture('commented-note',[mask('terminal-mono',64,212,'    # beta'),mask('terminal-mono',64,228,'    # alpha')])
  start=tap('t',('ctrl',));wait(b'[NOTEBOOK] active=1 documents=2',start)
  seed='{"a":[1,2]}';text(seed,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  tool('delimit',66);start=click(134,416);wait(b'[EDITING] ready=0 analyzed=1 option=0 pairs=2 marks=0 applied=3',start)
  capture('delimiter-pairs',[title('Notas: explorar delimitadores'),mask('ui-sans',136,246,'Par { }','paper','accent'),mask('ui-sans',500,246,'1','paper','accent'),mask('ui-sans',580,246,'11','paper','accent')])
  start=click(400,416);wait(b'[NOTES] visible bytes=11 cursor=10',start)
  tool('leitura',67,star=True)
  start=click(134,210);wait(b'[EDITING] ready=0 analyzed=0 option=0 pairs=2 marks=0 applied=3',start)
  text('1 2',lambda n:f' input=Leitura value={"1 2"[:n]}'.encode())
  start=click(134,416);wait(b'[EDITING] ready=0 analyzed=0 option=0 pairs=2 marks=1 applied=3',start)
  capture('reading-bookmarks',[title('Notas: marcadores de leitura'),mask('ui-sans',136,246,'Leitura','paper','accent'),mask('ui-sans',136,264,'Revisao disponivel; Abrir regressa a esta posicao.','paper','accent')])
  app('f7');start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start)
  tool('leitura',67);start=tap('ret');wait(b'[NOTEBOOK] active=1 documents=2',start);wait(b'[NOTES] visible bytes=11 cursor=1',start)
  start=tap('end');wait(b'[NOTES] visible bytes=11 cursor=11',start)
  capture('bookmark-restored',[mask('terminal-mono',64,212,'{"a":[1,2]}')])
  start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start);wait(b'[NOTES] visible bytes=34 cursor=34',start)
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,'echo Editing-ok',[r'\nEditing-ok\n'])
  records.append({'native_structured_editing_complete':True,'implementation_groups':5,'indent_bytes':28,'moved_block_cursor':9,'comment_bytes':34,'single_undo_redo_verified':True,'delimiter_pairs':2,'delimiter_close_cursor':10,'bookmark_note':1,'bookmark_cursor':1,'capture_caret_moved_to_end':True,'original_note_bytes':34,'favorites_high_word':4,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3, light theme. RAM/session only. Host tests cover stale/locked/pending sources, limits, move permutations and both themes.'})
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=portal.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U82',description=__doc__,validate_image=validate,session_type=portal.prompt.Session)
