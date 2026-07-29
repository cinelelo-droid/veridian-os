#!/usr/bin/env python3
"""Run every RB1 required and retained negative control against the verifier."""
from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path


REQUIRED = [
    "future-to-source", "remove-schema-version", "preexisting-source-input", "direct-count-28",
    "omit-derived-entry", "restore-line-drift", "restore-wrong-signature", "future-blob",
    "future-production", "orphan-authority", "restore-old-hash", "false-d2-complete",
    "empty-symbol-match", "wrong-owner",
]
RETAINED = [
    "missing-op", "missing-opcode", "missing-error", "dup-rule", "bad-d3-dep", "bad-d4-dep",
    "forbidden-tbd", "short-actor-row", "long-rollback-row", "short-fault-row", "blank-verification",
    "invalid-commit-class", "unknown-op-in-fault", "missing-terminal-class", "bad-surface-commit",
    "fp002-contradiction", "fake-bind-symbol", "direct-bind-notfound", "missing-private-mode",
    "shared-perpid-creds", "server-only-insert", "object-ignored-conflict", "request-id-setter-production",
    "move-cancel-cleanup-persist", "claim-omits-copy-delete", "move-ack-omits-dual-delete",
    "cancel-permission-denied", "empty-source-match", "signature-ellipsis",
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--verifier", required=True)
    ap.add_argument("--v3c-dir", required=True)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--vfs-freeze-repo", required=True)
    ap.add_argument("--vfs-freeze-commit", required=True)
    ap.add_argument("--output", required=True)
    args = ap.parse_args()
    base = [
        sys.executable, args.verifier, "--v3c-dir", args.v3c_dir,
        "--target-repo", args.target_repo, "--target-commit", args.target_commit,
        "--source-repo", args.source_repo, "--source-commit", args.source_commit,
        "--vfs-freeze-repo", args.vfs_freeze_repo, "--vfs-freeze-commit", args.vfs_freeze_commit,
    ]
    lines = ["suite=V3C-RB1-negative-controls", f"required={len(REQUIRED)}", f"retained={len(RETAINED)}"]
    failures = []
    for control in REQUIRED + RETAINED:
        p = subprocess.run(base + ["--mutate", control], capture_output=True, text=True)
        output = (p.stdout + p.stderr).strip().replace("\n", " ")
        ok = p.returncode == 0 and output.startswith("EXPECTED_REJECT ")
        lines.append(f"{control}\texit={p.returncode}\t{'PASS' if ok else 'FAIL'}\t{output}")
        if not ok:
            failures.append(control)
    lines.append(f"total={len(REQUIRED) + len(RETAINED)}")
    lines.append(f"failures={','.join(failures) if failures else 'none'}")
    text = "\n".join(lines) + "\n"
    Path(args.output).write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
