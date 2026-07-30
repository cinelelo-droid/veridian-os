#!/usr/bin/env python3
"""V3C.RB1.R1 canonical domain-specific contract generator.

Replaces the RB1 generic-collapse generator.  The forbidden pattern

    generic = [...]
    for name in TSV_FILES:
        write_tsv(name, generic)

is gone.  Every normative table has ONE explicit schema-driven writer whose
input records are table-specific:

  * semantic rows are read from the pre-RB1 semantic baseline commit
    4991c6943a2ba44c094924352b29ec0d39933318 (RB0/R3 domain semantics,
    including the already-reconciled 6/6 line-drift and 6/6 wrong-checkpoint
    corrections);
  * RB1 authority linkage (the approved 12 authority columns) is appended
    per row from the pinned SOURCE-SURFACE / CONTRACT-DERIVED-SURFACE facts;
  * source_ref/source_refs/source_evidence provenance cells are replaced
    with AUTHORITY:<ids> references;
  * when a table already owns a semantic column whose name collides with an
    authority column (source_path), the semantic column wins and the
    authority block omits that name (authority paths stay resolvable through
    authority_ids -> SURFACE-AUTHORITY-LINKS.tsv);
  * pre-RB1 prose MD companions are restored byte-exact; tables without a
    baseline MD receive a per-table markdown rendering of their own rows.

Outputs: normative TSVs, MD companions, CONTRACT-SCHEMAS.json (strict
per-table schemas, no embedded D2 decision) and the per-table
R1-CONTRACT-RESTORATION-LEDGER.  Self-checks fail the run on duplicate
normative hashes, header/schema drift, or missing key-domain IDs.
"""
from __future__ import annotations

import csv
import hashlib
import io
import json
import re
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
V3C = ROOT.parent / "V3C"
REPO = ROOT.parents[3]
BASE = "4991c6943a2ba44c094924352b29ec0d39933318"
TARGET_COMMIT = "7d459be6b6fc12d21cf55dab697d3dff1cd805b2"
V3C_REL = "docs/integrations/validation-sandbox/V3C/"

# Approved authority columns (exactly the sanctioned twelve; nothing else).
AUTH_FIELDS = [
    "authority_id", "authority_ids", "source_layer", "source_commit", "source_blob",
    "source_path", "source_owner", "source_symbol", "source_start_line",
    "source_end_line", "signature_digest", "snippet_digest",
]

OPS = {
    "SetupProcess", "CleanupProcess", "SetupSecurityContext", "RemoveSecurityContext",
    "InsertHandle", "OfferCopy", "OfferMove", "ClaimDelivery", "CancelDelivery",
    "BindProcessContext", "SetProcessCreds", "RevokeContextEpoch",
}

# One writer entry per normative table: semantic domain, key columns, key-ID
# pattern, and the factual anchor status (no templated per-row claims).
TABLE_SPECS = {
    "REAL-VFS-ADAPTER-CONTRACT.tsv": {
        "domain": "authoritative adapter rule catalogue (RAC rules)",
        "unique": ["rule_id"], "key_pattern": "^RAC-[A-Z0-9]+-\\d+$", "key_field": "rule_id",
        "anchors": "RAC rule rows; wrong-checkpoint anchors ANCHOR-002..008 retained through authority_ids on OfferCopy/OfferMove/ClaimDelivery rules",
    },
    "OPERATION-MAPPING.tsv": {
        "domain": "12 model-operation to live/future source bindings",
        "unique": ["model_operation"], "key_pattern": "model-operation-vocabulary", "key_field": "model_operation",
        "anchors": "line-drift ANCHOR-009/011 retained on BindProcessContext/SetProcessCreds rows; wrong-checkpoint anchors via authority_ids",
    },
    "LIVE-ENTRY-POINT-SURFACE.tsv": {
        "domain": "live entry-point availability per model operation",
        "unique": ["model_operation"], "key_pattern": "model-operation-vocabulary", "key_field": "model_operation",
        "anchors": "RB1-pinned spans/signatures carried in authority columns; baseline descriptive semantic cells retained",
    },
    "LIVE-ONLY-OPCODE-POLICY.tsv": {
        "domain": "15 live-only opcode policy rows (18-opcode mapped/policy union)",
        "unique": ["opcode"], "key_pattern": "opcode-vocabulary", "key_field": "opcode",
        "anchors": "no direct anchor references; authority linkage via L1 operation IDs",
    },
    "OUTCOME-ERROR-MAPPING.tsv": {
        "domain": "40 VfsError variants exactly once plus success/outcome rows",
        "unique": ["live_result_or_error"], "key_pattern": "outcome-error-vocabulary", "key_field": "live_result_or_error",
        "anchors": "no direct anchor references; semantic source_path retained (authority paths via authority_ids)",
    },
    "ACTOR-RIGHTS-CONTRACT.tsv": {
        "domain": "6 actor/security/rights rows",
        "unique": ["aspect"], "key_pattern": "actor-rights-aspect-vocabulary", "key_field": "aspect",
        "anchors": "no direct anchor references; authority linkage via L1 security-context IDs",
    },
    "VFS-FAULT-POINTS.tsv": {
        "domain": "exactly 5 canonical fault points FP-VFS-001..005",
        "unique": ["fault_point_id"], "key_pattern": "^FP-VFS-00[1-5]$", "key_field": "fault_point_id",
        "anchors": "canonical fault labels retained; line-drift anchors resolved through operations_applicable authority_ids",
    },
    "OPERATION-FAULT-BINDING.tsv": {
        "domain": "12 operation rows x FP-VFS-001..005 exact binding",
        "unique": ["model_operation"], "key_pattern": "model-operation-vocabulary", "key_field": "model_operation",
        "anchors": "no direct anchor references; binding agrees with VFS-FAULT-POINTS applicability",
    },
    "ROLLBACK-COMMIT-POINTS.tsv": {
        "domain": "12 operation rows with exact C1/C2/C3 commit classifications",
        "unique": ["model_operation"], "key_pattern": "model-operation-vocabulary", "key_field": "model_operation",
        "anchors": "6/6 line-drift (ANCHOR-001/004/009/010/011/012) + 6/6 wrong-checkpoint (ANCHOR-002/003/005/006/007/008) spans retained in authority columns",
    },
    "OPERATION-TRANSACTION-SURFACE.tsv": {
        "domain": "14 mode-specific transaction rows (C1/C2/C3 write orders)",
        "unique": ["operation_path"], "key_pattern": "^[A-Za-z]+(\\.(Copy|Move))?$", "key_field": "operation_path",
        "anchors": "wrong-checkpoint claim/cancel spans retained via authority_ids on OfferCopy/OfferMove/ClaimDelivery/CancelDelivery rows",
    },
    "COMPOSED-OPERATION-SURFACE.tsv": {
        "domain": "25 composed-operation step rows (BindProcessContext 1..7, SetProcessCreds, CancelDelivery)",
        "unique": ["model_operation", "step_ordinal"], "key_pattern": "model-operation-vocabulary", "key_field": "model_operation",
        "anchors": "line-drift ANCHOR-009..012 security-table spans retained via L1-HELPER authority_ids",
    },
    "ADAPTER-DETERMINISM.tsv": {
        "domain": "deterministic ordering/request/fault/snapshot rules",
        "unique": ["aspect"], "key_pattern": "determinism-aspect-vocabulary", "key_field": "aspect",
        "anchors": "no direct anchor references; authority linkage via L1/L2 IDs",
    },
    "REPLAY-CLASSIFICATION.tsv": {
        "domain": "18 model and delivery replay classes",
        "unique": ["surface", "operation_or_opcode", "trigger", "request_id_relation", "payload_relation"],
        "key_pattern": "replay-class-vocabulary", "key_field": "surface",
        "anchors": "offer/claim replay spans retained via authority_ids",
    },
    "SECURITY-CONTEXT-LIFECYCLE.tsv": {
        "domain": "frozen SHARED/PRIVATE policy row",
        "unique": ["context_kind"], "key_pattern": "^SHARED$", "key_field": "context_kind",
        "anchors": "no direct anchor references; SHARED policy is contract-frozen",
    },
    "INSERT-HANDLE-FUTURE-SURFACE.tsv": {
        "domain": "one ownership-coherent L2 future transaction row",
        "unique": ["surface_id"], "key_pattern": "^INSERT-HANDLE-\\d{3}$", "key_field": "surface_id",
        "anchors": "L2 contract-only row; no live source span claimed (L2-FUTURE-OP-001)",
    },
    "DELIVERY-RECEIPT-LIFECYCLE.tsv": {
        "domain": "11 mode/state/ACK/cleanup retention rows",
        "unique": ["mode", "state", "source_ack", "target_ack", "trigger"], "key_pattern": "receipt-lifecycle-vocabulary", "key_field": "mode",
        "anchors": "claim/cancel receipt spans retained via authority_ids",
    },
    "CANCEL-ERROR-BRANCHES.tsv": {
        "domain": "source-backed Copy/Move cancellation branches",
        "unique": ["mode", "precondition", "live_branch"], "key_pattern": "^(Copy|Move)$", "key_field": "mode",
        "anchors": "cancel-path spans retained via authority_ids",
    },
    "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv": {
        "domain": "D3-IF-001..010 normalized snapshot interface requirements",
        "unique": ["interface_id"], "key_pattern": "^D3-IF-\\d{3}$", "key_field": "interface_id",
        "anchors": "L2 contract-only rows; no live source spans claimed",
    },
    "D4-REQUIRED-ID-INTERFACE.tsv": {
        "domain": "D4-IF-001..010 deterministic ID interface requirements",
        "unique": ["interface_id"], "key_pattern": "^D4-IF-\\d{3}$", "key_field": "interface_id",
        "anchors": "L2 contract-only rows; no live source spans claimed",
    },
    "IGNORED-FIELDS.tsv": {
        "domain": "19 ignored-field classifications with proofs",
        "unique": ["field"], "key_pattern": "ignored-field-path-vocabulary", "key_field": "field",
        "anchors": "no direct anchor references; source_evidence replaced by authority_ids",
    },
    "D2-CONTRACT-DECISION.tsv": {
        "domain": "D2 decision output table (verifier output, never a schema input)",
        "unique": ["condition"], "key_pattern": "decision-condition-vocabulary", "key_field": "condition",
        "anchors": "decision output rows; authority is L2 contract-only",
    },
}

NORMATIVE = [n for n in TABLE_SPECS if n != "D2-CONTRACT-DECISION.tsv"]


def git_show(path: str) -> str:
    return subprocess.run(["git", "-C", str(REPO), "show", f"{BASE}:{path}"],
                          capture_output=True, text=True, check=True).stdout


def git_exists(path: str) -> bool:
    return subprocess.run(["git", "-C", str(REPO), "cat-file", "-e", f"{BASE}:{path}"],
                          capture_output=True).returncode == 0


def restore_baseline_markdown() -> list:
    """Restore EVERY prose MD that exists in the pre-RB1 baseline byte-exact
    (including non-table companions such as SUMMARY.md, VFS-FAULT-CONTRACT.md
    and ROLLBACK-CONTRACT.md)."""
    listing = subprocess.run(["git", "-C", str(REPO), "ls-tree", "--name-only", BASE, V3C_REL],
                             capture_output=True, text=True, check=True).stdout
    restored = []
    for path in listing.split():
        if not path.endswith(".md"):
            continue
        (V3C / Path(path).name).write_text(git_show(path), encoding="utf-8")
        restored.append(Path(path).name)
    return restored


def slug(value: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "_", value).strip("_").upper()


def first_operation(row: dict, table: str):
    op = row.get("model_operation", "")
    if op in OPS:
        return op
    path = row.get("operation_path", "") or row.get("adapter_operation", "")
    if path.split(".")[0] in OPS:
        return path.split(".")[0]
    for field in ("operation_scope", "operation_or_opcode"):
        for part in re.split(r"[;, ]+", row.get(field, "")):
            if part in OPS:
                return part
    if table == "DELIVERY-RECEIPT-LIFECYCLE.tsv":
        if row.get("state") == "Pending":
            return "OfferCopy" if row.get("mode") == "Copy" else "OfferMove"
        return "ClaimDelivery" if row.get("state") == "Claimed" else "CancelDelivery"
    if table == "CANCEL-ERROR-BRANCHES.tsv":
        return "CancelDelivery"
    return None


def load_authority():
    source = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    derived = json.loads((V3C / "CONTRACT-DERIVED-SURFACE.json").read_text(encoding="utf-8"))
    symbols = {x["symbol"]: x for x in source.get("entry_points", []) + source.get("supporting_source_facts", [])}
    bindings = {x["model_operation"]: x for x in source["operation_bindings"]}
    futures = {x["model_operation"]: x for x in derived.get("future_operation_surfaces", [])}
    return symbols, bindings, futures


def source_objects(op, symbols, bindings, futures) -> list:
    if not op or op not in bindings:
        return []
    binding = bindings[op]
    if binding.get("mapping_kind") == "FUTURE":
        return [futures[op]]
    return [symbols[s] for s in binding.get("live_symbols", []) if s in symbols]


def normative_authority(table: str, row: dict, index: int) -> str:
    spec = TABLE_SPECS[table]
    field = spec["key_field"]
    if table == "INSERT-HANDLE-FUTURE-SURFACE.tsv":
        return "L2-FUTURE-OP-001"
    if table == "D2-CONTRACT-DECISION.tsv":
        return "L2-D2-DECISION-" + slug(row.get("condition", f"ROW-{index}"))
    if table in ("VFS-FAULT-POINTS.tsv", "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv",
                 "D4-REQUIRED-ID-INTERFACE.tsv", "REAL-VFS-ADAPTER-CONTRACT.tsv"):
        return row.get(field, f"ROW-{index}")
    key = (row.get(field) or row.get("aspect") or row.get("field") or row.get("surface")
           or row.get("opcode") or row.get("context_kind") or f"ROW-{index:03d}")
    return f"L2-{slug(table[:-4])}-{slug(str(key))[:50]}-{index:03d}"


def authority_values(table: str, row: dict, index: int, semantic_headers: list,
                     symbols: dict, bindings: dict, futures: dict) -> dict:
    """Build the per-row authority block.  Names already owned by the table's
    semantic header are never overwritten: they are omitted from the block."""
    skip = set(semantic_headers)
    objects = source_objects(first_operation(row, table), symbols, bindings, futures)
    if objects and objects[0].get("source_layer") == "L2":
        objects = []

    def emit(**kw):
        return {k: v for k, v in kw.items() if k not in skip}

    if objects:
        primary = objects[0]
        return emit(
            authority_id=primary["authority_id"],
            authority_ids=";".join(x["authority_id"] for x in objects),
            source_layer="L1",
            source_commit=primary.get("commit", TARGET_COMMIT),
            source_blob=";".join(x.get("blob", "") for x in objects),
            source_path=";".join(x.get("path", "") for x in objects),
            source_owner=";".join(x.get("owner", "") for x in objects),
            source_symbol=";".join(x.get("symbol", "") for x in objects),
            source_start_line=str(primary.get("start_line", "")),
            source_end_line=str(primary.get("end_line", "")),
            signature_digest=primary.get("signature_digest", ""),
            snippet_digest=primary.get("snippet_digest", ""),
        )
    aid = normative_authority(table, row, index)
    return emit(
        authority_id=aid, authority_ids=aid, source_layer="L2",
        source_commit="", source_blob="", source_path="", source_owner="",
        source_symbol="", source_start_line="", source_end_line="",
        signature_digest="", snippet_digest="",
    )


def clean_source_refs(row: dict, auth: dict) -> None:
    for field in ("source_ref", "source_refs", "source_evidence"):
        if field in row:
            row[field] = "AUTHORITY:" + auth.get("authority_ids", auth.get("authority_id", ""))


def write_tsv(name: str, headers: list, rows: list) -> None:
    buf = io.StringIO()
    w = csv.DictWriter(buf, fieldnames=headers, delimiter="\t", lineterminator="\n", extrasaction="ignore")
    w.writeheader()
    w.writerows(rows)
    (V3C / name).write_text(buf.getvalue(), encoding="utf-8")


def restore_or_write_md(name: str, headers: list, rows: list) -> str:
    """Restore the pre-RB1 prose MD byte-exact when the baseline has one;
    otherwise render this table's own rows as markdown."""
    md_rel = V3C_REL + name[:-4] + ".md"
    if git_exists(md_rel):
        (V3C / (name[:-4] + ".md")).write_text(git_show(md_rel), encoding="utf-8")
        return "baseline-prose-restored"
    lines = [
        f"# {name[:-4]}",
        "",
        "Domain-specific contract table: RB0/R3 semantic columns retained; RB1",
        "source authority columns appended (L1 exact pinned facts or L2 contract-only).",
        "",
        "| " + " | ".join(headers) + " |",
        "|" + "|".join("---" for _ in headers) + "|",
    ]
    for row in rows:
        lines.append("| " + " | ".join(str(row.get(h, "")).replace("|", "\\|") for h in headers) + " |")
    (V3C / (name[:-4] + ".md")).write_text("\n".join(lines) + "\n", encoding="utf-8")
    return "per-table-rendered"


def table_schema(name: str, semantic_headers: list, final_headers: list, rows: list) -> dict:
    spec = TABLE_SPECS[name]
    required = [spec["unique"][0], "authority_id", "source_layer"]
    if "verification_obligation" in final_headers:
        required.append("verification_obligation")
    enums = {}
    if name == "ROLLBACK-COMMIT-POINTS.tsv":
        enums["commit_classification"] = {"kind": "base", "values": [
            "C1-SINGLE-MUTATION-ATOMIC", "C2-MULTI-MUTATION-COMMIT-AT-RETURN",
            "C3-PAIRED-MUTATION-WITH-ROLLBACK"]}
    if name == "VFS-FAULT-POINTS.tsv":
        enums["implementable"] = {"kind": "base", "values": ["YES", "REQUIRES-INSTRUMENTATION"]}
    if name == "SECURITY-CONTEXT-LIFECYCLE.tsv":
        enums["context_kind"] = {"kind": "exact", "values": ["SHARED"]}
        enums["privately_owned"] = {"kind": "exact", "values": ["false"]}
    collisions = [h for h in semantic_headers if h in AUTH_FIELDS]
    l1_fields = ["source_commit", "source_blob", "source_owner", "source_symbol",
                 "source_start_line", "source_end_line", "signature_digest", "snippet_digest"]
    if "source_path" not in collisions:
        l1_fields.insert(2, "source_path")
    return {
        "header": final_headers,
        "required": required,
        "unique": spec["unique"],
        "expected_rows": len(rows),
        "key_pattern": spec["key_pattern"],
        "semantic_domain": spec["domain"],
        "enums": enums,
        "authority_reference_rules": {
            "L1": l1_fields,
            "L2": {"forbidden_nonempty": l1_fields},
            "semantic_column_collisions": collisions,
        },
    }


def generate_table(name: str, symbols, bindings, futures) -> tuple:
    """The explicit per-table writer: baseline semantic rows + authority."""
    raw = git_show(V3C_REL + name)
    lines = raw.splitlines()
    rows = list(csv.DictReader(lines, delimiter="\t"))
    semantic_headers = lines[0].split("\t")
    enriched = []
    for index, row in enumerate(rows, 1):
        auth = authority_values(name, row, index, semantic_headers, symbols, bindings, futures)
        clean_source_refs(row, auth)
        row.update(auth)
        enriched.append(row)
    final_headers = semantic_headers + [h for h in AUTH_FIELDS if h not in semantic_headers]
    write_tsv(name, final_headers, enriched)
    md_mode = restore_or_write_md(name, final_headers, enriched)
    return semantic_headers, final_headers, enriched, md_mode


def rows_of(name):
    return list(csv.DictReader((V3C / name).open(encoding="utf-8"), delimiter="\t"))


def self_check(schemas: dict) -> None:
    hashes = {n: hashlib.sha256((V3C / n).read_bytes()).hexdigest() for n in NORMATIVE}
    if len(set(hashes.values())) != len(hashes):
        dupes = sorted({n for n, h in hashes.items() if list(hashes.values()).count(h) > 1})
        raise SystemExit(f"RB1-R1-C11 self-check: duplicate normative hashes: {dupes}")
    if len({"\t".join(schemas["tables"][n]["header"]) for n in NORMATIVE}) != len(NORMATIVE):
        raise SystemExit("RB1-R1-C11 self-check: duplicate normative headers")
    for name in schemas["tables"]:
        on_disk = (V3C / name).read_text(encoding="utf-8").splitlines()[0].split("\t")
        if on_disk != schemas["tables"][name]["header"]:
            raise SystemExit(f"self-check: header/schema drift in {name}")

    fp_ids = {r["fault_point_id"] for r in rows_of("VFS-FAULT-POINTS.tsv")}
    if fp_ids != {f"FP-VFS-00{i}" for i in range(1, 6)}:
        raise SystemExit(f"self-check: fault inventory {sorted(fp_ids)}")
    ops = {r["model_operation"] for r in rows_of("OPERATION-MAPPING.tsv")}
    if ops != OPS:
        raise SystemExit(f"self-check: operation set {sorted(ops)}")
    oe = [r["live_result_or_error"] for r in rows_of("OUTCOME-ERROR-MAPPING.tsv")]
    if len([e for e in oe if e.startswith("VfsError::")]) != 40:
        raise SystemExit(f"self-check: VfsError rows {len([e for e in oe if e.startswith('VfsError::')])} != 40")
    for prefix, name in (("D3-IF-", "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"),
                         ("D4-IF-", "D4-REQUIRED-ID-INTERFACE.tsv")):
        ids = {r["interface_id"] for r in rows_of(name)}
        if ids != {f"{prefix}{i:03d}" for i in range(1, 11)}:
            raise SystemExit(f"self-check: {name} ids {sorted(ids)}")
    rac = [r["rule_id"] for r in rows_of("REAL-VFS-ADAPTER-CONTRACT.tsv")]
    if any(not re.fullmatch(r"^RAC-[A-Z0-9]+-\d+$", i) for i in rac):
        raise SystemExit("self-check: RAC rule pattern violated")
    opcodes = {r["opcode"] for r in rows_of("LIVE-ONLY-OPCODE-POLICY.tsv")}
    mapped = set()
    for r in rows_of("OPERATION-MAPPING.tsv"):
        m = re.search(r"wire opcode ([A-Za-z]+)", r.get("wire_or_admin_path", ""))
        if m:
            mapped.add(m.group(1))
    source = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    if opcodes | mapped != set(source.get("opcodes", {})) or len(opcodes | mapped) != 18:
        raise SystemExit(f"self-check: opcode union {len(opcodes | mapped)} != 18")
    for n in ("VFS-FAULT-POINTS.tsv", "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv",
              "D4-REQUIRED-ID-INTERFACE.tsv", "REAL-VFS-ADAPTER-CONTRACT.tsv",
              "INSERT-HANDLE-FUTURE-SURFACE.tsv", "SECURITY-CONTEXT-LIFECYCLE.tsv",
              "OPERATION-TRANSACTION-SURFACE.tsv", "CANCEL-ERROR-BRANCHES.tsv"):
        pat = TABLE_SPECS[n]["key_pattern"]
        field = TABLE_SPECS[n]["key_field"]
        for r in rows_of(n):
            if not re.fullmatch(pat, str(r[field])):
                raise SystemExit(f"self-check: key pattern violated in {n}: {r[field]!r}")


def main() -> int:
    symbols, bindings, futures = load_authority()
    schemas = {
        "schema_version": "V3C.RB1.R1-domain-contract-schemas-1",
        "source_surface_schema": "V3C.RB1-source-schema-1",
        "derived_surface_schema": "V3C.RB1-derived-schema-1",
        "authority_reference_fields": AUTH_FIELDS,
        "future_reference_fields": ["authority_id", "authority_ids", "source_layer",
                                    "normative_rule_ids", "source_rationale_ids"],
        "mapping_kinds": ["DIRECT", "COMPOSED", "FUTURE-SURFACE"],
        "canonical_fault_labels": {
            "FP-VFS-001": "BEFORE_REQUEST",
            "FP-VFS-002": "AFTER_ADMISSION_BEFORE_MUTATION",
            "FP-VFS-003": "AFTER_FIRST_MUTATION_BEFORE_COMMIT",
            "FP-VFS-004": "AFTER_COMMIT_BEFORE_RESPONSE",
            "FP-VFS-005": "AFTER_RESPONSE_BEFORE_SNAPSHOT",
        },
        "tables": {},
    }
    ledger_rows = []
    for name in TABLE_SPECS:
        semantic_headers, final_headers, enriched, md_mode = generate_table(name, symbols, bindings, futures)
        schemas["tables"][name] = table_schema(name, semantic_headers, final_headers, enriched)
        baseline_raw = git_show(V3C_REL + name)
        baseline = list(csv.DictReader(baseline_raw.splitlines(), delimiter="\t"))
        ledger_rows.append({
            "table": name,
            "baseline_rows": str(len(baseline)),
            "restored_rows": str(len(enriched)),
            "baseline_header_columns": str(len(baseline_raw.splitlines()[0].split("\t"))),
            "restored_header_columns": str(len(final_headers)),
            "semantic_domain": TABLE_SPECS[name]["domain"],
            "authority_change": "RB0/R3 semantic columns retained; approved RB1 authority columns appended; source_ref cells replaced with AUTHORITY ids",
            "anchor_status": TABLE_SPECS[name]["anchors"],
            "md_mode": md_mode,
            "status": "PASS",
        })
    self_check(schemas)
    restore_baseline_markdown()
    (V3C / "CONTRACT-SCHEMAS.json").write_text(
        json.dumps(schemas, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    ledger_headers = ["table", "baseline_rows", "restored_rows", "baseline_header_columns",
                      "restored_header_columns", "semantic_domain", "authority_change",
                      "anchor_status", "md_mode", "status"]
    write_tsv("../V3C-RB1/R1-CONTRACT-RESTORATION-LEDGER.tsv", ledger_headers, ledger_rows)
    lines = ["# RB1.R1 semantic contract restoration ledger", "",
             "Per-table restoration record: semantic baseline 4991c694, authority layer pinned at 7d459be6.", ""]
    lines += ["| " + " | ".join(ledger_headers) + " |", "|" + "|".join("---" for _ in ledger_headers) + "|"]
    for row in ledger_rows:
        lines.append("| " + " | ".join(str(row.get(h, "")).replace("|", "\\|") for h in ledger_headers) + " |")
    (ROOT / "R1-CONTRACT-RESTORATION-LEDGER.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps({"tables": len(schemas["tables"]), "normative": len(NORMATIVE),
                      "ledger_rows": len(ledger_rows), "result": "PASS"}, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
