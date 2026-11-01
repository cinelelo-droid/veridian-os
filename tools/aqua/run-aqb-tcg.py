#!/usr/bin/env python3
"""Aqua lane B (AQ05/AQ06/AQ23) native desktop captures under QEMU TCG.

Builds the same image as the U85 gate (including its console stack-budget
check), boots it at Bochs 800x600 and stores QMP screendumps of the desktop,
an application window and the launcher overlay as PNG. The PNGs are the
evidence; nothing here claims KVM or hardware behaviour.

Usage: run-aqua-tcg.py --run-root DIR [--skip-build] [--shots desktop,files,notes,launcher]
"""
import importlib
import json
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
u = importlib.import_module('run-u85-tcg')
base = u.base
portal = u.portal
ROOT = Path(__file__).resolve().parents[2]
SHOTS = os.environ.get('AQUA_SHOTS', 'desktop,files,launcher').split(',')


def build(args, run):
    u.build(args, run)
    p = run / 'image.json'
    d = json.loads(p.read_text())
    d.update(lane='AQUA-B', scenario='aqua-b-captures')
    p.write_text(json.dumps(d, indent=2) + '\n')


def screendump(qmp, run, name):
    ppm = run / (name + '.ppm')
    qmp.request('screendump', {'filename': str(ppm)})
    for _ in range(50):
        if ppm.exists() and ppm.stat().st_size > 1_000_000:
            break
        time.sleep(0.1)
    from PIL import Image
    Image.open(ppm).save(run / (name + '.png'))
    ppm.unlink()
    return str(run / (name + '.png'))


def exercise(session, records):
    session.expect(b'[DESKTOP] report complete', 0, 600)
    run = Path(session.log.name).parent
    qmp = portal.u55.u54.u53.Qmp(run / 'monitor.sock')

    def settle(start, seconds=240):
        session.expect(b'[DESKTOP] report complete', start, seconds)
        time.sleep(2)

    def tap(key):
        start = len(session.data)
        qmp.tap(key)
        return start

    try:
        time.sleep(3)
        if 'desktop' in SHOTS:
            records.append(dict(capture=screendump(qmp, run, 'desktop')))
        if 'files' in SHOTS:
            start = tap('f2')
            settle(start)
            records.append(dict(capture=screendump(qmp, run, 'files-window')))
        if 'notes' in SHOTS:
            start = tap('f7')
            settle(start)
            records.append(dict(capture=screendump(qmp, run, 'notes-window')))
        if 'launcher' in SHOTS:
            start = tap('f8')
            settle(start)
            records.append(dict(capture=screendump(qmp, run, 'launcher')))
        render = [line for line in session.data.decode('latin1').splitlines() if line.startswith('[AQUA]') or line.startswith('[RENDER]')]
        records.append(dict(aqua_lines=render[-40:]))
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = portal.u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane='AQUA', description=__doc__,
              validate_image=None, session_type=portal.prompt.Session)
