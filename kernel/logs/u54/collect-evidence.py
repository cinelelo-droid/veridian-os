"""Retain U54 trials and validate final evidence against committed inputs."""

import argparse
import base64
from datetime import UTC, datetime
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(__file__).resolve().parent
IMPLEMENTATION = "0321920899975cabc8c1694461159b2ece85574a"
BASE = "bc7d20685e805fa1f09442f714f86a40163617e4"
INTEGRATION = "c1c46da607a1bdfb5a3d015860be15412c201089"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/workspace/scratch"))
    args = parser.parse_args()
    scratch = args.scratch
    spec = importlib.util.spec_from_file_location("retain_u54", DEST / "retain-evidence.py")
    keeper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(keeper)

    def read(relative):
        return json.loads((scratch / relative).read_text())

    def git(*argv):
        return subprocess.check_output(["git", *argv], cwd=ROOT)

    session = read("u54-current-command-tcg/session.json")
    image = read("u54-current-command-tcg/image.json")
    assert session["verdict"] == "PASS"
    assert session["head"] == IMPLEMENTATION and not session["dirty"]
    assert image["lane"] == "U54"
    sources = {
        "native_image": image["source_sha256"],
        "visual_host": read("u54-host-final/source-sha256.json"),
        "process_host": read("u54-carried-process/source-sha256.json"),
        "launch_host": read("u54-carried-launch/source-sha256.json"),
    }
    expected_counts = dict(native_image=112, visual_host=25, process_host=17, launch_host=49)
    for label, inputs in sources.items():
        assert len(inputs) == expected_counts[label]
        for filename, digest in inputs.items():
            assert hashlib.sha256(git("show", IMPLEMENTATION + ":" + filename)).hexdigest() == digest, (label, filename)
            assert hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() == digest, (label, filename, "working tree")

    for relative, count in [
        ("u54-host-final.log", 39), ("u54-carried-process.log", 71),
        ("u54-carried-launch.log", 113), ("u54-regression.log", 635),
        ("u54-regression-at-head.log", 635),
    ]:
        assert f"{count} passed; 0 failed" in (scratch / relative).read_text()
    for relative, count in [("u54-carried-observer.log", 7), ("u54-carried-pacing.log", 6)]:
        log = (scratch / relative).read_text()
        assert f"Ran {count} tests" in log and "\nOK\n" in log
    builds = read("u54-checks/build-results.json")
    assert len(builds) == 2 and all(row["exit"] == 0 for row in builds)
    comparison = read("u54-source-comparison.json")
    assert len(comparison["cases"]) == 43
    assert all(case["current"] == case["baseline"] == "FAIL" for case in comparison["cases"])
    assert comparison["binary_sha256_before"] == comparison["binary_sha256_after"]
    regression = read("u54-regression-at-head-command.json")
    assert regression["head"] == IMPLEMENTATION and regression["exit"] == 0
    assert set(regression["inherited_exclusions"]) == {case["test"] for case in comparison["cases"]}
    before = dict(line.split() for line in regression["cgroup_events_before"].splitlines())
    after = dict(line.split() for line in regression["cgroup_events_after"].splitlines())
    assert before["oom_kill"] == after["oom_kill"] == "1"
    abi = (scratch / "u54-abi-final-code.log").read_text()
    assert "all 105 manifest-touching transition(s)" in abi
    assert "PASS: frozen surface identical" in abi

    captures = [row for row in session["commands"] if "screenshot" in row]
    commands = [row for row in session["commands"] if "command" in row]
    assert len(captures) == 6 and len(commands) == 10
    for row in captures:
        assert row["source"] == "actual QEMU VGA framebuffer"
        assert row["anti_aliased_menu_glyphs_verified"]
        raw = (scratch / "u54-current-command-tcg" / row["screenshot"]).read_bytes()
        assert len(raw) == row["bytes"] and hashlib.sha256(raw).hexdigest() == row["sha256"]
    children = set(re.findall(r"wait pid=(\d+) exited code=", "\n".join(row.get("response", "") for row in session["commands"])))
    assert len(children) == 4
    assert any(row.get("shortcut") == 4 and row["cleared_and_prompt_redrawn"] for row in session["commands"])
    assert b"[CONSOLE] desktop composed strips=25" in (scratch / "u54-current-command-tcg/serial.raw.log").read_bytes()
    assert image["console_demand"] == 20 and image["console_band"] == [910, 934]
    assert sum((ROOT / "console/assets" / name).stat().st_size for name in ["ui-sans.bin", "terminal-mono.bin"]) == 11906

    protected = read("u54-protected-checks.json")
    delta = git("diff", "--name-only", BASE, "--", *protected["protected"]).decode().splitlines()
    assert not delta
    assert read("u54-census.json")["kernel"] == [251, 176388, 848, 174]
    parked = subprocess.check_output(
        ["sha256sum", "-c", "SHA256SUMS"], cwd=scratch / "parked-table-direct-map-retention", text=True
    )
    assert parked.count(": OK") == 6
    protected.update(protected_delta=delta, matched_sources=expected_counts, parked_copies=parked)
    (scratch / "u54-protected-checks.json").write_text(json.dumps(protected, indent=2) + "\n")

    records = []
    for source, target, normalize in [
        ("u54-host-final.log", "host/behavior.log", True),
        ("u54-host-final/source-sha256.json", "host/source-sha256.json", False),
        ("u54-carried-process.log", "host/carried-process.log", True),
        ("u54-carried-process/source-sha256.json", "host/carried-process-source-sha256.json", False),
        ("u54-carried-launch.log", "host/carried-launch.log", True),
        ("u54-carried-launch/source-sha256.json", "host/carried-launch-source-sha256.json", False),
        ("u54-regression.log", "host/regression-final.log", True),
        ("u54-regression-command.json", "host/regression-command.json", False),
        ("u54-regression-at-head.log", "host/regression-at-head.log", True),
        ("u54-regression-at-head-command.json", "host/regression-at-head-command.json", False),
        ("u54-source-comparison.json", "host/source-comparison.json", False),
        ("u54-source-comparison.log", "host/source-comparison.log", True),
        ("u54-inherited-current.log", "host/inherited-current.log", True),
        ("u54-inherited-baseline.log", "host/inherited-baseline.log", True),
        ("u54-base-export.json", "host/base-export.json", False),
        ("u54-compare-sources.py", "host/compare-sources.py", False),
        ("u54-census.json", "host/census.json", False),
        ("u54-carried-observer.log", "host/carried-outcomes.log", True),
        ("u54-carried-pacing.log", "host/carried-pacing.log", True),
        ("u54-checks/cargo-1.log", "cargo-default.log", True),
        ("u54-checks/cargo-2.log", "cargo-featured.log", True),
        ("u54-checks/build-results.json", "build-results.json", False),
        ("u54-toolversions.json", "toolversions.json", False),
        ("u54-abi-final-code.log", "abi-content.log", True),
        ("u54-format-check.log", "format-check.log", True),
        ("u54-font-check.log", "font-check.log", True),
        ("u54-protected-checks.json", "protected-checks.json", False),
        ("u54-cache-cleanup.json", "cache-cleanup.json", False),
    ]:
        records.append(keeper.retain(scratch / source, target, normalize))

    trials = []
    for folder, label in [
        ("u54-design-probe", "full-paint-before-publication"),
        ("u54-paint-optimized", "full-paint-covered-interiors"),
        ("u54-ready-first", "full-paint-first-write"),
        ("u54-progressive", "first-bounded-strips"),
        ("u54-delivery-tcg", "normalized-license-before-default-runner-forwarder"),
        ("u54-current-command-tcg", "final"),
    ]:
        source = scratch / folder
        relative = "tcg/final" if label == "final" else "tcg/trials/" + label
        trial = json.loads((source / "session.json").read_text())
        if label != "final":
            trials.append({"path": relative, "verdict": trial["verdict"],
                           "head": trial["head"], "dirty": trial["dirty"],
                           "error": trial.get("error"), "final_input_receipt": False})
        for filename in ["session.json", "image.json", "serial.raw.log", "qemu.stderr.log", "build.log"]:
            target = relative + ("/serial.log" if filename == "serial.raw.log" else "/" + filename)
            records.append(keeper.retain(source / filename, target, filename.endswith(".log")))
        driver = scratch / (folder + ".log")
        if driver.exists():
            records.append(keeper.retain(driver, relative + "/driver.log", True))
        for png in sorted(source.glob("desktop-*.png")):
            records.append(keeper.retain(png, relative + "/" + png.name))
        raw = (source / "serial.raw.log").read_bytes()
        encoded = base64.b64encode(raw) + b"\n"
        saved = DEST / relative / "serial.b64"
        saved.write_bytes(encoded)
        assert base64.b64decode(encoded) == raw
        records.append({"raw_path": str(source / "serial.raw.log"), "saved_path": str(saved.relative_to(ROOT)),
                        "normalization": "base64 exact UART; trailing LF", "raw": keeper.stats(raw), "saved": keeper.stats(encoded)})

    validation = {
        "timestamp": datetime.now(UTC).isoformat(), "implementation_commit": IMPLEMENTATION,
        "base": BASE, "integration_base": INTEGRATION,
        "host": {"graphics_passed": 39, "carried_graphics_cases": 33, "new_visual_cases": 6,
                 "carried_process_passed": 71, "carried_launch_passed": 113,
                 "carried_observer_outcomes": 7, "carried_observer_pacing": 6,
                 "actual_production_bodies": True, "capability_register_page_inputs_are_H_hooks": True,
                 "native_IO_IRQ_claim_from_host": False, "full_paint_matches_25_clipped_strips": True},
        "regressions": {"passed": 635, "failed": 0, "own_pins": 4, "inherited_exclusions": 43,
                        "same_final_binary_source_comparison_at_both_roots": True,
                        "independently_compiled_baseline_crate": False, "full_suite_green_claim": False,
                        "new_production_case_excluded": False, "oom_kill_increase": False,
                        "rederived_at_implementation_head": IMPLEMENTATION},
        "abi": {"additive_rows": 0, "new_markers": 0, "full_provenance_transitions": 105,
                "old_frozen_declarations_changed": False, "full_guard": "PASS"},
        "builds": builds,
        "native_tcg": {"verdict": "PASS", "head": session["head"], "dirty": session["dirty"],
                       "commands": 10, "native_children": 4, "captures": captures,
                       "native_PS2_input": "QMP input-send-event, not guest-memory or UART substitution",
                       "actual_pixel_glyph_readback": True, "anti_aliased_menu_glyph_readback": True,
                       "native_read_exit_codes": [0, 0, 0, 7], "serial_retained": True,
                       "keyboard_editing_and_shortcuts": True, "F4_atomic_packet": "Ctrl-U/Ctrl-L; no newline",
                       "F4_preserves_epoch_and_starts_no_child": True,
                       "documented_run_u53_default_forwarder_exercised": True,
                       "qemu_argv": session["qemu_argv"], "source_sha256": image["source_sha256"],
                       "staged_sha256": image["sha256"],
                       "staging": {k: v for k, v in image.items() if "demand" in k or "band" in k or k in ["delegated_pack", "programs", "tar_entries"]},
                       "backend": "Bochs DISPI800x600x32", "terminal_cells": [92, 25],
                       "font_asset_bytes": 11906, "initial_composition": "25 provider-owned strips; at most24 scanlines before each request"},
        "remaining_limits": {"keyboard": "US ASCII Set1", "window": "fixed; decorative frame markers",
                             "dock_input": "keyboard F1-F4; no mouse", "supported_video_backend": "Bochs/QEMU only",
                             "concurrent_bands": 4, "pm_rows": 20, "shell_jobs": 8,
                             "bootstrap_untyped_allocation": "finite, existing U52 frontier remains",
                             "assistant_present": False, "block_filesystem": "read-only",
                             "Unicode_multiwindow_hardware_KVM_inference_or_unlimited_launch_claim": False},
        "trials": trials, "protected": protected,
        "curation_tool_sha256": hashlib.sha256((DEST / "retain-evidence.py").read_bytes()).hexdigest(),
        "collector_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), "receipts": records,
    }
    (DEST / "validation.json").write_text(json.dumps(validation, indent=2) + "\n")
    print(f"Retained {len(records)} artifacts;39/71/113/635 host PASS;10 native commands/4 children/6 actual VGA captures")


if __name__ == "__main__":
    main()
