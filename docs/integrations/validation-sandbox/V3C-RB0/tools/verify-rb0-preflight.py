#!/usr/bin/env python3
"""R2 verifier for preflight ordering, historical truth and exit-index parity."""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import tempfile
from pathlib import Path


BASE = "daaf26f0ff964c9b1fd6b979a09123d849dbddf9"
ORIGINAL = {
    "command.txt": ("logs/rb0-preflight.command.txt", "728426e8dc179ed88aa5c52a083b168574456a55ab96033b665e180018f50893"),
    "cwd.txt": ("logs/rb0-preflight.cwd.txt", "71b8015bc9bf0f71320c1d0c50a2d21652489f6a02560f05f8a1a51af967f3f5"),
    "environment.txt": ("logs/rb0-preflight.environment.txt", "4bca024f94961b4c64833977be0005ddb92fc81a738a7c54ee14cf3b7f73515f"),
    "raw.log": ("logs/rb0-preflight.raw.log", "f40050f320626a8149d46626a8f6d9b7bdbc25f6b4710b08ef1aa6a3abb116c6"),
    "exit": ("logs/rb0-preflight.exit", "4355a46b19d348dc2f57c046f8ef63d4538ebb936000f3c9ee954a27460dd865"),
}


def digest(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def fail(errors):
    for e in errors:
        print("FAIL", e)
    return 1 if errors else 0


def index_exit_errors(rb0: Path, index_path: Path | None = None):
    index_path = index_path or (rb0 / "EVIDENCE-INDEX.tsv")
    errors = []
    with index_path.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    for row in rows:
        path = row["path"]
        if not path.startswith("logs/"):
            continue
        command = re.sub(r"\.command\.txt$|\.cwd\.txt$|\.environment\.txt$|\.raw\.log$|\.exit$", "", path)
        exit_path = rb0 / (command + ".exit")
        if not exit_path.exists():
            errors.append(f"{path}: missing {exit_path}")
            continue
        try:
            expected = int(exit_path.read_text(encoding="utf-8").strip())
            declared = int(row["exit_code"])
        except ValueError:
            errors.append(f"{path}: non-integer exit")
            continue
        if declared != expected:
            errors.append(f"{path}: index={declared} exit={expected}")
    return errors


def original_capture_errors(rb0: Path):
    errors = []
    for _, (rel, expected) in ORIGINAL.items():
        p = rb0 / rel
        if digest(p) != expected:
            errors.append(f"historical bytes changed: {rel}")
    raw = (rb0 / "logs/rb0-preflight.raw.log").read_text(encoding="utf-8")
    if "status='?? ./\\n'" not in raw:
        errors.append("historical failed status is not preserved")
    if (rb0 / "logs/rb0-preflight.exit").read_bytes() != b"1\n":
        errors.append("historical preflight exit is not exactly 1")
    return errors


def proof_fields(rb0: Path):
    p = rb0 / "PREFLIGHT-RECONCILIATION.tsv"
    if not p.exists():
        return {}, ["missing PREFLIGHT-RECONCILIATION.tsv"]
    with p.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    return {r["field"]: r["value"] for r in rows}, []


def proof_ok(fields):
    required = {
        "base_commit_fresh_worktree_proof": "PASS",
        "base_head": BASE,
        "base_status": "empty",
        "base_diff_check": "empty",
        "base_cached_diff_check": "empty",
        "base_replace_refs": "none",
        "base_grafts": "none",
        "current_final_worktree_proof": "PASS",
        "evidence_index_corrected": "YES",
        "substantive_RB0_decision_affected": "NO",
    }
    return all(fields.get(k) == v for k, v in required.items())


def order_errors(source: str):
    main_start = source.find("def main():")
    if main_start < 0:
        return ["main function not found"]
    main = source[main_start:]
    def pos(pattern):
        m = re.search(pattern, main, re.M)
        return m.start() if m else -1
    reads = {
        "branch": pos(r"branch\s*=\s*run\(\[.*\"branch\""),
        "head": pos(r"head\s*=\s*run\(\[.*\"HEAD\""),
        "status": pos(r"status\s*=\s*run\(\[.*\"status\""),
        "diff": pos(r"diff_check\s*=\s*run\(\[.*\"--check\""),
        "cached_diff": pos(r"cached_diff_check\s*=\s*run\(\[.*\"--cached\""),
    }
    errors = [f"missing preflight read: {k}" for k, v in reads.items() if v < 0]
    if errors:
        return errors
    first_read = min(reads.values())
    last_read = max(reads.values())
    writes = []
    for pattern in [r"\.mkdir\(", r"evidence_logs\(", r"write_text\(", r"\.write_bytes\(", r"open\("]:
        p = pos(pattern)
        if p >= 0:
            writes.append((p, pattern))
    if writes and min(p for p, _ in writes) <= last_read:
        errors.append("phase output write occurs before all preflight reads")
    if "preflight_exit = 0 if not status and head ==" not in main:
        errors.append("preflight exit does not require clean status and exact HEAD")
    if "not diff_check and not cached_diff_check" not in main:
        errors.append("preflight exit does not include diff checks")
    return errors


def positive_index(rb0):
    errors = index_exit_errors(rb0) + original_capture_errors(rb0)
    fields, field_errors = proof_fields(rb0)
    errors += field_errors
    if fields and not proof_ok(fields):
        errors.append("fresh-base/current proof fields are not PASS")
    return errors


def negative_controls(rb0: Path, source: str):
    results = []
    # 1. Move recovery.mkdir before status: static ordering must reject it.
    mutated = source.replace("status = run([\"git\", \"-C\", str(rb0), \"status\", \"--short\"])", "recovery.mkdir(parents=True, exist_ok=True)\n    status = run([\"git\", \"-C\", str(rb0), \"status\", \"--short\"])", 1)
    rejected = bool(order_errors(mutated))
    results.append(("move_recovery_mkdir_before_status", rejected))
    # 2. Change the original preflight index exit back to zero.
    with tempfile.TemporaryDirectory() as td:
        bad = Path(td) / "EVIDENCE-INDEX.tsv"
        text = (rb0 / "EVIDENCE-INDEX.tsv").read_text(encoding="utf-8")
        text = text.replace("logs/rb0-preflight.command.txt\t728426e8dc179ed88aa5c52a083b168574456a55ab96033b665e180018f50893\ttxt\trb0-preflight\t1\t", "logs/rb0-preflight.command.txt\t728426e8dc179ed88aa5c52a083b168574456a55ab96033b665e180018f50893\ttxt\trb0-preflight\t0\t")
        bad.write_text(text, encoding="utf-8")
        rejected = bool(index_exit_errors(rb0, bad))
    results.append(("restore_original_index_exit_to_zero", rejected))
    fields, _ = proof_fields(rb0)
    dirty = dict(fields); dirty["base_status"] = "dirty"
    results.append(("blank_fresh_base_status_proof", not proof_ok({**dirty, "base_status": ""})))
    wrong = dict(fields); wrong["base_head"] = "0000000000000000000000000000000000000000"
    results.append(("change_fresh_base_head", not proof_ok(wrong)))
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rb0-dir", required=True)
    ap.add_argument("--audit-tool", required=True)
    ap.add_argument("--check", choices=["index", "order", "negative", "all"], default="all")
    args = ap.parse_args()
    rb0 = Path(args.rb0_dir)
    source = Path(args.audit_tool).read_text(encoding="utf-8")
    if args.check in {"index", "all"}:
        errors = positive_index(rb0)
        if errors:
            return fail(errors)
        print("PASS index-exit-consistency")
        print("PASS original-failed-capture-preserved")
        print("PASS fresh-base-proof-recorded")
    if args.check in {"order", "all"}:
        errors = order_errors(source)
        if errors:
            return fail(errors)
        print("PASS preflight-read-before-write-order")
        print("PASS preflight-exit-gate-includes-head-status-diff")
    if args.check in {"negative", "all"}:
        results = negative_controls(rb0, source)
        bad = [name for name, rejected in results if not rejected]
        for name, rejected in results:
            print(("EXPECTED_REJECT " if rejected else "UNEXPECTED_ACCEPT ") + name)
        if bad:
            return fail(["negative controls accepted: " + ",".join(bad)])
        print("PASS negative-controls-rejected")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
