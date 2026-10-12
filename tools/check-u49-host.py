#!/usr/bin/env python3
"""Execute bounded launch and the actual shell command against real pm ARG/tmpfs handlers.

Registry/capability delivery, IPC deadlines, scheduler time and final child
creation are host hooks. Argument staging, ELF snapshot/permissions and the
shell command/diagnostic bodies are production code, not parallel models.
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
    args = parser.parse_args()
    out = Path(args.output_dir).resolve()
    subprocess.run(["python3", "-B", str(ROOT / "tools/check-u43-host.py"),
                    "--output-dir", str(out), "--emit-only"], check=True)
    driver = out / "native.rs"
    source = driver.read_text()
    # These two U43 final-loader hooks additionally accept one packaged
    # fixture. Real op_run/op_runv/op_arg still validate and stage it.
    source = source.replace(
        "fn program_preflight(_: &[u8], _: usize) -> Result<&'static [u8],u64> { Err(sc::SPAWN_ERR_NO_SUCH_PROGRAM) }",
        "fn program_preflight(name: &[u8], _: usize) -> Result<&'static [u8],u64> { if name == b\"bye\" { Ok(b\"host packaged fixture\") } else { Err(sc::SPAWN_ERR_NO_SUCH_PROGRAM) } }")
    source = source.replace(
        "fn spawn_named(_: &[u8],_: usize,_: Option<&DdenvArgs>,_: &mut SpawnPool) -> u64 { sc::spawn_reply(sc::SPAWN_OP_ERR,sc::SPAWN_ERR_NO_SUCH_PROGRAM) }",
        "fn spawn_named(name: &[u8],n: usize,args: Option<&DdenvArgs>,pool: &mut SpawnPool) -> u64 { match program_preflight(name,n) { Ok(image) => spawn_program(name,n,image,args,pool), Err(code) => sc::spawn_reply(sc::SPAWN_OP_ERR,code) } }")
    inputs = ["shell/src/program_launch.rs", "shell/src/process.rs", "shell/src/process_native.rs",
              "shell/src/main.rs", "pm/src/spawn_door.rs", "tools/check-u49-host.py",
              "kernel/tests/r01a-host/fixtures/u49_launch.rs.in"]
    source += "\n" + "\n".join(
        f"#[path = {json.dumps(str(ROOT / path))}] pub mod {name};"
        for name, path in [("program_launch", inputs[0]), ("process", inputs[1])])
    source += "\n" + item((ROOT / inputs[4]).read_text(), "fn op_run(")
    shell = (ROOT / inputs[3]).read_text()
    native = (ROOT / inputs[2]).read_text()
    declarations = ["const SHELL_VARS_MAX:", "const SHELL_VAR_NAME_MAX:", "const SHELL_VAR_VAL_MAX:",
                    "static mut SHELL_VAR_NAMES:", "static mut SHELL_VAR_VALS:",
                    "static mut SHELL_VAR_NLENS:", "static mut SHELL_VAR_VLENS:", "static mut SHELL_VAR_EXPORTED:"]
    command_items = "\n".join(re.search(r"^" + re.escape(d) + r".*?;[ \t]*$", shell, re.M | re.S).group()
                               for d in declarations)
    command_items += "\n" + "\n".join(item(shell, decl) for decl in
        ["fn cmd_run_mode(", "fn u19_val_wire(", "fn build_dec_tail(",
         "impl program_launch::Transport for ProgramLaunchNative"])
    command_items += "\nstruct ProgramLaunchNative;\n"
    command_items += "mod process_native { use super::*; use process::Deadline;\n" + item(native, "pub(super) enum RunMode")
    command_items += "\n" + item(native, "pub(super) fn launch_failure(")
    command_items += "\n" + (ROOT / inputs[-1]).read_text().split("// ADAPTER_HOOKS\n")[1].split("// ADAPTER_HOOKS_END")[0] + "\n}\n"
    fixture = (ROOT / inputs[-1]).read_text().split("// ADAPTER_HOOKS\n")[0]
    source += "\n" + fixture.replace("// PRODUCTION_COMMAND_ITEMS", command_items)
    driver.write_text(source)
    hashes = json.loads((out / "source-sha256.json").read_text())
    hashes.update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in inputs})
    (out / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(out / "native-tests"),
                    "--extern", f"veridian_vfs_proto={out / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(out / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
