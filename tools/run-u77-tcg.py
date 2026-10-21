#!/usr/bin/env python3
"""Five native desktop command-centre features, paced physical input and original Bochs pixels."""
import hashlib, importlib, json, subprocess, sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u76-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=u.prompt
ROOT=Path(__file__).resolve().parents[1]
MODULES=['command_index','context_help','desktop_hub','desktop_hub_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs' for n in MODULES]+['tools/run-u77-tcg.py','tools/check-u77-stack.py','tools/check-u77-host.py','kernel/tests/r01a-host/fixtures/u77_desktop_hub.rs.in']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u77-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'hub-stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U77',scenario='native-desktop-command-centre',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U77' or d.get('scenario')!='native-desktop-command-centre' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U77 requires all five workflows and pinned production and observer inputs')
    u.validate(dict(d,lane='U76',scenario='native-document-workflows'),run)

def exercise(session,records):
    session.expect(b'[DESKTOP] report complete',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];colours=palette(0);batches=[]
    def wait(marker,start,seconds=120):
        at=session.expect(marker,start,seconds)
        session.expect(b'[DESKTOP] report complete',at,seconds)
        return at
    def tap(key,modifiers=()):
        start=len(session.data)
        for m in modifiers:qmp.key(m,True)
        qmp.tap(key)
        for m in reversed(modifiers):qmp.key(m,False)
        return start
    def move(x,y):
        while position!=[x,y]:
            dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
            qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0]+=dx;position[1]+=dy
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
            wait(marker(end),start)
            batches.append({'logical_characters':end-previous,'shifted_characters':sum(int(s)for _,s in keys),'set2_bytes_upper_bound':cost});previous=end
    def app(key):
        start=tap(key);wait(b'[SUITE] space=1 panel=0',start);return start
    def choose(mode,application='f7'):
        if application:app(application)
        start=tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query= selected=0',start)
        query={7:'histor',42:'gestor'}[mode]
        text(query,lambda n:f'[WORKBENCH] mode=0 query={query[:n]} selected=0'.encode())
        start=tap('ret');wait(f'[WORKBENCH] mode={mode} query='.encode(),start);return start
    def mask(font,x,y,value,ink='ink',background='paper'):
        return(font,x,y,value,colours[ink],colours[background])
    def title(value):return mask('ui-sans',128,118,value)
    def capture(name,masks):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,[],colours)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,value,ink,background in masks:
            u57.verify_text(frame,font,x,y,value,ink,background);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=background))
        records[-1].update(suite_glyphs_verified=verified,palette=colours)
    def replace_note(value):
        app('f7');start=tap('a',('ctrl',));wait(b'[NOTES] visible bytes=',start)
        text(value,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
    def prepare():
        start=tap('ret');wait(b' ready=1 bytes=',start);return start
    def input_value(value):
        text(value,lambda n:(' input='+value[:n]).encode())
    try:
        app('f7');text('a',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        start=tap('a',('ctrl',));wait(b'[NOTES] visible bytes=1',start)
        start=tap('c',('ctrl',));wait(b'[NOTES] visible bytes=1',start)
        choose(42)
        capture('document-manager',[title('Notas: gestor de documentos'),mask('ui-sans',136,230,'Alterada','paper','accent')])
        start=tap('f1');wait(b'[HUB] help=1',start)
        capture('contextual-help',[title('Ajuda contextual'),mask('ui-sans',128,208,'Pesquisar, abrir, duplicar, proteger e fechar notas com recuperacao.')])
        start=tap('esc');wait(b'[HUB] help=0',start)
        start=click(134,416);wait(b'[NOTEBOOK] active=1 documents=2',start)
        start=click(268,416);wait(b'[WORKBENCH] mode=42',start)
        capture('protected-duplicate',[title('Notas: gestor de documentos'),mask('ui-sans',136,274,'Protegida','paper','accent')])
        start=click(268,416);wait(b'[WORKBENCH] mode=42',start)
        start=click(402,416);wait(b' armed=3',start)
        capture('confirmed-note-close',[title('Notas: gestor de documentos'),mask('ui-sans',128,445,'Ativa novamente para confirmar; navegar cancela.')])
        start=click(402,416);wait(b'[NOTEBOOK] active=0 documents=1',start)
        start=tap('esc');wait(b'[WORKBENCH] mode=0 query= selected=0',start)
        text('gestor',lambda n:f'[WORKBENCH] mode=0 query={"gestor"[:n]} selected=0'.encode())
        start=tap('d',('ctrl',));wait(b' favorites=2199023255552',start)
        start=tap('tab');wait(b' collection=1',start)
        capture('favorite-command',[title('Oficina - comandos e ferramentas'),mask('ui-sans',136,215,'Notas: gestor de documentos','paper','accent')])
        start=tap('tab');wait(b' collection=2',start)
        capture('recent-command',[title('Oficina - comandos e ferramentas'),mask('ui-sans',136,215,'Notas: gestor de documentos','paper','accent')])
        choose(7)
        start=click(134,416);wait(b'[WORKBENCH] mode=7',start)
        capture('pinned-clipboard',[title('Notas: historico da area de transferencia'),mask('ui-sans',136,230,'Fixado','paper','accent'),mask('ui-sans',394,238,'a')])
        start=click(402,474);wait(b' armed=2',start)
        start=click(402,474);wait(b' clips=1 armed=0',start)
        start=click(268,416);wait(b' armed=1',start)
        capture('confirmed-clip-delete',[title('Notas: historico da area de transferencia'),mask('ui-sans',128,445,'Ativa novamente para confirmar; navegar cancela.')])
        start=tap('down');wait(b' armed=0',start)
        start=tap('ret');wait(b'[NOTES] visible bytes=1',start)
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Hub-ok',[r'\nHub-ok\n'])
        records.append({'native_desktop_hub_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3; session-only data'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U77',description=__doc__,validate_image=validate,session_type=prompt.Session)
