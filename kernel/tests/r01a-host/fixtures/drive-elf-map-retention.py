"""Run the complete ELF loader with production VMM bodies and host backing."""

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--component", action="store_true")
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
fixtures = Path(__file__).parent
prior_out = args.out / "stack-cleanup"
prior = subprocess.run(
    [sys.executable, str(fixtures / "drive-stack-unmap-identity.py"),
     str(args.root), str(prior_out)], capture_output=True, text=True,
)
assert prior.returncode == 0, prior.stdout + prior.stderr
assert "46 passed; 0 failed" in prior.stdout, prior.stdout
source = (prior_out / "injected.rs").read_text()
elf = (args.root / "kernel/src/loader/elf.rs").read_text()
loader = (args.root / "kernel/src/loader/mod.rs").read_text()
inventory = (args.root / "shared/src/inventory.rs").read_text()
user_range = (args.root / "kernel/src/mm/user_range.rs").read_text()
consumer = (args.root / "kernel/src/component/consumer.rs").read_text()


def constant(text, name):
    match = re.search(r"pub(?:\([^)]*\))? const " + name + r"\b[^;]*;", text)
    assert match, name
    return match.group(0)


# Keep both feature branches for the actual roottask stack constants.
start = loader.index("pub(crate) const TELEMETRY_USER_VA:")
end = loader.index(";", loader.index("pub(crate) const USER_STACK_PAGES:")) + 1
loader_constants = loader[start:end]
needle = "    pub mod address { pub use crate::{PhysAddr, VirtAddr}; }"
assert source.count(needle) == 1
source = source.replace(needle, """
    pub mod address { pub(crate) use crate::{PhysAddr, VirtAddr, PAGE_SIZE, DIRECT_MAP_OFFSET}; }
    pub mod user_range { """ + constant(user_range, "USER_CANONICAL_TOP") + " }")
# Poison every new page, including the ELF's color-aware allocation, so
# the complete production zeroing body must clear file/BSS/page slack.
needle = "        assert!(self.live.insert(phys, Some(layout)).is_none());"
assert source.count(needle) == 1
source = source.replace(needle, needle + "\n        unsafe { std::ptr::write_bytes(ptr, 0xa5, 4096); }")
needle = "let _ = format_args!($($arg)*);"
assert source.count(needle) == 1
source = source.replace(needle, "crate::ELF_SERIAL.lock().push(format!($($arg)*));")
source += "\nstatic ELF_SERIAL: Lock<Vec<String>> = Lock::new(Vec::new());\n"
source += "mod veridian_shared { pub mod inventory { " + constant(inventory, "INVENTORY_MAP_VADDR") + " } }\n"
source += "mod component { pub mod consumer { " + constant(consumer, "STACK_TOP") + "\n" + constant(consumer, "STACK_PAGES") + " } }\n"
# The alias supplies the connected crate's copied constant, not policy.
elf = elf.replace("use crate::mm::address::", "use crate::veridian_shared;\nuse crate::mm::address::", 1)
source += "mod loader {\n" + loader_constants + "\npub mod elf {\n" + elf + "\n}\n}\n"
source += (fixtures / "elf-map-retention.rs.in").read_text()
assert "@@" not in source
assert "core::arch::asm!" not in source
path = args.out / "injected.rs"
path.write_text(source)
hashes = json.loads((prior_out / "source-hashes.json").read_text())
for name in ["kernel/src/loader/elf.rs", "kernel/src/loader/mod.rs",
             "kernel/src/mm/user_range.rs", "kernel/src/component/consumer.rs",
             "shared/src/inventory.rs"]:
    hashes[name] = hashlib.sha256((args.root / name).read_bytes()).hexdigest()
hashes["generated_replay"] = hashlib.sha256(source.encode()).hexdigest()
(args.out / "source-hashes.json").write_text(json.dumps(hashes, indent=2) + "\n")
binary = args.out / "injected-tests"
command = ["rustc", "--edition=2024", "--test", "-O", str(path), "-o", str(binary)]
if args.component:
    command += ["--cfg", 'feature="component-manifest"']
build = subprocess.run(command, capture_output=True, text=True)
if build.returncode:
    print(build.stdout + build.stderr)
    sys.exit(build.returncode)
result = subprocess.run([str(binary), "--test-threads=1", "--nocapture"], capture_output=True, text=True)
text = result.stdout + result.stderr
(args.out / "result.log").write_text(text)
print(text)
sys.exit(result.returncode)
