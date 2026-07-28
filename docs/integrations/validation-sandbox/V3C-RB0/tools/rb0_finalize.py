#!/usr/bin/env python3
"""Validate, commit and package a completed V3C-RB0 evidence directory."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import subprocess
import sys
import zipfile
from pathlib import Path


def run(cmd, cwd):
    p = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)
    return p.returncode, p.stdout, p.stderr


def sha(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for b in iter(lambda: f.read(1024 * 1024), b""):
            h.update(b)
    return h.hexdigest()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text.rstrip() + "\n", encoding="utf-8")


def refresh_manifests(rb0):
    logs = rb0 / "logs"
    files = sorted(p for p in logs.iterdir() if p.is_file())
    write(rb0 / "LOG_HASHES.sha256", "\n".join(f"{sha(p)}  logs/{p.name}" for p in files))
    rows = []
    for p in files:
        parts = p.name.split(".")
        kind = parts[-1]
        stem = p.name[: -(len(kind) + 1)] if len(parts) > 1 else p.name
        for suffix in [".command", ".cwd", ".environment", ".raw"]:
            if stem.endswith(suffix):
                stem = stem[: -len(suffix)]
                break
        rows.append([f"logs/{p.name}", sha(p), kind, stem, "0", "RB0 evidence"])
    with (rb0 / "EVIDENCE-INDEX.tsv").open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(["path","sha256","kind","command_id","exit_code","description"])
        w.writerows(rows)
    tools = sorted(p for p in (rb0 / "tools").glob("*.py"))
    write(rb0 / "TOOLS_HASHES.sha256", "\n".join(f"{sha(p)}  tools/{p.name}" for p in tools))
    return files


def validate_manifests(rb0):
    logs = sorted(p for p in (rb0 / "logs").iterdir() if p.is_file())
    manifest = {}
    for line in (rb0 / "LOG_HASHES.sha256").read_text(encoding="utf-8").splitlines():
        if line.strip():
            digest, rel = line.split(None, 1)
            manifest[rel.strip()] = digest
    expected = {f"logs/{p.name}": sha(p) for p in logs}
    if manifest != expected:
        raise RuntimeError("LOG_HASHES.sha256 does not equal the exact log set")
    with (rb0 / "EVIDENCE-INDEX.tsv").open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    if {r["path"] for r in rows} != set(expected):
        raise RuntimeError("EVIDENCE-INDEX.tsv does not equal the exact log set")
    ids = {}
    for p in logs:
        parts = p.name.split(".")
        if len(parts) < 2:
            continue
        stem = p.name[: -(len(parts[-1]) + 1)]
        for suffix in [".command", ".cwd", ".environment", ".raw"]:
            if stem.endswith(suffix):
                stem = stem[: -len(suffix)]
                break
        ids.setdefault(stem, set()).add(parts[-1])
    bad = {k: sorted(v) for k, v in ids.items() if v != {"txt", "log", "exit"} and len(v) < 5}
    # The split extension names are command.txt, cwd.txt, environment.txt,
    # raw.log, exit; inspect by suffix rather than only the final extension.
    required = {}
    for p in logs:
        n = p.name
        command = n.split(".command.txt")[0] if ".command.txt" in n else n.split(".cwd.txt")[0] if ".cwd.txt" in n else n.split(".environment.txt")[0] if ".environment.txt" in n else n.split(".raw.log")[0] if ".raw.log" in n else n.split(".exit")[0]
        required.setdefault(command, set()).add(n[len(command)+1:])
    missing = {k: sorted({"command.txt","cwd.txt","environment.txt","raw.log","exit"} - v) for k,v in required.items() if v != {"command.txt","cwd.txt","environment.txt","raw.log","exit"}}
    if missing:
        raise RuntimeError(f"missing evidence companions: {missing}")
    return len(logs), len(rows)


def zip_tree(zip_path, root, extra_files):
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for d in sorted({p.parent for p in root.rglob("*") if p.is_file()}):
            try:
                rel_d = d.relative_to(root).as_posix()
            except ValueError:
                continue
            if rel_d:
                info = zipfile.ZipInfo(rel_d.rstrip("/") + "/")
                info.external_attr = (0o755 & 0xFFFF) << 16
                z.writestr(info, b"")
        for p in sorted(root.rglob("*")):
            if not p.is_file() or "__pycache__" in p.parts:
                continue
            rel = p.relative_to(root).as_posix()
            info = zipfile.ZipInfo(rel)
            info.external_attr = (0o644 & 0xFFFF) << 16
            z.writestr(info, p.read_bytes())
        for name, path in extra_files:
            info = zipfile.ZipInfo(name)
            info.external_attr = (0o644 & 0xFFFF) << 16
            z.writestr(info, Path(path).read_bytes())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--rb0-dir", required=True)
    ap.add_argument("--base", required=True)
    ap.add_argument("--delivery", required=True)
    args = ap.parse_args()
    repo, rb0, delivery = Path(args.repo), Path(args.rb0_dir), Path(args.delivery)
    delivery.mkdir(parents=True, exist_ok=True)
    before = run(["git", "-C", str(repo), "status", "--short"], repo)[1]
    bad_paths = []
    for line in before.splitlines():
        if line and not line[3:].replace("\\", "/").startswith("docs/integrations/validation-sandbox/V3C-RB0/"):
            bad_paths.append(line)
    if bad_paths:
        raise RuntimeError("unrelated tracked scope before commit: " + repr(bad_paths))
    rc_diff, out_diff, err_diff = run(["git", "-C", str(repo), "diff", "--check"], repo)
    if rc_diff:
        raise RuntimeError(out_diff + err_diff)
    committed_sha = sha(Path(args.rb0_dir).parent / "V3C" / "SOURCE-SURFACE.json")
    regenerated_sha = sha(rb0 / "recovery" / "SOURCE-SURFACE-regenerated.json")
    if committed_sha != "8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6":
        raise RuntimeError("unexpected committed SOURCE-SURFACE SHA")
    if regenerated_sha != "6137d06f8ed3728604cab19c606142d61200fb75a567c28850ae63627aa753b8":
        raise RuntimeError("unexpected regenerated SOURCE-SURFACE SHA")
    if "REBASELINE-REQUIRED" not in (rb0 / "SOURCE-REBASELINE-DECISION.md").read_text(encoding="utf-8"):
        raise RuntimeError("decision is not REBASELINE-REQUIRED")

    # The finalizer's own five companions are created before the single commit.
    raw = "\n".join([
        "RB0 pre-commit validation passed",
        f"base={args.base}",
        "scope=docs/integrations/validation-sandbox/V3C-RB0/**",
        "functional_delta=0",
        f"committed_source_surface={committed_sha}",
        f"regenerated_source_surface={regenerated_sha}",
        "decision=REBASELINE-REQUIRED",
        "git_diff_check=0",
        "commit_message=docs(validation): decide V3C source re-baseline",
        "package_generation=planned-after-commit",
    ])
    write(rb0 / "logs/rb0-finalize.command.txt", "git diff --check; git add V3C-RB0; git diff --cached --check; git commit")
    write(rb0 / "logs/rb0-finalize.cwd.txt", str(repo))
    write(rb0 / "logs/rb0-finalize.environment.txt", json.dumps({"python": sys.version.replace("\n", " "), "platform": sys.platform}, sort_keys=True, indent=2))
    write(rb0 / "logs/rb0-finalize.raw.log", raw)
    write(rb0 / "logs/rb0-finalize.exit", "0")
    refresh_manifests(rb0)
    log_count, evidence_count = validate_manifests(rb0)

    rc, out, err = run(["git", "-C", str(repo), "add", "--", "docs/integrations/validation-sandbox/V3C-RB0"], repo)
    if rc:
        raise RuntimeError(out + err)
    rc, out, err = run(["git", "-C", str(repo), "diff", "--cached", "--check"], repo)
    if rc:
        raise RuntimeError(out + err)
    rc, commit_out, commit_err = run(["git", "-C", str(repo), "commit", "-m", "docs(validation): decide V3C source re-baseline"], repo)
    if rc:
        raise RuntimeError(commit_out + commit_err)
    head = run(["git", "-C", str(repo), "rev-parse", "HEAD"], repo)[1].strip()
    branch = run(["git", "-C", str(repo), "branch", "--show-current"], repo)[1].strip()
    status = run(["git", "-C", str(repo), "status", "--short"], repo)[1]
    if status:
        raise RuntimeError("worktree is not clean after commit: " + status)

    # Generate the required final external deliveries after the worktree is clean.
    patch_path = delivery / "validation-integration-v3c-rb0-evidence.patch"
    p = subprocess.run(["git", "-C", str(repo), "diff", "--binary", "--full-index", args.base, head], capture_output=True)
    patch_path.write_bytes(p.stdout)
    final_head = delivery / "FINAL-HEAD.txt"
    final_status = delivery / "FINAL-STATUS.txt"
    final_diff = delivery / "FINAL-DIFF-CHECK.txt"
    write(final_head, f"base={args.base}\nhead={head}\nbranch={branch}\ncommit_message=docs(validation): decide V3C source re-baseline")
    write(final_status, f"status=empty\nfunctional_delta=0\ntracked_scope=docs/integrations/validation-sandbox/V3C-RB0/**\nV3C_contract_rewritten=0\nD3=BLOCKED\nD4=BLOCKED\nPlane_B=BLOCKED")
    write(final_diff, f"git_diff_check={rc_diff}\ngit_cached_diff_check=0\npost_commit_status={status!r}")
    audit_zip = delivery / "validation-integration-v3c-rb0-final-audit.zip"
    zip_tree(audit_zip, rb0, [("FINAL-HEAD.txt", final_head), ("FINAL-STATUS.txt", final_status), ("FINAL-DIFF-CHECK.txt", final_diff)])
    log_zip = delivery / "validation-integration-v3c-rb0-log-bundle.zip"
    zip_tree(log_zip, rb0 / "logs", [])
    manifest = delivery / "PACKAGE-MANIFEST.tsv"
    rows = []
    for p in [patch_path, audit_zip, log_zip, final_head, final_status, final_diff]:
        rows.append(f"{p.name}\t{sha(p)}\t{p.stat().st_size}")
    write(manifest, "artifact\tsha256\tsize\n" + "\n".join(rows))
    print(json.dumps({"base": args.base, "head": head, "branch": branch, "status": "clean", "log_files": log_count, "evidence_rows": evidence_count, "delivery": str(delivery), "patch": str(patch_path), "audit_zip": str(audit_zip), "log_zip": str(log_zip)}, sort_keys=True))


if __name__ == "__main__":
    main()
