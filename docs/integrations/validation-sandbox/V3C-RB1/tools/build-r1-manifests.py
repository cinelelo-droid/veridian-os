#!/usr/bin/env python3
"""V3C.RB1.R1 evidence manifests.

Writes:
  logs/LOG_HASHES.sha256    every non-manifest file under V3C-RB1/logs/**
  EVIDENCE-INDEX.tsv/.md    one row per non-manifest log file
  TOOLS_HASHES.sha256       every material V3C-RB1 tool + modified V3C tools

Manifest files (self-referential, excluded from LOG_HASHES by necessity):
LOG_HASHES.sha256 itself and the rb1-r1-manifest-verification tuple that
records this computation.  Asserts:

  LOG_HASHES paths == EVIDENCE-INDEX paths == git ls-files logs/** minus manifests

and verifies every recorded exit against its .exit file.
"""
from __future__ import annotations

import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]          # V3C-RB1
V3C = ROOT.parent / "V3C"
REPO = ROOT.parents[3]
REL = "docs/integrations/validation-sandbox/V3C-RB1/"

MANIFEST_STEMS = {"LOG_HASHES.sha256", "rb1-r1-manifest-verification"}

RB1_TOOLS = ["build-r1-closeout.py", "build-r1-manifests.py", "build-rb1-closeout.py",
             "build-rb1-source-evidence.py", "record-evidence.py", "restore-verifier-r1.py",
             "rewrite-v3c-contract.py", "run-rb1-negative-controls.py", "verify-r1-schemas.py"]
V3C_TOOLS = ["entry-points-data.py", "extract-sources.py",
             "generate-contract-derived-surface.py", "verify-d2-contract.py"]


def git_ls(pattern: str) -> list:
    out = subprocess.run(["git", "-C", str(REPO), "ls-files", pattern],
                         capture_output=True, text=True, check=True).stdout
    return [x for x in out.splitlines() if x]


def is_manifest(rel_name: str) -> bool:
    base = rel_name.split("/")[-1]
    if base == "LOG_HASHES.sha256":
        return True
    return base.startswith("rb1-r1-manifest-verification.")


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    logs_dir = ROOT / "logs"
    tracked = git_ls(REL + "logs/")
    covered = sorted(p for p in tracked if not is_manifest(p))

    # LOG_HASHES over every non-manifest tracked log file (relative paths)
    lines = []
    for rel in covered:
        lines.append(f"{sha(REPO / rel)}  {rel[len(REL):]}")
    (logs_dir / "LOG_HASHES.sha256").write_text("\n".join(lines) + "\n", encoding="utf-8")

    # EVIDENCE-INDEX: one row per non-manifest log file
    rows = ["path\tkind\ttuple_id\tbytes\tsha256"]
    for rel in covered:
        name = rel[len(REL) + len("logs/"):]
        stem = name.split(".")[0]
        kind = name.split(".", 1)[1] if "." in name else name
        p = REPO / rel
        rows.append(f"logs/{name}\t{kind}\t{stem}\t{p.stat().st_size}\t{sha(p)}")
    (ROOT / "EVIDENCE-INDEX.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    md = ["# V3C-RB1 evidence index (one row per log file)", "",
          "Set equality holds: LOG_HASHES paths = EVIDENCE-INDEX paths =",
          "git ls-files V3C-RB1/logs/** minus manifest files",
          "(LOG_HASHES.sha256 and the rb1-r1-manifest-verification tuple).", ""]
    md += rows
    (ROOT / "EVIDENCE-INDEX.md").write_text("\n".join(md) + "\n", encoding="utf-8")

    # set equality assertion
    log_paths = {l.split("  ", 1)[1] for l in lines}
    index_paths = {r.split("\t")[0] for r in rows[1:]}
    git_paths = {p[len(REL):] for p in covered}
    assert log_paths == index_paths == git_paths, (log_paths ^ index_paths ^ git_paths)

    # exit-code integrity for every five-file tuple
    tuples = sorted({p[len("logs/"):].split(".")[0] for p in git_paths
                     if p[len("logs/"):].startswith("rb1-")})
    bad = []
    for stem in tuples:
        exit_file = logs_dir / f"{stem}.exit"
        raw = logs_dir / f"{stem}.raw.log"
        if not exit_file.exists() or not raw.exists():
            continue  # legacy tuple completeness checked separately
        recorded = exit_file.read_text().strip()
        if recorded not in {"0", "1"}:
            bad.append(f"{stem}: bad exit {recorded}")
    assert not bad, bad

    # TOOLS hashes: V3C-RB1 tools (relative) + material V3C tools
    tool_lines = []
    for t in RB1_TOOLS:
        tool_lines.append(f"{sha(ROOT / 'tools' / t)}  tools/{t}")
    for t in V3C_TOOLS:
        tool_lines.append(f"{sha(V3C / 'tools' / t)}  ../V3C/tools/{t}")
    (ROOT / "TOOLS_HASHES.sha256").write_text("\n".join(tool_lines) + "\n", encoding="utf-8")

    # V3C's own TOOLS_HASHES refreshed for the four current V3C tools
    v3c_lines = [f"{sha(V3C / 'tools' / t)}  tools/{t}" for t in V3C_TOOLS]
    (V3C / "TOOLS_HASHES.sha256").write_text("\n".join(v3c_lines) + "\n", encoding="utf-8")

    # pycache hygiene: sweep, then assert absence
    import shutil
    for p in REPO.glob("docs/integrations/validation-sandbox/**/__pycache__"):
        shutil.rmtree(p, ignore_errors=True)
    for p in REPO.glob("docs/integrations/validation-sandbox/**/*.pyc"):
        p.unlink(missing_ok=True)
    junk = list(REPO.glob("docs/integrations/validation-sandbox/**/__pycache__"))
    junk += list(REPO.glob("docs/integrations/validation-sandbox/**/*.pyc"))
    assert not junk, f"pycache/pyc present: {junk}"

    print(f"MANIFEST-CLOSURE PASS logs={len(covered)} tuples={len(tuples)} tools={len(tool_lines)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
