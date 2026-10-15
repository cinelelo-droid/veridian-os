#!/usr/bin/env python3
"""Run native file/terminal SDK, console dispatcher and program command bodies.

The U44 fixture supplies real tmpfs/VFS/storage implementations. UART port
access, registry deposits, IPC and time are host hooks. Native syscall,
device delivery, child creation and hardware are not exercised by H.
"""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
item = importlib.import_module("check-u41-host").item


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--elf", required=True)
    parser.add_argument("--emit-only", action="store_true")
    args = parser.parse_args()
    output = Path(args.output_dir).resolve()
    subprocess.run(["python3", str(ROOT / "tools/check-u44-host.py"), "--output-dir", str(output),
                    "--elf", args.elf, "--emit-only"], check=True)
    driver = output / "native.rs"
    source = driver.read_text()
    inputs = ["userland_rt/src/streams.rs", "userland_rt/src/services.rs", "userland_rt/src/file_apps.rs",
              "console/src/main.rs", "shared/src/console_contract.rs", "shared/src/ddenv.rs",
              "shared/src/spawn_contract.rs", "libveridian/src/types.rs", "libveridian/src/ipc.rs",
              "user/cat/src/main.rs", "user/cksum/src/main.rs", "userland_rt/src/directory.rs",
              "userland_rt/src/directory_apps.rs", "userland_rt/src/writer.rs",
              "userland_rt/src/genfile.rs", "userland_rt/src/removal.rs", "tools/check-u45-host.py",
              "userland_rt/src/process_snapshot.rs", "kernel/tests/r01a-host/fixtures/u45_io.rs.in"]
    for name, path in [("streams", inputs[0]), ("file_apps", inputs[2]), ("console_contract", inputs[4]),
                       ("spawn_contract", inputs[6]), ("types", inputs[7])]:
        source += f"\n#[path = {json.dumps(str(ROOT / path))}] pub mod {name};\n"
    for name in ("directory", "directory_apps", "writer", "genfile", "removal", "process_snapshot"):
        source += f"\n#[path = {json.dumps(str(ROOT / ('userland_rt/src/' + name + '.rs')))}] pub mod {name};\n"
    ddenv = (ROOT / inputs[5]).read_text()
    constants = "\n".join(re.findall(r"^pub const DDENV_ARGS_\w+:.*?;", ddenv, re.M))
    ddenv_items = constants + "\n#[repr(C)]\n#[derive(Clone,Copy,Debug,PartialEq,Eq)]\n"
    ddenv_items += "\n".join(item(ddenv, decl) for decl in ["pub struct DdenvArgs", "fn field_str(", "impl DdenvArgs"])
    source = re.sub(r"pub mod ddenv \{ (pub const DDENV_MAP_VADDR:.*?;) \}",
                    lambda m: "pub mod ddenv { " + m[1] + "\n" + ddenv_items + "\n}", source)
    source += "\nextern crate self as libveridian;\npub mod ipc { pub use crate::ServiceName;\n"
    ipc = (ROOT / inputs[8]).read_text()
    source += re.search(r"^pub const OP_LOOKUP:.*?;", ipc, re.M).group() + "\n}\n"
    source += "pub mod syscalls { pub use crate::{api_revoke as cnode_revoke, api_now as sched_now_us}; }\n"
    source += "\npub mod services {\n" + (ROOT / inputs[1]).read_text().replace("//!", "//") + "\n}\n"
    for name, path in [("cat_program", inputs[9]), ("cksum_program", inputs[10])]:
        source += f"\nmod {name} {{ use crate::{{file_apps, services}};\n" + item((ROOT / path).read_text(), "fn run(").replace("fn run(", "pub(super) fn run(", 1) + "\n}\n"
    console = (ROOT / inputs[3]).read_text()
    source += "\nmod terminal { use crate::console_contract as cc;\n"
    # GUI is deliberately disabled in the UART/SDK fixture; no rendering credit.
    source += "use core::sync::atomic::{AtomicBool,AtomicU8,Ordering};\n"
    source += "static GRAPHICAL_USER_SESSION:AtomicBool=AtomicBool::new(false); static TOOLBAR_ACTION:AtomicU8=AtomicU8::new(0);\n"
    source += "mod graphics {pub fn write(_:u8){} pub fn echo(_:u8,_:u8){}}\n"

    for name in ["UART_BASE", "UART_DATA", "UART_LSR", "LSR_THRE", "LSR_TEMT", "TX_SPIN_BOUND"]:
        source += re.search(rf"^const {name}:.*?;", console, re.M).group() + "\n"
    source += item(console, "fn uart_write_byte(") + "\n"
    source += item(console, "fn dispatch(").replace("fn dispatch(", "pub(super) fn dispatch(", 1) + "\n"
    source += "fn err_marker(_op:u64,_reason:&str) {}\nfn cnode_revoke(slot:u64)->u64 { crate::api_revoke(slot) }\n"
    source += "fn inb(_port:u16)->u8 { crate::UART.with(|s| { let s=s.borrow(); if s.fail_after.is_some_and(|n| s.bytes.len()>=n) { 0 } else { LSR_THRE|LSR_TEMT } }) }\n"
    source += "fn outb(port:u16,byte:u8) { assert_eq!(port,UART_BASE+UART_DATA); crate::UART.with(|s| s.borrow_mut().bytes.push(byte)); }\n"
    source += "fn rx_pop()->Option<u8> { crate::UART.with(|s| { let mut s=s.borrow_mut(); s.rx_calls+=1; s.input.pop_front() }) }\nfn uart_drain_rx()->u32 { 0 }\n}\n"
    golden = []
    for i, data in enumerate([b"", b"abc", bytes(range(256)), b"x" * 53, b"y" * 55,
                             bytes(range(256)) * 256]):
        result = subprocess.run(["cksum"], input=data, stdout=subprocess.PIPE, check=True).stdout.split()
        assert int(result[1]) == len(data)
        path = output / f"posix-{i}.bin"; path.write_bytes(data)
        golden.append({"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(), "crc": int(result[0])})
        source += f"\nconst POSIX_{i}: (&[u8],u32) = (include_bytes!({json.dumps(str(path))}),{int(result[0])});\n"
    source += (ROOT / inputs[-1]).read_text()
    driver.write_text(source)
    hashes = json.loads((output / "source-sha256.json").read_text())
    hashes.update({path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest() for path in inputs})
    (output / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    (output / "posix-reference.json").write_text(json.dumps(golden, indent=2) + "\n")
    if args.emit_only:
        return
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(output / "native-tests"),
                    "--extern", f"veridian_vfs_proto={output / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(output / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
