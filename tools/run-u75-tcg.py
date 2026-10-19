#!/usr/bin/env python3
"""Observe five native creative and data tools with original Bochs pixels and paced PS/2 input."""
import hashlib, importlib, json, subprocess, sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u74-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs' for n in ['pixel_studio','contact_book','worksheet','text_pipeline','data_digest','creative_suite','creative_view']]+['tools/run-u75-tcg.py','tools/check-u75-stack.py']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u75-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'creative-stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U75',scenario='native-creative-data-tools',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U75' or d.get('scenario')!='native-creative-data-tools' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U75 requires all five desktop groups and pinned production and observer inputs')
    u.validate(dict(d,lane='U74',scenario='native-desktop-essentials'),run)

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
        query={32:'pix',33:'pess',34:'folha',35:'transform',36:'sha'}[mode]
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
    try:
        app('f7');text('abc',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(32)
        # Ink, Erase, Line, Box. Two endpoints form a rectangle, then flood its interior.
        for _ in range(3):
            start=click(134,416);wait(b'status=Operacao concluida.',start)
        start=click(146,226);wait(b'[CREATIVE] pixels=0 contacts=0',start)
        start=click(210,274);wait(b'[CREATIVE] pixels=14 contacts=0',start)
        start=click(134,416);wait(b'status=Operacao concluida.',start)
        start=click(162,242);wait(b'[CREATIVE] pixels=20 contacts=0',start)
        capture('pixel-drawing',[title('Criar: desenho de pixeis'),mask('ui-sans',128,174,'Preencher regiao'),mask('ui-sans',540,216,'24 x 12')])
        start=click(268,474);wait(b'[NOTEBOOK] active=1 documents=2',start)
        app('f7');start=tap('home',('ctrl',));wait(b'[SCROLL] app=7 top=0 total=15',start)
        start=tap('end');wait(b'[NOTES] visible bytes=585 cursor=2',start)
        capture('pixel-pbm-note',[mask('terminal-mono',64,212,'P1'),mask('terminal-mono',64,228,'24 12')])
        start=click(80,120);wait(b'[NOTEBOOK] active=0 documents=2',start)

        choose(35,None)
        start=click(134,416);wait(b'status=Operacao concluida.',start)
        text('> ',lambda n:f' prefix={"> "[:n]} width='.encode())
        start=tap('ret');wait(b' preview=1 hash=',start)
        capture('text-transform-preview',[title('Notas: transformar texto'),mask('ui-sans',136,258,'> ABC')])
        start=click(554,474);wait(b'[NOTES] visible bytes=5 cursor=5',start)
        app('f7');capture('text-transform-applied',[mask('terminal-mono',64,212,'> ABC')])
        start=tap('z',('ctrl',));wait(b'[NOTES] visible bytes=3',start)

        choose(36,None)
        expected='ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'
        text(expected,lambda n:f' expected={expected[:n]}'.encode())
        start=tap('ret');wait(b'status=Operacao concluida.',start)
        capture('data-sha256-verified',[title('Dados: verificar SHA-256'),mask('ui-sans',136,268,expected[:32]),mask('ui-sans',136,292,expected[32:]),mask('ui-sans',128,382,'SHA-256 correspondente a captura.')])
        start=click(554,416);wait(b'[NOTEBOOK] active=2 documents=3',start)
        app('f7');start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
        filename='digest.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
        start=tap('ret');wait(b'[DOCUMENT] operation=save name=digest.txt status=ready',start)
        capture('data-digest-saved-ram',[mask('ui-sans',56,150,'digest.txt'),mask('terminal-mono',64,212,'SHA-256')])

        choose(34,None)
        text('12',lambda n:f' sheet_input={"12"[:n]} preview='.encode());start=tap('ret');wait(b' cell=0 sheet_input=12 preview=',start)
        start=click(270,220);wait(b' cell=1 sheet_input= preview=',start)
        formula='=A1*3';text(formula,lambda n:f' cell=1 sheet_input={formula[:n]} preview='.encode())
        start=tap('ret');wait(b' cell=1 sheet_input==A1*3 preview=',start)
        capture('worksheet-calculated',[title('Calculo: folha com formulas'),mask('ui-sans',133,235,'12','ink','menu'),mask('ui-sans',269,235,'36','paper','accent')])
        start=click(268,474);wait(b'[NOTEBOOK] active=3 documents=4',start)
        app('f7');capture('worksheet-results-note',[mask('terminal-mono',64,212,'12|36|0|0')])

        choose(33,None)
        start=click(400,222);wait(b' contacts=0 focus=1 cell=',start)
        text('Ada',lambda n:f'[CREATIVE_INPUT] name={"Ada"[:n]} email='.encode())
        start=tap('tab');wait(b' contacts=0 focus=2 cell=',start)
        email='ada@example.org';text(email,lambda n:f' email={email[:n]} phone='.encode())
        start=tap('tab');wait(b' contacts=0 focus=3 cell=',start)
        text('12345',lambda n:f' phone={"12345"[:n]} prefix='.encode())
        start=tap('ret');wait(b' contacts=1 focus=3 cell=',start)
        capture('contacts-saved',[title('Pessoas: contactos pesquisaveis'),mask('ui-sans',133,210,'Ada','paper','accent'),mask('ui-sans',402,272,'ada@example.org','ink','menu')])
        start=click(134,172);wait(b' contacts=1 focus=0 cell=',start)
        text('ada',lambda n:b'[CREATIVE] pixels=0 contacts=1 focus=0')
        capture('contacts-search',[title('Pessoas: contactos pesquisaveis'),mask('ui-sans',136,172,'ada','paper','accent'),mask('ui-sans',133,210,'Ada','paper','accent')])

        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Creative-ok',[r'\nCreative-ok\n'])
        records.append({'native_creative_tools_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'saved':'tmp:digest.txt','scope':'QEMU 10 TCG icount3 smp1; session models and RAM saves only'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U75',description=__doc__,validate_image=validate,session_type=prompt.Session)
