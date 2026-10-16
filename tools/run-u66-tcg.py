#!/usr/bin/env python3
"""Native drag selection, mouse clipboard, scroll thumbs and retained application state."""
import hashlib
import importlib
import json
from pathlib import Path
import re
from PIL import Image
u=importlib.import_module('run-u65-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/pointer_events.rs','console/src/pointer_capture.rs','console/src/scrollbar.rs','tools/run-u66-tcg.py']))

def build(args,run):
    u.build(args,run)
    path=run/'image.json';data=json.loads(path.read_text());data.update(lane='U66',scenario='native-pointer-workbench')
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')

def validate(data,run):
    if data.get('lane')!='U66' or data.get('scenario')!='native-pointer-workbench' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U66 requires actual pointer transport, capture, scrollbar and observer source receipts')
    u.validate(dict(data,lane='U65',scenario='native-damaged-region-composition'),run)

def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36]
    palette=dict(u57.u56.LIGHT,muted=(121,120,137))
    def tap(key,modifier=None):
        start=len(session.data)
        if modifier:qmp.key(modifier,True)
        qmp.tap(key)
        if modifier:qmp.key(modifier,False)
        return start
    def note(start,length,cursor=None,dirty=True):
        session.expect(f'[NOTES] visible bytes={length} cursor={length if cursor is None else cursor} dirty={"yes" if dirty else "no"}'.encode(),start,120)
    def scroll(start,app,top,total,page,captured):
        marker=f'[SCROLL] app={app} top={top} total={total} page={page} captured={captured}'.encode()
        session.expect(marker,start,120)
        records.append({'scroll_receipt':marker.decode(),'raw_interval':[start,len(session.data)]})
    def text(value):
        for offset in range(0,len(value),4):
            start=len(session.data)
            for char in value[offset:offset+4]:
                shifted=char.isupper() or char in u55.u54.u53.SHIFT
                key=u55.u54.u53.SHIFT.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted:qmp.key('shift',True)
                qmp.tap(key)
                if shifted:qmp.key('shift',False)
            note(start,offset+len(value[offset:offset+4]))
    def move(x,y):
        while position!=[x,y]:
            dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
            qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0]+=dx;position[1]+=dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(),start,30)
    def button(down):
        qmp.request('input-send-event',{'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
    def click(x,y):
        move(x,y);start=len(session.data);button(True);button(False);return start
    def drag_start(x,y):
        move(x,y);start=len(session.data);button(True);return start
    def drag_end(x,y):
        move(x,y);start=len(session.data);button(False);return start
    def capture(name,labels,body=None,body_ink=None,body_bg=None):
        move(779,420);move(780,420)
        u57.capture(qmp,run,records,name,position,labels,palette)
        if body is not None:
            ink=palette['ink'] if body_ink is None else body_ink
            bg=palette['paper'] if body_bg is None else body_bg
            frame=Image.open(run/(name+'.png')).convert('RGB');u57.verify_text(frame,'terminal-mono',64,212,body,ink,bg)
            records[-1]['actual_note_glyphs_verified']=[{'font':'terminal-mono','x':64,'y':212,'text':body,'ink':ink,'background':bg}]
        records[-1]['pointer_workbench_capture']=True
    checked=lambda command,expected:u55.u54.u53.u51.checked_command(session,records,command,expected,0)
    try:
        u55.type_text(qmp,session,'echo Pointer-')
        start=tap('f7');note(start,0,dirty=False);text('Alpha Beta')
        start=drag_start(64,218);scroll(start,7,0,1,14,1)
        start=drag_end(104,218);session.expect(b'[EDITOR] selected=5',start,120);scroll(start,7,0,1,14,0)
        capture('pointer-text-selection-light',[(532,446,'Selecao',palette['paper'],palette['muted'])],'Alph',palette['paper'],palette['cursor'])
        start=click(320,188);session.expect(b'clipboard=5',start,120)
        start=click(724,122);note(start,0,dirty=False)
        start=click(530,188);note(start,5)
        capture('pointer-pasted-document-light',[(56,150,'Sem nome',palette['paper'])],'Alpha')
        start=click(724,122);note(start,0,dirty=False)
        long=''.join(chr(65+i)+'\n' for i in range(20));text(long)
        # The insertion row20 is retained while the thumb moves the viewport.
        start=drag_start(754,290);scroll(start,7,7,21,14,1)
        start=drag_end(754,212);scroll(start,7,0,21,14,0)
        capture('pointer-note-scroll-top-light',[(240,446,'Linha',palette['paper'],palette['muted'])],'A')
        start=drag_start(754,212);scroll(start,7,0,21,14,1)
        start=drag_end(754,432);scroll(start,7,7,21,14,0)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);scroll(start,7,7,21,14,0)
        palette=dict(u57.u56.DARK,muted=(177,173,195))
        capture('pointer-note-scroll-bottom-dark',[(240,446,'Linha',palette['paper'],palette['muted'])],'H')
        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(230,214);session.expect(b'[FILES] selected name=binary.bin',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=binary.bin bytes=2051 captured=1024 page=0 mode=hex status=ready',start,120)
        start=drag_start(754,185);scroll(start,2,0,6,1,1)
        start=drag_end(754,399);scroll(start,2,5,6,1,0)
        capture('pointer-file-preview-last-page-dark',[(200,151,'Dados binarios',palette['paper'],palette['muted'])])
        start=tap('f3');session.expect(b'[MONITOR] visible rows=',start,120)
        session.expect(b' filter=all status=ready',start,120)
        view=bytes(session.data[start:]).replace(b'\r',b'')
        found=list(re.finditer(rb'\[MONITOR\] visible rows=(\d+) shown=(\d+) page=0 filter=all status=ready',view));assert found
        count=int(found[-1][2]);pages=(count+5)//6;assert pages>1
        start=drag_start(746,285);scroll(start,3,0,pages,1,1)
        start=drag_end(746,442);scroll(start,3,pages-1,pages,1,0)
        capture('pointer-process-last-page-dark',[(56,112,'Atividade do sistema',palette['paper'])])
        start=tap('f7');note(start,40,cursor=40);scroll(start,7,7,21,14,0)
        start=tap('tab','ctrl');note(start,10,cursor=5)
        start=tap('tab','ctrl');note(start,5)
        start=tap('s','ctrl');session.expect(b'[DIALOG] visible kind=save',start,120)
        filename='u66-drag.txt'
        for offset in range(0,len(filename),4):
            start=len(session.data)
            for char in filename[offset:offset+4]:qmp.tap(u55.u54.u53.PLAIN.get(char,char))
            session.expect(f'[DIALOG] visible kind=save name={filename[:offset+4]}'.encode(),start,120)
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u66-drag.txt status=ready',start,120);note(start,5,dirty=False)
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        u55.type_text(qmp,session,'ok');qmp.tap('ret');at=session.expect(b'[SHELL] cmd=echo',start,120);session.expect(b'Pointer-ok',at,120)
        checked('run cat tmp:u66-drag.txt',u55.u54.u53.u50.raw_literal('Alpha'))
        for refused in [b'UI terminal input refused:',b'UI action refused:',b'pointer gesture cancelled']:
            if refused in session.data:raise AssertionError('normal pointer workflow refusal/cancellation')
        records.append({'native_pointer_workflow':True,'selected_exact_bytes':'Alpha','clipboard':'mouse Copy / new tab / mouse Paste',
            'note_scroll':{'rows':21,'top':0,'bottom':7,'caret':40,'bytes':40},'preview_scroll':{'bytes':2051,'captured':1024,'last_page':5},
            'monitor_last_page':pages-1,'retained_terminal_command':'echo Pointer-ok','saved_ram_file':filename,'saved_original':'Alpha',
            'input':'real PS/2 relative motion, held/released left button and keyboard; GUI text paced in batches of at most4 characters',
            'scope':'focused U66; flat file list scrollbar covered in H with16 rows; no wheel negotiation or timer autoscroll'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U66',description=__doc__,validate_image=validate,session_type=prompt.Session)
