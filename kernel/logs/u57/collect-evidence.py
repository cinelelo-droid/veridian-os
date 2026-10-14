"""Validate and retain native U57 evidence against committed implementation bytes."""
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
IMPLEMENTATION = "8194b78b9e1fa407b151fc383f5f47b47740c863"
BASE = "ef48b6595cb67787c41d16f37f1b9b0fc8ab6f36"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/workspace/scratch"))
    scratch = parser.parse_args().scratch
    spec = importlib.util.spec_from_file_location("retain_u57", DEST / "retain-evidence.py")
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

    run = scratch / "u57-delivery-tcg"
    session = read("u57-delivery-tcg/session.json")
    image = read("u57-delivery-tcg/image.json")
    assert session["verdict"] == "PASS" and session["head"] == IMPLEMENTATION and not session["dirty"]
    assert image["lane"] == "U57" and image["console_demand"] <= 24
    assert image["console_band"] == [910, 934]
    inputs = {
        "native_image": image["source_sha256"],
        "visual_host": read("u57-host-final-delivery/source-sha256.json"),
        "process_host": read("u57-carried-process/source-sha256.json"),
        "launch_host": read("u57-carried-launch/source-sha256.json"),
    }
    for label, paths in inputs.items():
        for filename, digest in paths.items():
            assert hashlib.sha256(git("show", IMPLEMENTATION + ":" + filename)).hexdigest() == digest, (label, filename)
            assert hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() == digest, (label, filename, "current")
    for log, count in [("u57-host-final-delivery.log", 60), ("u57-carried-process.log", 71),
                       ("u57-carried-launch.log", 113), ("u57-regression.log", 647), ("u57-regression-at-head.log", 647)]:
        assert f"{count} passed; 0 failed" in (scratch / log).read_text(), log
    assert "Ran 26 tests" in (scratch / "u57-observer-tests.log").read_text()
    assert "\nOK\n" in (scratch / "u57-observer-tests.log").read_text()
    builds = read("u57-checks/build-results-final.json")
    assert len(builds) == 2 and all(row["exit"] == 0 and row["head"] == IMPLEMENTATION for row in builds)
    comparison = read("u57-source-comparison.json")
    assert comparison["baseline_commit"] == BASE and len(comparison["cases"]) == 43
    assert all(row["current"] == row["baseline"] == "FAIL" for row in comparison["cases"])
    assert comparison["binary_sha256_before"] == comparison["binary_sha256_after"]
    selected = read("u57-regression-at-head-command.json")
    assert selected["head"] == IMPLEMENTATION and selected["exit"] == 0
    assert selected["binary_sha256"] == comparison["binary_sha256_after"]
    assert set(selected["inherited_exclusions"]) == {case["test"] for case in comparison["cases"]}
    abi = (scratch / "u57-abi-at-head.log").read_text()
    assert "all 105 manifest-touching transition(s)" in abi and "PASS: frozen surface identical" in abi
    protected = read("u57-protected-checks.json")
    assert protected["protected_delta"] == [] and protected["kernel_census"] == [251, 176388, 848, 174]
    assert (scratch / "u57-parked-check.log").read_text().count(": OK") == 6

    # Independent pixel verification of every original pointer and browser receipt.
    import sys
    sys.path.insert(0, str(ROOT / "tools"))
    observer = importlib.import_module("run-u57-tcg")
    captures = [row for row in session["commands"] if "screenshot" in row]
    commands = [row for row in session["commands"] if "command" in row]
    browser_labels = 0
    for row in captures:
        path = run / row["screenshot"]
        assert hashlib.sha256(path.read_bytes()).hexdigest() == row["sha256"]
        assert path.stat().st_size == row["bytes"] and row["source"] == "actual QEMU VGA framebuffer"
        assert row["anti_aliased_menu_glyphs_verified"]
        frame = Image.open(path).convert("RGB")
        dark = frame.getpixel((400, 0)) == observer.u56.DARK["menu"]
        palette = observer.u56.DARK if dark else observer.u56.LIGHT
        if "pointer_position" in row:
            assert row["actual_pointer_pixels_verified"]
            x0, y0 = row["pointer_position"]
            for y in range(min(20, 600 - y0)):
                for x in range(min(14, 800 - x0)):
                    if observer.u56.OUTLINE[y] & (1 << x):
                        expected = palette["paper"] if observer.u56.FACE[y] & (1 << x) else palette["ink"]
                        assert frame.getpixel((x0 + x, y0 + y)) == expected, path.name
        glyphs = observer.u55.u54.glyphs("ui-sans", palette["ink"], palette["paper"])
        for label in row.get("actual_browser_glyphs_verified", []):
            x, y = label["x"], label["y"]
            for byte in label["text"].encode("ascii"):
                advance, width, height, gx0, gy0, coverage = glyphs[byte]
                for gy in range(height):
                    for gx in range(width):
                        expected = observer.u55.u54.blend(label["ink"], label["background"], coverage[gy * width + gx])
                        assert frame.getpixel((x + gx0 + gx, y + gy0 + gy)) == expected, (path.name, label["text"])
                x += advance
            browser_labels += 1
    assert browser_labels >= 12
    assert any(row.get("held_button_no_repeat") for row in session["commands"])
    assert {row["entries"] for row in session["commands"] if row.get("browser_root") == "tmp:"} >= {0, 1, 2}
    assert any(row.get("command") == "echo Explorer-Retained" and row.get("completed") for row in commands)

    pairs = [
        ("u57-checks/build-results-final.json", "build-results.json"),
        ("u57-checks/cargo-1-final.log", "cargo-default.log"),
        ("u57-checks/cargo-2-final.log", "cargo-featured.log"),
        ("u57-host-final-delivery.log", "host/desktop.log"),
        ("u57-host-final-delivery/source-sha256.json", "host/desktop-inputs.json"),
        ("u57-carried-process.log", "host/process.log"), ("u57-carried-process/source-sha256.json", "host/process-inputs.json"),
        ("u57-carried-launch.log", "host/launch.log"), ("u57-carried-launch/source-sha256.json", "host/launch-inputs.json"),
        ("u57-regression.log", "host/regression.log"), ("u57-regression-command.json", "host/regression-command.json"),
        ("u57-regression-at-head.log", "host/regression-at-head.log"), ("u57-regression-at-head-command.json", "host/regression-at-head-command.json"),
        ("u57-source-comparison.json", "host/source-comparison.json"),
        ("u57-inherited-current.log", "host/inherited-current.log"), ("u57-inherited-baseline.log", "host/inherited-baseline.log"),
        ("u57-base-export.json", "host/base-export.json"),
        ("u57-observer-tests.log", "host/observer-tests.log"),
        ("u57-regression-initial.log", "trials/regression-initial.log"),
        ("u57-regression-initial-command.json", "trials/regression-initial-command.json"),
        ("u57-host.log", "trials/desktop-initial.log"),
        ("u57-abi-at-head.log", "abi-content.log"), ("u57-protected-checks.json", "protected-checks.json"),
        ("u57-parked-check.log", "parked-check.log"), ("u57-format-check.log", "format-check.log"),
        ("u57-font-check.log", "font-check.log"), ("u57-manifest.log", "manifest.log"),
        ("u57-cache-cleanup.json", "cache-cleanup.json"), ("u57-toolversions.json", "toolversions.json"),
    ]
    for source, target in pairs:
        keep(source, target, source.endswith(".log"))
    for name, label in [("u57-probe-tcg", "oversized"), ("u57-size-tcg", "startup"),
                        ("u57-balanced-tcg", "pending-echo"), ("u57-focus-tcg", "observer-interleaving"),
                        ("u57-delivery-tcg", "final")]:
        directory = scratch / name
        for filename in ["session.json", "image.json", "build.log", "qemu.stderr.log"]:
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
        "native_commands": len(commands), "native_captures": len(captures), "browser_labels_checked": browser_labels,
        "host": {"desktop": 60, "process": 71, "launch": 113, "selected": 647, "observer": 26},
        "inherited_exclusions": 43, "same_binary_source_comparison": True,
        "independently_compiled_baseline": False, "full_host_suite_claim": False,
        "artifacts": receipts,
    }
    (DEST / "validation.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({key: value for key, value in summary.items() if key != "artifacts"}, indent=2))


if __name__ == "__main__":
    main()
