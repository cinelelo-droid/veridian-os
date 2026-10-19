#!/usr/bin/env python3
"""Close U75 contact search with20drawn pixels and4live notes on the unchanged console ELF."""
import hashlib,importlib,json,sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u75-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['tools/run-u75-contact-tcg.py']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U75',scenario='native-contact-search-closure',implementation_groups=1)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U75' or d.get('scenario')!='native-contact-search-closure' or d.get('implementation_groups')!=1 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('Contact closure requires its own one-group scope and complete source pins')
    u.validate(dict(d,scenario='native-creative-data-tools',implementation_groups=5),run)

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
        app('f7')
        for i in range(1,4):
            start=tap('t',('ctrl',));wait(f'[NOTEBOOK] active={i} documents={i+1}'.encode(),start)
        choose(32)
        for _ in range(3):
            start=click(134,416);wait(b'status=Operacao concluida.',start)
        start=click(146,226);wait(b'[CREATIVE] pixels=0 contacts=0',start)
        start=click(210,274);wait(b'[CREATIVE] pixels=14 contacts=0',start)
        start=click(134,416);wait(b'status=Operacao concluida.',start)
        start=click(162,242);wait(b'[CREATIVE] pixels=20 contacts=0',start)
        choose(33)
        start=click(400,222);wait(b' contacts=0 focus=1 cell=',start)
        text('Ada',lambda n:f'[CREATIVE_INPUT] name={"Ada"[:n]} email='.encode())
        start=tap('tab');wait(b' contacts=0 focus=2 cell=',start)
        email='ada@example.org';text(email,lambda n:f' email={email[:n]} phone='.encode())
        start=tap('tab');wait(b' contacts=0 focus=3 cell=',start)
        text('12345',lambda n:f' phone={"12345"[:n]} prefix='.encode())
        start=tap('ret');wait(b' contacts=1 focus=3 cell=',start)
        capture('contacts-regression-saved',[title('Pessoas: contactos pesquisaveis'),mask('ui-sans',133,210,'Ada','paper','accent'),mask('ui-sans',402,272,'ada@example.org','ink','menu')])
        start=click(134,172);wait(b' contacts=1 focus=0 cell=',start)
        text('ada',lambda n:b' contacts=1 focus=0 cell=')
        capture('contacts-search',[title('Pessoas: contactos pesquisaveis'),mask('ui-sans',136,172,'ada','paper','accent'),mask('ui-sans',133,210,'Ada','paper','accent')])
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Contact-closure-ok',[r'\nContact-closure-ok\n'])
        records.append({'native_contact_closure_complete':True,'implementation_groups':1,'drawn_pixels':20,'live_notes':4,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'scope':'Contact save/search after drawing20pixels and creating4notes; unchanged production ELF; QEMU10TCGicount3smp1 only'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U75',description=__doc__,validate_image=validate,session_type=prompt.Session)
