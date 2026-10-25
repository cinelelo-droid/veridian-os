#!/usr/bin/env python3
"""Verify the native process monitor, preferences, help and retained application state."""
import hashlib
import importlib
import json
from pathlib import Path
import re

u58 = importlib.import_module('run-u58-tcg')
u57, u55, base = u58.u57, u58.u55, u58.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u58.SOURCES + [
    'console/src/exchange.rs', 'console/src/controls.rs', 'console/src/monitor.rs',
    'console/src/preferences.rs', 'console/src/help.rs', 'console/src/workspace.rs',
    'userland_rt/src/process_snapshot.rs', 'userland_rt/src/lib.rs', 'tools/run-u59-tcg.py',
]))


def build(args, run):
    u58.build(args, run)
    path = run / 'image.json'
    data = json.loads(path.read_text())
    data['lane'] = 'U59'
    data['source_sha256'].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    data['desktop_applications'] = ['terminal', 'files', 'processes', 'help', 'preferences']
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + '\n')


def validate(data, run):
    if data.get('lane') != 'U59' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U59 requires actual routing, PM client, app and observer receipts')
    # Historical U59 reservation remains valid for retained images. U71 explicitly
    # relocates INIT-root staging after the bootcheck CNode extraction.
    if data['console_band'] not in ([1440, 1500], [1200, 1340], [1140, 1340]):
        raise ValueError('console requires a surveyed, declared reservation')
    if data['console_demand'] > data['console_band'][1] - data['console_band'][0]:
        raise ValueError('console exceeds its declared staging reservation')
    u58.validate(dict(data, lane='U58'), run)


def exercise_workspace(session, records):
    session.expect(b'[CONSOLE] desktop composed strips=25', 0, 180)
    run = Path(session.log.name).parent
    qmp = u55.u54.u53.Qmp(run / 'monitor.sock')
    position = next((list(r['pointer_position']) for r in reversed(records) if 'pointer_position' in r), [12, 36])
    light, dark = u57.u56.LIGHT, u57.u56.DARK
    palette = light

    def tap(key):
        start = len(session.data)
        qmp.tap(key)
        return start

    def visible(app, start):
        return session.expect(f'[DESKTOP] visible app={app}'.encode(), start, 120)

    def move(x, y):
        while position != [x, y]:
            dx = max(-80, min(80, x - position[0]))
            dy = max(-80, min(80, y - position[1]))
            start = len(session.data)
            qmp.request('input-send-event', {'events': [
                {'type': 'rel', 'data': {'axis': 'x', 'value': dx}},
                {'type': 'rel', 'data': {'axis': 'y', 'value': dy}},
            ]})
            position[0] += dx
            position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)

    def click(x, y):
        move(x, y)
        start = len(session.data)
        for down in [True, False]:
            qmp.request('input-send-event', {'events': [{'type': 'btn', 'data': {'down': down, 'button': 'left'}}]})
        return start

    def capture(name, labels):
        u57.capture(qmp, run, records, name, position,
                    [(x, y, text, palette['paper'], ink or palette['ink']) for x, y, text, ink in labels], palette)
        records[-1]['actual_workspace_glyphs_verified'] = True

    def monitor(start, page=0, live=False):
        pattern = rb'\[MONITOR\] visible rows=(\d+) shown=(\d+) page=' + str(page).encode() + rb' filter=' + (b'live' if live else b'all') + rb' status=ready'
        at = session.expect(b'[MONITOR] visible rows=', start, 120)
        session.expect((f' page={page} filter=' + ('live' if live else 'all') + ' status=ready').encode(), at, 120)
        raw = bytes(session.data[start:])
        found = re.search(pattern, raw)
        if found is None:
            raise AssertionError('native PM ready state absent')
        return int(found[1]), int(found[2])

    checked = lambda command, expected, code=0: u55.u54.u53.u51.checked_command(session, records, command, expected, code)
    try:
        checked('run bye 23', r'wait pid=\d+ exited code=23', 23)
        u55.type_text(qmp, session, 'echo Workspace-')
        start = tap('f3')
        count, shown = monitor(start)
        if count < 8 or shown != count:
            raise AssertionError('native PM seed and real child rows absent')
        capture('workspace-monitor-light', [(56,112,'Atividade do sistema',None),
            (132,289,'registry',None),(132,314,'virtio_blk_driver',None),(460,289,'Ativo',None)])
        tap('down')
        page = (count - 1) // 6
        for _ in range(page):
            start = tap('pgdn')
            # Selection moves six rows at a time, clamped at the last row.
            visible(3, start)
        start = tap('pgdn')
        monitor(start, page)
        rows = re.findall(rb'\[MONITOR\] row pid=(\d+) state=(\d+) code=(\d+) name=([^\r\n]+)', bytes(session.data))[-count:]
        if len(rows) != count or rows[-1][2:] != (b'23', b'bye'):
            raise AssertionError('snapshot did not observe the real exit code23 child')
        last_row = (count - 1) % 6
        capture('workspace-process-exit', [(132,289 + last_row*25,'bye',None),
            (460,289 + last_row*25,'Terminado',None),(660,289 + last_row*25,'23',None)])
        records.append({'native_process_rows': [{'pid':int(a),'state':int(b),'code':int(c),'name':d.decode('ascii')} for a,b,c,d in rows],
                        'real_child_exit_code':23, 'validated_PM_LIST': True})
        start = tap('f6'); visible(6,start)
        capture('workspace-preferences-light',[(232,124,'Escolhe o teu ambiente',None)])
        start = tap('2'); session.expect(b'[CONSOLE] desktop theme=Escuro', start, 120); visible(6,start)
        palette = dark
        capture('workspace-preferences-dark',[(232,124,'Escolhe o teu ambiente',None)])
        start = tap('tab');visible(6,start)
        capture('workspace-about-dark',[(232,124,'VeridianOS',None),(232,212,'Ecra: 800 x 600',(177,173,195))])
        start = tap('f1');visible(1,start)
        capture('workspace-help-dark',[(56,174,'Bem-vindo ao VeridianOS',None)])
        start = tap('tab');visible(1,start)
        capture('workspace-shortcuts-dark',[(56,174,'Move-te com o teclado',None)])
        start = click(100,460)
        visible(2,start)
        # Existing reader is retained; a fresh probe opens Files for the first time.
        if any(r.get('preview')=='hello.txt' for r in records):
            session.expect(b'[FILES] preview name=hello.txt',start,120)
        else:
            session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
            start=click(230,248);session.expect(b'[FILES] selected name=hello.txt',start,90)
            start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49',start,120)
        start=tap('f6');visible(6,start)
        start=tap('f2');visible(2,start)
        session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=text status=ready',start,120)
        payload=importlib.import_module('build_d1_disk').FILES[0][1].decode('ascii').rstrip('\n')
        u58.capture(qmp,run,records,'workspace-reader-retained',position,'hello.txt',[(0,payload)],dark)
        start=tap('f3');monitor(start,page)
        start=click(240,228);_, shown=monitor(start,0,True)
        if shown != 7: raise AssertionError('native active seed process filter incorrect')
        capture('workspace-monitor-active-dark',[(56,112,'Atividade do sistema',None),(132,289,'registry',None),(132,414,'shell',None)])
        start=tap('r');monitor(start,0,True)
        start=tap('f4');visible(4,start)
        start=len(session.data);u55.type_text(qmp,session,'Retained');qmp.tap('ret')
        at=session.expect(b'[SHELL] cmd=echo',start,30);at=session.expect(b'Workspace-Retained',at,30);session.expect(b'veridian> ',at,30)
        records.append({'command':'echo Workspace-Retained','completed':True,'input':'real native draft retained across all five applications'})
        start=tap('f1');visible(1,start)
        checked('echo Workspace-Serial','Workspace-Serial',None)
        records.append({'serial_focus_returns_to_terminal':True})
        start=tap('f6');visible(6,start)
        # Preferences preserved its About page; switch to Appearance by mouse.
        start=click(110,132);visible(6,start)
        start=click(300,256);session.expect(b'[CONSOLE] desktop theme=Claro',start,120);visible(6,start)
        palette=light
        capture('workspace-final-light',[(232,124,'Escolhe o teu ambiente',None)])
    finally:
        qmp.close()


def exercise(session, records):
    u58.exercise(session, records)
    exercise_workspace(session, records)


if __name__ == '__main__':
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane='U59', description=__doc__,
              validate_image=validate, session_type=u55.u54.u53.u50.Session)
