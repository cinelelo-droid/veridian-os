#!/usr/bin/env python3
"""Execute the U41 native shell adapter with host IPC/clock/console hooks.

The controller, adapter, wire contracts, and bounded rt pull implementation
come from production source. Existing parent helpers use host hooks;
the separate RUNV staging path is covered by the project's regression pins.
"""

import argparse
import hashlib
import json
import re
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def item(source, declaration):
    start = source.index(declaration)
    opening = source.index("{", start)
    depth = 1
    end = opening + 1
    while depth:
        if source[end] == "{":
            depth += 1
        elif source[end] == "}":
            depth -= 1
        end += 1
    return source[start:end]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--emit-only", action="store_true")
    args = parser.parse_args()
    out = Path(args.output_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    inputs = ["shell/src/process.rs", "shell/src/process_native.rs", "shared/src/spawn_contract.rs", "shared/src/syscall_abi.rs", "shared/src/slot_layout.rs", "userland_rt/src/lib.rs", "console/src/main.rs", "kernel/tests/r01a-host/fixtures/u41_native.rs.in"]
    rt = (ROOT / "userland_rt/src/lib.rs").read_text()
    pulled = "\n\n".join(item(rt, declaration) for declaration in ["pub enum PullWord", "pub enum PullDrain", "pub fn spawn_pull_word", "pub fn pull_bounded("])
    modules = "\n".join(
        f"#[path = {json.dumps(str(ROOT / path))}] pub mod {name};"
        for name, path in [("process", inputs[0]), ("process_native", inputs[1]), ("sc", inputs[2]), ("syscall_abi", inputs[3]), ("slot_layout", inputs[4])]
    )
    inputs.insert(-1, "shell/src/program_launch.rs")
    modules += "\n" + f"#[path = {json.dumps(str(ROOT / 'shell/src/program_launch.rs'))}] pub mod program_launch;"
    console = (ROOT / "console/src/main.rs").read_text()
    uart_consts = "\n".join(
        re.search(rf"^const {name}:.*?;", console, re.MULTILINE).group()
        for name in ["UART_BASE", "UART_IER", "UART_LCR", "UART_DATA", "UART_FCR", "UART_MCR", "LCR_DLAB"]
    )
    uart = "mod uart {\n" + uart_consts + "\n" + item(console, "fn uart_init()") + "\n" + (
        "fn outb(port: u16, byte: u8) { super::HOST.with(|host| host.borrow_mut().uart_writes.push((port, byte))); }\n"
        "pub fn initialize() { uart_init(); }\n}\n"
    )
    driver = out / "native.rs"
    driver.write_text("#![allow(dead_code)]\n" + modules + "\n" + (ROOT / inputs[-1]).read_text().replace("//!", "//") + "\n" + pulled + "\n" + uart)
    hashes = {path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest() for path in inputs}
    (out / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    if args.emit_only:
        return
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(out / "native-tests")], check=True)
    subprocess.run([str(out / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
