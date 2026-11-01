#!/usr/bin/env python3
"""Aqua (AQ01..AQ04, AQ10, AQ11) host gate: compile the real console render modules with
their golden fixtures and run them on the host.

The modules are integer-only no_std code; here they are pulled in with
#[path] exactly as the console builds them, plus the aq*.rs.in fixtures.
Usage: check-aqua-host.py --output-dir DIR [--test-filter NAME]
"""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = ['vector', 'compositor', 'shadow', 'vibrancy', 'motion', 'mission']
FIXTURES = ['aq01_vector', 'aq02_compositor', 'aq03_shadow', 'aq04_vibrancy', 'aq10_motion', 'aq11_mission']


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--output-dir', required=True)
    ap.add_argument('--test-filter')
    args = ap.parse_args()
    out = Path(args.output_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    src = '#![allow(dead_code)]\n'
    inputs = []
    for m in MODULES:
        p = ROOT / 'console/src' / (m + '.rs')
        if p.exists():
            src += f'#[path={json.dumps(str(p))}] pub mod {m};\n'
            inputs.append(p)
    for f in FIXTURES:
        p = ROOT / 'kernel/tests/r01a-host/fixtures' / (f + '.rs.in')
        if p.exists():
            src += p.read_text() + '\n'
            inputs.append(p)
    driver = out / 'aqua-host.rs'
    driver.write_text(src)
    (out / 'source-sha256.json').write_text(json.dumps(
        {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in inputs}, indent=2) + '\n')
    subprocess.run(['rustc', '--edition=2024', '--test', '-C', 'opt-level=2', '-C', 'overflow-checks=yes',
                    '-C', 'debug-assertions=yes', str(driver), '-o', str(out / 'aqua-host-tests')], check=True)
    subprocess.run([str(out / 'aqua-host-tests')] + ([args.test_filter] if args.test_filter else []) +
                   ['--test-threads=2'], check=True)


if __name__ == '__main__':
    main()
