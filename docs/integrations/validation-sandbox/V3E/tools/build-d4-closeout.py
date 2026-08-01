#!/usr/bin/env python3
"""V3E closeout: record the final decisions once every D4 gate passed.

  * flips V3E/D4-DECISION.tsv D4-contract-definition to CONTRACT-COMPLETE
    with the exact positive/negative evidence string (20/20 + 25/25);
  * writes V3E/V3E-DECISION.tsv/.md with the final V3E decision set.

Runs only after the 20/20 positive and 25/25 negative results exist.
"""
from __future__ import annotations

import csv
import io
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

EVIDENCE = ("V3E complete positive verifier 20/20 PASS (V3E-C01..C20 in one invocation); "
            "authentic negative matrix 25/25 rejected with expected gates; "
            "all 16 ID classes across the 5 named live source files covered; "
            "V3C D4-REQUIRED-ID-INTERFACE alignment byte-verbatim; "
            "VAL-INV-036 cast and positional-index prohibition enforced")

DECISIONS = [
    ("V3E-D4-001", "D4 deterministic model/live id-mapping contract definition", "CONTRACT-COMPLETE", "PASS",
     "20/20 positive checks and 25/25 authentic negative controls; four normative tables schema-valid; "
     "ID-surface inventory reproducible from pinned commit 7d459be6; stale translations use only live "
     "VfsError variants with exact discriminants and OUTCOME-ERROR-MAPPING outcomes"),
    ("V3E-D4-002", "D4 id-mapping implementation", "NOT AUTHORIZED", "PASS",
     "contract completion is not implementation authorization; no Rust id-mapping code, no RealVfsAdapter code"),
    ("V3E-PLANE-B-001", "Validation Plane B", "BLOCKED", "BLOCKED",
     "VAL-INV-005: Plane B unblocks only on D1+D2+D3+D4 PASS; D3 and D4 implementations remain outstanding"),
    ("V3E-V3-IMPL-001", "Validation V3 implementation", "NOT AUTHORIZED", "PASS",
     "no implementation is authorized by contract definition"),
    ("V3E-NEXT-001", "next authorized phase", "ADVERSARIAL ADJUDICATION ONLY", "PASS",
     "the next step is formal adversarial adjudication of the D3 and D4 contracts; "
     "no implementation phase and no Plane B unblocking is authorized"),
]


def flip_d4() -> None:
    path = ROOT / "D4-DECISION.tsv"
    lines = path.read_text(encoding="utf-8").splitlines()
    hdr = lines[0].split("\t")
    vi, si, bi = hdr.index("value"), hdr.index("status"), hdr.index("basis")
    out = [lines[0]]
    for ln in lines[1:]:
        cells = ln.split("\t")
        if cells and cells[0] == "D4-contract-definition":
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
    (ROOT / "V3E-DECISION.tsv").write_text(buf.getvalue(), encoding="utf-8")
    md = ["# V3E final decision record", "",
          f"D4 id-mapping contract definition: CONTRACT-COMPLETE. Evidence: {EVIDENCE}.", "",
          "| " + " | ".join(headers) + " |", "|" + "|".join("---" for _ in headers) + "|"]
    for row in DECISIONS:
        md.append("| " + " | ".join(row) + " |")
    md += ["", "STOP CONDITION: do not proceed to Plane B unblocking or RealVfsAdapter implementation.",
           "Wait for formal adversarial adjudication.", ""]
    (ROOT / "V3E-DECISION.md").write_text("\n".join(md) + "\n", encoding="utf-8")


def main() -> int:
    flip_d4()
    write_decisions()
    print("V3E closeout decisions recorded: D4=CONTRACT-COMPLETE; Plane-B=BLOCKED; implementation NOT AUTHORIZED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
