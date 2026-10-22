#!/usr/bin/env python3
"""Five native desktop portal features, paced physical input and original Bochs pixels."""
import hashlib, importlib, json, subprocess, sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u77-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=u.prompt
ROOT=Path(__file__).resolve().parents[1]
MODULES=['wide_math','desktop_navigation','desktop_links','desktop_portal','desktop_portal_view','notice_centre']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs' for n in MODULES]+['tools/run-u78-tcg.py','tools/check-u78-stack.py','tools/check-u78-host.py','kernel/tests/r01a-host/fixtures/u78_portal.rs.in']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u78-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'portal-stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U78',scenario='native-desktop-portal',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U78' or d.get('scenario')!='native-desktop-portal' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U78 requires all five workflows and pinned production and observer inputs')
    u.validate(dict(d,lane='U77',scenario='native-desktop-command-centre'),run)

def exercise(session,records):
    session.expect(b'[CONSOLE] wide-integer selfcheck PASS cases=8',0,180)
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
    def mask(font,x,y,value,ink='ink',background='paper'):
        return(font,x,y,value,colours[ink],colours[background])
    def title(value):return mask('ui-sans',128,118,value)
    def capture(name,masks):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,[],colours)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,value,ink,background in masks:
            u57.verify_text(frame,font,x,y,value,ink,background);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=background))
        records[-1].update(suite_glyphs_verified=verified,palette=colours)
    def home():
        start=click(40,12);wait(b'[WORKBENCH] mode=43 query=',start)
    def button(rect,value):
        font=(ROOT/'console/assets/ui-sans.bin').read_bytes()
        width=sum(font[8+(ord(c)-32)*8]for c in value)
        return mask('ui-sans',rect[0]+(rect[2]-width)//2,rect[1]+(rect[3]-16)//2,value,'ink','menu')
    try:
        app('f7');text('a',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
        text('os',lambda n:f'[DIALOG] visible kind=save name={"os"[:n]}'.encode())
        start=tap('ret');wait(b'[DOCUMENT] operation=save name=os status=ready',start)
        home()
        capture('desktop-home',[title('Ambiente: inicio'),mask('ui-sans',136,212,'Continuar a nota','ink','menu'),mask('ui-sans',136,230,'os','muted','menu')])
        start=click(414,216);wait(b'[WORKBENCH] mode=44 query=',start)
        text('os',lambda n:f'[WORKBENCH] mode=44 query={"os"[:n]} selected=0'.encode())
        capture('session-search',[title('Ambiente: pesquisa unificada'),mask('ui-sans',136,212,'os','paper','accent'),mask('ui-sans',136,230,'Nota','paper','accent')])
        start=tap('d',('ctrl',));wait(b'[PORTAL] links=1',start)
        home();start=click(136,262);wait(b'[WORKBENCH] mode=45 query=',start)
        start=click(268,416);wait(b' editing=1 name=os',start)
        text('!',lambda n:b' editing=1 name=os!')
        start=tap('ret');wait(b' editing=0 name=os!',start)
        capture('renamed-shortcut',[title('Ambiente: atalhos pessoais'),mask('ui-sans',136,212,'os!','paper','accent'),mask('ui-sans',136,230,'os','paper','accent')])
        start=click(268,416);wait(b' editing=1 name=os!',start)
        start=tap('f8');wait(b'[LAUNCHER] visible query=',start)
        start=tap('esc');wait(b'[SUITE] space=1 panel=0',start)
        start=tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query=',start)
        home()
        app('f6');home();start=click(414,308);wait(b'[WORKBENCH] mode=46 query=',start)
        capture('navigation-trail',[title('Ambiente: historico de navegacao'),mask('ui-sans',136,212,'Definicoes','paper','accent'),mask('ui-sans',136,258,'Notas','ink','menu')])
        start=click(134,416);wait(b'[NAVIGATION] length=3 cursor=1 app=7 space=1',start)
        capture('navigation-restored-note',[mask('ui-sans',56,150,'os'),mask('terminal-mono',64,212,'a')])
        home();start=click(414,308);wait(b'[WORKBENCH] mode=46 query=',start)
        start=click(268,416);wait(b'[NAVIGATION] length=3 cursor=2 app=6 space=1',start)
        start=tap('f11');wait(b'[NOTICES] filter=0 quiet=0 visible=1 selected=1 preview=0',start)
        capture('notification-centre',[mask('ui-sans',152,100,'Notificacoes - F11'),mask('ui-sans',164,150,'Nota guardada','paper','accent')])
        start=click(422,102);wait(b'[NOTICES] filter=0 quiet=1 visible=1',start)
        start=tap('tab');wait(b'[NOTICES] filter=1 quiet=1 visible=1',start)
        capture('notifications-unread-quiet',[mask('ui-sans',152,100,'Notificacoes - F11'),button((416,96,140,24),'Silencio: sim'),button((330,96,76,24),'Nao lidas')])
        start=click(430,480);wait(b' preview=1 query=',start)
        capture('notification-details',[mask('ui-sans',152,100,'Notificacoes - F11'),mask('ui-sans',164,156,'Nota guardada'),mask('ui-sans',164,200,'os')])
        start=tap('spc');wait(b'[NOTICES] filter=1 quiet=1 visible=0',start)
        start=tap('tab');wait(b'[NOTICES] filter=2 quiet=1 visible=0',start)
        start=tap('tab');wait(b'[NOTICES] filter=0 quiet=1 visible=1',start)
        start=click(294,480);wait(b'[NOTICES] filter=0 quiet=1 visible=0',start)
        capture('notifications-cleared',[mask('ui-sans',152,100,'Notificacoes - F11'),mask('ui-sans',164,182,'Sem operacoes registadas nesta colecao.','muted')])
        start=tap('esc');wait(b'[SUITE] space=1 panel=0',start)
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Portal-ok',[r'\nPortal-ok\n'])
        records.append({'native_desktop_portal_complete':True,'abandoned_rename_home_checked':True,'implementation_groups':5,'native_wide_integer_cases':8,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'saved':'tmp:os','scope':'QEMU TCG CPUmax smp1 Bochs800x600 icount3; session-only state and RAM save'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U78',description=__doc__,validate_image=validate,session_type=prompt.Session)
