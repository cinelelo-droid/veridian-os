#!/usr/bin/env python3
"""Execute production process-history, pm acknowledgement and shell clients.

The input status/device/IPC boundaries are H hooks. Retirement, identity,
permission/version/shape checks and cached-result handling are actual code.
"""
import argparse
import hashlib
import importlib
import json
import re
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
item = importlib.import_module("check-u41-host").item


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    args = parser.parse_args()
    out = Path(args.output_dir).resolve()
    subprocess.run(["python3", "-B", str(ROOT / "tools/check-u41-host.py"),
                    "--output-dir", str(out), "--emit-only"], check=True)
    source = (out / "native.rs").read_text()
    inputs = ["pm/src/proc_table.rs", "pm/src/spawn_pool.rs", "pm/src/spawn_door.rs",
              "tools/check-u41-host.py", "tools/check-u52-host.py",
              "kernel/tests/r01a-host/fixtures/u52_process.rs.in",
              "kernel/tests/r01a-host/fixtures/u52_client.rs.in"]
    table = (ROOT / inputs[0]).read_text().replace("//!", "//")
    table += "\npub(crate) fn reset_host_table() { unsafe { PROC_TABLE = ProcTable::new(); } }\n"
    table += (ROOT / inputs[-2]).read_text().split("// DISPATCH_TESTS\n")[0]
    source += "\nmod proc_table {\n" + table + "\n}\n"
    source += f"#[path = {json.dumps(str(ROOT / inputs[1]))}] mod spawn_pool;\n"
    source += "use spawn_pool::SpawnPool;\n#[derive(Default)] struct RecvOutput { length: usize, words:[u64;8] }\n"
    server = (ROOT / inputs[2]).read_text()
    source += re.search(r"^const PM_SPAWN_CLIENTS:.*?;", server, re.M).group() + "\n"
    source += item(server, "fn is_pm_spawn_client(") + "\n" + item(server, "fn op_ack_terminal(") + "\n"
    source += (ROOT / inputs[-2]).read_text().split("// DISPATCH_TESTS\n")[1]
    rt = (ROOT / "userland_rt/src/lib.rs").read_text()
    source += item(rt, "pub enum SpawnWait") + "\n"
    source += re.search(r"^pub const SPAWN_WAIT_POLLS:.*?;", rt, re.M).group() + "\n"
    source += item(rt, "pub fn spawn_wait(") + "\n"
    source += item((ROOT / "shell/src/main.rs").read_text(), "fn pm_wait_report(") + "\n"
    source += "\n" + (ROOT / inputs[-1]).read_text()
    driver = out / "native.rs"
    driver.write_text(source)
    hashes = json.loads((out / "source-sha256.json").read_text())
    hashes.update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in inputs})
    hashes["shell/src/main.rs"] = hashlib.sha256((ROOT / "shell/src/main.rs").read_bytes()).hexdigest()
    (out / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(out / "native-tests")], check=True)
    subprocess.run([str(out / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
