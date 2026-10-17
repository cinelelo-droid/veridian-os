#!/usr/bin/env python3
"""Five native workflows: buffered input, file navigation, Notes structure, calculator memory and searchable help."""
import hashlib
import importlib
import json
from pathlib import Path
import subprocess
from PIL import Image
u=importlib.import_module('run-u69-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+name+'.rs' for name in ['compact_text','file_history','outline','components','canvas','controls']]+['tools/run-u70-tcg.py']))
def build(args,run):
    u.build(args,run);path=run/'image.json';data=json.loads(path.read_text());data.update(lane='U70',scenario='native-desktop-workflows')
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')
def validate(data,run):
    if data.get('lane')!='U70' or data.get('scenario')!='native-desktop-workflows' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U70 requires all five workflows and its actual observer')
    u.validate(dict(data,lane='U69',scenario='native-desktop-expansion'),run)
def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36]
    palette=dict(u57.u56.LIGHT,muted=(121,120,137))
    def tap(key,modifiers=()):
        start=len(session.data)
        for modifier in modifiers:qmp.key(modifier,True)
        qmp.tap(key)
        for modifier in reversed(modifiers):qmp.key(modifier,False)
        return start
    def move(x,y):
        while position!=[x,y]:
            dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
            qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0]+=dx;position[1]+=dy;session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(),start,30)
    def click(x,y):
        move(x,y);start=len(session.data)
        for down in (True,False):qmp.request('input-send-event',{'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start
    def note(start,length,cursor,dirty=True):session.expect(f'[NOTES] visible bytes={length} cursor={cursor} dirty={"yes" if dirty else "no"}'.encode(),start,120)
    shifted_keys=dict(u55.u54.u53.SHIFT,**{'(':'9',')':'0','*':'8','%':'5','#':'3'})
    def field(value,marker):
        for offset in range(0,len(value),4):
            start=len(session.data)
            for char in value[offset:offset+4]:
                shifted=char.isupper() or char in shifted_keys
                key=shifted_keys.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted:qmp.key('shift',True)
                qmp.tap(key)
                if shifted:qmp.key('shift',False)
            session.expect(marker(offset+len(value[offset:offset+4])),start,120)
    def capture(name,labels=(),texts=(),caret=None):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,labels,palette)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,text,ink,bg in texts:
            u57.verify_text(frame,font,x,y,text,ink,bg);verified.append({'font':font,'x':x,'y':y,'text':text,'ink':ink,'background':bg})
        records[-1]['toolkit_glyphs_verified']=verified
        records[-1]['palette']=palette
        if caret:
            x,y,width,height,colour=caret
            assert all(frame.getpixel((xx,yy))==colour for yy in range(y,y+height) for xx in range(x,x+width))
            records[-1]['strong_caret_pixels']={'x':x,'y':y,'width':width,'height':height,'colour':colour}
    checked=lambda command,expected,exit_code=None:u55.u54.u53.u51.checked_command(session,records,command,expected,exit_code)
    try:
        start=tap('f7');note(start,0,0,False)
        burst='Az1+_9b?'
        batches=[]
        for offset in range(0,len(burst),2):
            events=[]
            def edge(key,down):events.append({'type':'key','data':{'down':down,'key':{'type':'qcode','data':key}}})
            for char in burst[offset:offset+2]:
                shifted=char.isupper() or char in shifted_keys
                key=shifted_keys.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted:edge('shift',True)
                edge(key,True);edge(key,False)
                if shifted:edge('shift',False)
            # Set-2 make/break costs three bytes per key; a Shift pair costs
            # another three. Two logical characters require at most12 of16.
            start=len(session.data);qmp.request('input-send-event',{'events':events})
            accepted=min(offset+2,len(burst));note(start,accepted,accepted)
            batches.append({'logical_characters':len(burst[offset:offset+2]),'qmp_events':len(events),'set2_queue_bytes_upper_bound':12})
        capture('notes-bounded-keyboard-input',texts=[('terminal-mono',64,212,burst,palette['ink'],palette['paper'])])
        records.append({'input_text':burst,'logical_characters':len(burst),'batches':batches,'observer_waits_for_model_between_batches':True,'contents_verified_by_native_pixels':True,'scope':'downstream backpressure; physical unpaced burst loss is not claimed fixed'})

        start=tap('a',('ctrl',));session.expect(b'[EDITOR] selected='+str(len(burst)).encode(),start,120)
        text='# Roadmap\n- [ ] ship\n## Review\n* [x] done'
        field(text,lambda n:f'[NOTES] visible bytes={n} cursor={n} dirty=yes'.encode())
        start=tap('o',('ctrl',));session.expect(b'[TEXTTOOLS] words=5 lines=4',start,120)
        capture('notes-live-structure',[(188,162,'Estrutura: titulos e tarefas',palette['paper'])],texts=[('ui-sans',196,198,'Roadmap',palette['paper'],palette['cursor']),('ui-sans',196,224,'[ ] ship',palette['ink'],palette['menu'])])
        start=tap('down');session.expect(b'[TEXTTOOLS] words=5 lines=4',start,120)
        start=tap('spc');note(start,len(text),14)
        capture('notes-task-completed',texts=[('ui-sans',196,224,'[x] ship',palette['paper'],palette['cursor'])])
        start=tap('ret');note(start,len(text),10)
        start=tap('z',('ctrl',));session.expect(b'[NOTES] visible bytes=',start,120)
        capture('notes-task-undo',texts=[('terminal-mono',64,228,'- [ ] ship',palette['ink'],palette['paper'])])
        start=tap('y',('ctrl',));session.expect(b'[NOTES] visible bytes=',start,120)

        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        for _ in range(3):start=tap('down')
        session.expect(b'[FILES] selected name=hello.txt',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        start=tap('left',('alt',));session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=tap('right',('alt',));session.expect(b'[FILES] opening',start,120);session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        capture('files-history-fresh-preview',texts=[('ui-sans',200,151,'Texto',palette['muted'],palette['paper']),('ui-sans',244,151,'hello.txt',palette['ink'],palette['paper'])])
        start=click(100,204);session.expect(b'[FILES] visible root=tmp:',start,120)
        start=click(104,118);session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        capture('files-history-pointer-back',texts=[('ui-sans',200,151,'Texto',palette['muted'],palette['paper']),('ui-sans',244,151,'hello.txt',palette['ink'],palette['paper'])])

        start=tap('f12');session.expect(b'[SESSION] visible=12',start,120)
        field('12+8',lambda n:('[CALC] input='+'12+8'[:n]).encode())
        start=tap('ret');session.expect(b'[CALC] input=12+8 result=20 history=1 status=ready',start,120)
        start=click(456,472);session.expect(b'[CALC] input=12+8 result=20',start,120)
        start=tap('c');session.expect(b'[CALC] input= result=none',start,120)
        field('2*',lambda n:('[CALC] input='+'2*'[:n]).encode())
        start=click(580,472);session.expect(b'[CALC] input=2*20 result=none',start,120)
        start=tap('ret');session.expect(b'[CALC] input=2*20 result=40 history=2 status=ready',start,120)
        capture('calculator-memory-recall',texts=[('terminal-mono',496,430,'20',palette['ink'],palette['paper']),('terminal-mono',56,208,'40',palette['ink'],palette['paper'])])
        field('7*',lambda n:('[CALC] input='+'7*'[:n]).encode())
        start=tap('up');session.expect(b'[CALC] input=2*20 result=40',start,120)
        start=tap('down');session.expect(b'[CALC] input=7*',start,120)
        start=tap('a');session.expect(b'[CALC] input=7*40 result=none',start,120)
        start=tap('ret');session.expect(b'[CALC] input=7*40 result=280 history=3 status=ready',start,120)
        capture('calculator-last-answer',texts=[('terminal-mono',56,208,'280',palette['ink'],palette['paper'])])

        start=tap('f1');session.expect(b'[DESKTOP] visible app=1',start,120)
        field('memoria',lambda n:b'[DESKTOP] visible app=1')
        capture('help-search-calculator',texts=[('ui-sans',64,162,'memoria',palette['paper'],palette['cursor'])],labels=[(56,196,'Calculadora de inteiros (F12)',palette['paper'])])
        start=tap('esc');session.expect(b'[DESKTOP] visible app=1',start,120)
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        checked('echo Five-workflows-ok',[r'\nFive-workflows-ok\n'])
        records.append({'native_workflows_complete':True,'implementations':5,'memory_page_limit':60,'claims':'QEMU TCG only; bounded PS2 burst, no arbitrary-length hardware-input claim'})
    finally:qmp.close()
if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U70',description=__doc__,validate_image=validate,session_type=prompt.Session)
