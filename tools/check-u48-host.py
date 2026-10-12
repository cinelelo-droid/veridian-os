#!/usr/bin/env python3
"""Execute real RAM-file removal, provider lifetime rules and native rm.

Composes U47's production providers/SDK/programs. Registry delivery, IPC,
clock, UART ports and disk sectors are explicit host hooks, not native T.
"""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
item = importlib.import_module("check-u41-host").item


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--elf", required=True)
    args = parser.parse_args()
    output = Path(args.output_dir).resolve()
    subprocess.run(["python3", str(ROOT / "tools/check-u47-host.py"), "--output-dir", str(output),
                    "--elf", args.elf, "--emit-only"], check=True)
    driver = output / "native.rs"
    inputs = ["user/rm/src/main.rs", "tools/check-u48-host.py",
              "kernel/tests/r01a-host/fixtures/u48_removal.rs.in"]
    source = driver.read_text() + "\nmod rm_program { use crate::{removal, services};\n"
    source += item((ROOT / inputs[0]).read_text(), "fn run(").replace("fn run(", "pub(super) fn run(", 1) + "\n}\n"
    source += (ROOT / inputs[-1]).read_text()
    driver.write_text(source)
    hashes = json.loads((output / "source-sha256.json").read_text())
    hashes.update({path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest() for path in inputs})
    (output / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(output / "native-tests"),
                    "--extern", f"veridian_vfs_proto={output / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(output / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
