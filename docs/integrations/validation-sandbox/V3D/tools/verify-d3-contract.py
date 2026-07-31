#!/usr/bin/env python3
"""V3D Gate D3 full contract verifier: checks V3D-C01 .. V3D-C20.

Validates the five normative contract tables plus the source inventory
against schemas/D3-SCHEMAS.json, cross-checks against the read-only V3C
authority (SOURCE-SURFACE.json, IGNORED-FIELDS.tsv,
D3-REQUIRED-SNAPSHOT-INTERFACE.tsv, VFS-FAULT-POINTS.tsv) and against the
pinned target commit file set, and enforces VAL-INV-010/035/005.

Exit 0 only when all 20 checks PASS.  Output: one line per check.
"""
from __future__ import annotations

import csv
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                  # V3D
VS = ROOT.parent
V3C = VS / "V3C"
SCHEMA_PATH = ROOT / "schemas/D3-SCHEMAS.json"
TARGET_REPO = Path("/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree")

RESULTS: list = []


def check(cid: str, title: str):
    def deco(fn):
        def wrapper():
            try:
                problems = fn() or []
            except Exception as exc:                       # noqa: BLE001
                problems = [f"exception: {exc!r}"]
            ok = not problems
            RESULTS.append((cid, ok))
            detail = "ok" if ok else "; ".join(problems[:4]) + (f" (+{len(problems) - 4} more)" if len(problems) > 4 else "")
            print(f"{'PASS' if ok else 'FAIL'} {cid} {title}: {detail}")
        return wrapper
    return deco


def load_rows(rel: str):
    with open(ROOT / rel, encoding="utf-8") as fh:
        return list(csv.DictReader(fh, delimiter="\t"))


SCHEMA_ERROR = None
try:
    SCHEMA = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
except Exception as exc:                                   # noqa: BLE001
    SCHEMA = {}
    SCHEMA_ERROR = repr(exc)
TABLES = SCHEMA.get("tables", {})
ROWS = {name: load_rows(name) for name in TABLES}


def table_rel(name):
    return ROOT / name


def need_schema():
    if SCHEMA_ERROR:
        return [f"schema unreadable: {SCHEMA_ERROR}"]
    if not TABLES:
        return ["no tables available"]
    return []


# ------------------------------------------------------------------ C01..C09
@check("V3D-C01", "schema present, versioned, no embedded D3 completion decision")
def c01():
    p = []
    if SCHEMA_ERROR:
        return [f"schema unreadable: {SCHEMA_ERROR}"]
    if SCHEMA.get("schema_version") != "V3D-d3-contract-schemas-1":
        p.append("bad schema_version")
    for key in ("base_commit", "pinned_target_commit", "snapshot_sections", "tables",
                "mandated_owner_aliases", "authority_reference_rules"):
        if key not in SCHEMA:
            p.append(f"missing {key}")
    if "CONTRACT-COMPLETE" in json.dumps(SCHEMA):
        p.append("schema embeds a D3 completion decision (must be verifier output)")
    return p


@check("V3D-C02", "headers exact across all six tables")
def c02():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        with open(table_rel(name), encoding="utf-8") as fh:
            header = fh.readline().rstrip("\n").split("\t")
        if header != spec["header"]:
            p.append(f"{name}: header mismatch")
    return p


@check("V3D-C03", "required fields non-empty")
def c03():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        for r in ROWS[name]:
            for col in spec["required"]:
                if not r.get(col, "").strip():
                    p.append(f"{name} {r.get(spec['unique'][0], '?')}: required '{col}' blank")
    return p


@check("V3D-C04", "unique keys unique")
def c04():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        for u in spec["unique"]:
            vals = [r[u] for r in ROWS[name]]
            dup = {v for v in vals if vals.count(v) > 1}
            if dup:
                p.append(f"{name}: duplicate {u} {sorted(dup)[:3]}")
    return p


@check("V3D-C05", "enum domains closed")
def c05():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        for col, es in spec.get("enums", {}).items():
            allowed = set(es["values"])
            for r in ROWS[name]:
                vals = r[col].split(";") if es["kind"] == "token" else [r[col]]
                for v in vals:
                    if v and v not in allowed:
                        p.append(f"{name} {r[spec['unique'][0]]}: {col}={v!r} outside domain")
    return p


@check("V3D-C06", "anchored key-ID patterns")
def c06():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        field = spec["unique"][0]
        for r in ROWS[name]:
            if not re.fullmatch(spec["key_pattern"], r[field]):
                p.append(f"{name}: {r[field]!r} !~ {spec['key_pattern']}")
    return p


@check("V3D-C07", "exact row counts")
def c07():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        if len(ROWS[name]) != spec["expected_rows"]:
            p.append(f"{name}: {len(ROWS[name])} rows != {spec['expected_rows']}")
    return p


@check("V3D-C08", "canonical sorting by primary key")
def c08():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        key = spec["canonical_sort_key"]
        vals = [r[key] for r in ROWS[name]]
        if vals != sorted(vals):
            p.append(f"{name}: not sorted by {key}")
    return p


@check("V3D-C09", "deterministic canonical JSON serialization of the schema")
def c09():
    raw = SCHEMA_PATH.read_text(encoding="utf-8")
    canon = json.dumps(json.loads(raw), indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    return [] if raw == canon else ["schema bytes differ from canonical serialization"]


# ------------------------------------------------------------- C10 coverage
@check("V3D-C10", "complete coverage of the 17 pinned live VFS files and all state owners")
def c10():
    p = []
    inv = ROWS["surfaces/V3D-SOURCE-INVENTORY.tsv"]
    pinned = f"{SCHEMA['pinned_target_commit']}"
    try:
        out = subprocess.run(["git", "-C", str(TARGET_REPO), "ls-tree", "-r", "--name-only", pinned,
                              "--", "crates/veridian-vfs-core/"], capture_output=True, text=True, check=True).stdout
        live = sorted(x for x in out.splitlines() if x)
    except Exception as exc:                               # noqa: BLE001
        return [f"cannot recompute pinned file set: {exc!r}"]
    inv_paths = sorted(r["file_path"] for r in inv)
    if inv_paths != live:
        p.append(f"inventory != pinned crate file set (inv={len(inv_paths)} live={len(live)})")
    if len(inv_paths) != 17:
        p.append(f"expected 17 live VFS source files, inventory has {len(inv_paths)}")
    # blob shas recompute (L0 authenticity)
    for r in inv:
        blob = subprocess.run(["git", "-C", str(TARGET_REPO), "rev-parse", f"{pinned}:{r['file_path']}"],
                              capture_output=True, text=True).stdout.strip()
        if blob != r["git_blob"]:
            p.append(f"{r['file_path']}: blob mismatch")
    owners = {s for r in inv for s in r["state_owner_symbols"].split(";") if s != "none"}
    ssc = ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]
    covered_files = {r["source_file"] for r in ssc}
    for r in inv:
        rel = r["file_path"][len("crates/veridian-vfs-core/"):]
        if rel not in covered_files:
            p.append(f"inventory file {rel} has no state-component row")
    ssc_owners = {s for r in ssc for s in r["source_owner"].split(";") if s != "none" and not s.startswith("(")}
    missing = owners - ssc_owners
    if missing:
        p.append(f"inventory owners without SSC coverage: {sorted(missing)}")
    aliases = SCHEMA["mandated_owner_aliases"]
    for mandate, live_name in aliases.items():
        if not any(live_name in o.split(";") for o in [r["source_owner"] for r in ssc]):
            p.append(f"mandated owner {mandate}->{live_name} uncovered")
    surface = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    l1_owners = {e["owner"] for grp in ("entry_points", "supporting_source_facts")
                 for e in surface[grp] if e.get("owner")}
    for o in l1_owners:
        if not any(o in r["source_owner"].split(";") for r in ssc):
            p.append(f"V3C L1 owner {o} uncovered")
    return p


# ---------------------------------------------------- C11 volatile leakage
POINTER_PATTERNS = [
    (re.compile(r"\b0x[0-9a-fA-F]{8,}\b"), "hex pointer literal"),
    (re.compile(r"\bas \*(const|mut)\b"), "raw pointer cast"),
    (re.compile(r"\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}"), "timestamp literal"),
    (re.compile(r"\b\d{13,}\s*(ns|us|ms|micros|millis)\b"), "epoch duration literal"),
    (re.compile(r"\bhost address (0x|[0-9]{6,})"), "host address value"),
]


@check("V3D-C11", "zero un-scrubbed volatile pointer leakage; volatile components scrub-covered")
def c11():
    p = []
    normative = ([ROOT / "contracts" / f for f in
                  ("SNAPSHOT-STATE-COMPONENTS.tsv", "SNAPSHOT-NORMALIZATION-RULES.tsv",
                   "SNAPSHOT-OBSERVATION-POINTS.tsv", "SNAPSHOT-DIFFERENTIAL-RULES.tsv",
                   "D3-SNAPSHOT-INTERFACE-SPEC.tsv")] +
                 [ROOT / "surfaces/V3D-SOURCE-INVENTORY.tsv", SCHEMA_PATH,
                  ROOT / "D3-DECISION.tsv", ROOT / "README-V3D.md"])
    for path in normative:
        text = path.read_text(encoding="utf-8")
        for rx, label in POINTER_PATTERNS:
            for m in rx.finditer(text):
                p.append(f"{path.name}: {label} {m.group(0)!r}")
    ssc = ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]
    snr = ROWS["contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"]
    covered = {c for r in snr for c in r["applies_to_components"].split(";")}
    covered.add("*")
    volatile = {"forbidden-internal", "d4-dependent", "ephemeral", "harness-runtime", "derived"}
    for r in ssc:
        if r["volatility_class"] in volatile and r["component_id"] not in covered:
            p.append(f"{r['component_id']} ({r['volatility_class']}) has no normalization rule")
    return p


# --------------------------------------------------- C12 normalization graph
@check("V3D-C12", "normalization referential integrity and differential dependency closure")
def c12():
    p = []
    ssc_ids = {r["component_id"] for r in ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]}
    snr_ids = {r["rule_id"] for r in ROWS["contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"]}
    for r in ROWS["contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"]:
        if r["applies_to_components"] != "*":
            for c in r["applies_to_components"].split(";"):
                if c not in ssc_ids:
                    p.append(f"{r['rule_id']} dangles on {c}")
    for r in ROWS["contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv"]:
        for d in r["normalization_dependencies"].split(";"):
            if d not in snr_ids:
                p.append(f"{r['rule_id']} dangles on {d}")
    sdr_deps = {d for r in ROWS["contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv"]
                for d in r["normalization_dependencies"].split(";")}
    for r in ROWS["contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"]:
        if r["application_stage"] not in ("response-domain", "post-rollback") and r["rule_id"] not in sdr_deps:
            p.append(f"{r['rule_id']} not referenced by any differential rule")
    return p


# ---------------------------------------------- C13 VAL-INV-035 consistency
@check("V3D-C13", "observation consistency: no required post-state the source deletes before the point")
def c13():
    p = []
    sop = ROWS["contracts/SNAPSHOT-OBSERVATION-POINTS.tsv"]
    ssc = ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]
    snr = ROWS["contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"]
    absence = {c for r in snr if r["rule_id"] in set(SCHEMA["absence_discipline_rules"])
               for c in r["applies_to_components"].split(";")}
    deleted_anywhere = set()
    fps = set(SCHEMA["fault_points"])
    for r in sop:
        req = set(r["required_state"].split(";")) if r["required_state"] else set()
        items = [x.strip() for x in r["deleted_before_point"].split(";")] if r["deleted_before_point"] else []
        whole = {x for x in items if "(" not in x and x}
        scoped = {x.split(" (")[0] for x in items if "(" in x}
        deleted_anywhere.update(whole | scoped)
        bad = req & whole
        if bad:
            p.append(f"{r['point_id']}: requires wholly-deleted components {sorted(bad)}")
        for c in req & scoped:
            if c not in absence:
                p.append(f"{r['point_id']}: requires scoped-deleted {c} without absence discipline rule")
        if r["fault_point_basis"] not in fps:
            p.append(f"{r['point_id']}: unknown fault point {r['fault_point_basis']}")
        if r["trigger_kind"] in ("lifecycle-pre-delete", "lifecycle-post-delete") and "D3-IF-007" not in r["d3_interfaces"].split(";"):
            p.append(f"{r['point_id']}: lifecycle point without D3-IF-007 pre-delete visibility")
        if r["trigger_kind"] == "barrier-post-cleanup" and "D3-IF-002" not in r["d3_interfaces"].split(";"):
            p.append(f"{r['point_id']}: cleanup barrier without D3-IF-002 receipt exposure")
    for r in ssc:
        if r["deletion_event"] and r["component_id"] not in deleted_anywhere:
            p.append(f"{r['component_id']}: deletion_event {r['deletion_event']} has no observation point deleting it")
        for ev in (e for e in r["deletion_event"].split(";") if e):
            if ev not in set(SCHEMA.get("deletion_events", [])):
                p.append(f"{r['component_id']}: deletion event {ev} outside the closed vocabulary")
    used_events = {e for r in ssc for e in r["deletion_event"].split(";") if e}
    for ev in set(SCHEMA.get("deletion_events", [])) - used_events:
        p.append(f"vocabulary event {ev} used by no component")
    return p


# ----------------------------------------------------- C14 differential cover
@check("V3D-C14", "differential predicate covers every sanctioned snapshot section")
def c14():
    p = []
    sections = set(SCHEMA["snapshot_sections"])
    sdr = ROWS["contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv"]
    if {r["snapshot_section"] for r in sdr} != sections:
        p.append("SDR section set != sanctioned snapshot sections")
    used = {r["snapshot_section"] for r in ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]}
    if not used <= sections:
        p.append(f"SSC uses unsanctioned sections {sorted(used - sections)}")
    if len({r["snapshot_section"] for r in sdr}) != len(sdr):
        p.append("duplicate SDR section coverage")
    return p


# ------------------------------------------------------- C15 interface align
@check("V3D-C15", "D3 interface spec aligns with V3C D3-REQUIRED-SNAPSHOT-INTERFACE")
def c15():
    p = []
    ifs = ROWS["contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv"]
    canon = {r["interface_id"]: r["adapter_operation"]
             for r in csv.DictReader(open(V3C / "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"), delimiter="\t")}
    if sorted(canon) != SCHEMA["d3_interfaces"]:
        p.append("V3C canonical interface id set mismatch")
    for r in ifs:
        if canon.get(r["interface_id"]) != r["adapter_operation"]:
            p.append(f"{r['interface_id']}: adapter_operation diverges from V3C canonical row")
        if r["owner"] != "RealVfsAdapter":
            p.append(f"{r['interface_id']}: owner must be RealVfsAdapter")
    ids = {r["interface_id"] for r in ifs}
    for t in ("contracts/SNAPSHOT-STATE-COMPONENTS.tsv",):
        for r in ROWS[t]:
            if r["d3_interface"] not in ids:
                p.append(f"{r['component_id']}: unknown interface {r['d3_interface']}")
    for r in ROWS["contracts/SNAPSHOT-OBSERVATION-POINTS.tsv"]:
        for i in r["d3_interfaces"].split(";"):
            if i not in ids:
                p.append(f"{r['point_id']}: unknown interface {i}")
    return p


# ----------------------------------------------------- C16 authority layers
@check("V3D-C16", "L0/L1/L2 separation: citations sanctioned; L2 rows claim no live spans")
def c16():
    p = []
    surface = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    sanctioned = {e["authority_id"] for grp in ("entry_points", "supporting_source_facts", "l0_facts")
                  for e in surface[grp] if e.get("authority_id")}
    ign = {r["authority_id"] for r in csv.DictReader(open(V3C / "IGNORED-FIELDS.tsv"), delimiter="\t")}
    survey = {f"V3D-SURVEY-{r['git_blob'][:8]}" for r in ROWS["surfaces/V3D-SOURCE-INVENTORY.tsv"]}
    pattern = re.compile(SCHEMA["tables"]["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]["authority_pattern"])
    for r in ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]:
        a = r["source_authority"]
        if not pattern.fullmatch(a):
            p.append(f"{r['component_id']}: authority form {a!r}")
        elif a.startswith("L1-") and a not in sanctioned:
            p.append(f"{r['component_id']}: unsanctioned L1 citation {a}")
        elif a.startswith("V3D-SURVEY-") and a not in survey:
            p.append(f"{r['component_id']}: unknown survey id {a}")
        elif a.startswith("L2-IGNORED_FIELDS-") and a not in ign:
            p.append(f"{r['component_id']}: unsanctioned ignored-field id {a}")
        elif a.startswith("SURFACE-KEY-") and a != "SURFACE-KEY-FAULT_CONTROLLER":
            p.append(f"{r['component_id']}: unknown surface key {a}")
        if r["authority_level"] == "L2" and r["source_authority"].startswith("L1-"):
            p.append(f"{r['component_id']}: L2 row cites L1 authority")
    span_rx = re.compile(r"\b[a-z_/]+\.rs:\d+")
    for name in ("contracts/SNAPSHOT-NORMALIZATION-RULES.tsv", "contracts/SNAPSHOT-OBSERVATION-POINTS.tsv",
                 "contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv", "contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv"):
        for r in ROWS[name]:
            blob = " ".join(r.values())
            m = span_rx.search(blob)
            if m:
                p.append(f"{name} {r[list(r)[0]]}: L2 row claims live span {m.group(0)!r}")
    return p


# ------------------------------------------------- C17 model counterpart form
@check("V3D-C17", "model counterpart closure: deterministic token form everywhere")
def c17():
    p = []
    rx = re.compile(r"^(none|[a-z][a-z0-9_]*)( \([A-Za-z0-9_ /:-]+\))?$")
    for r in ROWS["contracts/SNAPSHOT-STATE-COMPONENTS.tsv"]:
        if not rx.fullmatch(r["model_counterpart"]):
            p.append(f"{r['component_id']}: model_counterpart {r['model_counterpart']!r} not a deterministic token")
    return p


# ------------------------------------------------ C18 no implementation claims
IMPL_PATTERNS = [
    (re.compile(r"(^|\s)impl(<|\s+[A-Z])"), "impl block"),
    (re.compile(r"\bfn [a-z_]+\([^)]*\)\s*(->\s*[^ {]+\s*)?\{"), "function body"),
    (re.compile(r"\bunsafe\b"), "unsafe keyword"),
    (re.compile(r"\bpub fn\b"), "pub fn"),
    (re.compile(r"#\[derive\("), "derive attribute"),
    (re.compile(r"\bcargo (build|run|test)\b"), "build instruction"),
    (re.compile(r"implementation (provided|complete|done|performed)"), "implementation claim"),
]


@check("V3D-C18", "no production implementation claims in normative artifacts")
def c18():
    p = []
    files = [ROOT / "contracts" / f for f in
             ("SNAPSHOT-STATE-COMPONENTS.tsv", "SNAPSHOT-NORMALIZATION-RULES.tsv",
              "SNAPSHOT-OBSERVATION-POINTS.tsv", "SNAPSHOT-DIFFERENTIAL-RULES.tsv",
              "D3-SNAPSHOT-INTERFACE-SPEC.tsv")]
    files += [ROOT / "surfaces/V3D-SOURCE-INVENTORY.tsv", ROOT / "D3-DECISION.tsv", ROOT / "README-V3D.md"]
    for path in files:
        text = path.read_text(encoding="utf-8")
        for rx, label in IMPL_PATTERNS:
            m = rx.search(text)
            if m:
                p.append(f"{path.name}: {label} near {m.group(0)!r}")
    return p


# ---------------------------------------------------------- C19 scope hygiene
@check("V3D-C19", "scope hygiene: no pycache/pyc, newline-terminated, no CRLF/trailing ws")
def c19():
    p = []
    junk = list(ROOT.glob("**/__pycache__")) + list(ROOT.glob("**/*.pyc"))
    if junk:
        p.append(f"pycache/pyc present: {junk[:3]}")
    allowed_dirs = {"contracts", "schemas", "surfaces", "tools", "logs"}
    for entry in ROOT.iterdir():
        if entry.is_dir() and entry.name not in allowed_dirs:
            p.append(f"unexpected directory {entry.name}")
    for path in sorted(ROOT.rglob("*")):
        if path.is_dir():
            continue
        rel = path.relative_to(ROOT)
        if "__pycache__" in rel.parts:
            continue
        data = path.read_bytes()
        if not data:
            p.append(f"{rel}: empty file")
            continue
        if b"\r" in data:
            p.append(f"{rel}: CRLF content")
        if not data.endswith(b"\n"):
            p.append(f"{rel}: missing trailing newline")
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            p.append(f"{rel}: not UTF-8")
            continue
        if any(ln != ln.rstrip() for ln in text.splitlines()):
            p.append(f"{rel}: trailing whitespace")
    return p


# ------------------------------------------------------- C20 decision integrity
@check("V3D-C20", "decision integrity: D3 status coherent with gates; D4/Plane B BLOCKED")
def c20():
    p = []
    rows = {r["decision_id"]: r for r in load_rows("D3-DECISION.tsv")}
    d3 = rows.get("D3-contract-definition")
    if not d3:
        return ["D3-contract-definition row missing"]
    if d3["value"] not in ("INCOMPLETE", "CONTRACT-COMPLETE"):
        p.append(f"D3 value {d3['value']!r}")
    gates_ok = all(ok for _cid, ok in RESULTS)      # C01..C19 recorded so far
    if d3["value"] == "CONTRACT-COMPLETE":
        if "20/20" not in d3["basis"] or "25/25" not in d3["basis"]:
            p.append("CONTRACT-COMPLETE basis lacks the 20/20 positive and 25/25 negative evidence markers")
        if not gates_ok:
            p.append("CONTRACT-COMPLETE declared while C01-C19 failing in this run")
    if rows.get("D4", {}).get("value") != "BLOCKED":
        p.append("D4 must remain BLOCKED")
    if rows.get("Plane-B", {}).get("value") != "BLOCKED":
        p.append("Plane B must remain BLOCKED (VAL-INV-005)")
    for key in ("D3-implementation", "V3-implementation"):
        if rows.get(key, {}).get("value") != "NOT AUTHORIZED":
            p.append(f"{key} must remain NOT AUTHORIZED")
    return p


def main() -> int:
    for fn in (c01, c02, c03, c04, c05, c06, c07, c08, c09, c10, c11, c12,
               c13, c14, c15, c16, c17, c18, c19, c20):
        fn()
    passed = sum(1 for _, ok in RESULTS if ok)
    total = len(RESULTS)
    print(f"V3D-VERIFY RESULT: {passed}/{total} {'PASS' if passed == total else 'FAIL'}")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
