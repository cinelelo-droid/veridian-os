#!/usr/bin/env python3
"""Exercise native notes, exclusive RAM saves, imports, search, sorting and confirmed removal."""
import hashlib
import importlib
import json
from pathlib import Path
from PIL import Image

u59 = importlib.import_module('run-u59-tcg')
u57, u55, base = u59.u57, u59.u55, u59.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u59.SOURCES + [f'console/src/{n}.rs' for n in
    ['provider', 'buffer', 'document', 'document_ops', 'document_worker', 'notes', 'dialogs']] +
    ['userland_rt/src/writer.rs', 'userland_rt/src/removal.rs', 'tools/run-u60-tcg.py']))


def build(args, run):
    u59.build(args, run)
    path = run / 'image.json'
    data = json.loads(path.read_text())
    data['lane'] = 'U60'
    data['source_sha256'].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    data['desktop_applications'].append('notes')
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + '\n')


def validate(data, run):
    if data.get('lane') != 'U60' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U60 requires actual document, SDK and observer receipts')
    u59.validate(dict(data, lane='U59'), run)


def exercise_documents(session, records):
    session.expect(b'[CONSOLE] desktop composed strips=25', 0, 180)
    run = Path(session.log.name).parent
    qmp = u55.u54.u53.Qmp(run / 'monitor.sock')
    position = next((list(r['pointer_position']) for r in reversed(records) if 'pointer_position' in r), [12, 36])
    palette = u57.u56.LIGHT

    def tap(key):
        start = len(session.data)
        qmp.tap(key)
        return start

    def ctrl(key):
        start = len(session.data)
        qmp.key('ctrl', True); qmp.tap(key); qmp.key('ctrl', False)
        return start

    def visible(app, start):
        return session.expect(f'[DESKTOP] visible app={app}'.encode(), start, 120)

    def move(x, y):
        while position != [x, y]:
            dx, dy = max(-80, min(80, x-position[0])), max(-80, min(80, y-position[1]))
            start = len(session.data)
            qmp.request('input-send-event', {'events': [
                {'type': 'rel', 'data': {'axis':'x', 'value':dx}},
                {'type': 'rel', 'data': {'axis':'y', 'value':dy}}]})
            position[0] += dx; position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)

    def click(x,y):
        move(x,y); start = len(session.data)
        for down in [True,False]:
            qmp.request('input-send-event', {'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start

    def text(value, marker):
        # Eight intents per batch, below the production queue's fifteen-slot bound.
        for offset in range(0,len(value),8):
            start = len(session.data)
            for char in value[offset:offset+8]:
                shifted = char.isupper() or char in u55.u54.u53.SHIFT
                key = u55.u54.u53.SHIFT.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted: qmp.key('shift',True)
                qmp.tap(key)
                if shifted: qmp.key('shift',False)
            session.expect(marker(offset+len(value[offset:offset+8])),start,120)

    def note(length, start, dirty=True):
        session.expect(f'[NOTES] visible bytes={length}'.encode(),start,120)
        session.expect((' dirty='+('yes' if dirty else 'no')+' pending=no').encode(),start,120)

    def dialog(kind, start):
        session.expect(f'[DIALOG] visible kind={kind}'.encode(),start,120)

    def capture(name, labels=(), lines=()):
        move(780,420)
        u57.capture(qmp,run,records,name,position,[(x,y,t,palette['paper'],ink or palette['ink']) for x,y,t,ink in labels],palette)
        frame = Image.open(run/(name+'.png')).convert('RGB')
        for row, value in lines:
            u57.verify_text(frame,'terminal-mono',64,178+row*16,value,palette['ink'],palette['paper'])
        records[-1]['actual_note_glyphs_verified'] = [{'row':r,'text':v,'x':64,'y':178+r*16} for r,v in lines]

    checked = lambda command, expected, code=0: u55.u54.u53.u51.checked_command(session,records,command,expected,code)
    try:
        start=tap('f7'); note(0,start,False)
        draft='VeridianOS native note\nSecond linX'
        text(draft,lambda n:f'[NOTES] visible bytes={n}'.encode())
        start=tap('backspace');note(len(draft)-1,start)
        text('e',lambda n:f'[NOTES] visible bytes={len(draft)}'.encode())
        draft=draft[:-1]+'e'
        capture('documents-notes-light',[(56,118,'Sem nome',None)],[(0,'VeridianOS native note'),(1,'Second line')])
        start=ctrl('s');dialog('save',start)
        name='u60-note.txt'
        text(name,lambda n:f'[DIALOG] visible kind=save name={name[:n]}'.encode())
        capture('documents-save-dialog',[(200,184,'Guardar como',None)])
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u60-note.txt status=ready',start,120);note(len(draft),start,False)
        capture('documents-saved-light',[(56,118,'u60-note.txt',None)],[(0,'VeridianOS native note'),(1,'Second line')])
        checked('run cat tmp:u60-note.txt',u55.u54.u53.u50.raw_literal(draft))
        start=tap('f7');note(len(draft),start,False)
        start=ctrl('s');dialog('save',start);start=tap('ret')
        session.expect(b'[DOCUMENT] operation=save name=u60-note.txt status=exists creation=not-created',start,120)
        session.expect(b'Ja existe. Escolhe outro nome; rascunho mantido.',start,120)
        capture('documents-existing-name',[(56,476,'Ja existe. Escolhe outro nome; rascunho mantido.',(121,120,137))])
        start=ctrl('s');dialog('save',start);start=ctrl('u');dialog('save',start)
        name='u60-copy.txt';text(name,lambda n:f'[DIALOG] visible kind=save name={name[:n]}'.encode())
        start=tap('ret');session.expect(b'[DOCUMENT] operation=save name=u60-copy.txt status=ready',start,120);note(len(draft),start,False)
        checked('run cat tmp:u60-note.txt',u55.u54.u53.u50.raw_literal(draft))
        start=tap('f2');visible(2,start)
        start=click(100,160);session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(230,248);session.expect(b'[FILES] selected name=hello.txt',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=text status=ready',start,120)
        start=click(100,314);note(49,start)
        # Move the real insertion caret off the first glyph before pixel proof.
        start=tap('end');note(49,start)
        payload=importlib.import_module('build_d1_disk').FILES[0][1].decode('ascii').rstrip('\n')
        capture('documents-imported-copy',[(56,118,'Sem nome',None)],[(0,payload)])
        start=ctrl('n');dialog('new',start)
        capture('documents-unsaved-confirmation',[(200,184,'Descartar o rascunho atual?',None)])
        start=tap('esc');note(49,start)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);palette=u57.u56.DARK
        capture('documents-imported-dark',[(56,118,'Sem nome',None)],[(0,payload)])
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Claro',start,120);palette=u57.u56.LIGHT
        start=ctrl('n');dialog('new',start);start=tap('ret');note(0,start,False)
        start=tap('f2');visible(2,start);start=click(100,204)
        session.expect(b'[FILES] visible root=tmp: entries=2 status=ready',start,120)
        start=ctrl('f');visible(2,start)
        query='u60';text(query,lambda n:f'[FILES] view shown=2 query={query[:n]} sort=name'.encode())
        start=tap('ret');visible(2,start)
        start=click(100,396);session.expect(b'[FILES] view shown=2 query=u60 sort=size',start,120)
        start=click(230,180);session.expect(b'[FILES] selected name=u60-copy.txt',start,120)
        capture('documents-files-search-sort',[(192,474,'u60-copy.txt',None)])
        start=click(100,480);dialog('remove',start)
        capture('documents-remove-confirmation',[(200,184,'Remover ficheiro da RAM?',None),(200,254,'u60-copy.txt',None)])
        start=tap('esc');visible(2,start)
        checked('run stat tmp:u60-copy.txt',rf'file bytes={len(draft)}')
        start=tap('f2');visible(2,start);start=tap('delete');dialog('remove',start)
        start=tap('ret');session.expect(b'[DOCUMENT] operation=remove name=u60-copy.txt status=ready',start,120)
        session.expect(b'[FILES] visible root=tmp: entries=1 status=ready',start,120)
        capture('documents-file-removed',[(192,474,'Ficheiro removido da RAM.',None)])
        checked('run stat tmp:u60-copy.txt',u55.u54.u53.u50.raw_literal('stat: err not-found'),1)
        checked('run cat tmp:u60-note.txt',u55.u54.u53.u50.raw_literal(draft))
        records.append({'documents_native_workflow':True,'draft':draft,'exclusive_existing_name_preserved':True,'remove_cancel_preserved':True,'confirmed_remove_observed_not_found':True,'search_sort_identity':'u60-copy.txt','input':'native PS/2 keyboard and mouse','storage':'tmp: RAM only'})
    finally:
        qmp.close()


def exercise_reply_boundary(session, records):
    """Exercise the observed graphical-to-serial reply boundary before long scenarios."""
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    qmp=u55.u54.u53.Qmp(Path(session.log.name).parent/'monitor.sock')
    try:
        for app,key in [(1,'f1'),(6,'f6')]:
            start=len(session.data);qmp.tap(key)
            session.expect(f'[DESKTOP] visible app={app}'.encode(),start,120)
            u55.u54.u53.u51.checked_command(session,records,'echo U60-Reply-First','U60-Reply-First',None)
            session.expect(b'[DESKTOP] visible app=4',start,120)
            if b'con_read ERR=' in session.data[start:] or b'[CONSOLE] transport refusal=' in session.data[start:]:
                raise AssertionError('console reply boundary refused a normal transition')
        records.append({'reply_before_optional_paint_native':True,'graphical_to_serial_apps':[1,6]})
    finally:
        qmp.close()


def exercise(session, records):
    exercise_reply_boundary(session, records)
    u59.exercise(session, records)
    exercise_documents(session, records)


if __name__ == '__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U60',description=__doc__,validate_image=validate,session_type=u55.u54.u53.u50.Session)
