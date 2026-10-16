#!/usr/bin/env python3
"""Native damaged-region composition, editor work budgets and retained session behavior."""
import hashlib
import importlib
import json
import re
from pathlib import Path
from PIL import Image

u = importlib.import_module('run-u64-tcg')
u57, u55, base = u.u57, u.u55, u.base
prompt = importlib.import_module('u62_prompt_observer')
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u.SOURCES + ['console/src/damage.rs', 'console/src/repaint.rs', 'tools/run-u65-tcg.py']))


def build(args, run):
    u.build(args, run)
    path = run / 'image.json'
    data = json.loads(path.read_text())
    data.update(lane='U65', scenario='native-damaged-region-composition')
    data['source_sha256'].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + '\n')


def validate(data, run):
    if data.get('lane') != 'U65' or data.get('scenario') != 'native-damaged-region-composition' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U65 requires production damage, presentation differences and native observer receipts')
    u.validate(dict(data, lane='U64', scenario='native-document-workbench'), run)


def exercise(session, records):
    session.expect(b'[CONSOLE] desktop composed strips=25', 0, 180)
    run = Path(session.log.name).parent
    qmp = u55.u54.u53.Qmp(run / 'monitor.sock')
    position = [12, 36]
    palette = dict(u57.u56.LIGHT, muted=(121, 120, 137))

    def tap(key, modifier=None):
        start = len(session.data)
        if modifier:
            qmp.key(modifier, True)
        qmp.tap(key)
        if modifier:
            qmp.key(modifier, False)
        return start

    def note(start, length, cursor=None, dirty=True):
        cursor = length if cursor is None else cursor
        marker = f'[NOTES] visible bytes={length} cursor={cursor} dirty={"yes" if dirty else "no"}'.encode()
        return session.expect(marker, start, 120)

    def work(start, kind):
        session.expect(b'[CONSOLE] desktop theme=', start, 120)
        data = bytes(session.data[start:]).replace(b'\r', b'')
        matches = list(re.finditer(rb'\[RENDER\] strips=(\d+) pixels=(\d+) full=([01])\n', data))
        if not matches:
            raise AssertionError('missing complete native render work receipt')
        match = matches[-1]
        strips, pixels, full = map(int, match.groups())
        if kind == 'cursor':
            assert not full and strips < 10 and pixels < 72000, (kind, strips, pixels, full)
        elif kind == 'edit':
            assert not full and pixels < 336000, (kind, strips, pixels, full)
        elif kind == 'noop':
            assert (strips, pixels, full) == (0, 0, 0)
        elif kind == 'full':
            assert full and pixels >= 480000 and strips >= 25
        records.append({'render_work': kind, 'strips': strips, 'clipped_scene_pixels': pixels, 'full_invalidation': bool(full),
                        'raw_interval': [start, len(session.data)], 'metric': 'clipped scene area; layers may perform multiple stores; no latency claim'})

    def text(value, initial):
        for offset in range(0, len(value), 8):
            start = len(session.data)
            for char in value[offset:offset + 8]:
                shifted = char.isupper() or char in u55.u54.u53.SHIFT
                key = u55.u54.u53.SHIFT.get(char, u55.u54.u53.PLAIN.get(char, char.lower()))
                if shifted:
                    qmp.key('shift', True)
                qmp.tap(key)
                if shifted:
                    qmp.key('shift', False)
            note(start, initial + offset + len(value[offset:offset + 8]))
        return start

    def move(x, y):
        while position != [x, y]:
            dx, dy = max(-80, min(80, x - position[0])), max(-80, min(80, y - position[1]))
            start = len(session.data)
            qmp.request('input-send-event', {'events': [
                {'type': 'rel', 'data': {'axis': 'x', 'value': dx}},
                {'type': 'rel', 'data': {'axis': 'y', 'value': dy}}]})
            position[0] += dx
            position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)

    def capture(name, body, labels=()):
        # The receipt follows actual pointer restoration after optional painting.
        move(779, 420)
        move(780, 420)
        u57.capture(qmp, run, records, name, position, labels, palette)
        frame = Image.open(run / (name + '.png')).convert('RGB')
        u57.verify_text(frame, 'terminal-mono', 64, 212, body, palette['ink'], palette['paper'])
        records[-1]['actual_note_glyphs_verified'] = [{'font': 'terminal-mono', 'x': 64, 'y': 212,
            'text': body, 'ink': palette['ink'], 'background': palette['paper']}]

    checked = lambda command, expected: u55.u54.u53.u51.checked_command(session, records, command, expected, 0)
    try:
        u55.type_text(qmp, session, 'echo Smooth-')
        start = tap('f7')
        note(start, 0, dirty=False)
        work(start, 'full')
        text('Fast notes', 0)
        start = tap('x')
        note(start, 11)
        work(start, 'edit')
        start = tap('left')
        note(start, 11, 10)
        work(start, 'cursor')
        start = tap('end')
        note(start, 11)
        work(start, 'cursor')
        capture('damage-editor-light', 'Fast notesx', [(56, 150, 'Sem nome', palette['paper'])])
        start = tap('home')
        note(start, 11, 0)
        start = tap('left')
        note(start, 11, 0)
        work(start, 'noop')
        start = tap('end')
        note(start, 11)
        start = tap('s', 'ctrl')
        session.expect(b'[DIALOG] visible kind=save', start, 120)
        filename = 'u65-fast.txt'
        for offset in range(0, len(filename), 8):
            start = len(session.data)
            for char in filename[offset:offset + 8]:
                qmp.tap(u55.u54.u53.PLAIN.get(char, char))
            session.expect(f'[DIALOG] visible kind=save name={filename[:offset+8]}'.encode(), start, 120)
        start = tap('ret')
        session.expect(b'[DOCUMENT] operation=save name=u65-fast.txt status=ready', start, 120)
        note(start, 11, dirty=False)
        start = tap('a', 'ctrl')
        session.expect(b'[EDITOR] selected=11', start, 120)
        start = tap('c', 'ctrl')
        session.expect(b'clipboard=11', start, 120)
        start = tap('t', 'ctrl')
        session.expect(b'[NOTEBOOK] active=1 documents=2 dirty=0', start, 120)
        start = tap('v', 'ctrl')
        note(start, 11)
        start = tap('z', 'ctrl')
        note(start, 0, dirty=False)
        start = tap('y', 'ctrl')
        note(start, 11)
        start = tap('f5')
        session.expect(b'[CONSOLE] desktop theme=Escuro', start, 120)
        note(start, 11)
        work(start, 'full')
        palette = dict(u57.u56.DARK, muted=(177, 173, 195))
        capture('damage-tabs-dark', 'Fast notesx', [(56, 113, filename, palette['menu']), (218, 113, 'Nota', palette['cursor'], palette['paper'])])
        start = tap('f10')
        session.expect(b'[SESSION] visible=7 views=2 panel=1', start, 120)
        work(start, 'full')
        start = tap('esc')
        note(start, 11)
        work(start, 'full')
        start = tap('tab', 'ctrl')
        note(start, 11, dirty=False)
        start = tap('end')
        note(start, 11, dirty=False)
        capture('damage-retained-save-dark', 'Fast notesx', [(56, 150, filename, palette['paper'])])
        start = tap('f4')
        session.expect(b'[SESSION] visible=4', start, 120)
        u55.type_text(qmp, session, 'ok')
        qmp.tap('ret')
        at = session.expect(b'[SHELL] cmd=echo', start, 120)
        session.expect(b'Smooth-ok', at, 120)
        checked('run cat tmp:u65-fast.txt', u55.u54.u53.u50.raw_literal('Fast notesx'))
        if b'UI terminal input refused:' in session.data or b'UI action refused:' in session.data:
            raise AssertionError('normal damage workflow input refused')
        records.append({'native_damage_workflow': True, 'retained_terminal_command': 'echo Smooth-ok',
            'saved_ram_file': filename, 'saved_original': 'Fast notesx', 'cross_tab_clipboard_undo_redo': True,
            'themes': ['Claro', 'Escuro'], 'overview_restore': True,
            'input': 'real PS/2 keyboard and mouse', 'scope': 'focused U65; older full native scenarios not rerun'})
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane='U65', description=__doc__, validate_image=validate, session_type=prompt.Session)
