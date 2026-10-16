#!/usr/bin/env python3
"""Verify native global search, catalog actions, recent apps and retained terminal/Notes input."""
import hashlib
import importlib
import json
from pathlib import Path
from PIL import Image
u=importlib.import_module('run-u61-tcg')
u57,u55,base=u.u57,u.u55,u.base
ROOT=Path(__file__).resolve().parents[1]
prompt=importlib.import_module('u62_prompt_observer')
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/launcher.rs','console/src/ui_focus.rs','console/src/input_lease.rs','tools/run-u62-tcg.py','tools/u62_prompt_observer.py']))


def build(args,run):
    u.build(args,run)
    path=run/'image.json';data=json.loads(path.read_text());data['lane']='U62';data['scenario']='global-launcher-retained-input'
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')


def validate(data,run):
    if data.get('lane')!='U62' or data.get('scenario')!='global-launcher-retained-input' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U62 requires production launcher/focus/input lease and observer receipts')
    u.validate(dict(data,lane='U61',scenario='focused-editor-and-reply-boundary'),run)


def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock')
    position=[12,36];palette=u57.u56.LIGHT
    def tap(key,modifier=None):
        start=len(session.data)
        if modifier:qmp.key(modifier,True)
        qmp.tap(key)
        if modifier:qmp.key(modifier,False)
        return start
    def launcher(start,query='',count=7,selected=None):
        marker=f'[LAUNCHER] visible query={query} count={count}'
        if selected is not None:marker+=f' selected={selected}'
        session.expect(marker.encode(),start,120)
    def visible(start,app):session.expect(f'[DESKTOP] visible app={app}'.encode(),start,120)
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
    def capture(name,labels):
        move(780,420)
        u57.capture(qmp,run,records,name,position,[(x,y,t,bg,ink) for x,y,t,ink,bg in labels],palette)
        records[-1]['launcher_glyphs_verified']=True
    def query(value):
        start=tap('f8');launcher(start)
        text(value,lambda n:f'[LAUNCHER] visible query={value[:n]} count='.encode())
        return start
    try:
        # Real partial terminal command must survive every search and application visit.
        u55.type_text(qmp,session,'echo Keep-')
        start=tap('spc','ctrl');launcher(start,'',7,4)
        capture('launcher-empty-light',[(164,109,'Abrir aplicacao',palette['ink'],palette['paper']),(216,187,'Terminal',palette['paper'],palette['cursor'])])
        text('notes',lambda n:f'[LAUNCHER] visible query={"notes"[:n]} count=1 selected=7'.encode())
        start=tap('ret');visible(start,7);session.expect(b'[NOTES] visible bytes=0',start,120)
        draft='Native draft';text(draft,lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=query('files');launcher(start,'files',1,2)
        start=click(300,201);visible(start,2);session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=tap('tab','alt');visible(start,7);session.expect(b'[NOTES] visible bytes=12 cursor=12 dirty=yes',start,120)
        start=query('settings');launcher(start,'settings',1,6)
        capture('launcher-settings-light',[(216,187,'Definicoes',palette['paper'],palette['cursor']),(174,149,'settings',palette['ink'],palette['menu'])])
        start=tap('esc');visible(start,7);session.expect(b'[NOTES] visible bytes=12 cursor=12 dirty=yes',start,120)
        start=query('zzzz');launcher(start,'zzzz',0,0)
        capture('launcher-no-results',[(174,208,'Nenhum resultado. Experimenta outro nome.',(121,120,137),palette['paper'])])
        start=tap('ret');launcher(start,'zzzz',0,0)
        start=tap('u','ctrl');launcher(start)
        text('dark',lambda n:f'[LAUNCHER] visible query={"dark"[:n]} count=1 selected=5'.encode())
        start=tap('ret');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);visible(start,7);palette=u57.u56.DARK
        start=tap('f8');launcher(start,'',7,7)
        capture('launcher-recent-dark',[(216,187,'Notas',palette['paper'],palette['cursor']),(164,109,'Abrir aplicacao',palette['ink'],palette['paper'])])
        text('terminal',lambda n:f'[LAUNCHER] visible query={"terminal"[:n]} count=1 selected=4'.encode())
        # One QMP batch: choose terminal then finish the retained command, without a paint wait.
        start=len(session.data)
        events=[]
        for key in ['ret','o','k','ret']:
            for down in [True,False]:events.append({'type':'key','data':{'down':down,'key':{'type':'qcode','data':key}}})
        qmp.request('input-send-event',{'events':events})
        at=session.expect(b'[SHELL] cmd=echo',start,120);session.expect(b'Keep-ok',at,120);session.expect(b'veridian> ',at,120)
        if b'UI terminal input refused:' in session.data or b'UI action refused:' in session.data:
            raise AssertionError('normal native launcher input was refused')
        records.append({'command':'echo Keep-ok','completed':True,'input':'native partial terminal line retained across launcher/app/theme changes; terminal selection and suffix in one QMP batch'})
        records.append({'launcher_native_workflow':True,'real_file_snapshot':6,'retained_note':draft,'search_aliases':['notes','files','settings','dark','terminal'],'empty_result_does_not_dispatch':True,'mouse_launch':True,'alt_tab_retained_draft':True,'terminal_forwarded_bytes':bytes(session.data).count(b'[CONSOLE] UI terminal byte forwarded'),'input':'real PS/2 keyboard and mouse','native_scope':'focused U62; older full scenarios not rerun'})
    finally:qmp.close()


if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U62',description=__doc__,validate_image=validate,session_type=prompt.Session)
