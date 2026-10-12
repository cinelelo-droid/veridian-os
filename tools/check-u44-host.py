#!/usr/bin/env python3
"""Run actual native provider dispatchers, transfer engine and install grants.

IPC and scheduler time are host hooks. The block provider uses the real
BlockVfsTransport and VfsClient with a byte-exact VRD1FS sector image.
No native capability transport or child creation is claimed by this gate.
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
    parser.add_argument("--emit-only", action="store_true")
    parser.add_argument("--elf", required=True, help="built, unmodified user-bye ELF")
    args = parser.parse_args()
    output = Path(args.output_dir).resolve()
    elf = Path(args.elf).resolve()
    subprocess.run(["python3", str(ROOT / "tools/check-u42-host.py"),
                    "--output-dir", str(output), "--emit-only"], check=True)
    driver = output / "native.rs"
    source = driver.read_text()
    provider = (ROOT / "vfs_server/src/main.rs").read_text()
    source += "\nmod disk_provider {\nuse crate::d3_contract::*;\nuse crate::d3_session::D3SessionTable;\nuse crate::d3_len::d3_wire_len_ok;\n"
    source += "use veridian_vfs_proto::{BlockVfsTransport, BufferRef, FileDescriptor, FileMode, OpenFlags, PathRef, SeekWhence, VfsClient, VfsError, VfsResult};\n"
    source += "use veridian_vfs_proto::tagged_pull::TaggedPull;\n"
    source += "static mut SESS_STAGE:[[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS]=[[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS];\n"
    source += "static mut TAGGED_PULL:[TaggedPull; D3_VFS_MAX_SESSIONS]=[TaggedPull::new(); D3_VFS_MAX_SESSIONS];\n"
    source += "fn err_marker(_op:u64,_reason:&str) {}\n"
    source += item(provider, "fn name_from_words(") + "\n"
    source += item(provider, "fn short_args(") + "\n" + item(provider, "fn serve_op(") + "\n"
    source += "pub(super) fn reset() { unsafe { SESS_STAGE=[[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS]; TAGGED_PULL=[TaggedPull::new(); D3_VFS_MAX_SESSIONS]; } }\n"
    source += "pub(super) fn dispatch(client:&mut super::DiskClient,sess:&mut D3SessionTable,idx:usize,words:&[u64])->u64 { let mut out=[0;16]; out[2]=words.len() as u64; out[4..4+words.len()].copy_from_slice(words); serve_op(client,sess,idx,words[0],&out) }\n}\n"
    ddenv = (ROOT / "shared/src/ddenv.rs").read_text()
    source += "pub mod ddenv { " + re.search(r"^pub const DDENV_MAP_VADDR:.*?;", ddenv, re.M).group() + " }\n"
    source += f"#[path = {json.dumps(str(ROOT / 'pm/src/elf_image.rs'))}] mod elf_image;\n"
    source += f"const NATIVE_ELF: &[u8] = include_bytes!({json.dumps(str(elf))});\n"
    source += (ROOT / "kernel/tests/r01a-host/fixtures/u44_transfer.rs.in").read_text()
    driver.write_text(source)
    hashes = json.loads((output / "source-sha256.json").read_text())
    for path in ["vfs_server/src/main.rs", "pm/src/elf_image.rs", "shared/src/ddenv.rs", "tools/check-u44-host.py",
                 "kernel/tests/r01a-host/fixtures/u44_transfer.rs.in"]:
        hashes[path] = hashlib.sha256((ROOT / path).read_bytes()).hexdigest()
    (output / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    (output / "elf-receipt.json").write_text(json.dumps({"path": str(elf), "bytes": elf.stat().st_size,
        "sha256": hashlib.sha256(elf.read_bytes()).hexdigest()}, indent=2) + "\n")
    if args.emit_only:
        return
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(output / "native-tests"),
                    "--extern", f"veridian_vfs_proto={output / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(output / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
