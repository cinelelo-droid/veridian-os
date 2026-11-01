#!/usr/bin/env python3
"""Exercise real Cargo in two worktrees, with old and private target policies."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("build_inputs", ROOT / "tools/baseline_build.py")
inputs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(inputs)


def run(output):
    output = output.resolve()
    if output.is_relative_to(ROOT):
        raise ValueError("probe output must be outside the checkout")
    output.mkdir(parents=True, exist_ok=False)
    toolchain = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    env = dict(os.environ, RUSTUP_TOOLCHAIN=toolchain, CARGO_INCREMENTAL="0")
    env.pop("RUSTFLAGS", None)
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    report = dict(verdict="RUNNING", toolchain=toolchain, commands=[], cold=[],
                  observer_sha256=inputs.sha(Path(__file__)), helper_sha256=inputs.sha(ROOT / "tools/baseline_build.py"))

    def save():
        (output / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")

    def command(name, argv, cwd, extra=None):
        log = output / (name + ".log")
        with log.open("wb") as f:
            result = subprocess.run(list(map(str, argv)), cwd=cwd, env=dict(env, **(extra or {})),
                                    stdout=f, stderr=subprocess.STDOUT, timeout=120)
        report["commands"].append(dict(name=name, argv=list(map(str, argv)), cwd=str(cwd),
            env=dict(RUSTUP_TOOLCHAIN=toolchain, CARGO_INCREMENTAL="0", **(extra or {})),
            exit=result.returncode, log=log.name, log_sha256=inputs.sha(log)))
        save()
        if result.returncode:
            raise RuntimeError("probe command failed: " + name)
        return log

    save()
    try:
        a, b = output / "worktree-a", output / "worktree-b"
        a.mkdir()
        (a / "src").mkdir()
        (a / "Cargo.toml").write_text('[package]\nname="cache-probe"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
        (a / "src/main.rs").write_text('fn main() { println!("A"); }\n')
        shutil.copyfile(ROOT / "rust-toolchain.toml", a / "rust-toolchain.toml")
        command("git-init", ["git", "init", "-q"], a)
        command("lockfile", ["cargo", "generate-lockfile", "--offline"], a)
        command("add-a", ["git", "add", "."], a)
        commit = ["git", "-c", "user.name=Build probe", "-c", "user.email=probe@example.invalid", "commit", "-qm"]
        command("commit-a", [*commit, "fixture A"], a)
        command("worktree-b", ["git", "worktree", "add", "--detach", b, "HEAD"], a)
        (b / "src/main.rs").write_text('fn main() { println!("B"); }\n')
        command("add-b", ["git", "add", "src/main.rs"], b)
        command("commit-b", [*commit, "fixture B"], b)
        # Preserve content/Git identity while making B older than A's build,
        # reproducing the mtime condition of the historical cache failure.
        for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "src/main.rs"]:
            os.utime(b / name, ns=(1_000_000_000, 1_000_000_000))
        parent = output / "target-parent"
        args = ["cargo", "build", "--release", "--locked", "--offline", "--message-format=json-render-diagnostics"]
        command("cargo-version", ["cargo", "--version"], a)
        legacy = []
        for label, checkout in [("a", a), ("b", b)]:
            log = command("legacy-" + label, args, checkout, dict(CARGO_TARGET_DIR=str(parent)))
            events = [json.loads(line) for line in log.read_text().splitlines() if line.startswith("{")]
            artifact = next(e for e in events if e.get("reason") == "compiler-artifact" and e.get("target", {}).get("name") == "cache-probe")
            binary = Path(artifact["executable"])
            stdout = subprocess.check_output([str(binary)], text=True).strip()
            legacy.append(dict(checkout=str(checkout), stdout=stdout, fresh=artifact["fresh"], sha256=inputs.sha(binary)))
        report["legacy"] = legacy
        report["legacy_wrong_binary_observed"] = legacy[1]["stdout"] != "B"
        source_names = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "src/main.rs"]
        binary_spec = dict(binary="cache-probe", package=".", executable="release/cache-probe",
                           snapshot="binaries/cache-probe", features=[])
        for label, checkout in [("a", a), ("b", b)]:
            pins = {name: inputs.sha(checkout / name) for name in source_names}
            target, cache = inputs.allocate_target(parent, checkout, pins, toolchain)
            folder = output / ("cold-" + label)
            folder.mkdir()
            shutil.copyfile(target / inputs.OWNER, folder / cache["owner_snapshot"])
            log = command("cold-" + label, args, checkout, dict(CARGO_TARGET_DIR=str(target)))
            provenance = inputs.capture(log, cache, binary_spec, folder)
            stdout = subprocess.check_output([provenance["cargo"]["executable"]], text=True).strip()
            assert stdout == label.upper()
            report["cold"].append(dict(checkout=str(checkout), source_sha256=pins, build_cache=cache,
                provenance=provenance, stdout=stdout, log=log.name, log_sha256=inputs.sha(log)))
        assert report["cold"][0]["build_cache"]["directory"] != report["cold"][1]["build_cache"]["directory"]
        current = report["cold"][1]
        log = command("warm-b", args, b, dict(CARGO_TARGET_DIR=current["build_cache"]["directory"]))
        try:
            inputs.primary_artifact(log.read_text(), current["build_cache"], binary_spec)
        except ValueError as error:
            assert "reused from cache" in str(error)
            report["warm_rejected"] = str(error)
        else:
            raise AssertionError("warm primary must be refused")
        try:
            log = (output / current["log"]).read_text()
            inputs.primary_artifact(log, report["cold"][0]["build_cache"], binary_spec)
        except ValueError as error:
            assert "another checkout" in str(error)
            report["foreign_rejected"] = str(error)
        else:
            raise AssertionError("foreign checkout primary must be refused")
        for label, checkout in [("a", a), ("b", b)]:
            for name in source_names:
                path = output / "inputs" / label / name
                path.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(checkout / name, path)
        report["verdict"] = "PASS"
        print("PASS two real worktrees; isolated A/B binaries; warm and foreign artifacts refused", flush=True)
    except Exception as error:
        report.update(verdict="FAIL", error=str(error))
        raise
    finally:
        save()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    run(parser.parse_args().output)
