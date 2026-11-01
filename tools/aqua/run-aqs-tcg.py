#!/usr/bin/env python3
"""Aqua lane B round 3 (AQ07 menu bar, AQ08 Dock, AQ09 window chrome, AQ23
cursors) captures under QEMU TCG at Bochs 800x600.

Reuses run-aqb-tcg.py's build/boot (U85 image + stack check) and drives the
PS/2 mouse through QMP relative input events, calibrating against the
console's "[CONSOLE] pointer x= y=" serial lines. Stores PNG screendumps.

Usage: run-aqs-tcg.py --run-root DIR [--skip-build] [--timeout N]
"""
import importlib
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
aqb = importlib.import_module('run-aqb-tcg')
u, base, portal = aqb.u, aqb.base, aqb.portal
# C9: same lost-first-UART-write tolerance as tools/run-aqua-tcg.py (044d2824c)
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
Session = importlib.import_module('run-aqua-tcg').Session

POINTER = re.compile(rb'\[CONSOLE\] pointer x=(\d+) y=(\d+)')


def exercise(session, records):
    session.expect(b'[DESKTOP] report complete', 0, 600)
    run = Path(session.log.name).parent
    qmp = portal.u55.u54.u53.Qmp(run / 'monitor.sock')

    def shot(name):
        time.sleep(4)
        records.append(dict(capture=aqb.screendump(qmp, run, name)))

    def settle(start, seconds=240):
        try:
            session.expect(b'[DESKTOP] report complete', start, seconds)
        except Exception as e:  # keep going: a capture is still evidence
            records.append(dict(settle_timeout=str(e)[:200]))
        time.sleep(2)

    def tap(key):
        start = len(session.data)
        qmp.tap(key)
        return start

    def where():
        hits = POINTER.findall(session.data)
        return (int(hits[-1][0]), int(hits[-1][1])) if hits else None

    def send(events):
        qmp.request('input-send-event', {'events': events})

    def rel(dx, dy):
        while dx or dy:
            sx = max(-60, min(60, dx))
            sy = max(-60, min(60, dy))
            send([{'type': 'rel', 'data': {'axis': 'x', 'value': sx}}, {'type': 'rel', 'data': {'axis': 'y', 'value': sy}}])
            dx -= sx
            dy -= sy
            time.sleep(0.15)

    def move(x, y):
        for _ in range(5):
            cur = where()
            if cur is None:
                rel(1, 1)
                time.sleep(1.5)
                continue
            if abs(cur[0] - x) <= 1 and abs(cur[1] - y) <= 1:
                break
            rel(x - cur[0], y - cur[1])
            time.sleep(2.5)
        records.append(dict(moved_to=(x, y), pointer=where()))

    def click():
        send([{'type': 'btn', 'data': {'down': True, 'button': 'left'}}])
        time.sleep(0.2)
        send([{'type': 'btn', 'data': {'down': False, 'button': 'left'}}])
        time.sleep(2)

    try:
        time.sleep(3)
        shot('desktop')
        move(400, 565)          # Dock hover: magnification + tooltip
        shot('dock-hover')
        move(150, 12)           # "Ficheiro" title
        click()
        move(170, 62)
        shot('menu-file')
        tap('esc')
        time.sleep(2)
        move(20, 12)            # system (logo) menu
        click()
        move(60, 40)
        shot('menu-system')
        tap('esc')
        time.sleep(2)
        start = tap('f2')       # Files window, lights hover
        settle(start)
        move(60, 78)
        shot('files-lights-hover')
        move(776, 300)          # right edge: resize cursor
        shot('files-resize-cursor')
        start = tap('f8')
        settle(start)
        shot('launcher')
        lines = [l for l in session.data.decode('latin1').splitlines() if l.startswith('[RENDER]') or 'pointer x=' in l]
        records.append(dict(tail=lines[-30:]))
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = portal.u55.u54.u53.u50.diagnose
    base.main(build_image=aqb.build, drive=exercise, lane='AQUA', description=__doc__,
              validate_image=None, session_type=Session)
