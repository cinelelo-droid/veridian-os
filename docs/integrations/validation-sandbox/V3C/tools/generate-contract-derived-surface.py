#!/usr/bin/env python3
"""Deterministically generate the RB1 authority-separated V3C surfaces.

The extractor is the only component that reads pinned Git objects.  This
orchestrator consumes that freshly generated temporary result, separates the
27 direct/source-derived catalogue rows from the 12 helper facts, and emits
the 12 honest L2 future surfaces plus the authority links and schemas.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path


GENERATOR_VERSION = "V3C.RB1.GEN-1"
EXPECTED_DIRECT = 27
EXPECTED_HELPERS = 12


def run(cmd: list[str], check: bool = True) -> str:
    p = subprocess.run(cmd, capture_output=True, text=True)
    if check and p.returncode:
        raise SystemExit(f"command failed ({p.returncode}): {' '.join(cmd)}\n{p.stdout}{p.stderr}")
    return p.stdout


def git(repo: Path, *args: str) -> str:
    return run(["git", "-C", str(repo), *args]).strip()


def sha_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha_text(text: str) -> str:
    return sha_bytes(text.encode("utf-8"))


def write_json(path: Path, value: object) -> bytes:
    data = (json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n").encode("utf-8")
    path.write_bytes(data)
    return data


def write_sha(path: Path, filename: str, data: bytes) -> None:
    path.write_text(f"{sha_bytes(data)}  {filename}\n", encoding="utf-8")


def assert_object(repo: Path, object_id: str, label: str) -> str:
    git(repo, "cat-file", "-e", f"{object_id}^{{commit}}")
    return git(repo, "rev-parse", f"{object_id}^{{tree}}")


def assert_clean_git_controls(repo: Path, label: str) -> None:
    if git(repo, "replace", "-l"):
        raise SystemExit(f"{label}: replace refs are active")
    grafts = Path(git(repo, "rev-parse", "--git-path", "info/grafts"))
    if grafts.exists():
        raise SystemExit(f"{label}: graft file exists: {grafts}")


def slug(value: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "_", value).strip("_").lower()


def enrich(entry: dict, commit: str, layer: str, authority_id: str, fact_kind: str) -> dict:
    symbol = entry["symbol"]
    owner, _, leaf = symbol.partition("::")
    signature = entry.get("signature") or (
        f"{entry['visibility']} fn {leaf}({', '.join(x for x in entry.get('params', []) if x != '&mut self' and x != '&self')})"
        + (f" -> {entry['returns']}" if entry.get("returns") not in (None, "()") else "")
    )
    enriched = dict(entry)
    enriched.update({
        "authority_id": authority_id,
        "source_layer": layer,
        "fact_kind": fact_kind,
        "commit": commit,
        "owner": owner,
        "leaf_name": leaf,
        "signature": signature,
        "signature_digest": sha_text(signature),
        "snippet_digest": sha_text(json.dumps({"path": entry["path"], "start_line": entry["start_line"], "end_line": entry["end_line"], "body_markers": entry.get("body_markers", [])}, sort_keys=True)),
        "line_span": {"start": entry["start_line"], "end": entry["end_line"]},
        "input_l0_ids": [f"L0-TARGET-{entry['blob'][:12]}"],
        "derivation_rule_id": "RB1-DERIVE-SOURCE-ENTRY",
        "verification_obligation": "RB1-C05 exact owner, signature, blob and non-empty source span",
    })
    return enriched


def make_future(helper: dict, index: int) -> dict:
    helper_id = helper["authority_id"]
    spec_id = f"L2-FUTURE-{index:03d}"
    name = slug(helper["symbol"])
    model_ops = helper.get("model_operations") or []
    model_operation = model_ops[0] if model_ops else f"FutureSurface::{name}"
    owner = helper["owner"]
    return {
        "authority_id": spec_id,
        "source_layer": "L2",
        "authority": "CONTRACT-DERIVED",
        "future_surface_spec_id": spec_id,
        "model_operation": model_operation,
        "future_signature": f"pub fn future_{name}(input: FutureSurfaceInput) -> AdapterResult<FutureSurfaceOutput>",
        "state_ownership": [owner, "adapter-owned contract state", "D3 normalized snapshot", "D4 ID registry"],
        "prepare_commit_compensation": {
            "prepare": "validate authority IDs and reserve the named state owners without mutation",
            "commit": "publish the ordered adapter-visible result only after every fallible participant succeeds",
            "compensation": "release reservations and preserve the pre-operation state on failure",
        },
        "implementation_dependency": "D3 normalized snapshot contract and D4 ID registry contract must be authoritative before implementation",
        "source_rationale_ids": [helper_id],
        "source_rationale": f"Helper fact {helper_id} is an exact pinned-source rationale only; it is not a live L2 symbol authority.",
        "normative_rule_ids": ["RB1-C06", "RB1-C07", spec_id],
        "production_claim": "NOT-A-LIVE-PRODUCTION-SURFACE",
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--vfs-freeze-repo", required=True)
    ap.add_argument("--vfs-freeze-commit", required=True)
    ap.add_argument("--out-dir", required=True)
    args = ap.parse_args()

    target = Path(args.target_repo)
    source = Path(args.source_repo)
    freeze = Path(args.vfs_freeze_repo)
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)

    target_tree = assert_object(target, args.target_commit, "target")
    source_tree = assert_object(source, args.source_commit, "source")
    freeze_tree = assert_object(freeze, args.vfs_freeze_commit, "freeze")
    if freeze_tree != "3a350c5bd48b3025d849ce2c6793c30bebeafbb3":
        raise SystemExit(f"freeze tree mismatch: {freeze_tree}")
    for repo, label in ((target, "target"), (source, "source"), (freeze, "freeze")):
        assert_clean_git_controls(repo, label)

    extractor = Path(__file__).with_name("extract-sources.py")
    command = [
        sys.executable, str(extractor),
        "--target-repo", str(target), "--target-commit", args.target_commit,
        "--source-repo", str(source), "--source-commit", args.source_commit,
        "--out", "{fresh-source-output}",
    ]
    with tempfile.TemporaryDirectory(prefix="v3c-rb1-source-") as td:
        fresh = Path(td) / "SOURCE-SURFACE.fresh.json"
        fresh_command = [x if x != "{fresh-source-output}" else str(fresh) for x in command]
        result = subprocess.run(fresh_command, capture_output=True, text=True)
        (out / "SOURCE-REGENERATION-COMMAND.txt").write_text(" ".join(fresh_command) + "\n", encoding="utf-8")
        if result.returncode:
            (out / "SOURCE-REGENERATION-RESULT.json").write_text(json.dumps({"exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}, indent=2) + "\n", encoding="utf-8")
            raise SystemExit(result.stdout + result.stderr)
        generated = json.loads(fresh.read_text(encoding="utf-8"))

    direct_raw = generated.get("entry_points", [])
    helper_raw = generated.get("supporting_source_facts", [])
    if len(direct_raw) != EXPECTED_DIRECT or len(helper_raw) != EXPECTED_HELPERS:
        divergence = out / "RB1-COUNT-DIVERGENCE.tsv"
        divergence.write_text(
            "field\texpected\tactual\n"
            f"direct_entry_points\t{EXPECTED_DIRECT}\t{len(direct_raw)}\n"
            f"helper_source_facts\t{EXPECTED_HELPERS}\t{len(helper_raw)}\n",
            encoding="utf-8",
        )
        raise SystemExit("RB1 count divergence recorded; contract rewrite is blocked")

    direct = [enrich(x, args.target_commit, "L1", f"L1-DIRECT-{i:03d}", "DIRECT-SOURCE-ENTRY") for i, x in enumerate(direct_raw, 1)]
    helpers = [enrich(x, args.target_commit, "L1", f"L1-HELPER-{i:03d}", "SUPPORTING-SOURCE-FACT") for i, x in enumerate(helper_raw, 1)]
    derived = [make_future(x, i) for i, x in enumerate(helpers, 1)]
    future_operations = []
    for index, binding in enumerate((x for x in generated.get("operation_bindings", []) if x.get("mapping_kind") == "FUTURE"), 1):
        future_operations.append({
            "authority_id": f"L2-FUTURE-OP-{index:03d}",
            "source_layer": "L2",
            "authority": "FUTURE-SURFACE",
            "future_surface_spec_id": f"L2-FUTURE-OP-{index:03d}",
            "model_operation": binding["model_operation"],
            "future_signature": binding["signature"],
            "state_ownership": ["VfsServer", "VfsClient<T>", "D4 registry", "driver/FS fixture owner"],
            "prepare_commit_compensation": {
                "prepare": "validate process/context/object identity and reserve all four owners",
                "commit": "commit server, driver, client and D4 state in the documented order",
                "compensation": "release all reservations and restore every owner when a later commit fails",
            },
            "implementation_dependency": "D3 normalized snapshot and D4 ID registry contracts",
            "source_rationale_ids": [],
            "normative_rule_ids": ["RB1-C06", "RB1-C07", "INSERT-HANDLE-FUTURE-001"],
            "production_claim": "NOT-A-LIVE-PRODUCTION-SURFACE",
        })

    l0_facts = []
    for index, entry in enumerate(direct + helpers, 1):
        l0_facts.append({
            "authority_id": f"L0-TARGET-{entry['blob'][:12]}",
            "source_layer": "L0",
            "fact_kind": "EXACT-GIT-SOURCE-FACT",
            "commit": args.target_commit,
            "tree": target_tree,
            "git_blob": entry["blob"],
            "path": entry["path"],
            "owner": entry["owner"],
            "symbol": entry["symbol"],
            "start_line": entry["start_line"],
            "end_line": entry["end_line"],
            "signature": entry["signature"],
            "signature_digest": entry["signature_digest"],
            "snippet_digest": entry["snippet_digest"],
        })
    # Stable unique L0 facts by blob/path/span/symbol.
    l0_facts = list({(x["git_blob"], x["path"], x["start_line"], x["symbol"]): x for x in l0_facts}.values())
    l0_facts.sort(key=lambda x: x["authority_id"] + x["symbol"])

    source_surface = dict(generated)
    source_surface.update({
        "schema_version": "V3C.RB1-source-authority-1",
        "generator": {"name": "generate-contract-derived-surface.py", "version": GENERATOR_VERSION},
        "authority_model": {
            "L0": "exact Git facts from pinned objects",
            "L1": "deterministic source-derived direct entries and supporting helper facts",
            "L2": "emitted only in CONTRACT-DERIVED-SURFACE.json",
            "schema_metadata_is_not_source_fact": True,
        },
        "target_tree": target_tree,
        "source_tree": source_tree,
        "direct_entry_count": len(direct),
        "supporting_helper_fact_count": len(helpers),
        "combined_catalogue_count": len(direct) + len(derived),
        "entry_points": direct,
        "supporting_source_facts": helpers,
        "l0_facts": l0_facts,
    })

    derived_surface = {
        "schema_version": "V3C.RB1-contract-derived-surface-1",
        "generator": {"name": "generate-contract-derived-surface.py", "version": GENERATOR_VERSION},
        "authority_model": {
            "source_layer": "L2",
            "authority": "CONTRACT-DERIVED or FUTURE-SURFACE",
            "live_symbol_claims": False,
            "fabricated_source_spans": False,
            "production_availability_claims": False,
        },
        "derived_entry_count": len(derived),
        "future_operation_surface_count": len(future_operations),
        "combined_catalogue_count": len(direct) + len(derived),
        "entries": derived,
        "future_operation_surfaces": future_operations,
    }

    links = [[
        "catalogue_id", "authority_id", "source_layer", "authority_kind", "model_operation",
        "commit", "git_blob", "path", "owner", "symbol", "start_line", "end_line",
        "signature_digest", "source_rationale_ids", "normative_rule_ids",
    ]]
    for i, entry in enumerate(direct, 1):
        links.append([f"SRC-{i:03d}", entry["authority_id"], "L1", "DIRECT", ",".join(entry.get("model_operations", [])), entry["commit"], entry["blob"], entry["path"], entry["owner"], entry["symbol"], str(entry["start_line"]), str(entry["end_line"]), entry["signature_digest"], ",".join(entry["input_l0_ids"]), "RB1-C05"])
    for i, entry in enumerate(derived, 1):
        links.append([f"DRV-{i:03d}", entry["authority_id"], "L2", "FUTURE-SURFACE", entry["model_operation"], "", "", "", "", "", "", "", sha_text(entry["future_signature"]), ",".join(entry["source_rationale_ids"]), ",".join(entry["normative_rule_ids"])])

    source_schema = {
        "schema_version": "V3C.RB1-source-schema-1",
        "authority_layers": {"L0": "exact Git facts", "L1": "deterministic derivations"},
        "required_top_level": ["schema_version", "generator", "authority_model", "entry_points", "supporting_source_facts", "l0_facts"],
        "entry_point_count": EXPECTED_DIRECT,
        "helper_fact_count": EXPECTED_HELPERS,
        "forbidden_in_L2": ["live_symbol", "path", "git_blob", "start_line", "end_line", "production_available"],
    }
    derived_schema = {
        "schema_version": "V3C.RB1-derived-schema-1",
        "authority_layer": "L2",
        "required_entry_fields": ["authority_id", "source_layer", "authority", "future_surface_spec_id", "future_signature", "state_ownership", "prepare_commit_compensation", "implementation_dependency", "source_rationale_ids", "normative_rule_ids"],
        "future_operation_surface_count": 1,
        "forbidden_entry_fields": ["live_symbol", "symbol", "path", "git_blob", "blob", "start_line", "end_line", "production_available"],
    }

    source_bytes = write_json(out / "SOURCE-SURFACE.json", source_surface)
    derived_bytes = write_json(out / "CONTRACT-DERIVED-SURFACE.json", derived_surface)
    links_text = "\n".join("\t".join(row) for row in links) + "\n"
    (out / "SURFACE-AUTHORITY-LINKS.tsv").write_text(links_text, encoding="utf-8")
    write_json(out / "SOURCE-SURFACE-SCHEMA.json", source_schema)
    write_json(out / "CONTRACT-DERIVED-SURFACE-SCHEMA.json", derived_schema)
    write_sha(out / "SOURCE-SURFACE.sha256", "SOURCE-SURFACE.json", source_bytes)
    write_sha(out / "CONTRACT-DERIVED-SURFACE.sha256", "CONTRACT-DERIVED-SURFACE.json", derived_bytes)
    result = {
        "generator_version": GENERATOR_VERSION,
        "target_commit": args.target_commit,
        "target_tree": target_tree,
        "source_commit": args.source_commit,
        "source_tree": source_tree,
        "freeze_commit": args.vfs_freeze_commit,
        "freeze_tree": freeze_tree,
        "direct_entry_count": len(direct),
        "supporting_helper_fact_count": len(helpers),
        "derived_entry_count": len(derived),
        "combined_catalogue_count": len(direct) + len(derived),
        "source_surface_sha256": sha_bytes(source_bytes),
        "derived_surface_sha256": sha_bytes(derived_bytes),
        "exit": 0,
    }
    (out / "SOURCE-REGENERATION-RESULT.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
