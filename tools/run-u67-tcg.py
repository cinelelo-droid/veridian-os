#!/usr/bin/env python3
"""One native boot: Notes replacement, terminal scrollback and full binary GUI copy."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess
from PIL import Image
u = importlib.import_module('run-u66-tcg')
u57, u55, base = u.u57, u.u55, u.base
prompt = importlib.import_module('u62_prompt_observer')
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u.SOURCES + ['console/src/scrollback.rs', 'console/src/text_replace.rs',
    'console/src/file_copy.rs', 'tools/run-u67-tcg.py']))

def build(args, run):
    u.build(args, run)
    path = run / 'image.json'; data = json.loads(path.read_text())
    data.update(lane='U67', scenario='native-productivity-suite')
    data['source_sha256'].update({p: hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data, run); path.write_text(json.dumps(data, indent=2) + '\n')

def validate(data, run):
    if data.get('lane') != 'U67' or data.get('scenario') != 'native-productivity-suite' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U67 requires all three production implementations and observer receipts')
    u.validate(dict(data, lane='U66', scenario='native-pointer-workbench'), run)

def exercise(session, records):
    session.expect(b'[CONSOLE] desktop composed strips=25', 0, 180)
    run = Path(session.log.name).parent; qmp = u55.u54.u53.Qmp(run/'monitor.sock'); position = [12, 36]
    palette = dict(u57.u56.LIGHT, muted=(121, 120, 137))
    def tap(key, modifier=None):
        start = len(session.data)
        if modifier: qmp.key(modifier, True)
        qmp.tap(key)
        if modifier: qmp.key(modifier, False)
        return start
    def move(x, y):
        while position != [x, y]:
            dx, dy = max(-80, min(80, x-position[0])), max(-80, min(80, y-position[1])); start = len(session.data)
            qmp.request('input-send-event', {'events':[{'type':'rel','data':{'axis':'x','value':dx}}, {'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0] += dx; position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)
    def click(x, y):
        move(x, y); start = len(session.data)
        for down in (True, False): qmp.request('input-send-event', {'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start
    def note(start, length):
        session.expect(f'[NOTES] visible bytes={length} cursor={length} dirty=yes'.encode(), start, 120)
    def field(value, marker):
        # Bounded input pacing is explicit; this does not close U66's burst finding.
        for offset in range(0, len(value), 4):
            start = len(session.data)
            for char in value[offset:offset+4]:
                shifted = char.isupper() or char in u55.u54.u53.SHIFT
                key = u55.u54.u53.SHIFT.get(char, u55.u54.u53.PLAIN.get(char, char.lower()))
                if shifted: qmp.key('shift', True)
                qmp.tap(key)
                if shifted: qmp.key('shift', False)
            session.expect(marker(offset + len(value[offset:offset+4])), start, 120)
    def capture(name, labels=(), texts=()):
        move(779, 420); move(780, 420)
        u57.capture(qmp, run, records, name, position, labels, palette)
        frame = Image.open(run/(name+'.png')).convert('RGB'); verified = []
        for font, x, y, value in texts:
            u57.verify_text(frame, font, x, y, value, palette['ink'], palette['paper'])
            verified.append({'font':font,'x':x,'y':y,'text':value,'ink':palette['ink'],'background':palette['paper']})
        records[-1]['productivity_glyphs_verified'] = verified
    checked = lambda command, expected, code=None: u55.u54.u53.u51.checked_command(session, records, command, expected, code)
    try:
        u55.type_text(qmp, session, 'echo Suite-')
        start = tap('f7'); session.expect(b'[NOTES] visible bytes=0 cursor=0 dirty=no', start, 120)
        field('red red RED', lambda n:f'[NOTES] visible bytes={n} cursor={n} dirty=yes'.encode())
        start = tap('r', 'ctrl'); session.expect(b' replace=1 replaced=0', start, 120)
        field('red', lambda n:(' query='+'red'[:n]+' matches=3').encode())
        start = tap('tab'); session.expect(b' replace=1 replaced=0', start, 120)
        # Replacement field emits a complete render receipt, independent of body length.
        field('blue', lambda n:b'[CONSOLE] desktop theme=Claro')
        start = tap('r', 'ctrl'); note(start, 14); session.expect(b' replace=1 replaced=3', start, 120)
        capture('notes-replace-all', [(202,220,'Procurar e substituir',palette['paper'])])
        start = tap('esc'); note(start, 14)
        start = tap('z', 'ctrl'); note(start, 11)
        start = tap('y', 'ctrl'); note(start, 14)
        capture('notes-replacement-undone-redone', [(56,150,'Sem nome',palette['paper'])], [('terminal-mono',64,212,'blue blue blue')])
        start = tap('f4'); session.expect(b'[SESSION] visible=4', start, 120)
        start = len(session.data); u55.type_text(qmp, session, 'ok\n')
        at = session.expect(b'[SHELL] cmd=echo', start, 120)
        at = session.expect(b'Suite-ok', at, 120)
        session.expect(b'veridian> ', at + len(b'Suite-ok'), 120)
        records.append({'retained_terminal_command':'echo Suite-ok', 'raw_interval':[start,len(session.data)]})
        start = tap('l', 'ctrl'); session.expect(b'[CONSOLE] rx drained n=1', start, 120)
        checked('seq 1 35', [r'\n1\n2\n', r'\n34\n35\n'])
        start = tap('pgup'); session.expect(b'[TERMINAL] history=12 offset=12', start, 120)
        capture('terminal-history', (), [('terminal-mono',32,116,'1'), ('terminal-mono',32,484,'24')])
        start = click(720,78); session.expect(b'[TERMINAL] history=12 offset=0', start, 120)
        start = tap('f2'); session.expect(b'[FILES] visible root=blk: entries=6 status=ready', start, 120)
        start = click(230,214); session.expect(b'[FILES] selected name=binary.bin', start, 120)
        start = click(575,122); session.expect(b'[DIALOG] visible kind=copy', start, 120)
        filename = 'u67-copy.bin'
        field(filename, lambda n:f'[DIALOG] visible kind=copy name={filename[:n]}'.encode())
        start = tap('ret'); session.expect(b'[DOCUMENT] operation=copy name=u67-copy.bin status=ready', start, 120)
        start = click(90,203); session.expect(b'[FILES] visible root=tmp: entries=1 status=ready', start, 120)
        start = click(230,184); session.expect(b'[FILES] selected name=u67-copy.bin', start, 120)
        start = tap('ret'); session.expect(b'[FILES] preview name=u67-copy.bin bytes=2051 captured=1024 page=0 mode=hex status=ready', start, 120)
        literal = importlib.import_module('run-u58-tcg').hex_line((run/'binary.bin').read_bytes(), 0)
        capture('files-binary-copy-complete', [(200,151,'Dados binarios',palette['paper'],palette['muted'])], [('terminal-mono',200,175,literal)])
        start = tap('esc'); session.expect(b'[FILES] visible root=tmp: entries=1 status=ready', start, 120)
        start = click(90,163); session.expect(b'[FILES] visible root=blk: entries=6 status=ready', start, 120)
        start = click(230,214); session.expect(b'[FILES] selected name=binary.bin', start, 120)
        start = tap('d', 'ctrl'); session.expect(b'[DIALOG] visible kind=copy', start, 120)
        field(filename, lambda n:f'[DIALOG] visible kind=copy name={filename[:n]}'.encode())
        start = tap('ret'); session.expect(b'[DOCUMENT] operation=copy name=u67-copy.bin status=exists', start, 120)
        start = tap('f4'); session.expect(b'[SESSION] visible=4', start, 120)
        reference = subprocess.check_output(['cksum', str(run/'binary.bin')], text=True).split()[:2]
        expected = rf'\b{reference[0]} {reference[1]} tmp:u67-copy\.bin\b'
        checked('run cksum tmp:u67-copy.bin', [expected], 0)
        checked('echo Native-suite-ok', [r'\nNative-suite-ok\n'])
        records.append({'native_productivity_complete':True,'implementations':3,'copied_bytes':2051,
            'copy_reference':{'algorithm':'POSIX cksum','crc':int(reference[0]),'bytes':int(reference[1])},
            'input_pacing':'at most four logical characters; U66 burst finding remains open'})
    finally:
        qmp.close()

if __name__ == '__main__':
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane='U67', description=__doc__, validate_image=validate, session_type=prompt.Session)
