#!/usr/bin/env python3
"""Native multi-document tabs, background save ownership, copy/history, import and close protection."""
import hashlib
import importlib
import json
from pathlib import Path
from PIL import Image
u=importlib.import_module('run-u63-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/notebook.rs','tools/run-u64-tcg.py']))

def build(args,run):
    u.build(args,run)
    path=run/'image.json';data=json.loads(path.read_text());data['lane']='U64';data['scenario']='native-document-workbench'
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')

def validate(data,run):
    if data.get('lane')!='U64' or data.get('scenario')!='native-document-workbench' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U64 requires production notebook, shared history and observer source receipts')
    u.validate(dict(data,lane='U63',scenario='native-desktop-session'),run)

def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];palette=dict(u57.u56.LIGHT,muted=(121,120,137))
    def tap(key,modifier=None):
        start=len(session.data)
        if modifier:qmp.key(modifier,True)
        qmp.tap(key)
        if modifier:qmp.key(modifier,False)
        return start
    def book(start,active,count,dirty,pending=0):
        session.expect(f'[NOTEBOOK] active={active} documents={count} dirty={dirty} pending={pending}'.encode(),start,120)
    def note(start,length,dirty=True):
        session.expect(f'[NOTES] visible bytes={length} cursor={length} dirty={"yes" if dirty else "no"}'.encode(),start,120)
    def text(value,marker):
        for offset in range(0,len(value),8):
            start=len(session.data)
            for char in value[offset:offset+8]:
                shifted=char.isupper() or char in u55.u54.u53.SHIFT
                key=u55.u54.u53.SHIFT.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted:qmp.key('shift',True)
                qmp.tap(key)
                if shifted:qmp.key('shift',False)
            session.expect(marker(offset+len(value[offset:offset+8])),start,120)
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
    def capture(name,labels,body=None):
        # A fresh painted-position receipt follows the provider's optional composition.
        # Repeated captures at the same coordinates otherwise have no readiness edge.
        move(779,420)
        move(780,420)
        u57.capture(qmp,run,records,name,position,[(x,y,t,bg,ink) for x,y,t,ink,bg in labels],palette)
        records[-1]['notebook_glyphs_verified']=True
        if body is not None:
            frame=Image.open(run/(name+'.png')).convert('RGB')
            u57.verify_text(frame,'terminal-mono',64,212,body,palette['ink'],palette['paper'])
            records[-1]['actual_note_glyphs_verified']=[{'font':'terminal-mono','x':64,'y':212,'text':body,'ink':palette['ink'],'background':palette['paper']}]
    checked=lambda command,expected,code=0:u55.u54.u53.u51.checked_command(session,records,command,expected,code)
    try:
        u55.type_text(qmp,session,'echo Tabs-')
        start=tap('f7');book(start,0,1,0)
        text('Alpha',lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=tap('t','ctrl');book(start,1,2,1)
        text('Beta',lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=tap('tab','ctrl');book(start,0,2,2);note(start,5)
        start=tap('a','ctrl');session.expect(b'[EDITOR] selected=5',start,120)
        start=tap('c','ctrl');session.expect(b'clipboard=5',start,120)
        start=tap('end');note(start,5)
        start=tap('s','ctrl');session.expect(b'[DIALOG] visible kind=save',start,120)
        filename='u64-a.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
        # One native batch: submit immutable A, then switch to B before the worker wakes.
        start=len(session.data);events=[]
        for key,down in [('ret',True),('ret',False),('ctrl',True),('tab',True),('tab',False),('ctrl',False)]:events.append({'type':'key','data':{'down':down,'key':{'type':'qcode','data':key}}})
        qmp.request('input-send-event',{'events':events})
        session.expect(b'[DOCUMENT] operation=save name=u64-a.txt status=ready',start,120)
        book(start,1,2,1);note(start,4)
        capture('notebook-background-save-light',[(56,113,filename,palette['ink'],palette['menu']),(218,113,'Nota',palette['paper'],palette['cursor']),(56,150,'Sem nome',palette['ink'],palette['paper'])],'Beta')
        start=tap('v','ctrl');note(start,9)
        start=tap('z','ctrl');note(start,4)
        start=tap('y','ctrl');note(start,9)
        start=tap('tab','ctrl');book(start,0,2,1);note(start,5,False)
        start=tap('z','ctrl');note(start,4)
        start=tap('y','ctrl');note(start,5,False)
        start=tap('tab','ctrl');note(start,9)
        start=click(352,122);session.expect(b'[DIALOG] visible kind=close-tab',start,120)
        capture('notebook-close-protection',[(200,184,'Fechar documento alterado?',palette['ink'],palette['paper'])])
        start=tap('esc');note(start,9)
        start=tap('w','ctrl');session.expect(b'[DIALOG] visible kind=close-tab',start,120)
        start=tap('ret');book(start,0,1,0);note(start,5,False)
        start=click(724,122);book(start,1,2,0)
        start=tap('v','ctrl');note(start,5)
        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(230,248);session.expect(b'[FILES] selected name=hello.txt',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=text status=ready',start,120)
        start=click(100,314);book(start,2,3,2)
        start=tap('end');session.expect(b'[NOTES] visible bytes=49',start,120)
        payload=importlib.import_module('build_d1_disk').FILES[0][1].decode('ascii').rstrip('\n')
        capture('notebook-import-light',[(56,150,'Sem nome',palette['ink'],palette['paper'])],payload)
        start=tap('t','ctrl');book(start,3,4,2)
        text('Fourth',lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=tap('t','ctrl');book(start,3,4,3);session.expect(b'Maximo de 4 notas abertas. Fecha um separador.',start,120)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);book(start,3,4,3);palette=dict(u57.u56.DARK,muted=(177,173,195))
        capture('notebook-four-tabs-dark',[(56,113,filename,palette['ink'],palette['menu']),(542,113,'Nota',palette['paper'],palette['cursor']),(56,150,'Sem nome',palette['ink'],palette['paper'])],'Fourth')
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        start=len(session.data);u55.type_text(qmp,session,'ok');qmp.tap('ret');at=session.expect(b'[SHELL] cmd=echo',start,120);session.expect(b'Tabs-ok',at,120)
        checked('run cat tmp:u64-a.txt',u55.u54.u53.u50.raw_literal('Alpha'))
        if b'UI terminal input refused:' in session.data or b'UI action refused:' in session.data:raise AssertionError('normal notebook workflow input refused')
        records.append({'notebook_native_workflow':True,'background_save':'A submitted and Ctrl+Tab to B in one QMP batch; result updates inactive A','saved_original':'Alpha','other_draft':'BetaAlpha','clipboard_across_documents':True,'undo_redo_per_document':True,'close_cancel_then_confirm':True,'mouse_add_tab':True,'actual_file_import_bytes':49,'capacity_refusal_preserved':'Fourth','capacity':4,'retained_terminal_command':'echo Tabs-ok','storage':'tmp: RAM only','input':'real PS/2 keyboard and mouse','scope':'focused U64; older full native scenarios not rerun'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U64',description=__doc__,validate_image=validate,session_type=prompt.Session)
