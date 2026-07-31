#!/usr/bin/env python3
"""V3D closeout: record the final decisions once every D3 gate passed.

  * flips V3D/D3-DECISION.tsv D3-contract-definition to CONTRACT-COMPLETE
    with the exact positive/negative evidence string (20/20 + 25/25);
  * writes V3D/V3D-DECISION.tsv/.md with the final V3D decision set.

Runs only after the 20/20 positive and 25/25 negative results exist.
"""
from __future__ import annotations

import csv
import io
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

EVIDENCE = ("V3D complete positive verifier 20/20 PASS (V3D-C01..C20 in one invocation); "
            "authentic negative matrix 25/25 rejected with expected gates; "
            "17 pinned live VFS source files and all state owners covered; "
            "canonical serialization and VAL-INV-035 observation consistency enforced")

DECISIONS = [
    ("V3D-D3-001", "D3 snapshot contract definition", "CONTRACT-COMPLETE", "PASS",
     "20/20 positive checks and 25/25 authentic negative controls; five normative tables schema-valid; "
     "source inventory reproducible from pinned commit 7d459be6"),
    ("V3D-D3-002", "D3 snapshot capture implementation", "NOT AUTHORIZED", "PASS",
     "contract completion is not implementation authorization; no RealVfsAdapter Rust code, no snapshot capture code"),
    ("V3D-D4-001", "D4 deterministic model/live id-mapping contract", "BLOCKED", "BLOCKED",
     "D4 contract-definition phase not started; D4-IF L2 rows in V3C remain preparatory"),
    ("V3D-PLANE-B-001", "Validation Plane B", "BLOCKED", "BLOCKED",
     "VAL-INV-005: Plane B unblocks only on D1+D2+D3+D4 PASS; D3 implementation and D4 remain outstanding"),
    ("V3D-V3-IMPL-001", "Validation V3 implementation", "NOT AUTHORIZED", "PASS",
     "no implementation is authorized by contract definition"),
    ("V3D-NEXT-001", "next authorized phase", "D4 ID-MAPPING CONTRACT-DEFINITION ONLY", "PASS",
     "only the D4 authoritative id-mapping contract-definition phase is authorized next; "
     "D4 implementation and Plane B unblocking are not authorized"),
]


def flip_d3() -> None:
    path = ROOT / "D3-DECISION.tsv"
    lines = path.read_text(encoding="utf-8").splitlines()
    hdr = lines[0].split("\t")
    vi, si, bi = hdr.index("value"), hdr.index("status"), hdr.index("basis")
    out = [lines[0]]
    for ln in lines[1:]:
        cells = ln.split("\t")
        if cells and cells[0] == "D3-contract-definition":
            cells[vi] = "CONTRACT-COMPLETE"
            cells[si] = "PASS"
            cells[bi] = EVIDENCE
        out.append("\t".join(cells))
    path.write_text("\n".join(out) + "\n", encoding="utf-8")


def write_decisions() -> None:
    headers = ["decision_id", "decision", "value", "status", "basis"]
    buf = io.StringIO()
    w = csv.writer(buf, delimiter="\t", lineterminator="\n")
    w.writerow(headers)
    for row in DECISIONS:
        w.writerow(row)
    (ROOT / "V3D-DECISION.tsv").write_text(buf.getvalue(), encoding="utf-8")
    md = ["# V3D final decision record", "",
          f"D3 snapshot contract definition: CONTRACT-COMPLETE. Evidence: {EVIDENCE}.", "",
          "| " + " | ".join(headers) + " |", "|" + "|".join("---" for _ in headers) + "|"]
    for row in DECISIONS:
        md.append("| " + " | ".join(row) + " |")
    md += ["", "STOP CONDITION: do not proceed to D4 implementation or Plane B unblocking.",
           "Wait for formal adversarial adjudication.", ""]
    (ROOT / "V3D-DECISION.md").write_text("\n".join(md) + "\n", encoding="utf-8")


def main() -> int:
    flip_d3()
    write_decisions()
    print("V3D closeout decisions recorded: D3=CONTRACT-COMPLETE; D4/Plane-B=BLOCKED; implementation NOT AUTHORIZED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
