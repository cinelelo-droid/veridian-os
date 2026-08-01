#!/usr/bin/env python3
"""Write one self-describing command evidence tuple for the V3
implementation phase.

VAL-INV-040 five-file tuple: <id>.command.txt / <id>.cwd.txt /
<id>.environment.txt / <id>.raw.log / <id>.exit.  VAL-INV-041: the .exit
value is the recorded exit code of the authentic execution.
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--log-dir", required=True)
    ap.add_argument("--command-id", required=True)
    ap.add_argument("--command", required=True)
    ap.add_argument("--cwd", required=True)
    ap.add_argument("--raw-log", required=True)
    ap.add_argument("--raw-log-file", default="")
    ap.add_argument("--exit", type=int, required=True)
    args = ap.parse_args()
    root = Path(args.log_dir)
    root.mkdir(parents=True, exist_ok=True)
    stem = root / args.command_id
    (stem.with_suffix(".command.txt")).write_text(args.command.rstrip() + "\n", encoding="utf-8")
    (stem.with_suffix(".cwd.txt")).write_text(args.cwd.rstrip() + "\n", encoding="utf-8")
    env = {
        "utc": datetime.now(timezone.utc).isoformat(),
        "python": sys.version.replace("\n", " "),
        "platform": platform.platform(),
        "environment_keys": sorted(k for k in os.environ if k in {"PATH", "PYTHONPATH", "GIT_DIR", "GIT_WORK_TREE", "CARGO_TARGET_DIR", "RUSTUP_TOOLCHAIN", "PYTHONDONTWRITEBYTECODE"}),
        "git": subprocess.run(["git", "--version"], capture_output=True, text=True).stdout.strip(),
        "cargo": subprocess.run(["cargo", "--version"], capture_output=True, text=True).stdout.strip(),
        "rustc": subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip(),
    }
    (stem.with_suffix(".environment.txt")).write_text(json.dumps(env, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    raw_log = Path(args.raw_log_file).read_text(encoding="utf-8") if args.raw_log_file else args.raw_log
    (stem.with_suffix(".raw.log")).write_text(raw_log.rstrip() + "\n", encoding="utf-8")
    (stem.with_suffix(".exit")).write_text(str(args.exit) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
