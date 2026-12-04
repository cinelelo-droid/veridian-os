#!/usr/bin/env python3
"""Run unchanged own pins with existing host facades when full compilation OOMs.

Only unrelated lane module mounts are omitted. Production modules, kernel
models, the BFS engine and the candidate assertion file remain unchanged.
This is an own-pin fallback, never a substitute full-suite/red-set result.
"""
from _wincompat import rust_paths
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--repo", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--target", type=Path, required=True)
    a = p.parse_args()
    repo, out = a.repo.resolve(), a.out.resolve()
    src = repo / "kernel/tests/r01a-host/src"
    out.mkdir(parents=True, exist_ok=True)
    inputs = {}

    def read(path):
        raw = path.read_bytes()
        inputs[str(path.relative_to(repo))] = hashlib.sha256(raw).hexdigest()
        return raw.decode()

    original = read(src / "lib.rs")
    # Preserve the complete foundation and its production mounts. Omit only
    # sibling lane declaration items, including any associated attributes.
    omitted = []

    def lane(m):
        name = m.group(1)
        if name == "r_ext_cap_rights":
            return '#[path="' + str(src / (name + ".rs")) + '"]\npub mod ' + name + ';'
        if name.startswith("r02") or "model" in name:
            return m.group(0)
        omitted.append(name)
        return ""

    reduced = re.sub(r'(?m)^(?:#\[[^\n]+\]\n)*pub mod (r(?:_|\d)\w+);[^\n]*', lane, original)

    # Compile the generated crate root beside the original root. Rust's
    # ordinary and inline module paths then resolve exactly as in the full
    # crate; no production mount or child module needs rewriting.
    generated = src / ".ext-cap-rights-focused-lib.rs"
    if generated.exists():
        raise FileExistsError(generated)
    (out / "lib.rs").write_text(rust_paths(reduced), encoding="utf-8")
    manifest = read(src.parent / "Cargo.toml")
    for rel in ["../../../crates/microtensor-kv-cache", "../ipc-model"]:
        manifest = manifest.replace(rel, str((src.parent / rel).resolve()))
    manifest += '\n[lib]\npath="' + str(generated) + '"\n\n[profile.test]\ndebug=0\nincremental=true\n'
    (out / "Cargo.toml").write_text(rust_paths(manifest), encoding="utf-8")
    for rel in ["r_ext_cap_rights.rs", "pm_tests/cap_rights_dispatch.rs",
                "pm_tests/cap_rights_graph_products.rs", "pm_tests/virtq_graph_products.rs"]:
        read(src / rel)
    read(repo / "vmm_smoke/src/cap_rights.rs")
    for rel in ["cap/capability.rs", "cap/cnode.rs", "cap/cdt.rs", "cap/space.rs",
                "cap/transfer_policy.rs", "syscall/mod.rs", "syscall/helpers.rs",
                "syscall/abi.rs"]:
        read(repo / "kernel/src" / rel)
    (out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
    (out / "omitted-lane-modules.json").write_text(rust_paths(json.dumps(omitted, indent=2) + "\n"), encoding="utf-8")
    import os
    env = dict(os.environ, RUST_MIN_STACK="16777216", CARGO_BUILD_JOBS="1",
               CARGO_TARGET_DIR=str(a.target.resolve()), R01A_HOST_REPO_ROOT=str(repo))
    command = ["cargo", "+nightly-2026-09-02", "test", "-j1", "--manifest-path",
               str(out / "Cargo.toml"), "--lib", "r_ext_cap_rights", "--", "--nocapture"]
    generated.write_text(rust_paths(reduced), encoding="utf-8")
    try:
        return subprocess.run(command, cwd="/tmp", env=env).returncode
    finally:
        generated.unlink()


if __name__ == "__main__":
    raise SystemExit(main())
