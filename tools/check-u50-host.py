#!/usr/bin/env python3
"""Execute the actual x86 timer controller and IRQ frontend with MMIO/IF hooks.

--source-root also executes the pre-U50 implementation against the same
tests, reproducing postponement. No host test executes privileged hardware.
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


def declaration(source, prefix):
    return re.search(r"^" + re.escape(prefix) + r".*?;[ \t]*$", source, re.M | re.S).group()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--source-root", default=str(ROOT))
    args = parser.parse_args()
    source_root = Path(args.source_root).resolve()
    out = Path(args.output_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    paths = ["kernel/src/arch/x86_64/mod.rs", "kernel/src/arch/x86_64/smp.rs",
             "kernel/src/arch/x86_64/timer.rs"]
    arch, smp, timer = [(source_root / p).read_text() for p in paths]
    arch_items = "pub struct X86Timer;\n"
    arch_items += item(arch, "impl crate::arch::Timer for X86Timer") + "\n"
    arch_items += declaration(arch, "static LAST_ONESHOT_US:") + "\n" + item(arch, "pub fn last_oneshot_us(")
    if "static ONESHOT_PENDING:" in arch:
        arch_items += "\n" + declaration(arch, "static ONESHOT_PENDING:") + "\n" + item(arch, "pub fn consume_oneshot(")
        reset = "for flag in ONESHOT_PENDING.iter() { flag.store(false, Ordering::Relaxed); }"
    else:
        reset = ""
    arch_items += "\npub fn reset_shadow() { for slot in LAST_ONESHOT_US.iter() { slot.store(0, Ordering::Relaxed); } " + reset + "}\n"
    smp_items = declaration(smp, "static LAPIC_TICKS_10MS:") + "\n"
    smp_items += item(smp, "fn lapic_oneshot_count(") + "\n" + item(smp, "pub fn lapic_set_oneshot(")
    for name in ["lapic_timer_calibrated", "lapic_preserve_oneshot"]:
        if "pub fn " + name + "(" in smp:
            smp_items += "\n" + item(smp, "pub fn " + name + "(")
    smp_items += "\npub fn calibration(ticks:u32) { LAPIC_TICKS_10MS.store(ticks, Ordering::Release); }\n"
    timer_items = declaration(timer, "pub static TICKS:") + "\n" + item(timer, "pub fn timer_tick(")
    # Replace only the privileged EOI store; preserve the actual IRQ order.
    timer_items = timer_items.replace("lapic.add(0xB0 / 4).write_volatile(0);", "super::smp::lapic_write(0xB0, 0);")
    fixture = ROOT / "kernel/tests/r01a-host/fixtures/u50_timer.rs.in"
    text = fixture.read_text().replace("// ARCH_ITEMS", arch_items).replace("// SMP_ITEMS", smp_items).replace("// TIMER_ITEMS", timer_items)
    driver = out / "native.rs"
    driver.write_text(text)
    hashes = {p: hashlib.sha256((source_root / p).read_bytes()).hexdigest() for p in paths}
    hashes.update({str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
                   for p in [Path(__file__), fixture]})
    (out / "source-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
    subprocess.run(["rustc", "--edition=2024", "--test", str(driver), "-o", str(out / "native-tests")], check=True)
    subprocess.run([str(out / "native-tests"), "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
