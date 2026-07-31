#!/usr/bin/env python3
"""Standalone strict schema verification for the V3D contract tables.

Independent of the full verifier: validates schemas/D3-SCHEMAS.json against
the on-disk TSVs — exact headers, required non-empty fields, unique keys,
closed enum domains, exact row counts, anchored key patterns, canonical
sorting, and canonical JSON bytes.  Also asserts the schema embeds no D3
completion decision.
"""
from __future__ import annotations

import csv
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_PATH = ROOT / "schemas/D3-SCHEMAS.json"


def main() -> int:
    errs = []
    raw = SCHEMA_PATH.read_text(encoding="utf-8")
    schema = json.loads(raw)
    canon = json.dumps(schema, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    if raw != canon:
        errs.append("schema bytes differ from canonical serialization")
    if "CONTRACT-COMPLETE" in raw:
        errs.append("schema embeds a D3 completion decision")
    for name, spec in sorted(schema["tables"].items()):
        path = ROOT / name
        lines = path.read_text(encoding="utf-8").splitlines()
        header = lines[0].split("\t")
        if header != spec["header"]:
            errs.append(f"{name}: header mismatch")
            continue
        rows = list(csv.DictReader(lines, delimiter="\t"))
        if len(rows) != spec["expected_rows"]:
            errs.append(f"{name}: rows {len(rows)} != expected {spec['expected_rows']}")
        for r in rows:
            for col in spec.get("required", []):
                if not r.get(col, "").strip():
                    errs.append(f"{name} {r.get(spec['unique'][0], '?')}: required '{col}' blank")
        for u in spec.get("unique", []):
            vals = [r[u] for r in rows]
            if len(vals) != len(set(vals)):
                errs.append(f"{name}: duplicate unique key {u}")
        field = spec["unique"][0]
        for r in rows:
            if not re.fullmatch(spec["key_pattern"], r[field]):
                errs.append(f"{name}: key pattern violation {r[field]!r}")
        key = spec.get("canonical_sort_key")
        if key:
            vals = [r[key] for r in rows]
            if vals != sorted(vals):
                errs.append(f"{name}: not canonically sorted by {key}")
        for col, es in spec.get("enums", {}).items():
            allowed = set(es["values"])
            for r in rows:
                vals = r[col].split(";") if es["kind"] == "token" else [r[col]]
                for v in vals:
                    if v and v not in allowed:
                        errs.append(f"{name} {r[field]}: {col}={v!r} outside domain")
    for key in ("snapshot_sections", "d3_interfaces", "fault_points", "mandated_owner_aliases",
                "authority_reference_rules", "absence_discipline_rules"):
        if key not in schema:
            errs.append(f"schema metadata missing {key}")
    if errs:
        print("V3D-SCHEMA-VERIFICATION FAIL")
        for e in errs:
            print("  " + e)
        return 1
    print(f"V3D-SCHEMA-VERIFICATION PASS ({len(schema['tables'])} tables)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
