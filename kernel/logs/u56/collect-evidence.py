"""Retain U56 trials and validate final evidence against committed inputs."""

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
IMPLEMENTATION = "c8cd23f97597c93a6471d2e12773cae3d5d92472"
BASE = "f8547ba210b90dfba4cde099712074afc59795e0"
INTEGRATION = "c1c46da607a1bdfb5a3d015860be15412c201089"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/workspace/scratch"))
    args = parser.parse_args()
    scratch = args.scratch
    spec = importlib.util.spec_from_file_location("retain_u56", DEST / "retain-evidence.py")
    keeper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(keeper)

    def read(relative):
        return json.loads((scratch / relative).read_text())

    def git(*argv):
        return subprocess.check_output(["git", *argv], cwd=ROOT)

    session = read("u56-delivery-tcg/session.json")
    image = read("u56-delivery-tcg/image.json")
    assert session["verdict"] == "PASS"
    assert session["head"] == IMPLEMENTATION and not session["dirty"]
    assert image["lane"] == "U56"
    sources = {
        "native_image": image["source_sha256"],
        "visual_host": read("u56-host-final/source-sha256.json"),
        "process_host": read("u56-carried-process/source-sha256.json"),
        "launch_host": read("u56-carried-launch/source-sha256.json"),
    }
    expected_counts = dict(native_image=120, visual_host=35, process_host=17, launch_host=49)
    for label, inputs in sources.items():
        assert len(inputs) == expected_counts[label]
        for filename, digest in inputs.items():
            assert hashlib.sha256(git("show", IMPLEMENTATION + ":" + filename)).hexdigest() == digest, (label, filename)
            assert hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() == digest, (label, filename, "working tree")

    for relative, count in [
        ("u56-host-final.log", 51), ("u56-carried-process.log", 71),
        ("u56-carried-launch.log", 113), ("u56-regression.log", 643),
        ("u56-regression-at-head.log", 643),
    ]:
        assert f"{count} passed; 0 failed" in (scratch / relative).read_text()
    for relative, count in [("u56-carried-outcomes.log", 7), ("u56-carried-pacing-final.log", 6)]:
        log = (scratch / relative).read_text()
        assert f"Ran {count} tests" in log and "\nOK\n" in log
    builds = read("u56-checks/build-results.json")
    assert len(builds) == 2 and all(row["exit"] == 0 for row in builds)
    comparison = read("u56-source-comparison.json")
    assert len(comparison["cases"]) == 43
    assert all(case["current"] == case["baseline"] == "FAIL" for case in comparison["cases"])
    assert comparison["binary_sha256_before"] == comparison["binary_sha256_after"]
    regression = read("u56-regression-at-head-command.json")
    assert regression["head"] == IMPLEMENTATION and regression["exit"] == 0
    assert set(regression["inherited_exclusions"]) == {case["test"] for case in comparison["cases"]}
    before = dict(line.split() for line in regression["cgroup_events_before"].splitlines())
    after = dict(line.split() for line in regression["cgroup_events_after"].splitlines())
    assert before["oom_kill"] == after["oom_kill"] == "0"
    abi = (scratch / "u56-abi-content.log").read_text()
    assert "all 105 manifest-touching transition(s)" in abi
    assert "PASS: frozen surface identical" in abi

    captures = [row for row in session["commands"] if "screenshot" in row]
    commands = [row for row in session["commands"] if "command" in row]
    assert len(captures) == 15 and len(commands) == 16
    for row in captures:
        assert row["source"] == "actual QEMU VGA framebuffer"
        assert row["anti_aliased_menu_glyphs_verified"]
        raw = (scratch / "u56-delivery-tcg" / row["screenshot"]).read_bytes()
        assert len(raw) == row["bytes"] and hashlib.sha256(raw).hexdigest() == row["sha256"]
    children = set(re.findall(r"wait pid=(\d+) exited code=", "\n".join(row.get("response", "") for row in session["commands"])))
    assert len(children) == 5
    assert any(row.get("shortcut") == 4 and row["cleared_and_prompt_redrawn"] for row in session["commands"])
    assert b"[CONSOLE] desktop composed strips=25" in (scratch / "u56-delivery-tcg/serial.raw.log").read_bytes()
    assert image["console_demand"] == 22 and image["console_band"] == [910, 934]
    assert sum((ROOT / "console/assets" / name).stat().st_size for name in ["ui-sans.bin", "terminal-mono.bin"]) == 11906

    protected = read("u56-protected-checks.json")
    delta = git("diff", "--name-only", BASE, "--", *protected["protected"]).decode().splitlines()
    assert not delta
    assert read("u56-census.json")["kernel"] == [251, 176388, 848, 174]
    parked = subprocess.check_output(
        ["sha256sum", "-c", "SHA256SUMS"], cwd=scratch / "parked-table-direct-map-retention", text=True
    )
    assert parked.count(": OK") == 6
    protected.update(protected_delta=delta, matched_sources=expected_counts, parked_copies=parked)
    (scratch / "u56-protected-checks.json").write_text(json.dumps(protected, indent=2) + "\n")

    # Validate immutable recorded pointer coordinates against the actual PNGs too.
    from PIL import Image
    outline = [1,3,7,15,31,63,127,255,511,1023,2047,4095,8191,127,247,483,961,896,256,0]
    face = [0,0,2,6,14,30,62,126,254,510,1022,2046,62,54,98,192,384,256,0,0]
    for row in captures:
        if "pointer_position" not in row: continue
        frame = Image.open(scratch / "u56-delivery-tcg" / row["screenshot"]).convert("RGB")
        ink, paper = ((235,234,244),(36,38,49)) if frame.getpixel((0,0)) == (35,35,50) else ((48,52,67),(253,253,255))
        x0,y0 = row["pointer_position"]
        assert row["actual_pointer_pixels_verified"]
        for y in range(min(20,600-y0)):
            for x in range(min(14,800-x0)):
                if outline[y] & (1 << x): assert frame.getpixel((x0+x,y0+y)) == (paper if face[y] & (1 << x) else ink)

    records = []
    for source, target, normalize in [
        ("u56-host-final.log", "host/behavior.log", True),
        ("u56-host-final/source-sha256.json", "host/source-sha256.json", False),
        ("u56-carried-process.log", "host/carried-process.log", True),
        ("u56-carried-process/source-sha256.json", "host/carried-process-source-sha256.json", False),
        ("u56-carried-launch.log", "host/carried-launch.log", True),
        ("u56-carried-launch/source-sha256.json", "host/carried-launch-source-sha256.json", False),
        ("u56-regression-initial.log", "host/regression-compiler-no-space.log", True),
        ("u56-regression-initial-command.json", "host/regression-compiler-no-space-command.json", False),
        ("u56-regression.log", "host/regression-final.log", True),
        ("u56-regression-command.json", "host/regression-command.json", False),
        ("u56-regression-at-head.log", "host/regression-at-head.log", True),
        ("u56-regression-at-head-command.json", "host/regression-at-head-command.json", False),
        ("u56-source-comparison.json", "host/source-comparison.json", False),
        ("u56-source-comparison.log", "host/source-comparison.log", True),
        ("u56-inherited-current.log", "host/inherited-current.log", True),
        ("u56-inherited-baseline.log", "host/inherited-baseline.log", True),
        ("u56-base-export.json", "host/base-export.json", False),
        ("u56-compare-sources.py", "host/compare-sources.py", False),
        ("u56-census.json", "host/census.json", False),
        ("u56-carried-outcomes.log", "host/carried-outcomes.log", True),
        ("u56-carried-pacing-final.log", "host/carried-pacing.log", True),
        ("u56-checks/cargo-1.log", "cargo-default.log", True),
        ("u56-checks/cargo-2.log", "cargo-featured.log", True),
        ("u56-checks/build-results.json", "build-results.json", False),
        ("u56-toolversions.json", "toolversions.json", False),
        ("u56-abi-content.log", "abi-content.log", True),
        ("u56-format-check.log", "format-check.log", True),
        ("u56-font-check.log", "font-check.log", True),
        ("u56-protected-checks.json", "protected-checks.json", False),
        ("u56-cache-cleanup.json", "cache-cleanup.json", False),
    ]:
        records.append(keeper.retain(scratch / source, target, normalize))

    trials = []
    for folder, label in [
        ("u56-probe-tcg", "observer-lf-versus-raw-crlf"),
        ("u56-clicks-tcg", "first-native-clicks-with-draft-coordinate-metadata"),
        ("u56-delivery-tcg", "final"),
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
        "host": {"graphics_passed": 51, "carried_graphics_cases": 44, "new_pointer_cases": 7,
                 "carried_process_passed": 71, "carried_launch_passed": 113,
                 "carried_observer_outcomes": 7, "carried_observer_pacing": 6,
                 "actual_production_bodies": True, "capability_register_page_inputs_are_H_hooks": True,
                 "native_IO_IRQ_claim_from_host": False, "full_paint_matches_25_clipped_strips": True},
        "regressions": {"passed": 643, "failed": 0, "own_pins": 4, "inherited_exclusions": 43,
                        "same_final_binary_source_comparison_at_both_roots": True,
                        "independently_compiled_baseline_crate": False, "full_suite_green_claim": False,
                        "new_production_case_excluded": False, "oom_kill_increase": False,
                        "rederived_at_implementation_head": IMPLEMENTATION},
        "abi": {"additive_rows": 0, "new_markers": 0, "full_provenance_transitions": 105,
                "old_frozen_declarations_changed": False, "full_guard": "PASS"},
        "builds": builds,
        "native_tcg": {"verdict": "PASS", "head": session["head"], "dirty": session["dirty"],
                       "commands": 16, "native_children": 5, "captures": captures,
                       "native_PS2_input": "QMP input-send-event, not guest-memory or UART substitution",
                       "actual_pixel_glyph_readback": True, "anti_aliased_menu_glyph_readback": True,
                       "native_read_exit_codes": [0, 0, 0, 7, 0], "serial_retained": True,
                       "keyboard_editing_and_shortcuts": True, "F4_atomic_packet": "Ctrl-U/Ctrl-L; no newline",
                       "F4_preserves_epoch_and_starts_no_child": True,
                       "documented_run_u53_default_forwarder_exercised": True,
                       "qemu_argv": session["qemu_argv"], "source_sha256": image["source_sha256"],
                       "staged_sha256": image["sha256"],
                       "staging": {k: v for k, v in image.items() if "demand" in k or "band" in k or k in ["delegated_pack", "programs", "tar_entries"]},
                       "backend": "Bochs DISPI800x600x32", "terminal_cells": [92, 25],
                       "font_asset_bytes": 11906, "themes": ["Claro", "Escuro"],
                       "F5_preserves_partial_input_output_and_console_epoch": True,
                       "native_PS2_relative_button_input": True, "held_button_no_repeat": True,
                       "live_write_pixels_retained_after_pointer_move": True,
                       "mouse_theme_click_retains_partial_input": True, "IRQ12": "disabled; AUX READ-polled",
                       "pointer_mask": [14, 20], "background_patch_bytes": 1120,
                       "custom_third_descriptor_checked_on_host": True, "initial_and_theme_composition": "25 provider-owned strips; at most24 scanlines before each request"},
        "remaining_limits": {"keyboard": "US ASCII Set1", "window": "fixed; decorative frame markers",
                             "dock_input": "keyboard F1-F4; F5 cycles theme; native mouse left-clicks", "supported_video_backend": "Bochs/QEMU only",
                             "concurrent_bands": 4, "pm_rows": 20, "shell_jobs": 8,
                             "bootstrap_untyped_allocation": "finite, existing U52 frontier remains",
                             "assistant_present": False, "block_filesystem": "read-only",
                             "Unicode_multiwindow_hardware_KVM_inference_or_unlimited_launch_claim": False},
        "trials": trials, "protected": protected,
        "curation_tool_sha256": hashlib.sha256((DEST / "retain-evidence.py").read_bytes()).hexdigest(),
        "collector_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), "receipts": records,
    }
    (DEST / "validation.json").write_text(json.dumps(validation, indent=2) + "\n")
    print(f"Retained {len(records)} artifacts;51/71/113/643 host PASS;16 native commands/5 children/15 actual VGA captures")


if __name__ == "__main__":
    main()
