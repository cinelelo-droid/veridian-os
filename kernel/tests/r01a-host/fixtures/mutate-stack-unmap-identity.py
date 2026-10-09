"""Mutate generated replay source; keep all host backing accesses bounded."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("source", type=Path)
parser.add_argument("out", type=Path)
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
source = args.source.read_text()
start = source.index("    pub(crate) fn unmap_stack_page_expect(")
end = source.index("\n    }", start) + 6
method = source[start:end]
flush_start = method.index("        super::tlb::flush_vspace_invalidations_batched(")
flush_end = method.index(".map_err(UnmapError::ShootdownFailed)?;", flush_start)
flush_end += len(".map_err(UnmapError::ShootdownFailed)?;")
flush = method[flush_start:flush_end]
identity = "            Some(phys) if phys != expected => ExpectUnmap::PhysMismatch(phys),\n"
assert method.count(identity) == 1
geometry = "if virt.page_offset() != 0 || expected.as_u64() & (PAGE_SIZE - 1) != 0"
assert method.count(geometry) == 1
mutants = {
    "replacement-identity-check-removed": method.replace(identity, ""),
    "absent-replaced-invalidation-skipped": method.replace(
        flush, "        if matches!(outcome, ExpectUnmap::Unmapped(_)) {\n" + flush + "\n        }"
    ),
    "shootdown-error-discarded": method.replace(
        ".map_err(UnmapError::ShootdownFailed)?;", ".map_err(UnmapError::ShootdownFailed);"
    ),
    "geometry-guard-disabled": method.replace(geometry, "if false"),
}
for name, body in mutants.items():
    assert body != method, name
    mutated = source.replace(method, body)
    path = args.out / (name + ".rs")
    path.write_text(mutated)
    binary = args.out / name
    build = subprocess.run(["rustc", "--edition=2024", "--test", "-O", str(path),
                            "-o", str(binary)], capture_output=True, text=True)
    assert build.returncode == 0, build.stdout + build.stderr
    result = subprocess.run([str(binary), "--test-threads=1", "--nocapture"],
                            capture_output=True, text=True)
    receipt = result.stdout + result.stderr
    (args.out / (name + ".log")).write_text(receipt)
    assert result.returncode == 101, (name, result.returncode)
    summary = next(line for line in receipt.splitlines() if line.startswith("test result:"))
    print(json.dumps({"control": name, "exit": result.returncode,
                      "source_sha256": hashlib.sha256(mutated.encode()).hexdigest(),
                      "result": summary}))
