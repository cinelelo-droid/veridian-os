"""Validate and retain native U59 evidence against committed implementation bytes."""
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
IMPLEMENTATION = "edb3ace13084bbfbe8a7cf92115b8f4a4c1dfe20"
BASE = "42c37f90e20ef2c96e7664b91ec15610eecfcb1f"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/workspace/scratch"))
    scratch = parser.parse_args().scratch
    spec = importlib.util.spec_from_file_location("retain_u59", DEST / "retain-evidence.py")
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

    run = scratch / "u59-delivery-tcg"
    session = read("u59-delivery-tcg/session.json")
    image = read("u59-delivery-tcg/image.json")
    assert session["verdict"] == "PASS" and session["head"] == IMPLEMENTATION and not session["dirty"]
    assert image["lane"] == "U59" and image["console_demand"] <= 60
    assert image["console_band"] == [1440, 1500]
    inputs = {
        "native_image": image["source_sha256"],
        "visual_host": read("u59-host-final/source-sha256.json"),
        "process_host": read("u59-process/source-sha256.json"),
        "launch_host": read("u59-launch/source-sha256.json"),
        "sdk_host": read("u59-sdk/source-sha256.json"),
    }
    for label, paths in inputs.items():
        for filename, digest in paths.items():
            assert hashlib.sha256(git("show", IMPLEMENTATION + ":" + filename)).hexdigest() == digest, (label, filename)
            assert hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() == digest, (label, filename, "current")
    for log, count in [("u59-host-final.log", 85), ("u59-process.log", 71),
                       ("u59-launch.log", 113), ("u59-sdk.log", 92), ("u59-regression.log", 655), ("u59-regression-at-head.log", 655)]:
        assert f"{count} passed; 0 failed" in (scratch / log).read_text(), log
    assert "Ran 26 tests" in (scratch / "u59-observer-tests.log").read_text()
    assert "\nOK\n" in (scratch / "u59-observer-tests.log").read_text()
    builds = read("u59-checks/build-results-final.json")
    assert len(builds) == 2 and all(row["exit"] == 0 and row["head"] == IMPLEMENTATION for row in builds)
    comparison = read("u59-source-comparison.json")
    assert comparison["baseline_commit"] == BASE and len(comparison["cases"]) == 43
    assert all(row["current"] == row["baseline"] == "FAIL" for row in comparison["cases"])
    assert comparison["binary_sha256_before"] == comparison["binary_sha256_after"]
    selected = read("u59-regression-at-head-command.json")
    assert selected["head"] == IMPLEMENTATION and selected["exit"] == 0
    assert selected["binary_sha256"] == comparison["binary_sha256_after"]
    assert set(selected["inherited_exclusions"]) == {case["test"] for case in comparison["cases"]}
    abi = (scratch / "u59-abi-at-head.log").read_text()
    assert "all 105 manifest-touching transition(s)" in abi and "PASS: frozen surface identical" in abi
    protected = read("u59-protected-checks.json")
    assert protected["protected_delta"] == [] and protected["kernel_census"] == [251, 176388, 848, 174]
    assert (scratch / "u59-parked-check.log").read_text().count(": OK") == 6

    # Independent pixel verification of every original pointer and browser receipt.
    import sys
    sys.path.insert(0, str(ROOT / "tools"))
    observer = importlib.import_module("run-u59-tcg")
    captures = [row for row in session["commands"] if "screenshot" in row]
    commands = [row for row in session["commands"] if "command" in row]
    browser_labels = 0
    content_lines = 0
    for row in captures:
        path = run / row["screenshot"]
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
    assert browser_labels >= 7 and content_lines >= 6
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
        ("u59-checks/build-results-final.json", "build-results.json"),
        ("u59-checks/cargo-1-final.log", "cargo-default.log"),
        ("u59-checks/cargo-2-final.log", "cargo-featured.log"),
        ("u59-host-final.log", "host/desktop.log"),
        ("u59-host-final/source-sha256.json", "host/desktop-inputs.json"),
        ("u59-process.log", "host/process.log"), ("u59-process/source-sha256.json", "host/process-inputs.json"),
        ("u59-launch.log", "host/launch.log"), ("u59-launch/source-sha256.json", "host/launch-inputs.json"),
        ("u59-regression.log", "host/regression.log"), ("u59-regression-command.json", "host/regression-command.json"),
        ("u59-regression-at-head.log", "host/regression-at-head.log"), ("u59-regression-at-head-command.json", "host/regression-at-head-command.json"),
        ("u59-source-comparison.json", "host/source-comparison.json"),
        ("u59-inherited-current.log", "host/inherited-current.log"), ("u59-inherited-baseline.log", "host/inherited-baseline.log"),
        ("u59-base-export.json", "host/base-export.json"),
        ("u59-observer-tests.log", "host/observer-tests.log"),
        ("u59-regression-before-pin-refresh.log", "trials/regression-before-pin-refresh.log"),
        ("u59-regression-before-pin-refresh-command.json", "trials/regression-before-pin-refresh-command.json"),
        ("u59-first-check.log", "trials/first-console-check.log"),
        ("u59-resources.json", "resources.json"),
        ("u59-cache-cleanup.json", "cache-cleanup.json"),
        ("u59-sdk.log", "host/sdk.log"), ("u59-sdk/source-sha256.json", "host/sdk-inputs.json"),
        ("u59-probe-entry.py", "trials/probe-entry.py"),
        ("u59-abi-at-head.log", "abi-content.log"), ("u59-protected-checks.json", "protected-checks.json"),
        ("u59-parked-check.log", "parked-check.log"), ("u59-format-check.log", "format-check.log"),
        ("u59-font-check.log", "font-check.log"), ("u59-manifest.log", "manifest.log"),
        ("u59-toolversions.json", "toolversions.json"),
    ]
    for source, target in pairs:
        keep(source, target, source.endswith(".log"))
    for name, label in [("u59-probe-tcg", "initial-slot-collision"), ("u59-refined-tcg", "initial-provider-stack"), ("u59-separated-tcg", "workspace-probe"), ("u59-delivery-tcg", "final")]:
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
            if label == "final":
                keep(name + "/serial.raw.log", "tcg/final/serial.txt", True)
    summary = {
        "timestamp": datetime.now(UTC).isoformat(), "implementation": IMPLEMENTATION, "base": BASE,
        "native_verdict": session["verdict"], "console_slots": image["console_demand"],
        "source_counts": {label: len(paths) for label, paths in inputs.items()},
        "native_commands": len(commands), "native_captures": len(captures), "browser_labels_checked": browser_labels, "content_lines_checked": content_lines,
        "host": {"desktop": 85, "process": 71, "launch": 113, "sdk": 92, "selected": 655, "observer": 26},
        "inherited_exclusions": 43, "same_binary_source_comparison": True,
        "independently_compiled_baseline": False, "full_host_suite_claim": False,
        "artifacts": receipts,
    }
    (DEST / "validation.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({key: value for key, value in summary.items() if key != "artifacts"}, indent=2))


if __name__ == "__main__":
    main()
