#!/usr/bin/env python3
"""V3E standalone strict schema check for the five D4-governed tables.

Independent of the full verifier: validates headers, required fields,
unique keys, closed enums, exact row counts, anchored key patterns,
canonical sorting, and canonical JSON bytes against schemas/D4-SCHEMAS.json.
Exit 0 only when every table passes every rule.
"""
from __future__ import annotations

import csv
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_PATH = ROOT / "schemas/D4-SCHEMAS.json"


def main() -> int:
    problems = []
    try:
        schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    except Exception as exc:                               # noqa: BLE001
        print(f"FAIL schema unreadable: {exc!r}")
        return 1
    if schema.get("schema_version") != "V3E-d4-contract-schemas-1":
        problems.append("schema_version mismatch")
    if "CONTRACT-COMPLETE" in json.dumps(schema):
        problems.append("schema embeds a completion decision")
    raw = SCHEMA_PATH.read_text(encoding="utf-8")
    canon = json.dumps(json.loads(raw), indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    if raw != canon:
        problems.append("schema bytes are not canonical")

    for name, spec in schema["tables"].items():
        path = ROOT / name
        with open(path, encoding="utf-8") as fh:
            rows = list(csv.DictReader(fh, delimiter="\t"))
        with open(path, encoding="utf-8") as fh:
            header = fh.readline().rstrip("\n").split("\t")
        if header != spec["header"]:
            problems.append(f"{name}: header mismatch")
        if len(rows) != spec["expected_rows"]:
            problems.append(f"{name}: {len(rows)} rows != {spec['expected_rows']}")
        for r in rows:
            for col in spec["required"]:
                if not r.get(col, "").strip():
                    problems.append(f"{name} {r.get(spec['unique'][0], '?')}: required '{col}' blank")
        for u in spec["unique"]:
            vals = [r[u] for r in rows]
            dup = {v for v in vals if vals.count(v) > 1}
            if dup:
                problems.append(f"{name}: duplicate {u} {sorted(dup)[:3]}")
        for col, es in spec.get("enums", {}).items():
            allowed = set(es["values"])
            for r in rows:
                vals = r[col].split(";") if es["kind"] == "token" else [r[col]]
                for v in vals:
                    if v and v not in allowed:
                        problems.append(f"{name} {r[spec['unique'][0]]}: {col}={v!r} outside domain")
        key_field = spec["unique"][0]
        for r in rows:
            if not re.fullmatch(spec["key_pattern"], r[key_field]):
                problems.append(f"{name}: {r[key_field]!r} !~ {spec['key_pattern']}")
        sort_vals = [r[spec["canonical_sort_key"]] for r in rows]
        if sort_vals != sorted(sort_vals):
            problems.append(f"{name}: not canonically sorted")

    if problems:
        for x in problems[:20]:
            print(f"FAIL {x}")
        print(f"V3E-SCHEMA RESULT: FAIL ({len(problems)} problems)")
        return 1
    print(f"V3E-SCHEMA RESULT: PASS ({len(schema['tables'])} governed tables)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
