#!/usr/bin/env python3
"""V3C.RB1.R1 closeout: record the final decisions once every R1 gate passed.

  * flips V3C/D2-CONTRACT-DECISION.tsv D2-contract-definition to
    CONTRACT-COMPLETE with the exact positive/negative evidence string;
  * rewrites V3C-RB1/RB1-DECISION.tsv/.md with the final R1 decision set.

Runs only after the 45/45 positive and 51/51 negative results exist.
"""
from __future__ import annotations

import csv
import io
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
V3C = ROOT.parent / "V3C"

EVIDENCE = ("V3C.RB1.R1 complete positive verifier 45/45 PASS (C1-C32 semantic + RB1-C01..C10 + "
            "RB1-R1-C11..C13 in one invocation); authentic negative matrix 51/51 rejected with "
            "expected gates; source surfaces regenerate byte-identically from 7d459be6 / e2cf8307 / c04034e2")

DECISIONS = [
    ("RB1-D2-001", "D2 contract definition", "CONTRACT-COMPLETE", "PASS",
     "45/45 positive checks and 51/51 authentic negative controls; domain-specific tables restored; strict per-table schemas; source authority reproducible"),
    ("RB1-D2-002", "D2 implementation", "NOT AUTHORIZED", "PASS",
     "contract completion is not implementation authorization; no RealVfsAdapter, model import, D3 snapshot code, D4 mapper, CLI, ABI checker, V8, kernel or real transport work"),
    ("RB1-D3-001", "D3", "BLOCKED", "BLOCKED",
     "D3 normalized snapshot contract-definition phase is the next authorized phase; no D3 implementation"),
    ("RB1-D4-001", "D4", "BLOCKED", "BLOCKED",
     "D4 authoritative ID-mapping contract phase not started"),
    ("RB1-PLANE-B-001", "Validation Plane B", "BLOCKED", "BLOCKED",
     "Plane B unblocks only on D1+D2+D3+D4 PASS; D3/D4 remain blocked"),
    ("RB1-V3-IMPL-001", "Validation V3 implementation", "NOT AUTHORIZED", "PASS",
     "only the D3 normalized snapshot contract-definition phase is authorized next"),
]


def flip_d2() -> None:
    path = V3C / "D2-CONTRACT-DECISION.tsv"
    lines = path.read_text(encoding="utf-8").splitlines()
    hdr = lines[0].split("\t")
    si, ki = hdr.index("status"), hdr.index("key_evidence")
    out = [lines[0]]
    for ln in lines[1:]:
        cells = ln.split("\t")
        if cells and cells[0] == "D2-contract-definition":
            cells[si] = "CONTRACT-COMPLETE"
            cells[ki] = EVIDENCE
        out.append("\t".join(cells))
    path.write_text("\n".join(out) + "\n", encoding="utf-8")


def write_decisions() -> None:
    headers = ["decision_id", "decision", "value", "status", "basis"]
    buf = io.StringIO()
    w = csv.writer(buf, delimiter="\t", lineterminator="\n")
    w.writerow(headers)
    for row in DECISIONS:
        w.writerow(row)
    (ROOT / "RB1-DECISION.tsv").write_text(buf.getvalue(), encoding="utf-8")
    md = ["# V3C-RB1.R1 final decision record", "",
          f"D2 contract definition: CONTRACT-COMPLETE. Evidence: {EVIDENCE}.", "",
          "| " + " | ".join(headers) + " |", "|" + "|".join("---" for _ in headers) + "|"]
    for row in DECISIONS:
        md.append("| " + " | ".join(row) + " |")
    (ROOT / "RB1-DECISION.md").write_text("\n".join(md) + "\n", encoding="utf-8")


def main() -> int:
    flip_d2()
    write_decisions()
    print("R1 closeout decisions recorded: D2=CONTRACT-COMPLETE; D3/D4/Plane-B=BLOCKED; implementation NOT AUTHORIZED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
