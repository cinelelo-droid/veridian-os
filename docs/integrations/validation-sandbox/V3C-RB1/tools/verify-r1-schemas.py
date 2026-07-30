#!/usr/bin/env python3
"""Standalone strict schema verification for the V3C normative tables.

Independent of the D2 verifier: validates CONTRACT-SCHEMAS.json against the
on-disk TSVs — exact headers, required non-empty fields, unique compound
keys, enum domains, exact row counts and the anchored key-ID patterns.
"""
from __future__ import annotations

import csv
import json
import re
import sys
from pathlib import Path

V3C = Path(__file__).resolve().parents[2] / "V3C"
ANCHORED_PATTERNS = ("^RAC-", "^FP-VFS-", "^D3-IF-", "^D4-IF-", "^INSERT-HANDLE-", "^SHARED$", "^(Copy|Move)", "^[A-Za-z]+(\\.(Copy|Move))?$")


def base_enum(cell: str) -> str:
    return cell.split(" (")[0].strip()


def main() -> int:
    schemas = json.loads((V3C / "CONTRACT-SCHEMAS.json").read_text(encoding="utf-8"))
    errs = []
    for name, spec in sorted(schemas["tables"].items()):
        path = V3C / name
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        header = lines[0].split("\t")
        if header != spec["header"]:
            errs.append(f"{name}: header mismatch")
            continue
        rows = list(csv.DictReader(lines, delimiter="\t"))
        if len(rows) != spec["expected_rows"]:
            errs.append(f"{name}: rows {len(rows)} != expected {spec['expected_rows']}")
        for row in rows:
            for col in spec.get("required", []):
                if col in row and not row[col].strip():
                    errs.append(f"{name} {row.get(header[0], '?')}: required '{col}' blank")
        uniq = spec.get("unique")
        if uniq:
            keys = [tuple(r.get(c, "") for c in uniq) for r in rows]
            if len(keys) != len(set(keys)):
                errs.append(f"{name}: duplicate unique keys on {uniq}")
        for col, es in spec.get("enums", {}).items():
            for row in rows:
                val = base_enum(row.get(col, "")) if es["kind"] == "base" else row.get(col, "")
                if val not in es["values"]:
                    errs.append(f"{name} {row.get(header[0], '?')}: {col}={row.get(col)!r} outside {es['values']}")
        pat = spec.get("key_pattern", "")
        if pat.startswith("^"):
            field = spec["unique"][0]
            for row in rows:
                if not re.fullmatch(pat, str(row.get(field, ""))):
                    errs.append(f"{name}: key pattern violation {row.get(field)!r} !~ {pat}")
    # schema-level closure
    for key in ("source_surface_schema", "derived_surface_schema", "authority_reference_fields",
                "future_reference_fields", "canonical_fault_labels"):
        if key not in schemas:
            errs.append(f"schema metadata missing {key}")
    if "D2 CONTRACT-COMPLETE" in json.dumps(schemas):
        errs.append("schema embeds a D2 completion decision (must be verifier output)")
    if errs:
        print("SCHEMA-VERIFICATION FAIL")
        for e in errs:
            print("  " + e)
        return 1
    print(f"SCHEMA-VERIFICATION PASS ({len(schemas['tables'])} tables)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
