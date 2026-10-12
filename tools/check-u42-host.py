#!/usr/bin/env python3
"""Execute the real tmpfs dispatcher and shell copy client with host IPC hooks.

Storage, file/handle tables, operation dispatch, session table, codecs,
copy client and bounded runtime pulls come from production source.
The host hook replaces call_words and pre-binds dispatcher sessions;
registry/HELLO transport, capabilities and hardware are not emulated.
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
    parser.add_argument("--emit-only", action="store_true", help="emit the production fixture without compiling")
    args = parser.parse_args()
    output = Path(args.output_dir).resolve()
    output.mkdir(parents=True, exist_ok=True)
    inputs = ["tmpfs/src/storage.rs", "tmpfs/src/main.rs", "shell/src/main.rs",
              "shared/src/d3_contract.rs", "shared/src/d3_session.rs",
              "shared/src/syscall_abi.rs", "userland_rt/src/lib.rs",
              "userland_rt/src/d3_len.rs", "libveridian/src/ipc.rs", "shared/src/slot_layout.rs",
              "tools/check-u42-host.py", "tools/check-u41-host.py",
              "kernel/tests/r01a-host/fixtures/u42_tmpfs.rs.in"]
    provider = (ROOT / inputs[1]).read_text()
    shell = (ROOT / inputs[2]).read_text()
    runtime = (ROOT / inputs[6]).read_text()
    ipc = (ROOT / inputs[8]).read_text()
    modules = "\n".join(f"#[path = {json.dumps(str(ROOT / path))}] pub mod {name};"
                        for name, path in [("storage", inputs[0]), ("d3_contract", inputs[3]),
                                          ("d3_session", inputs[4]), ("syscall_abi", inputs[5]),
                                          ("d3_len", inputs[7]), ("slot_layout", inputs[9])])
    tables = provider[provider.index("/// Data arena total"):provider.index("// \u2500\u2500 Bring-up")]
    provider_items = "\n\n".join(item(provider, "fn " + name + "(") for name in
                                 ["short_args", "release_session", "name_from_words", "name_len", "file_index",
                                  "fd_alloc", "fd_get", "file_exec_locked", "serve_op"])
    shell_items = "\n\n".join(item(shell, "fn " + name + "(") for name in
                              ["fs_is_err", "fs_open_name", "fs_create", "fs_write_all",
                               "fs_delete", "fs_close_fd", "fs_stat_typed", "fs_copy"])
    runtime_items = "\n\n".join(item(runtime, declaration) for declaration in
                                ["pub enum PullWord", "pub enum PullDrain", "pub fn d3_pull_word(",
                                 "pub fn pull_bounded(", "pub fn next_word(",
                                 "pub fn d3_pull_bounded(", "pub fn vfs_read_bulk("])
    name_items = re.search(r"pub const REGISTER_MEMBER_NAME_BYTES:.*?;", ipc).group() + "\n"
    name_items += "pub struct ServiceName(pub [u8; 32]);\n" + item(ipc, "impl ServiceName")
    bound = re.search(r"^const COPY_MAX_BYTES:.*?;", shell, re.M).group()
    driver = output / "native.rs"
    driver.write_text("#![allow(dead_code)]\nextern crate self as veridian_shared;\n" + modules +
                      "\nuse d3_contract::*;\nuse d3_session::D3SessionTable;\n"
                      "use d3_len::d3_wire_len_ok;\nuse syscall_abi::is_lapse_word;\n" +
                      tables + "\n" + provider_items + "\n" + name_items + "\n" + bound + "\n" +
                      item(shell, "enum CopyVerdict") + "\n" + shell_items + "\n" + runtime_items +
                      "\nmod userland_rt { pub use super::vfs_read_bulk; }\n" +
                      (ROOT / inputs[-1]).read_text())
    hashes = {path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest() for path in inputs}
    (output / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    if args.emit_only:
        return
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(output / "native-tests")], check=True)
    subprocess.run([str(output / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
