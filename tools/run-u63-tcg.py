#!/usr/bin/env python3
"""Native session lifecycle, overview, real operation notices and retained input."""
import hashlib
import importlib
import json
from pathlib import Path
u=importlib.import_module('run-u62-tcg')
u57,u55,base=u.u57,u.u55,u.base
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/session.rs','console/src/activity.rs','console/src/session_view.rs','tools/run-u63-tcg.py']))

def build(args,run):
    u.build(args,run)
    path=run/'image.json';data=json.loads(path.read_text());data['lane']='U63';data['scenario']='native-desktop-session'
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')

def validate(data,run):
    if data.get('lane')!='U63' or data.get('scenario')!='native-desktop-session' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U63 requires session, history, panel and observer source receipts')
    u.validate(dict(data,lane='U62',scenario='global-launcher-retained-input'),run)

def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];palette=dict(u57.u56.LIGHT,muted=(121,120,137))
    def tap(key,modifier=None):
        start=len(session.data)
        if modifier:qmp.key(modifier,True)
        qmp.tap(key)
        if modifier:qmp.key(modifier,False)
        return start
    def state(start,app,views,panel=0,maximized=0,notices=0,unread=0):
        session.expect(f'[SESSION] visible={app} views={views} panel={panel} maximized={maximized} notices={notices} unread={unread}'.encode(),start,120)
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
        records[-1]['session_glyphs_verified']=True
    checked=lambda command,expected,code=0:u55.u54.u53.u51.checked_command(session,records,command,expected,code)
    try:
        u55.type_text(qmp,session,'echo Session-')
        start=tap('f7');state(start,7,2)
        draft='Session draft'
        text(draft,lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=click(83,78);state(start,7,2,maximized=1)
        capture('session-maximized-light',[(56,118,'Sem nome',palette['ink'],palette['paper'])])
        start=click(40,48);state(start,4,2)
        start=tap('f10');state(start,4,2,panel=1)
        capture('session-overview-light',[(152,100,'Vistas abertas - F10',palette['ink'],palette['paper']),(206,201,'Notas',palette['ink'],palette['paper']),(206,221,'Minimizada - rascunho com alteracoes',palette['muted'],palette['paper'])])
        tap('down');start=tap('ret');state(start,7,2,maximized=1)
        session.expect(b'[NOTES] visible bytes=13 cursor=13 dirty=yes',start,120)
        start=click(59,48);state(start,7,2)
        start=tap('s','ctrl');session.expect(b'[DIALOG] visible kind=save',start,120)
        name='u63-note.txt';text(name,lambda n:f'[DIALOG] visible kind=save name={name[:n]}'.encode())
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u63-note.txt status=ready',start,120);state(start,7,2,notices=1,unread=1)
        capture('session-save-toast-light',[(460,38,'Nota guardada',palette['cursor'],palette['paper']),(460,61,name,palette['muted'],palette['paper'])])
        text('!',lambda n:b'[NOTES] visible bytes=14')
        start=tap('s','ctrl');session.expect(b'[DIALOG] visible kind=save',start,120)
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u63-note.txt status=exists creation=not-created',start,120);state(start,7,2,notices=2,unread=2)
        start=tap('f11');state(start,7,2,panel=2,notices=2,unread=2)
        capture('session-notifications-light',[(152,100,'Notificacoes - F11',palette['ink'],palette['paper']),(164,150,'Gravacao sem sucesso',palette['paper'],palette['cursor']),(366,150,name,palette['paper'],palette['cursor']),(164,200,'Nota guardada',palette['ink'],palette['paper'])])
        start=tap('spc');state(start,7,2,panel=2,notices=2,unread=1)
        start=tap('ret');state(start,7,2,notices=2,unread=1)
        start=click(44,78);state(start,4,1,notices=2,unread=1)
        start=click(44,78);state(start,0,0,notices=2,unread=1)
        for key in ['b','a','d']:qmp.tap(key)
        capture('session-desktop-light',[])
        start=tap('f8');session.expect(b'[LAUNCHER] visible query= count=9',start,120)
        text('notes',lambda n:f'[LAUNCHER] visible query={"notes"[:n]} count=1 selected=7'.encode())
        start=tap('ret');state(start,7,1,notices=2,unread=1);session.expect(b'[NOTES] visible bytes=14 cursor=14 dirty=yes',start,120)
        start=tap('f11');state(start,7,1,panel=2,notices=2,unread=1)
        start=click(200,485);state(start,7,1,panel=2,notices=2,unread=0)
        start=click(340,485);state(start,7,1,panel=2)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);palette=dict(u57.u56.DARK,muted=(177,173,195))
        capture('session-notifications-empty-dark',[(152,100,'Notificacoes - F11',palette['ink'],palette['paper']),(164,182,'Sem operacoes registadas nesta sessao.',palette['muted'],palette['paper'])])
        start=tap('f4');state(start,4,2)
        start=len(session.data);u55.type_text(qmp,session,'ok\n');at=session.expect(b'[SHELL] cmd=echo',start,120);session.expect(b'Session-ok',at,120)
        checked('run cat tmp:u63-note.txt',u55.u54.u53.u50.raw_literal(draft))
        if b'UI terminal input refused:' in session.data or b'UI action refused:' in session.data:raise AssertionError('normal session workflow input refused')
        records.append({'session_native_workflow':True,'retained_draft':draft+'!','saved_original':draft,'minimize_restore':True,'close_reopen':True,'maximize_restore':True,'empty_desktop_keys_ignored':'bad','retained_terminal_command':'echo Session-ok','real_operation_notices':2,'exclusive_name_refusal':True,'mark_read_clear_read':True,'storage':'tmp: RAM only','input':'real PS/2 keyboard and mouse','scope':'focused U63; older full scenarios not rerun'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U63',description=__doc__,validate_image=validate,session_type=u.prompt.Session)
