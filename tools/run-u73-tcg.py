#!/usr/bin/env python3
"""Observe five bounded native productivity tools, with complete-report physical input pacing."""
import hashlib
import importlib
import json
import subprocess
import sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u72-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in ['note_guard','input_field','task_board','json_tree','note_merge','notebook_replace','desktop_preset','productivity','productivity_view']]+['tools/run-u73-tcg.py','tools/check-u73-stack.py']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u73-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U73',scenario='native-productivity-suite',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U73' or d.get('scenario')!='native-productivity-suite' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U73 requires five productivity groups and every production/observer input')
    u.validate(dict(d,lane='U72',scenario='native-desktop-suite'),run)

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
        app('f7');draft='- [ ] Ship\n- [x] Test\n'
        text(draft,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(22);start=click(134,416);wait(b'[PRODUCTIVITY] tasks=2 done=2',start)
        capture('notes-task-board',[title('Notas: quadro de tarefas'),mask('ui-sans',136,214,'[x]','paper','accent'),mask('ui-sans',174,214,'Ship','paper','accent')])
        start=click(554,474);wait(b'status=Alteracoes aplicadas; Ctrl+Z desfaz em cada nota alterada.',start)
        app('f7');capture('notes-tasks-applied',[mask('terminal-mono',64,212,'- [x] Ship'),mask('terminal-mono',64,228,'- [x] Test')])

        start=tap('t',('ctrl',));wait(b'[NOTEBOOK] active=1 documents=2',start)
        raw='{"ok":true}';text(raw,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(23);capture('notes-json-tree',[title('Notas: explorar e formatar JSON'),mask('ui-sans',332,214,'objeto','paper','accent'),mask('ui-sans',144,244,'"ok"','ink','menu'),mask('ui-sans',410,244,'true','ink','menu')])
        start=click(134,416);wait(b' json_nodes=2 formatted=1 preview=1',start)
        capture('notes-json-preview',[title('Notas: explorar e formatar JSON'),mask('ui-sans',136,242,'  "ok": true')])
        start=click(554,474);wait(b'status=Alteracoes aplicadas; Ctrl+Z desfaz em cada nota alterada.',start)
        app('f7');capture('notes-json-applied',[mask('terminal-mono',64,228,'  "ok": true')])

        # Create an independent source/reference pair using the existing notebook.
        start=tap('a',('ctrl',));wait(b'[NOTES] visible bytes=16',start)
        text('a\nc\n',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        start=tap('t',('ctrl',));wait(b'[NOTEBOOK] active=2 documents=3',start)
        text('a\nb\nc\n',lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        start=tap('tab',('ctrl','shift'));wait(b'[NOTEBOOK] active=1 documents=3',start)
        choose(24);capture('notes-merge-insertion',[title('Notas: integrar diferencas entre notas'),mask('ui-sans',414,214,'b','paper','accent')])
        start=click(134,416);wait(b' hunks=0 accepted=1',start)
        start=click(554,474);wait(b'status=Alteracoes aplicadas; Ctrl+Z desfaz em cada nota alterada.',start)
        app('f7');capture('notes-merge-applied',[mask('terminal-mono',64,212,'a'),mask('terminal-mono',64,228,'b'),mask('terminal-mono',64,244,'c')])

        choose(25);text('a',lambda n:b'[PRODUCTIVITY_INPUT] task= query=a value=')
        start=tap('tab');wait(b'[PRODUCTIVITY_INPUT] task= query=a value=',start)
        text('A',lambda n:b'[PRODUCTIVITY_INPUT] task= query=a value=A')
        start=tap('ret');wait(b' matches=2 plan=1',start)
        capture('notes-notebook-replace-plan',[title('Notas: substituir em todos os separadores'),mask('ui-sans',136,172,'a','ink','menu'),mask('ui-sans',136,222,'A','paper','accent')])
        start=click(554,474);wait(b'status=Alteracoes aplicadas; Ctrl+Z desfaz em cada nota alterada.',start)
        app('f7');capture('notes-notebook-replaced',[mask('terminal-mono',64,212,'A'),mask('terminal-mono',64,228,'b')])

        choose(26);capture('desktop-preset-export',[title('Ambiente: configuracoes portateis'),mask('ui-sans',136,210,'VERIDIAN-DESKTOP 1'),mask('ui-sans',136,254,'space 0 Principal')])
        start=click(554,416);wait(b'[NOTEBOOK] active=3 documents=4',start)
        # Prove import applies the captured light settings after a live dark change.
        app('f6')
        start=tap('2');wait(b'[CONSOLE] desktop theme=Escuro',start);colours=palette(1)
        choose(26);start=click(268,416);wait(b' preset=1 preset_bytes=',start)
        capture('desktop-preset-import-preview',[title('Ambiente: configuracoes portateis'),mask('ui-sans',136,246,'Principal'),mask('ui-sans',410,336,'Personalizado')])
        start=click(554,474);wait(b'[CONSOLE] desktop theme=Claro',start);colours=palette(0)
        app('f7');start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
        filename='desk.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
        start=tap('ret');wait(b'[DOCUMENT] operation=save name=desk.txt status=ready',start)
        capture('desktop-preset-saved-ram',[mask('ui-sans',56,150,'desk.txt'),mask('terminal-mono',64,212,'VERIDIAN-DESKTOP 1')])
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Productivity-ok',[r'\nProductivity-ok\n'])
        records.append({'native_productivity_suite_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'preset_saved':'tmp:desk.txt','scope':'QEMU TCG only; no hardware, cross-boot persistence or unpaced keyboard claim'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U73',description=__doc__,validate_image=validate,session_type=prompt.Session)
