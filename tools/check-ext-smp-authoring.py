#!/usr/bin/env python3
"""Audit authored ASCII and frozen inputs against the final integration snapshot."""
import hashlib
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASE = "80d0f35ac1ca192befea919d3085fe706fff817f"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


paths = git("diff", "--name-only", BASE).decode().splitlines()
authored = [p for p in paths if not p.startswith("kernel/logs/")]
for name in ["bus-products.rs", "concurrent-products.rs", "vmcs-concurrent.rs",
             "requirement-audit.log"]:
    assert (ROOT / "kernel/logs/ext-smp-concurrency" / name).read_bytes().isascii(), name
assert (ROOT / "kernel/logs/solo-integration/ext-smp-concurrency.cmd.txt").read_bytes().isascii()
for line in git("diff", "--no-ext-diff", BASE, "--", *authored).splitlines():
    if line.startswith(b"+") and not line.startswith(b"+++"):
        assert line[1:].isascii(), line
for path in ["shared/src/lib.rs", "shared/src/syscall_abi.rs", "libveridian/src/syscalls.rs",
             "conformance/abi-freeze-1.0.manifest.txt", "init/src/loader.rs"]:
    assert (ROOT / path).read_bytes() == git("show", f"{BASE}:{path}"), path
path = "kernel/logs/ext-smp-concurrency/svm-exclusive-carrier.log"
blob = git("show", f"HEAD:{path}")
assert blob == (ROOT / path).read_bytes(), path
print(f"committed-verbatim={path} SHA256={hashlib.sha256(blob).hexdigest()}")
print(f"PASS: {len(authored)} authored file deltas ASCII; proof/sidecar ASCII; "
      "frozen surfaces and integrated loader unchanged; committed carrier bytes identical")
