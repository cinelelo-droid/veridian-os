#!/usr/bin/env python3
"""Five native file-discovery workflows with real listings, fresh reads and original pixels."""
import hashlib,importlib,json,subprocess,sys
from pathlib import Path
u=importlib.import_module('run-u84-tcg');base=u.base;portal=u.portal
ROOT=Path(__file__).resolve().parents[1]
MODULES=['file_index','saved_file_search','file_inventory','file_discovery','file_discovery_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in MODULES]+['tools/run-u85-tcg.py','tools/check-u85-host.py','tools/check-u85-stack.py','kernel/tests/r01a-host/fixtures/u85_files.rs.in']))
def build(args,run):
 u.build(args,run)
 subprocess.run([sys.executable,str(ROOT/'tools/check-u85-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'file-discovery-stack-budget.json')],check=True)
 p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U85',scenario='native-file-discovery',implementation_groups=5)
 d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES});validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')
def validate(d,run):
 if d.get('lane')!='U85'or d.get('scenario')!='native-file-discovery'or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):raise ValueError('U85 requires all five file workflows and their current source')
 u.validate(dict(d,lane='U84',scenario='native-view-organisation'),run)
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
 def query(value):text(value,lambda n:f' query={value[:n]} name='.encode())
 try:
  app('f7');text('keep',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
  start=app('f2');wait(b'[FILES] visible root=blk:',start)
  tool('pesquisa conjunta',78);wait(b'[DISCOVERY] ready=1',start);query('hello.txt')
  capture('joint-index',[title('Ficheiros: pesquisa conjunta'),mask('ui-sans',136,250,'hello.txt','paper','accent'),mask('ui-sans',536,250,'blk:','paper','accent'),mask('ui-sans',400,268,'49','paper','accent')])
  start=click(400,416);wait(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=text status=ready',start,240)
  records.append(dict(fresh_index_read='blk:hello.txt',complete_bytes=49))
  tool('pesquisa conjunta',78);start=click(268,416);wait(b'[DISCOVERY] ready=3',start,240)
  start=click(556,472);wait(b'[WORKBENCH] mode=80 query=',start)
  start=click(134,416);wait(b'status=Base fixada com duas leituras independentes.',start)
  tool('pesquisas guardadas',79,True)
  value='Trabalho';text(value,lambda n:f' name={value[:n]}'.encode());start=tap('tab');wait(b' field=1 matches=',start)
  query('u85-*')
  for scope in [1,2]:
   start=click(400,472);wait(f' scope={scope} compared='.encode(),start)
  start=click(268,416);wait(b' searches=1 scope=2',start)
  capture('saved-search',[title('Ficheiros: pesquisas guardadas'),mask('ui-sans',136,250,'Trabalho','paper','accent'),mask('ui-sans',136,268,'u85-*','paper','accent'),mask('ui-sans',536,250,'RAM','paper','accent')])
  app('f7');start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
  filename='u85-note.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
  start=tap('ret');wait(b'[NOTES] visible bytes=4 cursor=4 dirty=no pending=no',start,240)
  tool('pesquisas guardadas',79);start=click(134,416);wait(b'[WORKBENCH] mode=78 query=',start)
  start=click(268,416);wait(b' matches=1 selected=',start,240)
  start=tap('down');wait(b'[WORKBENCH] mode=78 query= selected=0',start)
  capture('saved-live',[title('Ficheiros: pesquisa conjunta'),mask('ui-sans',136,250,filename,'paper','accent'),mask('ui-sans',536,250,'tmp:','paper','accent'),mask('ui-sans',400,268,'4','paper','accent')])
  start=click(556,472);wait(b'[WORKBENCH] mode=80 query=',start)
  start=click(268,416);wait(b' compared=1 differences=1',start)
  capture('directory-changes',[title('Ficheiros: comparar listagens'),mask('ui-sans',136,250,filename,'paper','accent'),mask('ui-sans',472,250,'Novo','paper','accent'),mask('ui-sans',248,268,'-','paper','accent'),mask('ui-sans',412,268,'4','paper','accent')])
  start=click(556,472);wait(b'[WORKBENCH] mode=81 query=',start)
  for scope in [1,2]:
   start=click(400,472);wait(f' scope={scope} compared='.encode(),start)
  start=click(400,416);wait(b'[WORKBENCH] mode=81 query= selected=1',start)
  capture('storage-summary',[title('Ficheiros: resumo de armazenamento'),mask('ui-sans',248,244,'1'),mask('ui-sans',552,244,'4'),mask('ui-sans',136,322,'.txt / .md'),mask('ui-sans',380,322,'4')])
  start=click(556,416);wait(b'[WORKBENCH] mode=82 query= selected=2',start)
  for selected in [1,0]:
   start=tap('up');wait(f'[WORKBENCH] mode=82 query= selected={selected}'.encode(),start)
  query(filename);start=click(134,416);wait(b' planned=1 field=',start)
  capture('inventory-preview',[title('Ficheiros: inventarios exportaveis'),mask('ui-sans',136,232,'VERIDIAN FICHEIROS 1'),mask('ui-sans',136,250,'Pagina de ficheiros'),mask('ui-sans',136,322,'tmp:u85-note.txt bytes=4 file')])
  start=click(268,416);wait(b'status=Inventario copiado para uma nova nota.',start)
  start=app('f7');wait(b'[NOTEBOOK] active=1 documents=2',start)
  capture('inventory-note',[mask('terminal-mono',64,212,'VERIDIAN FICHEIROS 1'),mask('terminal-mono',64,228,'Pagina de ficheiros'),mask('terminal-mono',64,292,'tmp:u85-note.txt bytes=4 file')])
  start=tap('tab',('ctrl',));wait(b'[NOTEBOOK] active=0 documents=2',start);wait(b'[NOTES] visible bytes=4 cursor=4',start)
  capture('original-note',[mask('terminal-mono',64,212,'keep'),mask('ui-sans',56,150,filename)])
  app('f4');portal.u55.u54.u53.u51.checked_command(session,records,'cat tmp:u85-note.txt',[r'keep'])
  portal.u55.u54.u53.u51.checked_command(session,records,'echo Discovery-ok',[r'\nDiscovery-ok\n'])
  records.append(dict(native_file_discovery_complete=True,implementation_groups=5,both_roots_observed=True,baseline_both_roots=True,fresh_open='blk:hello.txt',fresh_open_bytes=49,saved_search_name='Trabalho',saved_query='u85-*',saved_scope='RAM',dynamic_match_after_creation=True,owned_file='tmp:u85-note.txt',owned_file_bytes=4,directory_changes=1,directory_change_kind='Novo',filtered_storage_files=1,filtered_storage_bytes=4,exported_new_note=True,original_note_preserved='keep',owned_file_readback='keep',physical_input_batch_limit=4,set2_bytes_upper_bound=12,input_batches=batches,report_complete_pacing=True,scope='QEMU TCG CPUmax smp1 Bochs800x600 icount3, light theme. Metadata from separate complete LIST requests, never a cross-root atomic snapshot or free-space/content-equality claim. Only owned new RAM file and new note; no cross-boot persistence.'))
 finally:qmp.close()

if __name__=='__main__':
 base.diagnose=portal.u55.u54.u53.u50.diagnose
 base.main(build_image=build,drive=exercise,lane='U85',description=__doc__,validate_image=validate,session_type=portal.prompt.Session)
