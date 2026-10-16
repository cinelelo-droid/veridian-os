#!/usr/bin/env python3
"""Verify native editor selection, clipboard, history, search, themes and saved bytes."""
import hashlib
import importlib
import json
from pathlib import Path
from PIL import Image
u = importlib.import_module('run-u60-tcg')
u57, u55, base = u.u57, u.u55, u.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u.SOURCES + ['console/src/edit_history.rs', 'console/src/text_search.rs', 'tools/run-u61-tcg.py']))


def build(args, run):
    u.build(args, run)
    path = run / 'image.json'
    data = json.loads(path.read_text())
    data['lane'] = 'U61'
    data['scenario'] = 'focused-editor-and-reply-boundary'
    data['source_sha256'].update({p: hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2)+'\n')


def validate(data, run):
    if data.get('lane') != 'U61' or data.get('scenario') != 'focused-editor-and-reply-boundary' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U61 requires editor, history, search and focused observer source receipts')
    u.validate(dict(data, lane='U60'), run)


def exercise(session, records):
    u.exercise_reply_boundary(session, records)
    run = Path(session.log.name).parent
    qmp = u55.u54.u53.Qmp(run/'monitor.sock')
    position = [12,36]
    palette = u57.u56.LIGHT

    def tap(key, modifier=None):
        start = len(session.data)
        if modifier: qmp.key(modifier, True)
        qmp.tap(key)
        if modifier: qmp.key(modifier, False)
        return start

    def wait(start, length, cursor=None, selected=None, clipboard=None, query=None):
        marker = f'[NOTES] visible bytes={length}'
        if cursor is not None: marker += f' cursor={cursor}'
        session.expect(marker.encode(), start, 120)
        if selected is not None: session.expect(f'[EDITOR] selected={selected} '.encode(), start, 120)
        if clipboard is not None: session.expect(f' clipboard={clipboard} '.encode(), start, 120)
        if query is not None: session.expect(f' query={query} matches='.encode(), start, 120)

    def type_text(value, marker):
        for offset in range(0,len(value),8):
            start = len(session.data)
            for char in value[offset:offset+8]:
                shifted = char.isupper() or char in u55.u54.u53.SHIFT
                key = u55.u54.u53.SHIFT.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted: qmp.key('shift',True)
                qmp.tap(key)
                if shifted: qmp.key('shift',False)
            session.expect(marker(offset+len(value[offset:offset+8])), start, 120)

    def move(x,y):
        while position != [x,y]:
            dx,dy = max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]))
            start = len(session.data)
            qmp.request('input-send-event', {'events':[
                {'type':'rel','data':{'axis':'x','value':dx}},
                {'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0] += dx; position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)

    def click(x,y):
        move(x,y); start = len(session.data)
        for down in [True,False]:
            qmp.request('input-send-event', {'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start

    def capture(name, text, selected=False, search=False):
        move(780,420)
        labels = [(56,118,'Sem nome',palette['paper'],palette['ink'])]
        u57.capture(qmp,run,records,name,position,labels,palette)
        frame = Image.open(run/(name+'.png')).convert('RGB')
        ink,bg = (palette['paper'],palette['cursor']) if selected else (palette['ink'],palette['paper'])
        u57.verify_text(frame,'terminal-mono',64,178,text,ink,bg)
        checks=[{'font':'terminal-mono','x':64,'y':178,'text':text,'ink':ink,'background':bg}]
        if search:
            u57.verify_text(frame,'ui-sans',64,475,'alpha',palette['paper'],palette['cursor'])
            checks.append({'font':'ui-sans','x':64,'y':475,'text':'alpha','ink':palette['paper'],'background':palette['cursor']})
        records[-1]['editor_glyphs_verified']=checks

    checked=lambda command,expected,code=0: u55.u54.u53.u51.checked_command(session,records,command,expected,code)
    try:
        start=tap('f7');wait(start,0,0,0)
        draft='Alpha beta ALPHA'
        type_text(draft,lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=tap('home','shift');wait(start,16,0,16)
        start=tap('a','ctrl');wait(start,16,16,16)
        capture('editor-selected-light',draft,True)
        start=tap('c','ctrl');wait(start,16,16,16,16)
        start=tap('x','ctrl');wait(start,0,0,0,16)
        start=tap('v','ctrl');wait(start,16,16,0,16)
        start=click(106,153);wait(start,0,0,0,16)
        start=click(214,153);wait(start,16,16,0,16)
        capture('editor-history-restored',draft)
        start=tap('f','ctrl');wait(start,16,16,0,16)
        type_text('alpha',lambda n:f' query={"alpha"[:n]} matches=2'.encode())
        wait(start,16,5,5,16,'alpha')
        capture('editor-search-light','Alpha',True,True)
        start=tap('ret');wait(start,16,16,5)
        start=click(506,483);wait(start,16,5,5)
        # Enter left the query field: normal typing replaces the selected result.
        start=tap('z');wait(start,12,1,0)
        start=tap('z','ctrl');wait(start,16,5,0)
        start=tap('esc');wait(start,16,5,0)
        start=tap('end');wait(start,16,16,0)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120)
        palette=u57.u56.DARK
        capture('editor-dark',draft)
        start=tap('f6');session.expect(b'[DESKTOP] visible app=6',start,120)
        start=tap('f7');wait(start,16,16,0,16)
        start=tap('s','ctrl');session.expect(b'[DIALOG] visible kind=save',start,120)
        name='u61-edit.txt'
        type_text(name,lambda n:f'[DIALOG] visible kind=save name={name[:n]}'.encode())
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u61-edit.txt status=ready',start,120)
        session.expect(b' dirty=no pending=no',start,120)
        # The saved revision is recoverable through undo/redo without losing its identity.
        start=tap('1','shift');wait(start,17,17,0)
        start=tap('z','ctrl');wait(start,16,16,0)
        session.expect(b' dirty=no pending=no',start,120)
        checked('run cat tmp:u61-edit.txt',u55.u54.u53.u50.raw_literal(draft))
        records.append({'editor_native_workflow':True,'shift_selection':True,'clipboard_cut_paste':True,
            'mouse_undo_redo':True,'case_insensitive_matches':2,'search_result_replacement_undo':True,
            'saved_revision_restored_clean':True,'saved_bytes':draft,'storage':'tmp: RAM only',
            'input':'real PS/2 keyboard and mouse','native_scope':'focused U61 plus reply-boundary; older full scenarios not rerun'})
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U61',description=__doc__,validate_image=validate,session_type=u55.u54.u53.u50.Session)
