#!/usr/bin/env python3
"""Run authentic negative controls against temporary mutated V3C copies."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


CONTROLS = [
    ("future-to-source", "RB1-C01"), ("remove-schema-version", "RB1-C01"), ("preexisting-source-input", "RB1-C02"),
    ("direct-count-28", "RB1-C03"), ("omit-derived-entry", "RB1-C03"), ("restore-line-drift", "RB1-C05"),
    ("restore-wrong-signature", "RB1-C05"), ("future-blob", "RB1-C06"), ("future-production", "RB1-C06"),
    ("orphan-authority", "RB1-C07"), ("restore-old-hash", "RB1-C09"), ("false-d2-complete", "RB1-C10"),
    ("empty-symbol-match", "RB1-C05"), ("wrong-owner", "RB1-C05"),
    ("missing-op", "C1"), ("missing-opcode", "C2"), ("missing-error", "C3"), ("dup-rule", "C12"),
    ("bad-d3-dep", "C8"), ("bad-d4-dep", "C9"), ("forbidden-tbd", "C7"), ("short-actor-row", "C12"),
    ("long-rollback-row", "C12"), ("short-fault-row", "C12"), ("blank-verification", "C12"),
    ("invalid-commit-class", "C13"), ("unknown-op-in-fault", "C14"), ("missing-terminal-class", "C14"),
    ("bad-surface-commit", "C15"), ("fp002-contradiction", "C16"), ("fake-bind-symbol", "C24"),
    ("direct-bind-notfound", "C24"), ("missing-private-mode", "C25"), ("shared-perpid-creds", "C25"),
    ("server-only-insert", "C26"), ("object-ignored-conflict", "C27"), ("request-id-setter-production", "C27"),
    ("move-cancel-cleanup-persist", "C28"), ("claim-omits-copy-delete", "C28"),
    ("move-ack-omits-dual-delete", "C28"), ("cancel-permission-denied", "C30"),
    ("empty-source-match", "C24"), ("signature-ellipsis", "C26"),
    ("replace-fault-with-operation", "C12"), ("replace-outcome-with-operation", "C3"),
    ("identical-d3-d4", "RB1-R1-C11"), ("remove-fault-row", "RB1-R1-C12"), ("remove-error-row", "C3"),
    ("remove-live-opcode", "C2"), ("restore-verifier-bypass", "RB1-R1-C13"),
    ("hardcode-mutation-name", "RB1-R1-C13"),
]


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def change_file(v3c: Path, name: str, transform) -> tuple[str, str]:
    path = v3c / name
    before = sha(path)
    text = path.read_text(encoding="utf-8")
    path.write_text(transform(text), encoding="utf-8")
    return name, before + "->" + sha(path)


def drop_row(text: str, predicate) -> str:
    lines = text.splitlines()
    return "\n".join([lines[0]] + [line for line in lines[1:] if not predicate(line)]) + "\n"


def _set_bind_step_symbol(t: str, ordinal: int, new_symbol: str) -> str:
    """Rewrite the live_symbol cell of one BindProcessContext composed step."""
    lines = t.splitlines()
    hdr = lines[0].split("\t")
    li, oi = hdr.index("live_symbol"), hdr.index("step_ordinal")
    out = [lines[0]]
    for ln in lines[1:]:
        cells = ln.split("\t")
        if len(cells) > max(li, oi) and cells[0] == "BindProcessContext" and cells[oi] == str(ordinal):
            cells[li] = new_symbol
        out.append("\t".join(cells))
    return "\n".join(out) + "\n"


def mutate(name: str, v3c: Path) -> tuple[str, str]:
    if name == "future-to-source":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entry_points=json.loads(t)["entry_points"] + [json.loads((v3c / "CONTRACT-DERIVED-SURFACE.json").read_text())["entries"][0]]), indent=2, sort_keys=True) + "\n")
    if name == "remove-schema-version":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps({k: v for k, v in json.loads(t).items() if k != "schema_version"}, indent=2, sort_keys=True) + "\n")
    if name == "preexisting-source-input":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), preexisting_source_input="SOURCE-SURFACE.json"), indent=2, sort_keys=True) + "\n")
    if name == "direct-count-28":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), direct_entry_count=28), indent=2, sort_keys=True) + "\n")
    if name == "omit-derived-entry":
        def omit(t):
            x = json.loads(t); x["entries"] = x["entries"][:-1]; return json.dumps(x, indent=2, sort_keys=True) + "\n"
        return change_file(v3c, "CONTRACT-DERIVED-SURFACE.json", omit)
    if name == "restore-line-drift":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entry_points=[dict(x, start_line=int(x["end_line"]) + 1) if i == 0 else x for i, x in enumerate(json.loads(t)["entry_points"])]), indent=2, sort_keys=True) + "\n")
    if name == "restore-wrong-signature":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entry_points=[dict(x, signature="pub fn stale_checkpoint() -> VfsResult<()>") if i == 0 else x for i, x in enumerate(json.loads(t)["entry_points"])]), indent=2, sort_keys=True) + "\n")
    if name == "future-blob":
        return change_file(v3c, "CONTRACT-DERIVED-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entries=[dict(json.loads(t)["entries"][0], git_blob="deadbeef")] + json.loads(t)["entries"][1:]), indent=2, sort_keys=True) + "\n")
    if name == "future-production":
        return change_file(v3c, "CONTRACT-DERIVED-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entries=[dict(json.loads(t)["entries"][0], production_available=True)] + json.loads(t)["entries"][1:]), indent=2, sort_keys=True) + "\n")
    if name == "orphan-authority":
        return change_file(v3c, "SURFACE-AUTHORITY-LINKS.tsv", lambda t: t + "ORPHAN\tNO-SUCH-AUTHORITY\tL2\tORPHAN\t\t\t\t\t\t\t\t\t\t\t\n")
    if name == "restore-old-hash":
        return change_file(v3c, "SUMMARY.md", lambda t: t + "superseded source hash 8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6\n")
    if name == "false-d2-complete":
        def false_complete(t):
            lines = t.splitlines()
            hdr = lines[0].split("\t")
            si, ki = hdr.index("status"), hdr.index("key_evidence")
            out = [lines[0]]
            for ln in lines[1:]:
                cells = ln.split("\t")
                if cells and cells[0] == "D2-contract-definition":
                    cells[si] = "CONTRACT-COMPLETE"
                    cells[ki] = "no evidence recorded"
                out.append("\t".join(cells))
            return "\n".join(out) + "\n"
        return change_file(v3c, "D2-CONTRACT-DECISION.tsv", false_complete)
    if name == "empty-symbol-match":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entry_points=[dict(x, symbol="") if i == 0 else x for i, x in enumerate(json.loads(t)["entry_points"])]), indent=2, sort_keys=True) + "\n")
    if name == "wrong-owner":
        return change_file(v3c, "SOURCE-SURFACE.json", lambda t: json.dumps(dict(json.loads(t), entry_points=[dict(x, owner="WrongOwner") if i == 0 else x for i, x in enumerate(json.loads(t)["entry_points"])]), indent=2, sort_keys=True) + "\n")
    if name == "missing-op": return change_file(v3c, "OPERATION-MAPPING.tsv", lambda t: drop_row(t, lambda l: l.startswith("OfferCopy\t")))
    if name == "missing-opcode": return change_file(v3c, "LIVE-ONLY-OPCODE-POLICY.tsv", lambda t: drop_row(t, lambda l: l.startswith("Read\t")))
    if name == "missing-error": return change_file(v3c, "OUTCOME-ERROR-MAPPING.tsv", lambda t: drop_row(t, lambda l: l.startswith("VfsError::Revoked\t")))
    if name == "dup-rule": return change_file(v3c, "REAL-VFS-ADAPTER-CONTRACT.tsv", lambda t: t + t.splitlines()[1] + "\n")
    if name == "bad-d3-dep": return change_file(v3c, "OPERATION-MAPPING.tsv", lambda t: t.replace("D3-IF-001", "D3-IF-999", 1))
    if name == "bad-d4-dep": return change_file(v3c, "OPERATION-MAPPING.tsv", lambda t: t.replace("D4-IF-001", "D4-IF-999", 1))
    if name == "forbidden-tbd": return change_file(v3c, "OPERATION-MAPPING.tsv", lambda t: t.replace("AUTHORITY:", "tbd AUTHORITY:", 1))
    if name == "short-actor-row": return change_file(v3c, "ACTOR-RIGHTS-CONTRACT.tsv", lambda t: "\n".join([t.splitlines()[0], "\t".join(t.splitlines()[1].split("\t")[:-1])] + t.splitlines()[2:]) + "\n")
    if name == "long-rollback-row": return change_file(v3c, "ROLLBACK-COMMIT-POINTS.tsv", lambda t: t.replace("SetProcessCreds\t", "SetProcessCreds\t", 1).replace("\n", "\textra\n", 1))
    if name == "short-fault-row": return change_file(v3c, "VFS-FAULT-POINTS.tsv", lambda t: "\n".join([t.splitlines()[0]] + ["\t".join(x.split("\t")[:-1]) if x.startswith("FP-VFS-002\t") else x for x in t.splitlines()[1:]]) + "\n")
    if name == "blank-verification": return change_file(v3c, "ACTOR-RIGHTS-CONTRACT.tsv", lambda t: t.replace("test ACT-01 and ACT-02", "", 1))
    if name == "invalid-commit-class": return change_file(v3c, "ROLLBACK-COMMIT-POINTS.tsv", lambda t: t.replace("C1-SINGLE-MUTATION-ATOMIC", "C4-BOGUS-CLASS", 1))
    if name == "unknown-op-in-fault": return change_file(v3c, "VFS-FAULT-POINTS.tsv", lambda t: t.replace("RevokeContextEpoch\t", "RevokeContextEpoch; BogusOperation\t", 1))
    if name == "missing-terminal-class":
        def drop_terminal(t):
            lines = t.splitlines()
            ti = lines[0].split("\t").index("terminal_classification")
            out = [lines[0]]
            for ln in lines[1:]:
                cells = ln.split("\t")
                if cells and cells[0] == "FP-VFS-005":
                    cells[ti] = ""
                out.append("\t".join(cells))
            return "\n".join(out) + "\n"
        return change_file(v3c, "VFS-FAULT-POINTS.tsv", drop_terminal)
    if name == "bad-surface-commit": return change_file(v3c, "SOURCE-SURFACE.json", lambda t: t.replace("7d459be6b6fc12d21cf55dab697d3dff1cd805b2", "0000000000000000000000000000000000000000", 1))
    if name == "fp002-contradiction": return change_file(v3c, "VFS-FAULT-POINTS.tsv", lambda t: t.replace("INJECTED-FAULT-NO-MUTATION", "NotFound natural admission failure", 1))
    if name == "fake-bind-symbol":
        return change_file(v3c, "COMPOSED-OPERATION-SURFACE.tsv",
                           lambda t: _set_bind_step_symbol(t, 7, "VfsServer::bind_process_context"))
    if name == "direct-bind-notfound": return change_file(v3c, "COMPOSED-OPERATION-SURFACE.tsv", lambda t: t.replace("AlreadyExists; InternalError", "NotFound; InternalError", 1))
    if name == "missing-private-mode": return change_file(v3c, "SECURITY-CONTEXT-LIFECYCLE.tsv", lambda t: t.replace("\tfalse\t", "\ttrue\t", 1))
    if name == "shared-perpid-creds": return change_file(v3c, "OPERATION-MAPPING.tsv", lambda t: t.replace("no isolated process_creds", "isolated process_creds[pid]", 1))
    if name == "server-only-insert": return change_file(v3c, "INSERT-HANDLE-FUTURE-SURFACE.tsv", lambda t: t.replace("ValidationVfsFixtureHarness", "VfsServer", 1))
    if name == "object-ignored-conflict": return change_file(v3c, "D4-REQUIRED-ID-INTERFACE.tsv", lambda t: t.replace("object field is not ignored", "object field is ignored", 1))
    if name == "request-id-setter-production": return change_file(v3c, "IGNORED-FIELDS.tsv", lambda t: t.replace("#[cfg(test)]", "#[cfg(any)]"))
    if name == "move-cancel-cleanup-persist": return change_file(v3c, "DELIVERY-RECEIPT-LIFECYCLE.tsv", lambda t: t.replace("absent: source-owned Cancelled receipt is deleted", "present: source-owned Cancelled receipt persists", 1))
    if name == "claim-omits-copy-delete": return change_file(v3c, "DELIVERY-RECEIPT-LIFECYCLE.tsv", lambda t: t.replace("deletes every Copy Claimed receipt", "does not delete every Copy Claimed receipt", 1))
    if name == "move-ack-omits-dual-delete": return change_file(v3c, "DELIVERY-RECEIPT-LIFECYCLE.tsv", lambda t: t.replace("deletes the receipt when the other ACK is already true", "does not delete the receipt when the other ACK is already true", 1))
    if name == "cancel-permission-denied": return change_file(v3c, "CANCEL-ERROR-BRANCHES.tsv", lambda t: t.replace("NotFound", "PermissionDenied", 1))
    if name == "empty-source-match":
        return change_file(v3c, "COMPOSED-OPERATION-SURFACE.tsv",
                           lambda t: _set_bind_step_symbol(t, 7, "MissingSymbol::bind_process_context"))

    if name == "signature-ellipsis": return change_file(v3c, "INSERT-HANDLE-FUTURE-SURFACE.tsv", lambda t: t.replace("VfsResult<ValidationFixtureInstall>", "VfsResult<...>", 1))
    if name == "replace-fault-with-operation": return change_file(v3c, "VFS-FAULT-POINTS.tsv", lambda t: (v3c / "OPERATION-MAPPING.tsv").read_text(encoding="utf-8"))
    if name == "replace-outcome-with-operation": return change_file(v3c, "OUTCOME-ERROR-MAPPING.tsv", lambda t: (v3c / "OPERATION-MAPPING.tsv").read_text(encoding="utf-8"))
    if name == "identical-d3-d4": return change_file(v3c, "D4-REQUIRED-ID-INTERFACE.tsv", lambda t: (v3c / "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv").read_text(encoding="utf-8"))
    if name == "remove-fault-row": return change_file(v3c, "VFS-FAULT-POINTS.tsv", lambda t: drop_row(t, lambda l: l.startswith("FP-VFS-005\t")))
    if name == "remove-error-row": return change_file(v3c, "OUTCOME-ERROR-MAPPING.tsv", lambda t: drop_row(t, lambda l: l.startswith("VfsError::NotFound\t")))
    if name == "remove-live-opcode": return change_file(v3c, "LIVE-ONLY-OPCODE-POLICY.tsv", lambda t: drop_row(t, lambda l: l.startswith("Read\t")))
    if name == "restore-verifier-bypass":
        return change_file(v3c, "tools/verify-d2-contract.py", lambda t: t.replace("        rb1_r1_checks(v3c, args, results)\n", "        pass  # r1 checks bypassed\n", 1))
    if name == "hardcode-mutation-name":
        return change_file(v3c, "tools/verify-d2-contract.py", lambda t: t + "\n# hardcode-mutation-name unconditional rejection\n")
    raise ValueError(name)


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
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    controls = [x for x in CONTROLS if not args.only or x[0] == args.only]
    lines = ["suite=V3C-RB1.R1-authentic-negative-controls", f"controls={len(controls)}"]
    failures = []
    for control, expected in controls:
        with tempfile.TemporaryDirectory(prefix="rb1-r1-negative-") as td:
            sandbox = Path(td) / "validation-sandbox"
            sandbox.mkdir()
            temp_v3c = sandbox / "V3C"
            shutil.copytree(Path(args.v3c_dir), temp_v3c)
            temp_rb1 = sandbox / "V3C-RB1"
            temp_rb1.mkdir()
            source_rb1 = Path(args.v3c_dir).parent / "V3C-RB1"
            for anchor in ("LINE-DRIFT-RECONCILIATION.tsv", "WRONG-CHECKPOINT-REWRITE.tsv"):
                shutil.copy2(source_rb1 / anchor, temp_rb1 / anchor)
            changed, hashes = mutate(control, temp_v3c)
            verifier = temp_v3c / "tools" / "verify-d2-contract.py"
            cmd = [sys.executable, str(verifier), "--v3c-dir", str(temp_v3c), "--target-repo", args.target_repo, "--target-commit", args.target_commit, "--source-repo", args.source_repo, "--source-commit", args.source_commit, "--vfs-freeze-repo", args.vfs_freeze_repo, "--vfs-freeze-commit", args.vfs_freeze_commit]
            p = subprocess.run(cmd, capture_output=True, text=True)
            output = (p.stdout + p.stderr).strip().replace("\n", " ")
            gates = re.findall(r"FAIL\s+([A-Z0-9-]+)", p.stdout + p.stderr)
            if not gates and p.stderr:
                gates = ["EXCEPTION:" + p.stderr.strip().replace("\n", " ")[:800]]
            ok = p.returncode != 0 and expected in gates
            lines.append(f"{control}\tchanged={changed}\thash={hashes}\texit={p.returncode}\texpected={expected}\tobserved={','.join(gates) if gates else 'none'}\t{'PASS' if ok else 'FAIL'}")
            print(lines[-1], flush=True)
            if not ok:
                failures.append(control)
    lines.append(f"failures={','.join(failures) if failures else 'none'}")
    text = "\n".join(lines) + "\n"
    Path(args.output).write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
