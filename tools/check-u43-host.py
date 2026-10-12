#!/usr/bin/env python3
"""Execute production tmpfs leases, binary reader, ELF preflight and ARG staging.

The U42 generator supplies the actual provider, codec and client bodies.
Only registry transport, time, reaping and the final loader/pool boundary
are host hooks. No capability, thread creation or hardware claim.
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
    parser.add_argument("--emit-only", action="store_true", help="emit production fixture without compiling")
    args = parser.parse_args()
    output = Path(args.output_dir).resolve()
    subprocess.run(["python3", str(ROOT / "tools/check-u42-host.py"),
                    "--output-dir", str(output), "--emit-only"], check=True)
    driver = output / "native.rs"
    source = driver.read_text()
    inputs = ["pm/src/elf_image.rs", "pm/src/tmpfs_exec.rs", "pm/src/spawn_door.rs",
              "pm/src/spawn_pool.rs", "pm/src/tmpfs_native.rs", "pm/src/pm_loader.rs",
              "shell/src/programs.rs", "shared/src/spawn_contract.rs", "shared/src/ddenv.rs",
              "libveridian/src/types.rs", "tools/check-u43-host.py",
              "kernel/tests/r01a-host/fixtures/u43_exec.rs.in"]
    modules = "\n".join(f"#[path = {json.dumps(str(ROOT / path))}] pub mod {name};"
                        for name, path in [("elf_image", inputs[0]), ("tmpfs_exec", inputs[1]),
                                          ("spawn_pool", inputs[3]), ("spawn_contract", inputs[7]),
                                          ("types", inputs[9])])
    ddenv = (ROOT / inputs[8]).read_text()
    constants = "\n".join(re.findall(r"^pub const (?:DDENV_ARGS_\w+|DDENV_MAP_VADDR):.*?;", ddenv, re.M))
    args_items = constants + "\n#[repr(C)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n"
    args_items += "\n".join(item(ddenv, decl) for decl in
                            ["pub struct DdenvArgs", "fn field_str(", "impl DdenvArgs"])
    pm = (ROOT / inputs[2]).read_text()
    pm_items = "\n".join(item(pm, decl) for decl in
                         ["struct ArgStage", "impl ArgStage", "fn decode_name(", "fn decode_tmp_name(",
                          "fn spawn_tmpfs_named(", "fn op_run_tmp(",
                          "fn op_tmpfs_request(", "fn is_pm_spawn_client(", "fn op_runv(",
                          "fn op_arg("])
    pm_items += "\n" + re.search(r"^static mut RUNTIME_IMAGE:.*;$", pm, re.M).group()
    pm_items += "\n" + re.search(r"^struct RuntimeImage\(.*\);$", pm, re.M).group()
    pm_items += "\n" + re.search(r"^const PM_SPAWN_CLIENTS:.*?;", pm, re.M).group()
    pm_items = pm_items.replace("struct RuntimeImage", "#[repr(align(8))]\nstruct RuntimeImage")
    loader = (ROOT / inputs[5]).read_text()
    pm_items += "\n#[repr(C, packed)]\n" + item(loader, "struct Elf64_Ehdr")
    pm_items += "\n#[repr(C, packed)]\n" + item(loader, "struct Elf64_Phdr")
    pm_items += "\n" + "\n".join(item(loader, decl) for decl in
                                 ["fn phdr_table_in_bounds(", "fn elf_load_pages(", "pub(crate) fn elf_demand_pages("])
    client = item((ROOT / inputs[6]).read_text(), "pub fn run_tmpfs(")
    source += "\n" + modules + "\npub mod ddenv {\n" + args_items + "\n}\n"
    source += "\nuse ddenv::DdenvArgs;\nuse spawn_contract as sc;\nuse spawn_pool::SpawnPool;\nuse types::RecvOutput;\n"
    source += "\nuse core::mem::size_of;\n" + pm_items + "\n"
    source += "\nmod programs { use crate::spawn_contract as sc; use crate::pm_call as call_words;\n" + client + "\n}\n"
    source += (ROOT / inputs[-1]).read_text()
    driver.write_text(source)
    hashes = json.loads((output / "source-sha256.json").read_text())
    hashes.update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in inputs})
    (output / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    if args.emit_only:
        return
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(output / "native-tests"), "--extern", f"veridian_vfs_proto={output / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(output / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
