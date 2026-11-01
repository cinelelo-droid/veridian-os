#!/usr/bin/env python3
"""Check real relocated ownership and a firmware refusal at 96 MiB RAM.

Reuses the exact verified image, firmware and TCG command of the full campaign.
The constrained-RAM case must stop at the complete-kernel claim before copy.
"""
import argparse
import json
from pathlib import Path
import re
import shutil
import signal
import subprocess
import time

from runpy import run_path

ROOT = Path(__file__).resolve().parents[1]
BASELINE = run_path(str(ROOT / "tools/check-integration-baseline.py"))
sha = BASELINE["sha"]
WINDOW = 64 * 1024 * 1024
ALIGNMENT = 2 * 1024 * 1024
DIAGNOSTIC = "[BOOT] Cannot claim complete kernel memory"


def validate_owned_serial(text):
    metrics = BASELINE["validate_serial"](text)
    owned = re.search(r"\[BOOT\] Kernel ownership: (0x[0-9a-f]+)\.\.(0x[0-9a-f]+); mapped (0x[0-9a-f]+)\.\.(0x[0-9a-f]+)", text)
    kernel = re.search(r"^\[MM\] Kernel memory owned: (0x[0-9a-f]+)\.\.(0x[0-9a-f]+) linked=(\d+) file=(\d+)", text, re.M)
    assert owned and kernel, "ownership markers missing"
    start, end, base, mapped_end = [int(n, 16) for n in owned.groups()]
    kernel_base, kernel_end = [int(n, 16) for n in kernel.groups()[:2]]
    linked, file_size = [int(n) for n in kernel.groups()[2:]]
    assert start <= base < mapped_end <= end <= 1 << 32
    assert base % ALIGNMENT == 0 and mapped_end - base == WINDOW
    assert (kernel_base, kernel_end) == (base, mapped_end)
    assert 0 < file_size <= linked <= WINDOW
    assert "[MM] Kernel mapping verified: 32 leaves; owned bounds passed" in text
    assert "[PMM] reservation self-test passed" in text
    assert end - start in [WINDOW, WINDOW + ALIGNMENT - 4096]
    return dict(allocation=[start, end], mapped=[base, mapped_end], linked_bytes=linked,
                file_bytes=file_size, relocated=base != ALIGNMENT, metrics=metrics)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--campaign", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    source, out = a.campaign.resolve(), a.output.resolve()
    if out.is_relative_to(ROOT):
        p.error("output must be outside the checkout")
    data = json.loads((source / "receipt.json").read_text())
    assert data["verdict"] == "PASS" and not data["dirty"] and len(data["native"]) == 3
    assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)
    for name, digest in data["source_sha256"].items():
        assert sha(ROOT / name) == digest, name
    for name, digest in data["image_sha256"].items():
        assert sha(source / "esp" / name) == digest, name
    for name, digest in data["firmware_sha256"].items():
        assert sha(Path(name)) == digest, name
    positive = []
    for cycle in data["native"]:
        log = source / f"tcg-{cycle['cycle']}/serial.log"
        assert sha(log) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(validate_owned_serial(log.read_text(errors="replace")))
    assert all(case["relocated"] for case in positive), "campaign must exercise actual relocation"
    out.mkdir(parents=True, exist_ok=False)
    report = dict(head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  image_head=data["head"], observer_sha256=sha(Path(__file__)),
                  campaign_sha256=sha(source / "receipt.json"), positive=positive,
                  cases=[], verdict="RUNNING")

    def save():
        (out / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")

    save()
    try:
        run = out / "no-contiguous-window"
        run.mkdir()
        vars_source = next(Path(n) for n in data["firmware_sha256"] if "VARS" in n)
        shutil.copyfile(vars_source, run / "vars.fd")
        log = run / "serial.log"
        argv = [v.replace(str(source / "tcg-1/vars.fd"), str(run / "vars.fd"))
                .replace(str(source / "tcg-1/serial.log"), str(log))
                for v in data["native"][0]["argv"]]
        argv[argv.index("-m") + 1] = "96"
        case = dict(case="no-contiguous-window", ram_mib=96, argv=argv, verdict="FAIL")
        with (run / "qemu.log").open("wb") as f:
            proc = subprocess.Popen(argv, stdout=f, stderr=f, start_new_session=True)
            started, observed = time.monotonic(), None
            try:
                while time.monotonic() - started < 45:
                    text = log.read_text(errors="replace") if log.exists() else ""
                    if "[KERN]" in text or "[BOOT] Kernel placed" in text or proc.poll() is not None:
                        break
                    if (DIAGNOSTIC in text and "Unavailable" in text
                            and "Kernel claim Preferred" in text and "Kernel claim Below" in text):
                        observed = observed or time.monotonic()
                        if time.monotonic() - observed >= 2:
                            case["verdict"] = "PASS"
                            break
                    time.sleep(0.1)
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(proc.pid, signal.SIGKILL)
                        proc.wait()
                text = log.read_text(errors="replace") if log.exists() else ""
                case.update(exit=proc.returncode, serial_sha256=sha(log) if log.exists() else None,
                            copied="[BOOT] Kernel placed" in text, kernel_started="[KERN]" in text)
                report["cases"].append(case)
                save()
        assert case["verdict"] == "PASS" and not case["copied"] and not case["kernel_started"]
        report["verdict"] = "PASS"
        print("PASS 3 real relocated windows and firmware refusal before copy at 96 MiB", flush=True)
    except Exception as error:
        report.update(verdict="FAIL", error=str(error))
        raise
    finally:
        save()


if __name__ == "__main__":
    main()
