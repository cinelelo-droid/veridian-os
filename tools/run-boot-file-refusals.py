#!/usr/bin/env python3
"""Exercise real UEFI FileInfo size refusals on copies of a verified boot image."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import time


def sha(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for b in iter(lambda: f.read(1024 * 1024), b""):
            h.update(b)
    return h.hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--campaign", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    source, out = a.campaign.resolve(), a.output.resolve()
    if out.is_relative_to(root):
        p.error("output must be outside the checkout")
    d = json.loads((source / "receipt.json").read_text())
    assert d["verdict"] == "PASS" and len(d["native"]) == 3
    assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=root)
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    for name, digest in d["source_sha256"].items():
        assert sha(root / name) == digest, name
    for name, digest in d["image_sha256"].items():
        assert sha(source / "esp" / name) == digest, name
    out.mkdir(parents=True, exist_ok=False)
    report = dict(head=head, image_head=d["head"], campaign_sha256=sha(source / "receipt.json"),
                  observer_sha256=sha(Path(__file__)), cases=[], verdict="RUNNING")
    def save():
        (out / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    save()
    try:
        for label, name, size in [("kernel", "kernel.bin", 32 * 1024 * 1024 + 1),
                                  ("archive", "initramfs.tar", 64 * 1024 * 1024 + 1)]:
            run = out / label
            shutil.copytree(source / "esp", run / "esp")
            target = run / "esp/EFI/veridian" / name
            with target.open("wb") as f:
                f.truncate(size)  # sparse, deterministic all-zero fixture
            vars_source = next(Path(n) for n in d["firmware_sha256"] if "VARS" in n)
            assert sha(vars_source) == d["firmware_sha256"][str(vars_source)]
            shutil.copyfile(vars_source, run / "vars.fd")
            log = run / "serial.log"
            argv = list(d["native"][0]["argv"])
            argv = [v.replace(str(source / "esp"), str(run / "esp"))
                    .replace(str(source / "tcg-1/vars.fd"), str(run / "vars.fd"))
                    .replace(str(source / "tcg-1/serial.log"), str(log)) for v in argv]
            case = dict(case=label, fixture_name=name, fixture_bytes=size,
                        fixture_sha256=sha(target), argv=argv, verdict="FAIL")
            with (run / "qemu.log").open("wb") as f:
                proc = subprocess.Popen(argv, stdout=f, stderr=f, start_new_session=True)
                started, observed = time.monotonic(), None
                try:
                    while time.monotonic() - started < 45:
                        text = log.read_text(errors="replace") if log.exists() else ""
                        if "[KERN]" in text or proc.poll() is not None:
                            break
                        diagnostic = "[BOOT] Failed to load kernel file" if label == "kernel" else "[BOOT] Optional boot image rejected"
                        if "TooLarge" in text and diagnostic in text:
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
                                kernel_started="[KERN]" in text)
                    report["cases"].append(case)
                    save()
            assert case["verdict"] == "PASS" and not case["kernel_started"], label
            print("PASS UEFI refusal", label, flush=True)
        report["verdict"] = "PASS"
    except Exception as error:
        report.update(verdict="FAIL", error=str(error))
        raise
    finally:
        save()


if __name__ == "__main__":
    main()
