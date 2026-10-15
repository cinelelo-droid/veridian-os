"""Validate and retain native U60 evidence against committed implementation bytes."""
import argparse
from datetime import UTC, datetime
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(__file__).resolve().parent
IMPLEMENTATION = "7cfa1eb25580b8481b8e7478e65ead126286cc2d"
BASE = "3f732c9b63b9a98a4a2945aa4f32a0e6b1b291fa"
GATE_HEAD = "7cfa1eb25580b8481b8e7478e65ead126286cc2d"
WORKFLOW = "d7d4de9bbeaf846efabf687828acf51975ed4b18"
CARRIED = "66158315e3b18933a398f9dfb31d4c32a0fb35b3"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/workspace/scratch"))
    scratch = parser.parse_args().scratch
    spec = importlib.util.spec_from_file_location("retain_u60", DEST / "retain-evidence.py")
    keeper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(keeper)
    receipts = []

    def read(path):
        return json.loads((scratch / path).read_text())

    def keep(source, target, normalize=False):
        receipt = keeper.retain(scratch / source, target, normalize)
        receipts.append(receipt)

    def git(*argv):
        return subprocess.check_output(["git", *argv], cwd=ROOT)

    run = scratch / "u60-delivery-tcg"
    session = read("u60-delivery-tcg/session.json")
    image = read("u60-delivery-tcg/image.json")
    assert session["verdict"] == "BOUND" and session["head"] == CARRIED and not session["dirty"]
    handoff = read("u60-carried-handoff.json")
    assert handoff["completed_prefix"] == "run-u59-tcg.exercise" and handoff["intentionally_stopped"]
    carried_raw=(run / "serial.raw.log").read_bytes()
    assert carried_raw[handoff["marker_offset"]:].startswith(handoff["marker"].encode())
    assert hashlib.sha256(carried_raw[:handoff["marker_offset"]+len(handoff["marker"])]).hexdigest()==handoff["prefix_sha256"]
    assert hashlib.sha256((run / "workspace-final-light.png").read_bytes()).hexdigest()==handoff["final_workspace_png_sha256"]
    assert image["lane"] == "U60" and image["console_demand"] <= 60
    assert image["console_band"] == [1440, 1500]
    workflow_run = scratch / "u60-complete-workflow-tcg"
    workflow_session = read("u60-complete-workflow-tcg/session.json")
    workflow_image = read("u60-complete-workflow-tcg/image.json")
    assert workflow_session["verdict"] == "BOUND" and workflow_session["head"] == WORKFLOW and not workflow_session["dirty"]
    post=read("u60-workflow-postvalidation.json")
    assert post["original_session_verdict"]=="BOUND" and post["stat_not_found_postvalidated"] and post["stat_exit"]==1
    assert post["session_sha256"]==hashlib.sha256((workflow_run/"session.json").read_bytes()).hexdigest()
    final_run=scratch/"u60-removal-final-tcg"
    final_session=read("u60-removal-final-tcg/session.json")
    final_image=read("u60-removal-final-tcg/image.json")
    assert final_session["verdict"]=="PASS" and final_session["head"]==IMPLEMENTATION and not final_session["dirty"]
    assert any(row.get("removal_sort_identity_native") and row.get("actual_size_order_changed") and row.get("original_contents_verified_after_removal") for row in final_session["commands"])
    console_sha=lambda directory: hashlib.sha256((directory/"stage/console.elf").read_bytes()).hexdigest()
    assert console_sha(final_run)==console_sha(workflow_run)
    workflow_changed=[]
    for filename,digest in workflow_image["source_sha256"].items():
        assert hashlib.sha256(git("show",WORKFLOW+":"+filename)).hexdigest()==digest
        if hashlib.sha256((ROOT/filename).read_bytes()).hexdigest()!=digest:workflow_changed.append(filename)
    assert workflow_changed==["tools/run-u60-tcg.py"],workflow_changed
    assert workflow_image["lane"] == "U60" and workflow_image["console_demand"] == image["console_demand"]
    assert workflow_image["console_band"] == [1440,1500]
    # Carried differences: pure receive-metadata classifier and a document-only
    # observer End key after import, outside the completed U53-U59 prefix.
    # Every other carried native input must be byte-identical at final source.
    changed=[]
    for filename,digest in image["source_sha256"].items():
        assert hashlib.sha256(git("show",CARRIED+":"+filename)).hexdigest()==digest
        if hashlib.sha256((ROOT/filename).read_bytes()).hexdigest()!=digest: changed.append(filename)
    assert set(changed) == {"console/src/provider.rs", "tools/run-u60-tcg.py"}, changed
    assert post["ten_original_captures_verified"]
    assert any(row.get("reply_before_optional_paint_native") for row in workflow_session["commands"])
    inputs = {
        "native_image": final_image["source_sha256"],
        "visual_host": read("u60-host-final/source-sha256.json"),
        "process_host": read("u60-process/source-sha256.json"),
        "launch_host": read("u60-launch/source-sha256.json"),
        "sdk_host": read("u60-sdk/source-sha256.json"),
    }
    for label, paths in inputs.items():
        for filename, digest in paths.items():
            assert hashlib.sha256(git("show", IMPLEMENTATION + ":" + filename)).hexdigest() == digest, (label, filename)
            assert hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() == digest, (label, filename, "current")
            assert hashlib.sha256(git("show", GATE_HEAD + ":" + filename)).hexdigest() == digest, (label, filename, "gate-head")
    for log, count in [("u60-host-final.log", 98), ("u60-process.log", 71),
                       ("u60-launch.log", 113), ("u60-sdk.log", 92), ("u60-regression.log", 659), ("u60-regression-at-head.log", 659)]:
        assert f"{count} passed; 0 failed" in (scratch / log).read_text(), log
    assert "Ran 26 tests" in (scratch / "u60-observer-tests.log").read_text()
    assert "\nOK\n" in (scratch / "u60-observer-tests.log").read_text()
    builds = read("u60-checks/build-results-final.json")
    assert len(builds) == 2 and all(row["exit"] == 0 and row["head"] == GATE_HEAD for row in builds)
    comparison = read("u60-source-comparison.json")
    assert comparison["baseline_commit"] == BASE and len(comparison["cases"]) == 43
    assert all(row["current"] == row["baseline"] == "FAIL" for row in comparison["cases"])
    assert comparison["binary_sha256_before"] == comparison["binary_sha256_after"]
    selected = read("u60-regression-at-head-command.json")
    assert selected["head"] == GATE_HEAD and selected["exit"] == 0
    assert selected["binary_sha256"] == comparison["binary_sha256_after"]
    assert set(selected["inherited_exclusions"]) == {case["test"] for case in comparison["cases"]}
    abi = (scratch / "u60-abi-at-head.log").read_text()
    assert "all 105 manifest-touching transition(s)" in abi and "PASS: frozen surface identical" in abi
    protected = read("u60-protected-checks.json")
    assert protected["protected_delta"] == [] and protected["kernel_census"] == [251, 176388, 848, 174]
    assert (scratch / "u60-parked-check.log").read_text().count(": OK") == 6

    # Independent pixel verification of every original pointer and browser receipt.
    import sys
    sys.path.insert(0, str(ROOT / "tools"))
    observer = importlib.import_module("run-u60-tcg")
    captures = [row for row in session["commands"] if "screenshot" in row]
    commands = [row for row in session["commands"] if "command" in row]
    workflow_captures = [row for row in workflow_session["commands"] if "screenshot" in row]
    removal_captures=[row for row in final_session["commands"] if "screenshot" in row]
    browser_labels = 0
    content_lines = 0
    note_lines = 0
    for directory, row in [(run,row) for row in captures] + [(workflow_run,row) for row in workflow_captures] + [(final_run,row) for row in removal_captures]:
        path = directory / row["screenshot"]
        assert hashlib.sha256(path.read_bytes()).hexdigest() == row["sha256"]
        assert path.stat().st_size == row["bytes"] and row["source"] == "actual QEMU VGA framebuffer"
        assert row["anti_aliased_menu_glyphs_verified"]
        frame = Image.open(path).convert("RGB")
        dark = frame.getpixel((400, 0)) == observer.u57.u56.DARK["menu"]
        palette = observer.u57.u56.DARK if dark else observer.u57.u56.LIGHT
        if "pointer_position" in row:
            assert row["actual_pointer_pixels_verified"]
            x0, y0 = row["pointer_position"]
            for y in range(min(20, 600 - y0)):
                for x in range(min(14, 800 - x0)):
                    if observer.u57.u56.OUTLINE[y] & (1 << x):
                        expected = palette["paper"] if observer.u57.u56.FACE[y] & (1 << x) else palette["ink"]
                        assert frame.getpixel((x0 + x, y0 + y)) == expected, path.name
        def verify_string(font, x, y, text, ink, background):
            glyphs = observer.u55.u54.glyphs(font, ink, background)
            placements, points = [], set()
            for byte in text.encode("ascii"):
                advance, width, height, gx0, gy0, coverage = glyphs[byte]
                placements.append((x + gx0, y + gy0, width, height, coverage))
                points.update((px, py) for py in range(y + gy0, y + gy0 + height) for px in range(x + gx0, x + gx0 + width))
                x += advance
            for px, py in points:
                alpha = 0
                for gx, gy, width, height, coverage in reversed(placements):
                    if gx <= px < gx + width and gy <= py < gy + height:
                        value = coverage[(py - gy) * width + px - gx]
                        if value:
                            alpha = value
                            break
                expected = observer.u55.u54.blend(ink, background, alpha)
                assert frame.getpixel((px, py)) == expected, (path.name, text, (px, py))
        for label in row.get("actual_browser_glyphs_verified", []):
            verify_string("ui-sans", label["x"], label["y"], label["text"], label["ink"], label["background"])
            browser_labels += 1
        for line in row.get("actual_content_glyphs_verified", []):
            verify_string("terminal-mono", 200, 175 + line["row"] * 16, line["text"], palette["ink"], palette["paper"])
            content_lines += 1
        for line in row.get("actual_note_glyphs_verified", []):
            verify_string("terminal-mono", line["x"], line["y"], line["text"], palette["ink"], palette["paper"])
            note_lines += 1
    assert any(row.get("reply_before_optional_paint_native") for row in session["commands"])
    assert browser_labels >= 7 and content_lines >= 6 and note_lines >= 6
    assert post["stat_not_found_postvalidated"] and post["remaining_original_snapshot_bytes"]==34
    for name in ["documents-notes-light", "documents-saved-light", "documents-existing-name", "documents-imported-dark", "documents-files-search-sort", "documents-file-removed"]:
        assert any(row["screenshot"] == name + ".png" for row in workflow_captures), name
    previews = [row for row in session["commands"] if row.get("real_read_visible")]
    assert any(row["preview"] == "binary.bin" and row["bytes"] == 2051 and row["captured"] == 1024 and row["page"] == 1 for row in previews)
    assert any(row["preview"] == "empty.txt" and row["bytes"] == 0 for row in previews)
    assert any(row["preview"] == "note.txt" and row["bytes"] == 25 for row in previews)
    assert any(row.get("command") == "echo Reader-Retained" and row.get("completed") for row in commands)

    assert any(row.get("real_child_exit_code") == 23 and row.get("validated_PM_LIST") for row in session["commands"])
    assert any(row.get("command") == "echo Workspace-Retained" and row.get("completed") for row in commands)
    assert any(row.get("serial_focus_returns_to_terminal") for row in session["commands"])
    assert sum(bool(row.get("actual_workspace_glyphs_verified")) for row in captures) >= 8

    pairs = [
        ("u60-checks/build-results-final.json", "build-results.json"),
        ("u60-checks/cargo-1-final.log", "cargo-default.log"),
        ("u60-checks/cargo-2-final.log", "cargo-featured.log"),
        ("u60-host-final.log", "host/desktop.log"),
        ("u60-host-final/source-sha256.json", "host/desktop-inputs.json"),
        ("u60-process.log", "host/process.log"), ("u60-process/source-sha256.json", "host/process-inputs.json"),
        ("u60-launch.log", "host/launch.log"), ("u60-launch/source-sha256.json", "host/launch-inputs.json"),
        ("u60-regression.log", "host/regression.log"), ("u60-regression-command.json", "host/regression-command.json"),
        ("u60-regression-at-head.log", "host/regression-at-head.log"), ("u60-regression-at-head-command.json", "host/regression-at-head-command.json"),
        ("u60-source-comparison.json", "host/source-comparison.json"),
        ("u60-inherited-current.log", "host/inherited-current.log"), ("u60-inherited-baseline.log", "host/inherited-baseline.log"),
        ("u60-base-export.json", "host/base-export.json"),
        ("u60-observer-tests.log", "host/observer-tests.log"),
        ("u60-console-check.log", "trials/initial-console-check.log"),
        ("u60-console-final-check.log", "console-check.log"),
        ("u60-stack-frames.json", "trials/probe-stack-frames.json"),
        ("u60-cache-cleanup.json", "cache-cleanup.json"),
        ("u60-resources.json", "resources.json"),
        ("u60-carried-handoff.json", "tcg/carried-prefix/handoff.json"),
        ("u60-workflow-postvalidation.json", "tcg/workflow-observer-bound/postvalidation.json"),
        ("u60-workflow-postvalidation.log", "tcg/workflow-observer-bound/postvalidation.log"),
        ("u60-postvalidate-workflow.py", "postvalidate-workflow.py"),
        ("u60-stat-observer-correction.json", "trials/stat-observer-correction.json"),
        ("u60-watch-handoff.py", "tcg/carried-prefix/watch-handoff.py"),
        ("u60-handoff-watch.log", "tcg/carried-prefix/handoff-watch.log"),
        ("u60-observer-correction.json", "trials/observer-correction.json"),
        ("u60-cursor-correction.json", "trials/cursor-correction.json"),
        ("u60-provider-correction.json", "trials/provider-correction.json"),
        ("u60-caret-observer-correction.json", "trials/caret-observer-correction.json"),
        ("u60-regression-before-provider-pin-refresh.log", "trials/regression-before-provider-pin-refresh.log"),
        ("u60-regression-before-provider-pin-refresh-command.json", "trials/regression-before-provider-pin-refresh-command.json"),
        ("u60-provider-stall-diagnostic.json", "trials/extra-provider-diagnostic.json"),
        ("u60-sdk.log", "host/sdk.log"), ("u60-sdk/source-sha256.json", "host/sdk-inputs.json"),
        ("u60-probe.py", "trials/probe-entry.py"),
        ("u60-abi-at-head.log", "abi-content.log"), ("u60-protected-checks.json", "protected-checks.json"),
        ("u60-parked-check.log", "parked-check.log"), ("u60-format-check.log", "format-check.log"),
        ("u60-fonts.log", "font-check.log"), ("u60-manifest.log", "manifest.log"),
        ("u60-toolversions.json", "toolversions.json"),
    ]
    for source, target in pairs:
        keep(source, target, source.endswith(".log"))
    for name, label in [("u60-probe-tcg", "initial-document-probe"), ("u60-observer-trial-tcg", "observer-correction"), ("u60-cursor-trial-tcg", "cursor-correction"), ("u60-reply-trial-tcg", "reply-before-paint-finding"), ("u60-provider-probe-tcg", "provider-early-probe"), ("u60-delivery-tcg", "carried-prefix"), ("u60-caret-trial-tcg", "import-caret-observer"), ("u60-complete-workflow-tcg", "workflow-observer-bound"), ("u60-removal-final-tcg", "final")]:
        directory = scratch / name
        for filename in ["session.json", "image.json", "build.log", "qemu.stderr.log", "binary.bin"]:
            if (directory / filename).exists():
                keep(name + "/" + filename, f"tcg/{label}/{filename}", filename.endswith(".log"))
        if (scratch / (name + ".log")).exists():
            keep(name + ".log", f"tcg/{label}/runner.log", True)
        for png in sorted(directory.glob("*.png")):
            keep(name + "/" + png.name, f"tcg/{label}/{png.name}")
        raw_path = directory / "serial.raw.log"
        if raw_path.exists():
            raw = raw_path.read_bytes()
            # Lossless archival only: the original UART bytes remain recoverable.
            archived = gzip.compress(raw, mtime=0)
            dest = DEST / f"tcg/{label}/serial.raw.gz"
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(archived)
            assert gzip.decompress(archived) == raw
            receipts.append({"raw_path": str(raw_path), "saved_path": str(dest.relative_to(ROOT)),
                             "normalization": "lossless gzip, mtime=0; decompress for exact original UART",
                             "raw": keeper.stats(raw), "saved": keeper.stats(archived)})
            if label in ["final", "carried-prefix", "workflow-observer-bound"]:
                keep(name + "/serial.raw.log", f"tcg/{label}/serial.txt", True)
    summary = {
        "timestamp": datetime.now(UTC).isoformat(), "implementation": IMPLEMENTATION, "base": BASE, "gate_head": GATE_HEAD,
        "native_final_removal_verdict": final_session["verdict"], "workflow_session_verdict": workflow_session["verdict"], "workflow_implementation": WORKFLOW, "workflow_source_differences": workflow_changed, "identical_workflow_and_final_console_elf": console_sha(final_run), "workflow_stat_not_found_postvalidated": True, "carried_native_session_verdict": session["verdict"], "carried_U53_U59_prefix_completed": True, "combined_session_intentionally_stopped_at_U60_handoff": True, "carried_implementation": CARRIED, "carried_current_source_differences": changed, "console_slots": image["console_demand"],
        "source_counts": {label: len(paths) for label, paths in inputs.items()},
        "carried_prefix_commands": len(commands), "carried_prefix_captures": len(captures), "final_document_commands": sum("command" in row for row in workflow_session["commands"]), "final_document_captures": len(workflow_captures), "native_captures_total": len(captures)+len(workflow_captures)+len(removal_captures), "final_removal_captures":len(removal_captures), "final_removal_commands":sum("command" in row for row in final_session["commands"]), "browser_labels_checked": browser_labels, "content_lines_checked": content_lines, "note_lines_checked": note_lines,
        "host": {"desktop": 98, "process": 71, "launch": 113, "sdk": 92, "selected": 659, "observer": 26},
        "inherited_exclusions": 43, "same_binary_source_comparison": True,
        "independently_compiled_baseline": False, "full_host_suite_claim": False,
        "artifacts": receipts,
    }
    (DEST / "validation.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({key: value for key, value in summary.items() if key != "artifacts"}, indent=2))


if __name__ == "__main__":
    main()
