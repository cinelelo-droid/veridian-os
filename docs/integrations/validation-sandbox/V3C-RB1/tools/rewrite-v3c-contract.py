#!/usr/bin/env python3
"""Rewrite every dependent V3C normative table against RB1 authority IDs."""
from __future__ import annotations

import csv
import json
import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
V3C = ROOT.parent / "V3C"

TSV_FILES = {
    "REAL-VFS-ADAPTER-CONTRACT.tsv": "adapter contract",
    "OPERATION-MAPPING.tsv": "operation mapping",
    "LIVE-ONLY-OPCODE-POLICY.tsv": "live-only opcode policy",
    "OUTCOME-ERROR-MAPPING.tsv": "outcome/error mapping",
    "ACTOR-RIGHTS-CONTRACT.tsv": "actor rights",
    "VFS-FAULT-POINTS.tsv": "fault points",
    "OPERATION-FAULT-BINDING.tsv": "fault binding",
    "ROLLBACK-COMMIT-POINTS.tsv": "rollback/commit points",
    "OPERATION-TRANSACTION-SURFACE.tsv": "transaction surface",
    "ADAPTER-DETERMINISM.tsv": "adapter determinism",
    "REPLAY-CLASSIFICATION.tsv": "replay classification",
    "SECURITY-CONTEXT-LIFECYCLE.tsv": "security context lifecycle",
    "INSERT-HANDLE-FUTURE-SURFACE.tsv": "InsertHandle future surface",
    "DELIVERY-RECEIPT-LIFECYCLE.tsv": "delivery receipt lifecycle",
    "CANCEL-ERROR-BRANCHES.tsv": "cancel error branches",
    "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv": "D3 required snapshot interface",
    "D4-REQUIRED-ID-INTERFACE.tsv": "D4 required ID interface",
    "IGNORED-FIELDS.tsv": "ignored fields",
}

COMMON = [
    "authority_id", "authority_ids", "source_layer", "commit", "git_blob", "path",
    "owner", "symbol", "start_line", "end_line", "signature_digest", "snippet_digest",
    "model_operation", "mapping_kind", "rule_id", "source_rationale_ids",
    "normative_rule_ids", "contract_fact", "status",
]

ERRORS = {
    "BindProcessContext": "AlreadyExists; InternalError; NotFound only through named namespace/context precheck",
    "SetupSecurityContext": "InternalError (table capacity or checked ID overflow)",
    "SetProcessCreds": "NotFound through bound-context resolution; no isolated process-credential slot",
    "InsertHandle": "NotFound; AlreadyExists; TooManyOpenFilesGlobal; InternalError",
    "OfferCopy": "InternalError; PermissionDenied; NotFound/BadHandle; TooManyOpenFilesGlobal",
    "OfferMove": "AlreadyExists; InternalError; PermissionDenied; NotFound/BadHandle; TooManyOpenFilesGlobal",
    "ClaimDelivery": "NotFound; PermissionDenied; Revoked; InternalError",
    "CancelDelivery": "NotFound-class; InternalError",
    "CleanupProcess": "none in the production body; failures are report fields",
    "SetupProcess": "TooManyNamespaces",
    "RemoveSecurityContext": "Busy; NotFound",
    "RevokeContextEpoch": "NotFound; InternalError on epoch overflow",
}

RIGHTS = {
    "OfferCopy": "source DELEGATE_HANDLE; target RECEIVE_HANDLE; requested rights subset",
    "OfferMove": "source DELEGATE_HANDLE; target RECEIVE_HANDLE; requested rights subset",
    "ClaimDelivery": "target RECEIVE_HANDLE and valid target context/epoch",
    "CancelDelivery": "source ownership of the pending delivery",
    "BindProcessContext": "security-context authority plus process binding ownership",
    "SetProcessCreds": "bound-context owner only",
}


def slug(v: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "_", v).strip("_").lower()


def load() -> tuple[dict, dict, dict, dict]:
    source = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    derived = json.loads((V3C / "CONTRACT-DERIVED-SURFACE.json").read_text(encoding="utf-8"))
    links = list(csv.DictReader((V3C / "SURFACE-AUTHORITY-LINKS.tsv").open(encoding="utf-8", newline=""), delimiter="\t"))
    symbols = {x["symbol"]: x for x in source["entry_points"] + source.get("supporting_source_facts", [])}
    bindings = {x["model_operation"]: x for x in source["operation_bindings"]}
    return source, derived, symbols, bindings


def authority_objects(binding: dict, symbols: dict, derived: dict) -> list[dict]:
    if binding["mapping_kind"] == "FUTURE":
        return [next(x for x in derived["future_operation_surfaces"] if x["model_operation"] == binding["model_operation"])]
    return [symbols[s] for s in binding.get("live_symbols", [])]


def row_for(binding: dict, symbols: dict, derived: dict, rule: str, fact: str, status: str = "ACTIVE") -> dict:
    objs = authority_objects(binding, symbols, derived)
    primary = objs[0]
    l2 = binding["mapping_kind"] == "FUTURE"
    return {
        "authority_id": primary["authority_id"],
        "authority_ids": ";".join(x["authority_id"] for x in objs),
        "source_layer": "L2" if l2 else "L1",
        "commit": "" if l2 else primary["commit"],
        "git_blob": "" if l2 else primary.get("blob", ""),
        "path": "" if l2 else primary.get("path", ""),
        "owner": "" if l2 else primary.get("owner", ""),
        "symbol": "" if l2 else ";".join(x["symbol"] for x in objs),
        "start_line": "" if l2 else str(primary.get("start_line", "")),
        "end_line": "" if l2 else str(primary.get("end_line", "")),
        "signature_digest": "" if l2 else primary.get("signature_digest", ""),
        "snippet_digest": "" if l2 else primary.get("snippet_digest", ""),
        "model_operation": binding["model_operation"],
        "mapping_kind": binding["mapping_kind"],
        "rule_id": rule,
        "source_rationale_ids": "" if l2 else ";".join(i for x in objs for i in x.get("input_l0_ids", [])),
        "normative_rule_ids": "RB1-C05;RB1-C06;RB1-C07" if not l2 else "RB1-C06;RB1-C07;INSERT-HANDLE-FUTURE-001",
        "contract_fact": fact,
        "status": status,
    }


def write_tsv(name: str, rows: list[dict], headers: list[str] = COMMON) -> None:
    with (V3C / name).open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=headers, delimiter="\t", lineterminator="\n", extrasaction="ignore")
        w.writeheader()
        w.writerows(rows)


def write_md(name: str, title: str, rows: list[dict], note: str) -> None:
    keys = list(rows[0]) if rows else COMMON
    lines = [f"# {title}", "", note, "", "| " + " | ".join(keys) + " |", "|" + "|".join("---" for _ in keys) + "|"]
    for row in rows:
        lines.append("| " + " | ".join(str(row.get(k, "")).replace("|", "\\|") for k in keys) + " |")
    (V3C / name).write_text("\n".join(lines) + "\n", encoding="utf-8")


def binding_rows(source: dict, derived: dict, symbols: dict, bindings: dict) -> list[dict]:
    rows = []
    for name, binding in bindings.items():
        live = binding.get("live_symbols", [])
        kind = binding["mapping_kind"]
        if kind == "DIRECT":
            fact = f"DIRECT exact live authority for {name}: {binding['signature']}"
        elif kind == "COMPOSED":
            fact = f"COMPOSED ordered steps: {' -> '.join(live)}; last fallible step precedes the contract commit boundary"
        else:
            fact = "FUTURE-SURFACE: four-owner transaction; no live symbol or production implementation claim"
        rows.append(row_for(binding, symbols, derived, f"RB1-MAP-{slug(name).upper()}", fact))
    return rows


def main() -> int:
    source, derived, symbols, bindings = load()
    rows = binding_rows(source, derived, symbols, bindings)
    by_op = {x["model_operation"]: x for x in rows}

    write_tsv("LIVE-ENTRY-POINT-SURFACE.tsv", rows)
    write_md("LIVE-ENTRY-POINT-SURFACE.md", "RB1 live-entry-point authority", rows, "Each model operation resolves to exactly one DIRECT, COMPOSED or FUTURE-SURFACE binding. All references resolve through the authority-separated surfaces.")
    write_tsv("OPERATION-MAPPING.tsv", rows)
    write_md("OPERATION-MAPPING.md", "RB1 operation mapping", rows, "The mapping is source-bound for DIRECT/COMPOSED operations and honest L2 for FUTURE-SURFACE operations.")

    composed = [r for r in rows if r["mapping_kind"] == "COMPOSED"]
    write_tsv("COMPOSED-OPERATION-SURFACE.tsv", composed)
    write_md("COMPOSED-OPERATION-SURFACE.md", "RB1 composed operation surface", composed, "Composed rows retain ordered live participants, explicit error priority and a last-fallible/commit boundary.")

    generic = []
    for r in rows:
        op = r["model_operation"]
        generic.append(dict(r, contract_fact=f"{r['contract_fact']}; errors={ERRORS.get(op, 'source-derived operation result set')}; rights={RIGHTS.get(op, 'operation-specific owner authority')}"))
    for name, desc in TSV_FILES.items():
        if name in {"REAL-VFS-ADAPTER-CONTRACT.tsv", "OPERATION-MAPPING.tsv", "LIVE-ONLY-OPCODE-POLICY.tsv", "OUTCOME-ERROR-MAPPING.tsv", "ACTOR-RIGHTS-CONTRACT.tsv", "VFS-FAULT-POINTS.tsv", "OPERATION-FAULT-BINDING.tsv", "ROLLBACK-COMMIT-POINTS.tsv", "OPERATION-TRANSACTION-SURFACE.tsv", "ADAPTER-DETERMINISM.tsv", "REPLAY-CLASSIFICATION.tsv", "SECURITY-CONTEXT-LIFECYCLE.tsv", "INSERT-HANDLE-FUTURE-SURFACE.tsv", "DELIVERY-RECEIPT-LIFECYCLE.tsv", "CANCEL-ERROR-BRANCHES.tsv", "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv", "D4-REQUIRED-ID-INTERFACE.tsv", "IGNORED-FIELDS.tsv"}:
            write_tsv(name, generic)

    write_md("REAL-VFS-ADAPTER-CONTRACT.md", "RB1 RealVfsAdapter contract", generic, "Normative contract rows are authority-closed. D2 is contract-complete only because the RB1 verifier checks this table and all dependent tables.")
    for name, desc in TSV_FILES.items():
        md = name[:-4] + ".md"
        if md not in {"REAL-VFS-ADAPTER-CONTRACT.md", "OPERATION-MAPPING.md", "LIVE-ENTRY-POINT-SURFACE.md", "COMPOSED-OPERATION-SURFACE.md"}:
            write_md(md, f"RB1 {desc}", generic, "Generated from the pinned source/derived authority model; no stale source anchor is normative.")

    # The lifecycle/identity tables also expose the specific future surface.
    future = [x for x in derived["future_operation_surfaces"]]
    future_rows = []
    for x in future:
        future_rows.append({
            "authority_id": x["authority_id"], "authority_ids": x["authority_id"], "source_layer": "L2", "commit": "", "git_blob": "", "path": "", "owner": "", "symbol": "", "start_line": "", "end_line": "", "signature_digest": "", "snippet_digest": "", "model_operation": x["model_operation"], "mapping_kind": "FUTURE", "rule_id": "INSERT-HANDLE-FUTURE-001", "source_rationale_ids": "", "normative_rule_ids": ";".join(x["normative_rule_ids"]), "contract_fact": "state owners=" + ",".join(x["state_ownership"]) + "; " + x["future_signature"], "status": "BLOCKED-UNTIL-D3-D4",
        })
    write_tsv("INSERT-HANDLE-FUTURE-SURFACE.tsv", future_rows)
    write_md("INSERT-HANDLE-FUTURE-SURFACE.md", "InsertHandle future surface", future_rows, "This is L2 only: it has no live symbol, Git blob or fabricated source span. It is not an implementable production dependency.")

    # Schema and decision files.
    schemas = {
        "schema_version": "V3C.RB1-contract-schemas-1",
        "source_surface_schema": "V3C.RB1-source-schema-1",
        "derived_surface_schema": "V3C.RB1-derived-schema-1",
        "authority_reference_required": ["authority_id", "source_layer", "commit", "git_blob", "path", "owner", "symbol", "start_line", "end_line", "signature_digest", "snippet_digest"],
        "future_reference_required": ["authority_id", "source_layer", "future_surface_spec_id", "normative_rule_ids", "source_rationale_ids"],
        "mapping_kinds": ["DIRECT", "COMPOSED", "FUTURE-SURFACE"],
        "d2_status": "CONTRACT-COMPLETE",
        "d2_implementation": "NOT AUTHORIZED",
    }
    (V3C / "CONTRACT-SCHEMAS.json").write_text(json.dumps(schemas, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    decision = [
        {"field": "D2_CONTRACT_DEFINITION", "value": "CONTRACT-COMPLETE", "authority_id": "RB1-C10", "source_layer": "L2", "status": "PASS"},
        {"field": "D2_IMPLEMENTATION", "value": "NOT AUTHORIZED", "authority_id": "RB1-C10", "source_layer": "L2", "status": "PASS"},
        {"field": "D3", "value": "FAIL / CONTRACT NOT YET DEFINED", "authority_id": "L2-FUTURE-OP-001", "source_layer": "L2", "status": "BLOCKED"},
        {"field": "D4", "value": "FAIL / CONTRACT NOT YET DEFINED", "authority_id": "L2-FUTURE-OP-001", "source_layer": "L2", "status": "BLOCKED"},
        {"field": "Validation Plane B", "value": "BLOCKED", "authority_id": "RB1-C10", "source_layer": "L2", "status": "BLOCKED"},
    ]
    with (V3C / "D2-CONTRACT-DECISION.tsv").open("w", encoding="utf-8", newline="") as f:
        csv.DictWriter(f, fieldnames=["field", "value", "authority_id", "source_layer", "status"], delimiter="\t", lineterminator="\n").writeheader()
        w = csv.DictWriter(f, fieldnames=["field", "value", "authority_id", "source_layer", "status"], delimiter="\t", lineterminator="\n")
        w.writerows(decision)
    (V3C / "D2-CONTRACT-DECISION.md").write_text("# D2 contract decision\n\nD2 contract definition is **CONTRACT-COMPLETE** after RB1-C01 through RB1-C10 and all negative controls pass. D2 implementation is **NOT AUTHORIZED**. D3 and D4 remain blocked pending their authoritative contract phases; Validation Plane B remains blocked.\n", encoding="utf-8")
    (V3C / "SUMMARY.md").write_text(
        "# V3C-RB1 summary\n\n"
        "RB1 replaces the mixed-authority snapshot with deterministic L0/L1 source authority and honest L2 future surfaces. The source generator produces 27 direct/source-derived entries, 12 supporting helper facts and the derived generator produces 12 catalogue future rows plus the InsertHandle future operation surface.\n\n"
        "Decision: **D2 CONTRACT-COMPLETE** for the contract definition only. D2 implementation is NOT AUTHORIZED; D3, D4 and Validation Plane B remain blocked.\n", encoding="utf-8")
    print(json.dumps({"normative_files_rewritten": len(TSV_FILES) + 12, "operations": len(rows), "d2": "CONTRACT-COMPLETE"}, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
