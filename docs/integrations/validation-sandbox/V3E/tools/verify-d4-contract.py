#!/usr/bin/env python3
"""V3E Gate D4 full contract verifier: checks V3E-C01 .. V3E-C20.

Validates the four normative D4 contract tables plus the ID-surface
inventory against schemas/D4-SCHEMAS.json, cross-checks against the
read-only V3C authority (D4-REQUIRED-ID-INTERFACE.tsv, SOURCE-SURFACE.json,
IGNORED-FIELDS.tsv, OUTCOME-ERROR-MAPPING.tsv), against the pinned target
commit (live file set, blob shas, re-derived ID declarations and VfsError
variant/discriminant map), and enforces VAL-INV-002/005/010/036.

Exit 0 only when all 20 checks PASS.  Output: one line per check.
"""
from __future__ import annotations

import csv
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                  # V3E
VS = ROOT.parent
V3C = VS / "V3C"
SCHEMA_PATH = ROOT / "schemas/D4-SCHEMAS.json"
TARGET_REPO = Path("/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree")
CRATE = "crates/veridian-vfs-core"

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

IDM = ROWS.get("contracts/D4-ID-MAPPING-CATALOGUE.tsv", [])
AGR = ROWS.get("contracts/D4-ALLOCATION-GENERATION-RULES.tsv", [])
SHM = ROWS.get("contracts/D4-STALE-HANDLE-MAP.tsv", [])
IFS = ROWS.get("contracts/D4-INTERFACE-SPEC.tsv", [])
INV = ROWS.get("surfaces/V3E-ID-SURFACE-INVENTORY.tsv", [])


def need_schema():
    if SCHEMA_ERROR:
        return [f"schema unreadable: {SCHEMA_ERROR}"]
    if not TABLES:
        return ["no tables available"]
    return []


def pinned_show(rel: str) -> str:
    pinned = SCHEMA["pinned_target_commit"]
    r = subprocess.run(["git", "-C", str(TARGET_REPO), "show", f"{pinned}:{CRATE}/{rel}"],
                       capture_output=True, text=True, check=True)
    return r.stdout


# ------------------------------------------------------------------ C01..C09
@check("V3E-C01", "schema present, versioned, no embedded D4 completion decision")
def c01():
    p = []
    if SCHEMA_ERROR:
        return [f"schema unreadable: {SCHEMA_ERROR}"]
    if SCHEMA.get("schema_version") != "V3E-d4-contract-schemas-1":
        p.append("bad schema_version")
    if SCHEMA.get("base_commit") != "08e6615b048de8a2df106924c184fcf9a4974bf2":
        p.append("base_commit is not the V3D HEAD baseline (VAL-INV-002)")
    for key in ("pinned_target_commit", "tables", "d4_interfaces", "mandated_model_id_classes",
                "directive_token_alignment", "authority_reference_rules", "vfs_error_variants",
                "coverage_source_files", "forbidden_cast_patterns"):
        if key not in SCHEMA:
            p.append(f"missing {key}")
    if "CONTRACT-COMPLETE" in json.dumps(SCHEMA):
        p.append("schema embeds a D4 completion decision (must be verifier output)")
    return p


@check("V3E-C02", "headers exact across all five tables")
def c02():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        with open(ROOT / name, encoding="utf-8") as fh:
            header = fh.readline().rstrip("\n").split("\t")
        if header != spec["header"]:
            p.append(f"{name}: header mismatch")
    return p


@check("V3E-C03", "required fields non-empty")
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


@check("V3E-C04", "unique keys unique")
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


@check("V3E-C05", "enum domains closed")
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


@check("V3E-C06", "anchored key-ID patterns")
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


@check("V3E-C07", "exact row counts")
def c07():
    p = need_schema()
    if p:
        return p
    for name, spec in TABLES.items():
        if len(ROWS[name]) != spec["expected_rows"]:
            p.append(f"{name}: {len(ROWS[name])} rows != {spec['expected_rows']}")
    return p


@check("V3E-C08", "canonical sorting by primary key")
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


@check("V3E-C09", "deterministic canonical JSON serialization (schema and inventory)")
def c09():
    p = []
    for path in (SCHEMA_PATH, ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.json"):
        raw = path.read_text(encoding="utf-8")
        canon = json.dumps(json.loads(raw), indent=2, sort_keys=True, ensure_ascii=True) + "\n"
        if raw != canon:
            p.append(f"{path.name}: bytes differ from canonical serialization")
    return p


# ------------------------------------------------------------- C10 coverage
ID_SHAPED = re.compile(r"^pub struct ([A-Z][A-Za-z0-9]*(?:Id|Epoch))\((pub\s+)?(u64|i32)\)", re.M)
ID_EXPLICIT = {"VfsHandle", "FileDescriptor", "DriverHandle"}
ID_EXPLICIT_RE = re.compile(r"^pub struct (VfsHandle|FileDescriptor|DriverHandle)\((pub\s+)?(u64|i32)\)", re.M)


@check("V3E-C10", "complete ID mapping coverage: 5 named files, 17 pinned files, directive classes")
def c10():
    p = need_schema()
    if p:
        return p
    pinned = SCHEMA["pinned_target_commit"]
    try:
        out = subprocess.run(["git", "-C", str(TARGET_REPO), "ls-tree", "-r", "--name-only", pinned,
                              "--", CRATE + "/"], capture_output=True, text=True, check=True).stdout
        live = sorted(x for x in out.splitlines() if x)
    except Exception as exc:                               # noqa: BLE001
        return [f"cannot recompute pinned file set: {exc!r}"]
    inv_paths = sorted(r["file_path"] for r in INV)
    if inv_paths != live or len(inv_paths) != 17:
        p.append(f"inventory != pinned crate file set (inv={len(inv_paths)} live={len(live)})")
    for r in INV:
        blob = subprocess.run(["git", "-C", str(TARGET_REPO), "rev-parse", f"{pinned}:{r['file_path']}"],
                              capture_output=True, text=True).stdout.strip()
        if blob != r["git_blob"]:
            p.append(f"{r['file_path']}: blob mismatch")
    # re-derive ID types declared in the five named coverage files (non-test section)
    id_classes = {r["id_class"] for r in IDM}
    aliases = SCHEMA["directive_id_class_aliases"]
    live_ids = {}
    for rel in SCHEMA["coverage_source_files"]:
        text = pinned_show(rel).split("#[cfg(test)]")[0]
        found = {m.group(1) for m in ID_SHAPED.finditer(text)} | {m.group(1) for m in ID_EXPLICIT_RE.finditer(text)}
        live_ids[rel] = found
        for t in found:
            if t not in id_classes:
                p.append(f"{rel}: live ID type {t} has no catalogue row")
    # directive-mandated model classes covered (alias-resolved)
    for c in SCHEMA["mandated_model_id_classes"]:
        if aliases.get(c, c) not in id_classes:
            p.append(f"directive-mandated class uncovered: {c}")
    # catalogue id classes grounded in the inventory (model-only exempt)
    survey_ids = set(json.loads((ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.json")
                                .read_text(encoding="utf-8"))["all_id_types"])
    model_only = set(SCHEMA["model_only_id_classes"])
    extra = id_classes - survey_ids - model_only
    if extra:
        p.append(f"catalogue id classes absent from the pinned inventory: {sorted(extra)}")
    # inventory counter owners each have an AGR row
    agr_owners = {r["counter_owner"] for r in AGR}
    inv_json = json.loads((ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.json").read_text(encoding="utf-8"))
    for tok in inv_json["all_counters"]:
        owner = tok.split(":")[0]
        if owner not in agr_owners:
            p.append(f"inventory counter {owner} without AGR row")
    return p


# --------------------------------------------- C11 VAL-INV-036 + leakage
POINTER_PATTERNS = [
    (re.compile(r"\b0x[0-9a-fA-F]{8,}\b"), "hex pointer literal"),
    (re.compile(r"\bas \*(const|mut)\b"), "raw pointer cast"),
    (re.compile(r"\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}"), "timestamp literal"),
    (re.compile(r"\bhost address (0x|[0-9]{6,})"), "host address value"),
]


@check("V3E-C11", "VAL-INV-036: no cast/positional-index identity substitutes; counter classes AGR-bound")
def c11():
    p = []
    cast = [re.compile(x) for x in SCHEMA.get("forbidden_cast_patterns", [])]
    normative = [ROOT / "contracts" / f for f in
                 ("D4-ID-MAPPING-CATALOGUE.tsv", "D4-ALLOCATION-GENERATION-RULES.tsv",
                  "D4-STALE-HANDLE-MAP.tsv", "D4-INTERFACE-SPEC.tsv")]
    normative += [ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.tsv", SCHEMA_PATH,
                  ROOT / "D4-DECISION.tsv", ROOT / "README-V3E.md"]
    for path in normative:
        text = path.read_text(encoding="utf-8")
        if path == SCHEMA_PATH:
            # the pattern DEFINITIONS are data, not assertions: scan the
            # schema with the pattern-list keys removed
            obj = json.loads(text)
            obj.pop("forbidden_cast_patterns", None)
            obj.pop("forbidden_nondeterminism_patterns", None)
            text = json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=True)
        for rx in cast:
            for m in rx.finditer(text):
                p.append(f"{path.name}: forbidden cast/positional pattern {m.group(0)!r}")
        for rx, label in POINTER_PATTERNS:
            for m in rx.finditer(text):
                p.append(f"{path.name}: {label} {m.group(0)!r}")
    # every counter-backed mapping class is bound to an AGR rule
    agr_refs = {t for r in AGR for t in r["id_class_refs"].split(";")}
    counter_classes = {"allocated-counter", "epoch-counter", "strictly-monotonic-allocator",
                       "lowest-free-slot-allocation", "driver-scoped-counter"}
    for r in IDM:
        if r["generation_class"] in counter_classes and r["id_class"] not in agr_refs:
            p.append(f"{r['mapping_id']}: counter-backed class {r['id_class']} without AGR rule")
    # positional slot indices must be named FORBIDDEN where slots are discussed
    fd_rules = [r for r in AGR if r["id_class_refs"] == "FileDescriptor"]
    if not fd_rules or "FORBIDDEN" not in fd_rules[0]["wraparound_rule"] + fd_rules[0]["notes"]:
        p.append("fd allocation rule does not name positional slot indices FORBIDDEN")
    return p


# --------------------------------------------------- C12 referential closure
@check("V3E-C12", "referential integrity: AGR/SHM/IF closure over the catalogue; coverage total")
def c12():
    p = []
    id_classes = {r["id_class"] for r in IDM}
    shm_ids = {r["mapping_id"] for r in SHM}
    for r in AGR:
        for t in r["id_class_refs"].split(";"):
            if t != "*" and t not in id_classes:
                p.append(f"{r['rule_id']}: id_class_refs dangles on {t}")
    covered = set()
    for r in IDM:
        for t in r["stale_map_coverage"].split(";"):
            if t != "none":
                if t not in shm_ids:
                    p.append(f"{r['mapping_id']}: stale_map_coverage dangles on {t}")
                covered.add(t)
    orphan = shm_ids - covered
    if orphan:
        p.append(f"orphan SHM rows referenced by no catalogue row: {sorted(orphan)}")
    for r in SHM:
        if r["id_class_ref"] not in id_classes:
            p.append(f"{r['mapping_id']}: id_class_ref {r['id_class_ref']} not catalogued")
    for r in IFS:
        for t in r["stale_translation_obligation"].split(";"):
            if t not in shm_ids:
                p.append(f"{r['interface_id']}: stale_translation_obligation dangles on {t}")
    exempt = set(SCHEMA.get("stale_exempt_lifecycles", []))
    for r in IDM:
        if r["lifecycle_class"] not in exempt and r["stale_map_coverage"] == "none":
            p.append(f"{r['mapping_id']}: non-exempt lifecycle {r['lifecycle_class']} without SHM coverage")
    return p


# --------------------------------------- C13 stale map L0-anchored exactness
@check("V3E-C13", "stale translations use only live VfsError variants with exact discriminants and outcomes")
def c13():
    p = []
    try:
        text = pinned_show("src/error.rs")
    except Exception as exc:                               # noqa: BLE001
        return [f"cannot re-read pinned error.rs: {exc!r}"]
    live_variants = {m.group(1): int(m.group(2))
                     for m in re.finditer(r"^\s+([A-Z][A-Za-z0-9]*) = (-(?:[1-9][0-9]*|0)),", text, re.M)}
    schema_variants = SCHEMA.get("vfs_error_variants", {})
    if {k: int(v) for k, v in schema_variants.items()} != live_variants:
        p.append("schema variant map diverges from the pinned error.rs re-derivation")
    outcome = {}
    for row in csv.DictReader(open(V3C / "OUTCOME-ERROR-MAPPING.tsv"), delimiter="\t"):
        key = row[list(row)[0]]
        if key.startswith("VfsError::"):
            tok = row[list(row)[3]]
            outcome[key[len("VfsError::"):]] = "none" if tok.startswith("(") else tok
    for r in SHM:
        code, disc = r["vfs_error_code"], r["error_discriminant"]
        if r["result_kind"] == "vfs-error":
            if code == "none":
                p.append(f"{r['mapping_id']}: vfs-error row without a code")
                continue
            if code not in live_variants:
                p.append(f"{r['mapping_id']}: {code} is not a live VfsError variant")
            elif str(live_variants[code]) != disc:
                p.append(f"{r['mapping_id']}: discriminant {disc} != live {live_variants[code]} for {code}")
            if code in outcome:
                want = outcome[code]
                if r["model_outcome"] != want:
                    p.append(f"{r['mapping_id']}: model_outcome {r['model_outcome']} != OUTCOME-ERROR-MAPPING {want}")
        else:
            if code != "none" or disc != "none":
                p.append(f"{r['mapping_id']}: non-vfs-error row carries a live code/discriminant")
            if r["model_outcome"] != r["result_kind"]:
                p.append(f"{r['mapping_id']}: model_outcome must equal result_kind for non-vfs rows")
    # directive-named token alignment coverage
    for directive_tok, live_tok in SCHEMA.get("directive_token_alignment", {}).items():
        hit = any(r["vfs_error_code"] == live_tok or live_tok in r["classification_rationale"] for r in SHM)
        if not hit:
            p.append(f"directive-named token {directive_tok}->{live_tok} covered by no SHM row")
    return p


# ---------------------------------------------- C14 generation rule closure
@check("V3E-C14", "allocation rules cover every live counter; determinism preserved")
def c14():
    p = []
    inv_json = json.loads((ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.json").read_text(encoding="utf-8"))
    agr_owners = {r["counter_owner"] for r in AGR}
    for tok in inv_json["all_counters"]:
        if tok.split(":")[0] not in agr_owners:
            p.append(f"live counter {tok.split(':')[0]} without an AGR row")
    ndr = [re.compile(x) for x in SCHEMA.get("forbidden_nondeterminism_patterns", [])]
    for r in AGR:
        blob = "\t".join(r.values())
        for rx in ndr:
            m = rx.search(blob)
            if m:
                p.append(f"{r['rule_id']}: nondeterminism token {m.group(0)!r}")
        if not r["deterministic_substitute"].strip():
            p.append(f"{r['rule_id']}: empty deterministic_substitute")
    # wraparound semantics recorded for the two divergent live counters
    wrap = {r["id_class_refs"]: r for r in AGR if r["counter_semantics"] in
            ("wrapping-add-monotonic", "saturating-monotonic")}
    if "MountId" not in wrap or "NamespaceId" not in wrap:
        p.append("divergent live counter semantics (wrapping/saturating) not explicitly ruled")
    for r in wrap.values():
        if "VAL-INV-036" not in r["wraparound_rule"] and "identity" not in r["wraparound_rule"]:
            p.append(f"{r['rule_id']}: wraparound rule does not forbid identity derivation")
    return p


# ------------------------------------------------------- C15 interface align
@check("V3E-C15", "D4 interface spec byte-verbatim aligned with V3C D4-REQUIRED-ID-INTERFACE")
def c15():
    p = []
    canon = {r["interface_id"]: r["lookup_direction"]
             for r in csv.DictReader(open(V3C / "D4-REQUIRED-ID-INTERFACE.tsv"), delimiter="\t")}
    if sorted(canon) != SCHEMA.get("d4_interfaces"):
        p.append("schema d4_interfaces != V3C canonical id set")
    ids = {r["interface_id"] for r in IFS}
    if ids != set(canon):
        p.append(f"interface spec id set mismatch: {sorted(ids ^ set(canon))}")
    for r in IFS:
        if canon.get(r["interface_id"]) != r["lookup_direction_v3c"]:
            p.append(f"{r['interface_id']}: lookup_direction diverges from the V3C canonical row")
        if r["owner"] != "RealVfsAdapter":
            p.append(f"{r['interface_id']}: owner must be RealVfsAdapter")
        if r["v3c_basis"] != r["interface_id"]:
            p.append(f"{r['interface_id']}: v3c_basis must equal the interface id")
    return p


# ----------------------------------------------------- C16 authority layers
@check("V3E-C16", "L0/L1/L2 separation: citations sanctioned; L2 rows claim no live spans")
def c16():
    p = []
    surface = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    sanctioned = {e["authority_id"] for grp in ("entry_points", "supporting_source_facts", "l0_facts")
                  for e in surface[grp] if e.get("authority_id")}
    survey = {f"V3E-SURVEY-{r['git_blob'][:8]}" for r in INV}
    v3d_survey = {f"V3D-SURVEY-{json.loads((VS / 'V3D/surfaces/V3D-SOURCE-INVENTORY.json')
                                           .read_text(encoding='utf-8'))['files'][i]['git_blob'][:8]}"
                  for i in range(17)}
    ign = {r["authority_id"] for r in csv.DictReader(open(V3C / "IGNORED-FIELDS.tsv"), delimiter="\t")}
    pattern = re.compile(TABLES["contracts/D4-ID-MAPPING-CATALOGUE.tsv"]["authority_pattern"])
    for table in (IDM, AGR):
        for r in table:
            a = r["source_authority"]
            for tok in a.split(";"):
                if not pattern.fullmatch(tok):
                    p.append(f"{r[list(r)[0]]}: authority form {tok!r}")
                elif tok.startswith("L1-") and tok not in sanctioned:
                    p.append(f"{r[list(r)[0]]}: unsanctioned L1 citation {tok}")
                elif tok.startswith("V3E-SURVEY-") and tok not in survey:
                    p.append(f"{r[list(r)[0]]}: unknown V3E survey id {tok}")
                elif tok.startswith("V3D-SURVEY-") and tok not in v3d_survey:
                    p.append(f"{r[list(r)[0]]}: unknown V3D survey id {tok}")
                elif tok.startswith("L2-IGNORED_FIELDS-") and tok not in ign:
                    p.append(f"{r[list(r)[0]]}: unsanctioned ignored-field id {tok}")
            is_l2 = a.split(";")[0].startswith("L2-")
            if r["authority_level"] == "L2" and not is_l2:
                p.append(f"{r[list(r)[0]]}: L2 row cites L1-family authority")
            if r["authority_level"] == "L1" and is_l2:
                p.append(f"{r[list(r)[0]]}: L1 row cites L2-family authority")
    span_rx = re.compile(r"\b[a-z_/]+\.rs:\d+")
    for name in ("contracts/D4-ID-MAPPING-CATALOGUE.tsv", "contracts/D4-ALLOCATION-GENERATION-RULES.tsv",
                 "contracts/D4-STALE-HANDLE-MAP.tsv", "contracts/D4-INTERFACE-SPEC.tsv"):
        for r in ROWS[name]:
            m = span_rx.search("\t".join(r.values()))
            if m:
                p.append(f"{name} {r[list(r)[0]]}: normative row claims live span {m.group(0)!r}")
    return p


# ------------------------------------------------- C17 deterministic tokens
@check("V3E-C17", "deterministic token form: keys, counterparts, substitutes")
def c17():
    p = []
    strict = re.compile(r"^(none|[a-z][a-z0-9_]*)( \([A-Za-z0-9_ /,:-]+\))?$")
    phrase = re.compile(r"^[a-z][a-z0-9_ ]*( \([A-Za-z0-9_ /,:-]+\))?$")
    for r in IDM:
        if not phrase.fullmatch(r["primary_key"]):
            p.append(f"{r['mapping_id']}: primary_key {r['primary_key']!r} not a deterministic token")
        if not strict.fullmatch(r["model_counterpart"]):
            p.append(f"{r['mapping_id']}: model_counterpart {r['model_counterpart']!r} not a deterministic token")
    for r in AGR:
        if not strict.fullmatch(r["deterministic_substitute"]):
            p.append(f"{r['rule_id']}: deterministic_substitute {r['deterministic_substitute']!r} not a token")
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


@check("V3E-C18", "no production implementation claims in normative artifacts")
def c18():
    p = []
    files = [ROOT / "contracts" / f for f in
             ("D4-ID-MAPPING-CATALOGUE.tsv", "D4-ALLOCATION-GENERATION-RULES.tsv",
              "D4-STALE-HANDLE-MAP.tsv", "D4-INTERFACE-SPEC.tsv")]
    files += [ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.tsv", ROOT / "D4-DECISION.tsv", ROOT / "README-V3E.md"]
    for path in files:
        text = path.read_text(encoding="utf-8")
        for rx, label in IMPL_PATTERNS:
            m = rx.search(text)
            if m:
                p.append(f"{path.name}: {label} near {m.group(0)!r}")
    return p


# ---------------------------------------------------------- C19 scope hygiene
@check("V3E-C19", "scope hygiene: no pycache/pyc, newline-terminated, no CRLF/trailing ws")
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
@check("V3E-C20", "decision integrity: D4 status coherent with gates; Plane B BLOCKED")
def c20():
    p = []
    rows = {r["decision_id"]: r for r in load_rows("D4-DECISION.tsv")}
    d4 = rows.get("D4-contract-definition")
    if not d4:
        return ["D4-contract-definition row missing"]
    if d4["value"] not in ("INCOMPLETE", "CONTRACT-COMPLETE"):
        p.append(f"D4 value {d4['value']!r}")
    gates_ok = all(ok for _cid, ok in RESULTS)      # C01..C19 recorded so far
    if d4["value"] == "CONTRACT-COMPLETE":
        if "20/20" not in d4["basis"] or "25/25" not in d4["basis"]:
            p.append("CONTRACT-COMPLETE basis lacks the 20/20 positive and 25/25 negative evidence markers")
        if not gates_ok:
            p.append("CONTRACT-COMPLETE declared while C01-C19 failing in this run")
    if rows.get("Plane-B", {}).get("value") != "BLOCKED":
        p.append("Plane B must remain BLOCKED (VAL-INV-005)")
    for key in ("D4-implementation", "V3-implementation"):
        if rows.get(key, {}).get("value") != "NOT AUTHORIZED":
            p.append(f"{key} must remain NOT AUTHORIZED")
    return p


def main() -> int:
    for fn in (c01, c02, c03, c04, c05, c06, c07, c08, c09, c10, c11, c12,
               c13, c14, c15, c16, c17, c18, c19, c20):
        fn()
    passed = sum(1 for _, ok in RESULTS if ok)
    total = len(RESULTS)
    print(f"V3E-VERIFY RESULT: {passed}/{total} {'PASS' if passed == total else 'FAIL'}")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
