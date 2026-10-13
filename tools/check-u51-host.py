#!/usr/bin/env python3
"""Execute production block cursors, VFS reads and inventory/span checks.

Only disk IO, IPC delivery and yielding are host hooks. Claim values are
extracted from the actual loader spec, not copied into a parallel model.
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
    out.mkdir(parents=True, exist_ok=True)
    loader = (ROOT / "init/src/loader.rs").read_text()
    at = loader.index('elf_name: "virtio_blk_driver.elf"')
    spec = item(loader[loader.rfind("DriverDomainSpec {", 0, at):], "DriverDomainSpec {")
    request = item(spec, "DomainDeviceRequest {")
    claim = item(spec, "claim_span: SlotSpan {").split(":", 1)[1]
    sync = [int(re.search(r"child_" + name + r"_slot:\s*(\d+)", spec)[1]) for name in ("i2d", "d2i")]
    declarations = item(loader, "pub struct DomainDeviceRequest {")
    declarations += "\nconst REQUEST: DomainDeviceRequest = " + request + ";"
    declarations += "\nconst CLAIM_SPAN: SlotSpan = " + claim + ";"
    declarations += f"\nconst SYNC: (u64,u64) = ({sync[0]},{sync[1]});\n"
    driver_source = (ROOT / "crates/virtio-blk-driver/src/main.rs").read_text()
    phase_b = driver_source[driver_source.index("// ── Phase B: the registered door") :]
    phase_b = phase_b[phase_b.index("        let mut session_open = false;"):]
    loop = item(phase_b, "loop {")
    # Substitute only the reply/receive IO boundary to finish a finite script.
    loop = loop.replace("w0 = reply_recv_word(door, reply, &mut out);",
                        "match reply_recv_word(door, reply, &mut out) { Some(next) => w0 = next, None => break }")
    dispatch = "let mut session_open=false; let mut session_tid=0; let mut w0=recv_msg(door,&mut out);\n" + loop
    fixture = ROOT / "kernel/tests/r01a-host/fixtures/u51_block.rs.in"
    modules = "\n".join(f'#[path = {json.dumps(str(ROOT / path))}] mod {name};'
                        for name, path in [
                            ("provider", "crates/virtio-blk-driver/src/block_read.rs"),
                            ("consumer", "vfs_server/src/block_read.rs"),
                            ("launch", "shell/src/program_launch.rs"),
                            ("snapshot", "pm/src/tmpfs_exec.rs"),
                            ("claim_span", "init/src/loader/claim_span.rs")])
    driver = out / "native.rs"
    source = fixture.read_text().replace("// MODULES", modules).replace("// DECLARATIONS", declarations)
    source += "\n" + (ROOT / "kernel/tests/r01a-host/fixtures/u51_dispatch.rs.in").read_text().replace("// DISPATCH", dispatch)
    source += "\n" + (ROOT / "kernel/tests/r01a-host/fixtures/u51_launch.rs.in").read_text()
    driver.write_text(source)
    inputs = ["init/src/loader.rs", "init/src/loader/claim_span.rs",
              "crates/virtio-blk-driver/src/main.rs", "crates/virtio-blk-driver/src/block_read.rs",
              "vfs_server/src/main.rs", "vfs_server/src/block_read.rs",
              "tools/check-u41-host.py", "tools/check-u51-host.py",
              "kernel/tests/r01a-host/fixtures/u51_dispatch.rs.in",
              "kernel/tests/r01a-host/fixtures/u51_launch.rs.in", "shell/src/program_launch.rs", "pm/src/tmpfs_exec.rs",
              str(fixture.relative_to(ROOT))]
    inputs += [str(p.relative_to(ROOT)) for directory in ("shared/src", "crates/veridian-vfs-core/src")
               for p in sorted((ROOT / directory).rglob("*.rs"))]
    (out / "source-sha256.json").write_text(json.dumps({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest()
                                                       for p in inputs}, indent=2) + "\n")
    for name, source in [("veridian_shared", "shared/src/lib.rs"),
                         ("veridian_vfs_proto", "crates/veridian-vfs-core/src/lib.rs")]:
        subprocess.run(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name", name,
                        str(ROOT / source), "-o", str(out / ("lib" + name + ".rlib"))], check=True)
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(out / "native-tests"),
                    "--extern", f"veridian_shared={out / 'libveridian_shared.rlib'}",
                    "--extern", f"veridian_vfs_proto={out / 'libveridian_vfs_proto.rlib'}"], check=True)
    subprocess.run([str(out / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
