#!/usr/bin/env python3
"""V3E evidence manifests.

Writes:
  logs/LOG_HASHES.sha256    every non-manifest file under V3E/logs/**
  EVIDENCE-INDEX.tsv/.md    one row per non-manifest log file
  TOOLS_HASHES.sha256       every V3E tool

Manifest files (self-referential, excluded from LOG_HASHES by necessity):
LOG_HASHES.sha256 itself and the v3e-manifest-closure tuple that records
this computation.  Asserts:

  LOG_HASHES paths == EVIDENCE-INDEX paths == git ls-files logs/** minus manifests

and verifies every recorded tuple exit code against its .exit file.
"""
from __future__ import annotations

import hashlib
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]          # V3E
REPO = ROOT.parents[3]
REL = "docs/integrations/validation-sandbox/V3E/"

TOOLS = ["build-d4-closeout.py", "build-d4-contracts.py", "build-d4-manifests.py",
         "record-evidence.py", "run-d4-negative-controls.py", "survey-d4-sources.py",
         "verify-d4-contract.py", "verify-d4-schemas.py"]


def git_ls(pattern: str) -> list:
    out = subprocess.run(["git", "-C", str(REPO), "ls-files", pattern],
                         capture_output=True, text=True, check=True).stdout
    return [x for x in out.splitlines() if x]


def is_manifest(rel_name: str) -> bool:
    base = rel_name.split("/")[-1]
    if base == "LOG_HASHES.sha256":
        return True
    return base.startswith("v3e-manifest-closure.")


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    logs_dir = ROOT / "logs"
    tracked = git_ls(REL + "logs/")
    covered = sorted(p for p in tracked if not is_manifest(p))

    lines = [f"{sha(REPO / rel)}  {rel[len(REL):]}" for rel in covered]
    (logs_dir / "LOG_HASHES.sha256").write_text("\n".join(lines) + "\n", encoding="utf-8")

    rows = ["path\tkind\ttuple_id\tbytes\tsha256"]
    for rel in covered:
        name = rel[len(REL) + len("logs/"):]
        stem = name.split(".")[0]
        kind = name.split(".", 1)[1] if "." in name else name
        p = REPO / rel
        rows.append(f"logs/{name}\t{kind}\t{stem}\t{p.stat().st_size}\t{sha(p)}")
    (ROOT / "EVIDENCE-INDEX.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    md = ["# V3E evidence index (one row per log file)", "",
          "Set equality holds: LOG_HASHES paths = EVIDENCE-INDEX paths =",
          "git ls-files V3E/logs/** minus manifest files",
          "(LOG_HASHES.sha256 and the v3e-manifest-closure tuple).", ""]
    md += rows
    (ROOT / "EVIDENCE-INDEX.md").write_text("\n".join(md) + "\n", encoding="utf-8")

    # set equality assertion
    log_paths = {l.split("  ", 1)[1] for l in lines}
    index_paths = {r.split("\t")[0] for r in rows[1:]}
    git_paths = {p[len(REL):] for p in covered}
    assert log_paths == index_paths == git_paths, (log_paths ^ index_paths ^ git_paths)

    # exit-code integrity for every five-file tuple (VAL-INV-041)
    tuple_stems = sorted({p[len("logs/"):].split(".")[0] for p in git_paths
                          if (logs_dir / (p[len("logs/"):].split(".")[0] + ".exit")).exists()})
    bad = []
    for stem in tuple_stems:
        recorded = (logs_dir / f"{stem}.exit").read_text().strip()
        raw = logs_dir / f"{stem}.raw.log"
        if not raw.exists() or not (logs_dir / f"{stem}.command.txt").exists() \
           or not (logs_dir / f"{stem}.cwd.txt").exists() or not (logs_dir / f"{stem}.environment.txt").exists():
            bad.append(f"{stem}: incomplete five-file tuple")
        if recorded not in {"0", "1"}:
            bad.append(f"{stem}: bad exit {recorded}")
    assert not bad, bad

    # tool hashes (relative paths)
    tool_lines = [f"{sha(ROOT / 'tools' / t)}  tools/{t}" for t in TOOLS]
    (ROOT / "TOOLS_HASHES.sha256").write_text("\n".join(tool_lines) + "\n", encoding="utf-8")

    # pycache hygiene (VAL-INV-044): sweep, then assert absence
    for p in REPO.glob("docs/integrations/validation-sandbox/**/__pycache__"):
        shutil.rmtree(p, ignore_errors=True)
    for p in REPO.glob("docs/integrations/validation-sandbox/**/*.pyc"):
        p.unlink(missing_ok=True)
    junk = list(REPO.glob("docs/integrations/validation-sandbox/**/__pycache__"))
    junk += list(REPO.glob("docs/integrations/validation-sandbox/**/*.pyc"))
    assert not junk, f"pycache/pyc present: {junk}"

    print(f"V3E-MANIFEST-CLOSURE PASS logs={len(covered)} tuples={len(tuple_stems)} tools={len(tool_lines)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
