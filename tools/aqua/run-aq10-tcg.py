#!/usr/bin/env python3
"""AQ10 native captures under QEMU TCG (icount): window open/switch animation.

Builds the U85-gate image (stack checks included) through run-aqua-tcg.py,
boots it at 800x600, then taps F2 (Files) and F7 (Notes) and takes a burst
of QMP screendumps right after each tap, so frames of the open transition
(scaled 0.9 -> 1.0 with fade-in and spring) are caught mid-flight, followed
by a settled capture. `[AQUA] motion ...` serial lines are recorded.

Usage: run-aq10-tcg.py --run-root DIR [--timeout S] [--icount N]
"""
import importlib
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
a = importlib.import_module('run-aqua-tcg')
u = a.u
portal = a.portal
base = a.base

BURST = [0.15, 0.4, 0.8, 1.4, 2.2]


def exercise(session, records):
    session.expect(b'[DESKTOP] report complete', 0, 600)
    run = Path(session.log.name).parent
    qmp = portal.u55.u54.u53.Qmp(run / 'monitor.sock')
    try:
        time.sleep(3)
        records.append(dict(capture=a.screendump(qmp, run, 'aq10-desktop')))
        for key, name in (('f2', 'files'), ('f7', 'notes')):
            start = len(session.data)
            t0 = time.time()
            qmp.tap(key)
            for i, at in enumerate(BURST):
                delay = t0 + at - time.time()
                if delay > 0:
                    time.sleep(delay)
                records.append(dict(capture=a.screendump(qmp, run, f'aq10-{name}-{i}'), at=at))
            session.expect(b'[AQUA] motion done', start, 240)
            time.sleep(2)
            records.append(dict(capture=a.screendump(qmp, run, f'aq10-{name}-settled')))
        lines = [l for l in session.data.decode('latin1').splitlines() if l.startswith('[AQUA]')]
        records.append(dict(aqua_lines=lines[-40:]))
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = portal.u55.u54.u53.u50.diagnose
    base.main(build_image=a.build, drive=exercise, lane='AQUA', description=__doc__,
              validate_image=None, session_type=portal.prompt.Session)
