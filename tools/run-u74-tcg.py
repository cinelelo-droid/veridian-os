#!/usr/bin/env python3
"""Observe five native desktop essentials with original Bochs pixels and paced PS/2 input."""
import hashlib, importlib, json, subprocess, sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u73-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs' for n in ['calendar','snippets','data_codec','finance','layout_library','essentials','essentials_view']]+['tools/run-u74-tcg.py','tools/check-u74-stack.py']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u74-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'essentials-stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U74',scenario='native-desktop-essentials',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U74' or d.get('scenario')!='native-desktop-essentials' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U74 requires all five desktop groups and pinned production and observer inputs')
    u.validate(dict(d,lane='U73',scenario='native-productivity-suite'),run)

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
        page=24 if mode>=25 else 16
        for selected in range(8,page+1,8):
            start=tap('pgdn');wait(f'[WORKBENCH] mode=0 query= selected={selected}'.encode(),start)
        start=click(300,222+(mode-1-page)*30);wait(f'[WORKBENCH] mode={mode} query='.encode(),start);return start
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
        app('f7');text('Hi',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(28);text('Greet',lambda n:f'[ESSENTIALS_INPUT] date= title= snippet={"Greet"[:n]} amount= rate= layout='.encode())
        start=click(134,416);wait(b' snippets=1 codec_bytes=0 codec_ready=0',start)
        capture('notes-snippet-library',[title('Notas: biblioteca de trechos'),mask('ui-sans',134,214,'Greet','paper','accent'),mask('ui-sans',394,238,'Hi')])
        start=click(554,474);wait(b'[NOTES] visible bytes=4 cursor=4',start)
        app('f7');capture('notes-snippet-inserted',[mask('terminal-mono',64,212,'HiHi')])
        start=tap('z',('ctrl',));wait(b'[NOTES] visible bytes=2',start)

        choose(29);start=tap('ret');wait(b' codec_bytes=4 codec_ready=1',start)
        capture('data-base64-preview',[title('Dados: Base64, hexadecimal e URL'),mask('ui-sans',128,174,'Base64'),mask('ui-sans',136,212,'SGk=')])
        start=click(554,474);wait(b'[NOTES] visible bytes=4 cursor=4',start)
        app('f7');capture('data-base64-applied',[mask('terminal-mono',64,212,'SGk=')])

        choose(30,None);text('100',lambda n:f' amount={"100"[:n]} rate= layout='.encode())
        start=tap('tab');wait(b' amount=100 rate= layout=',start)
        text('23',lambda n:f' amount=100 rate={"23"[:n]} layout='.encode())
        start=tap('ret');wait(b' finance_ready=1 layouts=0',start)
        capture('finance-tax-calculation',[title('Calculo: financas e reparticoes'),mask('ui-sans',136,258,'Acrescentar IVA'),mask('ui-sans',136,324,'Resultado: 123.00')])
        start=click(554,416);wait(b'[NOTEBOOK] active=1 documents=2',start)
        app('f7');capture('finance-report-note',[mask('terminal-mono',64,212,'Acrescentar IVA'),mask('terminal-mono',64,260,'Resultado: 123.00')])

        choose(27,None);start=tap('tab');wait(b'[ESSENTIALS_INPUT] date=2026-01-01 title= snippet=Greet',start)
        text('Review',lambda n:f'[ESSENTIALS_INPUT] date=2026-01-01 title={"Review"[:n]} snippet=Greet'.encode())
        start=tap('ret');wait(b'[ESSENTIALS] agenda=1 editing=0 snippets=1',start)
        capture('calendar-appointment',[title('Agenda: calendario e compromissos'),mask('ui-sans',136,172,'2026-01-01','ink','menu'),mask('ui-sans',430,262,'2026-01-01 [ ] Review','paper','accent')])
        start=click(400,416);wait(b'[ESSENTIALS] agenda=1 editing=0 snippets=1',start)
        capture('calendar-completed',[title('Agenda: calendario e compromissos'),mask('ui-sans',430,262,'2026-01-01 [x] Review','paper','accent')])
        start=click(268,474);wait(b'status=Agenda copiada; cola numa nota para guardar em RAM.',start)
        app('f7');start=tap('t',('ctrl',));wait(b'[NOTEBOOK] active=2 documents=3',start)
        start=tap('v',('ctrl',));wait(b'[NOTES] visible bytes=22 cursor=22',start)
        start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
        filename='agenda.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
        start=tap('ret');wait(b'[DOCUMENT] operation=save name=agenda.txt status=ready',start)
        capture('agenda-saved-ram',[mask('ui-sans',56,150,'agenda.txt'),mask('terminal-mono',64,212,'2026-01-01 [x] Review')])

        choose(31,None);text('Desk',lambda n:f' layout={"Desk"[:n]}'.encode())
        start=click(134,416);wait(b' layouts=1',start)
        capture('desktop-layout-library',[title('Ambiente: layouts de trabalho'),mask('ui-sans',134,214,'Desk','paper','accent'),mask('ui-sans',390,332,'Notas / 1 aberta'),mask('ui-sans',134,252,'(vazio)','ink','menu')])
        app('f4');choose(31,None)
        start=click(554,474);wait(b'[SUITE] space=1 panel=0',start)
        capture('desktop-layout-restored',[mask('ui-sans',56,150,'agenda.txt'),mask('terminal-mono',64,212,'2026-01-01 [x] Review')])
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Essentials-ok',[r'\nEssentials-ok\n'])
        records.append({'native_desktop_essentials_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'agenda_saved':'tmp:agenda.txt','layout_restored':'Notes','scope':'QEMU 10 TCG icount3 smp1 only; session data and RAM saves; no RTC alarms or cross-boot persistence'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U74',description=__doc__,validate_image=validate,session_type=prompt.Session)
