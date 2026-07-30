#!/usr/bin/env python3
"""V3C.RB1.R1 complete contract verifier.

One invocation executes the original semantic C1-C32 suite and the
source-authority/domain-restoration RB1.R1-C01..C13 gates. Negative controls
run this verifier against a real temporary mutated V3C copy; the verifier has
no mutation-name knowledge and no unconditional mutation rejection path.
"""
import argparse
import csv
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

FORBIDDEN = ["tbd", "implementation-defined", "best effort", "as appropriate", " etc.", "etc. "]
DELIVERY = {"OfferHandle", "ClaimHandle", "CancelHandle",
            "ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}
PARTIAL_WINDOW_TOKENS = ["paired", "two", " + ", "plus", "transition", "restore",
                         "counter", "pending-move", "checkpoint/restore"]

def rb1_r1_checks(v3c, args, results):
    """Append all authority, domain, and no-bypass checks to the same result list."""
    root = Path(v3c)
    source = json.loads((root / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
    derived = json.loads((root / "CONTRACT-DERIVED-SURFACE.json").read_text(encoding="utf-8"))
    links = list(csv.DictReader((root / "SURFACE-AUTHORITY-LINKS.tsv").open(encoding="utf-8", newline=""), delimiter="\t"))
    source_items = source.get("entry_points", []) + source.get("supporting_source_facts", [])
    source_ids = {x.get("authority_id") for x in source_items}
    derived_items = derived.get("entries", []) + derived.get("future_operation_surfaces", [])
    derived_ids = {x.get("authority_id") for x in derived_items}
    l2_patterns = (r"^L2-", r"^FP-VFS-00[1-5]$", r"^D[34]-IF-\d+$", r"^RAC-[A-Z0-9]+-\d+$", r"^RB1-C\d+$")

    def add(cid, ok, detail):
        results.append((cid, bool(ok), detail))

    frozen = {
        "SOURCE-SURFACE.json": "36bcc756cb60811b647060e2f74b12b4cbc7503ed9f556a39886b0c97f0c7b82",
        "SOURCE-SURFACE.sha256": "32fd203f5fc515a6d1c3af2165bb8865309c7fc18701eda9551482383094c2a6",
        "SOURCE-SURFACE-SCHEMA.json": "52b6cfe90eb94681e39496709eeae12fa0da8f47c030fb4d77db59c9d3555acf",
        "CONTRACT-DERIVED-SURFACE.json": "6e615a091140caea8ae19c824c1480fd97c97ce379d5590c4793c269155c2108",
        "CONTRACT-DERIVED-SURFACE.sha256": "41a4e35ad36cfa816a00c59a7f7d997584f2131c20d8aabd091898483503d665",
        "CONTRACT-DERIVED-SURFACE-SCHEMA.json": "a6cbf76e43f4a5edc83b7c9e0d857242f1e6fafe23176a8e6f86144eb1ff8dd0",
        "SURFACE-AUTHORITY-LINKS.tsv": "46de3fd74be14970ebef0791ed899f0bb026df2d54b4cc8d40a598f27c17308e",
        "SOURCE-REGENERATION-RESULT.json": "5763b730f5b4717c32ff96bf57ee8628e7e68022c004f465c226fc1762839f82",
        "SOURCE-REGENERATION-COMMAND.txt": "11756784a7e2285e046fd6395212b6efb88bced85fcc6378acff34337af15d15",
    }
    freeze_fail = []
    for name, want in frozen.items():
        data = (root / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != want:
            freeze_fail.append(name)
    add("RB1-C01", not freeze_fail and "schema_version" in source and "schema_version" in derived,
        f"authority bytes {'stable' if not freeze_fail else 'changed: ' + str(freeze_fail)}")

    with tempfile.TemporaryDirectory(prefix="rb1-r1-regeneration-") as td:
        generator = root / "tools" / "generate-contract-derived-surface.py"
        cmd = [sys.executable, str(generator), "--target-repo", args.target_repo, "--target-commit", args.target_commit, "--source-repo", args.source_repo, "--source-commit", args.source_commit, "--vfs-freeze-repo", args.vfs_freeze_repo or "/mnt/c/Users/leo1l/veridian-authoritative-provenance/validation-e2cf8307", "--vfs-freeze-commit", args.vfs_freeze_commit, "--out-dir", td]
        regen = subprocess.run(cmd, capture_output=True, text=True)
        regen_names = ["SOURCE-SURFACE.json", "SOURCE-SURFACE.sha256", "SOURCE-SURFACE-SCHEMA.json", "CONTRACT-DERIVED-SURFACE.json", "CONTRACT-DERIVED-SURFACE.sha256", "CONTRACT-DERIVED-SURFACE-SCHEMA.json", "SURFACE-AUTHORITY-LINKS.tsv"]
        regen_fail = [n for n in regen_names if regen.returncode or (Path(td) / n).read_bytes() != (root / n).read_bytes()]
    add("RB1-C02", not regen_fail, f"fresh regeneration {'byte-identical' if not regen_fail else 'differs: ' + str(regen_fail)}")
    add("RB1-C03", source.get("direct_entry_count") == 27 and len(source.get("entry_points", [])) == 27 and source.get("supporting_helper_fact_count") == 12 and len(source.get("supporting_source_facts", [])) == 12 and derived.get("derived_entry_count") == 12 and len(derived.get("entries", [])) == 12 and source.get("combined_catalogue_count") == 39 and derived.get("combined_catalogue_count") == 39 and len(links) == 39, "27 direct + 12 helper + 12 derived + 39 links")
    line_path = root.parent / "V3C-RB1" / "LINE-DRIFT-RECONCILIATION.tsv"
    wrong_path = root.parent / "V3C-RB1" / "WRONG-CHECKPOINT-REWRITE.tsv"
    line_rows = list(csv.DictReader(line_path.open(encoding="utf-8"), delimiter="\t"))
    wrong_rows = list(csv.DictReader(wrong_path.open(encoding="utf-8"), delimiter="\t"))
    add("RB1-C04", len(line_rows) == 6 and all(x.get("result") == "PASS" for x in line_rows) and len(wrong_rows) == 6 and all(x.get("result") == "PASS" for x in wrong_rows), "line-drift 6/6; wrong-checkpoint 6/6")

    source_fail = []
    for item in source_items:
        if item.get("source_layer") != "L1" or item.get("commit") != args.target_commit or not item.get("blob") or not item.get("path") or not item.get("owner") or not item.get("symbol"):
            source_fail.append(item.get("authority_id"))
        if item.get("signature_digest") != hashlib.sha256(item.get("signature", "").encode()).hexdigest():
            source_fail.append(item.get("authority_id") + ":signature")
        if item.get("owner") != item.get("symbol", "").split("::")[0] or int(item.get("start_line", 0)) > int(item.get("end_line", 0)):
            source_fail.append(item.get("authority_id") + ":owner-or-span")
        try:
            blob_text = subprocess.run(["git", "-C", args.target_repo, "show", f"{args.target_commit}:{item['path']}"], capture_output=True, text=True, check=True).stdout
            span = "\n".join(blob_text.splitlines()[int(item["start_line"]) - 1:int(item["end_line"])])
            if item.get("symbol", "").split("::")[-1] not in span:
                source_fail.append(item.get("authority_id") + ":symbol-span")
        except (subprocess.CalledProcessError, KeyError, ValueError):
            source_fail.append(item.get("authority_id") + ":unresolvable-span")
    add("RB1-C05", not source_fail, f"exact L1 authority rows {'resolved' if not source_fail else 'failed: ' + str(source_fail[:4])}")
    forbidden_l2 = {"live_symbol", "symbol", "path", "git_blob", "blob", "start_line", "end_line", "production_available"}
    l2_fail = [x.get("authority_id") for x in derived_items if x.get("source_layer") != "L2" or forbidden_l2.intersection(x) or "..." in x.get("future_signature", "")]
    add("RB1-C06", not l2_fail, f"L2 honesty {'PASS' if not l2_fail else 'failed: ' + str(l2_fail)}")

    schemas = json.loads((root / "CONTRACT-SCHEMAS.json").read_text(encoding="utf-8"))
    schema_fail = []
    known = source_ids | derived_ids
    for name, spec in schemas.get("tables", {}).items():
        p = root / name
        if not p.exists():
            schema_fail.append(name + ":missing")
            continue
        lines = p.read_text(encoding="utf-8").splitlines()
        if lines[0].split("\t") != spec.get("header"):
            schema_fail.append(name + ":header")
        for row in csv.DictReader(lines, delimiter="\t"):
            aid = row.get("authority_id", "")
            for ref in row.get("authority_ids", "").split(";"):
                if not ref:
                    continue
                if ref not in known and not any(re.match(pat, ref) for pat in l2_patterns):
                    schema_fail.append(name + ":orphan:" + ref)
            if not aid or not row.get("source_layer"):
                schema_fail.append(name + ":missing-authority")
    if len(links) != 39 or any(x.get("authority_id") not in source_ids | derived_ids for x in links):
        schema_fail.append("SURFACE-AUTHORITY-LINKS.tsv:closure")
    add("RB1-C07", not schema_fail, f"normative authority closure {'PASS' if not schema_fail else 'failed: ' + str(schema_fail[:4])}")
    bindings = {x["model_operation"]: x for x in source.get("operation_bindings", [])}
    op_rows = list(csv.DictReader((root / "OPERATION-MAPPING.tsv").open(encoding="utf-8"), delimiter="\t"))
    op_fail = []
    for row in op_rows:
        op = row.get("model_operation")
        if op not in bindings:
            op_fail.append(op)
        elif bindings[op].get("mapping_kind") != "FUTURE":
            expected = {x for x in bindings[op].get("live_symbols", []) if x in {i.get("symbol") for i in source_items}}
            actual = set(row.get("source_symbol", "").split(";"))
            if not expected.issubset(actual):
                op_fail.append(op + ":symbols")
    add("RB1-C08", len(op_rows) == 12 and not op_fail, f"12 operation rows and source bindings {'agree' if not op_fail else 'failed: ' + str(op_fail)}")
    active_text = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in root.iterdir() if p.suffix in {".tsv", ".md", ".json"} and p.name not in {"BASELINE.md", "SOURCE-PROVENANCE.md"})
    old_hash = "8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6"
    add("RB1-C09", old_hash not in active_text and "VfsResult<...>" not in active_text and not re.search(r"\bfn\s+\w+\([^)]*\.\.\.", active_text), "stale checkpoint and unspecified signatures absent")
    d2 = list(csv.DictReader((root / "D2-CONTRACT-DECISION.tsv").open(encoding="utf-8"), delimiter="\t"))
    d2_row = next((x for x in d2 if x.get("condition") == "D2-contract-definition"), {})
    d2_status = d2_row.get("status", "")
    d2_complete_evidence = "45/45" in d2_row.get("key_evidence", "") and "51/51" in d2_row.get("key_evidence", "")
    add("RB1-C10", d2_status in {"INCOMPLETE", "BLOCKED-ON-PROVENANCE"} or (d2_status == "CONTRACT-COMPLETE" and d2_complete_evidence), f"D2 decision output status={d2_status}")

    normative = [n for n in schemas.get("tables", {}) if n != "D2-CONTRACT-DECISION.tsv"]
    hashes = [hashlib.sha256((root / n).read_bytes()).hexdigest() for n in normative]
    headers = [(root / n).read_text(encoding="utf-8").splitlines()[0] for n in normative]
    add("RB1-R1-C11", len(hashes) == len(set(hashes)) and len(headers) == len(set(headers)), "distinct normative TSV hashes and headers")
    expected_counts = {"REAL-VFS-ADAPTER-CONTRACT.tsv": 46, "OPERATION-MAPPING.tsv": 12, "LIVE-ENTRY-POINT-SURFACE.tsv": 12, "LIVE-ONLY-OPCODE-POLICY.tsv": 15, "OUTCOME-ERROR-MAPPING.tsv": 46, "ACTOR-RIGHTS-CONTRACT.tsv": 6, "VFS-FAULT-POINTS.tsv": 5, "OPERATION-FAULT-BINDING.tsv": 12, "ROLLBACK-COMMIT-POINTS.tsv": 12, "OPERATION-TRANSACTION-SURFACE.tsv": 14, "ADAPTER-DETERMINISM.tsv": 11, "REPLAY-CLASSIFICATION.tsv": 18, "SECURITY-CONTEXT-LIFECYCLE.tsv": 1, "INSERT-HANDLE-FUTURE-SURFACE.tsv": 1, "DELIVERY-RECEIPT-LIFECYCLE.tsv": 11, "CANCEL-ERROR-BRANCHES.tsv": 10, "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv": 10, "D4-REQUIRED-ID-INTERFACE.tsv": 10, "IGNORED-FIELDS.tsv": 19, "COMPOSED-OPERATION-SURFACE.tsv": 25}
    inv_fail = []
    for name, count in expected_counts.items():
        rows = list(csv.reader((root / name).open(encoding="utf-8"), delimiter="\t"))[1:]
        if len(rows) != count:
            inv_fail.append(f"{name}:{len(rows)}!={count}")
    add("RB1-R1-C12", not inv_fail, f"domain inventory {'closed' if not inv_fail else 'failed: ' + str(inv_fail)}")
    verifier_text = Path(__file__).read_text(encoding="utf-8")
    semantic_ids = {x[0] for x in results if re.fullmatch(r"C(?:[1-9]|[12][0-9]|3[0-2])", x[0])}
    bypass_tokens = ("return " + "rb1_run(args)", "retained_" + "checks", "def " + "build_mutation", "if " + "mutate", "hardcode" + "-mutation-name")
    bypass = any(token in verifier_text for token in bypass_tokens)
    r1_ids = {x[0] for x in results if x[0].startswith("RB1-")}
    add("RB1-R1-C13", len(semantic_ids) == 32 and len(r1_ids) >= 12 and not bypass, f"semantic suite reachable: {len(semantic_ids)}/32; authority gates: {len(r1_ids)}/12; bypass={bypass}")

def raw(path):
    return open(path).read()

def base_enum(cell):
    return cell.split(" (")[0].strip()

def parse_strict(text, schema):
    """Strict TSV parse -> (rows, errors). Never raises on malformed input."""
    errs = []
    lines = text.splitlines()
    if not lines:
        return [], ["empty file"]
    hdr = lines[0].split("\t")
    if hdr != schema["header"]:
        errs.append(f"header mismatch: got {hdr}")
        return [], errs
    n = len(hdr)
    rows = []
    for i, ln in enumerate(lines[1:], 2):
        if not ln.strip():
            continue
        cells = ln.split("\t")
        if len(cells) != n:
            errs.append(f"row {i} ({cells[0] if cells else '?'}): {len(cells)} cells, expected {n}")
            continue
        rows.append(dict(zip(hdr, cells)))
    return rows, errs

def load(v3c, name, schemas):
    text = raw(f"{v3c}/{name}")
    return parse_strict(text, schemas["tables"][name])

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--v3c-dir", required=True)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--vfs-freeze-repo", default="")
    ap.add_argument("--vfs-freeze-commit", default="c04034e238a4b1acb800988eaacff9fd91543059")
    args = ap.parse_args()
    v3c = args.v3c_dir

    schemas = json.loads(raw(f"{v3c}/CONTRACT-SCHEMAS.json"))
    surface, surface_errs = load_surface(v3c)

    tables = {}
    schema_errs = []
    for name in schemas["tables"]:
        rows, errs = load(v3c, name, schemas)
        tables[name] = rows
        for e in errs:
            schema_errs.append(f"{name}: {e}")
    op = tables["OPERATION-MAPPING.tsv"]
    pol = tables["LIVE-ONLY-OPCODE-POLICY.tsv"]
    oe = tables["OUTCOME-ERROR-MAPPING.tsv"]
    rc = tables["REAL-VFS-ADAPTER-CONTRACT.tsv"]
    rb = tables["ROLLBACK-COMMIT-POINTS.tsv"]
    fp = tables["VFS-FAULT-POINTS.tsv"]
    act = tables["ACTOR-RIGHTS-CONTRACT.tsv"]
    ign = tables["IGNORED-FIELDS.tsv"]
    d2dec = tables["D2-CONTRACT-DECISION.tsv"]

    results = []
    def check(cid, ok, detail):
        results.append((cid, ok, detail))

    model_ops = set(surface.get("model_operations", []))
    opcodes = surface.get("opcodes", {})
    errors_list = surface.get("errors", [])
    outcomes = set(surface.get("model_outcomes", []))

    # ---------- C12 strict schemas ----------
    c12_details = list(schema_errs)
    # required non-empty + unique
    for name, sch in schemas["tables"].items():
        for row in tables[name]:
            for col in sch.get("required", []):
                if col in row and not row[col].strip():
                    c12_details.append(f"{name} row '{row.get(sch['header'][0], '?')}': required column '{col}' is blank")
            # unique handled below
        uniq = sch.get("unique")
        if uniq:
            keys = [tuple(r.get(col, "") for col in uniq) for r in tables[name]]
            dup = sorted({v for v in keys if keys.count(v) > 1})
            if dup:
                c12_details.append(f"{name}: duplicate compound keys {dup}")
    check("C12", not c12_details, f"{len(c12_details)} schema violations: {c12_details[:4]}")

    # ---------- C13 domain enums ----------
    c13 = []
    for name, sch in schemas["tables"].items():
        for col, spec in sch.get("enums", {}).items():
            for row in tables[name]:
                if col not in row:
                    continue
                val = row[col]
                if spec["kind"] == "exact":
                    if val not in spec["values"]:
                        c13.append(f"{name} {row.get(sch['header'][0], '?')}: {col}={val!r} not in {spec['values']}")
                elif spec["kind"] == "base":
                    if base_enum(val) not in spec["values"]:
                        c13.append(f"{name} {row.get(sch['header'][0], '?')}: base of {col}={val!r} not in {spec['values']}")
                elif spec["kind"] == "non_negative_integer":
                    if not re.fullmatch(r"\d+", val):
                        c13.append(f"{name} {row.get(sch['header'][0], '?')}: {col}={val!r} not a non-negative integer")
    check("C13", not c13, f"{len(c13)} domain violations: {c13[:4]}")

    # ---------- C1 ----------
    mapped_ops = {r["model_operation"] for r in op}
    check("C1", model_ops == mapped_ops and len(model_ops) == 12,
          f"model={len(model_ops)} mapped={len(mapped_ops)} missing={sorted(model_ops-mapped_ops)} extra={sorted(mapped_ops-model_ops)}")

    # ---------- C2 ----------
    mapped_opcodes = set()
    for r in op:
        m = re.search(r"wire opcode ([A-Za-z]+)", r.get("wire_or_admin_path", ""))
        if m:
            mapped_opcodes.add(m.group(1))
    policy_opcodes = {r["opcode"] for r in pol}
    union = mapped_opcodes | policy_opcodes
    disjoint = not (mapped_opcodes & policy_opcodes)
    individual = all(d in union for d in DELIVERY)
    check("C2", union == set(opcodes) and disjoint and individual and len(opcodes) == 18,
          f"union={len(union)} missing={sorted(set(opcodes)-union)} disjoint={disjoint} delivery_individual={individual}")

    # ---------- C3 ----------
    err_names = [e["name"] for e in errors_list]
    oe_names = [r["live_result_or_error"].replace("VfsError::", "") for r in oe
                if r["live_result_or_error"].startswith("VfsError::")]
    dupes = sorted({n for n in oe_names if oe_names.count(n) > 1})
    missing = sorted(set(err_names) - set(oe_names))
    check("C3", len(err_names) == 40 and sorted(oe_names) == sorted(err_names) and not dupes,
          f"src_errors={len(err_names)} rows={len(oe_names)} dupes={dupes} missing={missing}")

    # ---------- C4 ----------
    oe_text = " ".join(r.get("model_outcome", "") + " " + r.get("live_result_or_error", "") for r in oe)
    covered = {o for o in outcomes if o in oe_text}
    check("C4", outcomes == covered, f"outcomes={len(outcomes)} covered={len(covered)} missing={sorted(outcomes-covered)}")

    # ---------- C5 ----------
    rb_ops = {r["model_operation"] for r in rb
              if base_enum(r.get("commit_classification", "")) in
              ["C1-SINGLE-MUTATION-ATOMIC", "C2-MULTI-MUTATION-COMMIT-AT-RETURN", "C3-PAIRED-MUTATION-WITH-ROLLBACK"]}
    fp_covered = set()
    for r in fp:
        for tok in [t.strip() for t in r.get("operations_applicable", "").split(";")]:
            if tok in model_ops:
                fp_covered.add(tok)
    op_faults_ok = all(r.get("fault_points", "").strip() for r in op)
    check("C5", rb_ops == model_ops and fp_covered == model_ops and op_faults_ok,
          f"rollback_exact_enum={len(rb_ops)} fault_covered={len(fp_covered)} op_fault_cells_ok={op_faults_ok}")

    # ---------- C6 ----------
    ids = [r["rule_id"] for r in rc]
    pat = re.compile(r"^RAC-[A-Z0-9]+-\d+$")
    bad = [i for i in ids if not pat.match(i)]
    dup = sorted({i for i in ids if ids.count(i) > 1})
    check("C6", not bad and not dup and len(ids) == len(set(ids)),
          f"rules={len(ids)} bad_pattern={bad} dupes={dup}")

    # ---------- C7 ----------
    scan_files = list(schemas["tables"].keys())
    hits = []
    for name in scan_files:
        text = raw(f"{v3c}/{name}")
        for ln_no, ln in enumerate(text.splitlines()[1:], 2):
            cells = ln.split("\t")
            blocked = any("BLOCKED-ON-D3" in c or "BLOCKED-ON-D4" in c for c in cells)
            named_dep = bool(re.search(r"D[34]-IF-\d+", ln))
            low = ln.lower()
            for word in FORBIDDEN:
                if word in low and not (blocked and named_dep):
                    hits.append(f"{name}:{ln_no}:{word}")
    check("C7", not hits, f"placeholder_hits={hits[:5]} total={len(hits)}")

    # ---------- C8 / C9 ----------
    d3_ids = {r["interface_id"] for r in tables["D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"]}
    d4_ids = {r["interface_id"] for r in tables["D4-REQUIRED-ID-INTERFACE.tsv"]}
    d3_refs, d4_refs = set(), set()
    for name in scan_files:
        text = raw(f"{v3c}/{name}")
        d3_refs |= set(re.findall(r"D3-IF-\d+", text))
        d4_refs |= set(re.findall(r"D4-IF-\d+", text))
    check("C8", not sorted(d3_refs - d3_ids), f"d3_refs={len(d3_refs)} defined={len(d3_ids)} unresolved={sorted(d3_refs-d3_ids)}")
    check("C9", not sorted(d4_refs - d4_ids), f"d4_refs={len(d4_refs)} defined={len(d4_ids)} unresolved={sorted(d4_refs-d4_ids)}")

    # ---------- C10 ----------
    cmd_md = raw(f"{v3c}/REAL-VFS-ADAPTER-CONTRACT.md")
    op_md = raw(f"{v3c}/OPERATION-MAPPING.md")
    md_missing_rules = [i for i in set(ids) if i not in cmd_md]
    md_missing_ops = [o for o in model_ops if o not in op_md]
    check("C10", not md_missing_rules and not md_missing_ops,
          f"md_missing_rules={md_missing_rules} md_missing_ops={md_missing_ops}")

    # ---------- C11 ----------
    def lines_in(repo, commit, path):
        r = subprocess.run(["/usr/bin/git", "-C", repo, "show", f"{commit}:{path}"],
                           capture_output=True)
        return r.stdout.decode("utf-8", "replace").count("\n") + 1 if r.returncode == 0 else None
    refs = set()
    for name in scan_files:
        text = raw(f"{v3c}/{name}")
        refs |= set(re.findall(r"(crates/[A-Za-z0-9_/-]+\.rs):(\d+)(?:-(\d+))?", text))
    bad_refs = []
    for path, start, end in sorted(refs):
        repo = args.target_repo if path.startswith("crates/veridian-vfs-core") else args.source_repo
        commit = args.target_commit if path.startswith("crates/veridian-vfs-core") else args.source_commit
        n = lines_in(repo, commit, path)
        if n is None:
            bad_refs.append(f"{path}: MISSING FILE")
        elif int(start) > n or (end and int(end) > n):
            bad_refs.append(f"{path}:{start}-{end}: out of range (file has {n})")
    check("C11", not bad_refs, f"checked={len(refs)} bad={bad_refs[:5]} total_bad={len(bad_refs)}")

    # ---------- C14 cross-table integrity ----------
    c14 = []
    fp_ids = {r["fault_point_id"] for r in fp}
    for r in op:
        for tok in set(re.findall(r"FP-VFS-\d+", r.get("fault_points", ""))):
            if tok not in fp_ids:
                c14.append(f"operation {r['model_operation']}: references unknown fault point {tok}")
    for r in fp:
        toks = [t.strip() for t in r.get("operations_applicable", "").split(";") if t.strip()]
        for t in toks:
            if t not in model_ops:
                c14.append(f"fault {r['fault_point_id']}: applicability token {t!r} is not a model operation")
    # FP-VFS-003 partial-window agreement is enforced by C20 against the
    # transaction surface (OPERATION-TRANSACTION-SURFACE partial_states is
    # authoritative; rollback-row token matching is not used here)
    # REQUIRES-INSTRUMENTATION must name a future surface
    for r in fp:
        if base_enum(r.get("implementable", "")) == "REQUIRES-INSTRUMENTATION":
            if "future" not in r.get("live_hook_surface", "").lower():
                c14.append(f"fault {r['fault_point_id']}: REQUIRES-INSTRUMENTATION without a named future hook surface")
        if not r.get("terminal_classification", "").strip():
            c14.append(f"fault {r['fault_point_id']}: missing terminal classification")
    check("C14", not c14, f"{len(c14)} cross-table violations: {c14[:4]}")

    # ---------- C15 source-surface provenance ----------
    c15 = list(surface_errs)
    if not surface_errs:
        if surface["target_commit"] != args.target_commit:
            c15.append(f"target_commit {surface['target_commit']} != pinned {args.target_commit}")
        if surface["source_commit"] != args.source_commit:
            c15.append(f"source_commit {surface['source_commit']} != pinned {args.source_commit}")
        for key, want in (("errors", 40), ("opcodes", 18), ("handlers", 18)):
            if len(surface.get(key, [])) != want:
                c15.append(f"{key} count {len(surface.get(key, []))} != {want}")
        for key, want in (("model_operations", 12), ("model_outcomes", 12)):
            if len(surface.get(key, [])) != want:
                c15.append(f"{key} count {len(surface.get(key, []))} != {want}")
        if not surface.get("admin_entry_points"):
            c15.append("admin_entry_points empty")
        for label, repo, commit in (("target", args.target_repo, args.target_commit),
                                    ("source", args.source_repo, args.source_commit),
                                    ("canonical source-freeze", args.source_repo,
                                     "c04034e238a4b1acb800988eaacff9fd91543059")):
            chk = subprocess.run(["/usr/bin/git", "-C", repo, "cat-file", "-e", f"{commit}^{{commit}}"],
                                 capture_output=True)
            if chk.returncode != 0:
                c15.append(f"{label} commit object missing: {commit}")
    check("C15", not c15, f"{len(c15)} provenance violations: {c15[:4]}")

    # ---------- C16 after-admission fault semantics ----------
    c16 = []
    fp002 = next((r for r in fp if r["fault_point_id"] == "FP-VFS-002"), None)
    if fp002 is None:
        c16.append("FP-VFS-002 row missing")
    else:
        emo = fp002.get("expected_model_outcome", "")
        if "INJECTED-FAULT-NO-MUTATION" not in emo:
            c16.append("FP-VFS-002 expected_model_outcome lacks INJECTED-FAULT-NO-MUTATION")
        for nat in ("PermissionDenied", "NotFound", "Revoked"):
            if nat in emo:
                c16.append(f"FP-VFS-002 expected_model_outcome names natural admission failure {nat}")
        if fp002.get("canonical_point", "") != "AFTER_ADMISSION_BEFORE_MUTATION":
            c16.append("FP-VFS-002 canonical_point is not AFTER_ADMISSION_BEFORE_MUTATION")
    if "RAC-FLT-03" not in set(ids):
        c16.append("invariant rule RAC-FLT-03 missing from REAL-VFS-ADAPTER-CONTRACT.tsv")
    check("C16", not c16, f"{len(c16)} after-admission violations: {c16[:4]}")

    # ---------- C17 exact fault binding ----------
    c17 = []
    schemas_json = json.loads(raw(f"{v3c}/CONTRACT-SCHEMAS.json"))
    canon = schemas_json.get("canonical_fault_labels", {})
    binding, _ = load(v3c, "OPERATION-FAULT-BINDING.tsv", schemas)
    trans, _ = load(v3c, "OPERATION-TRANSACTION-SURFACE.tsv", schemas)
    live, _ = load(v3c, "LIVE-ENTRY-POINT-SURFACE.tsv", schemas)
    fp_ids = ["FP-VFS-001", "FP-VFS-002", "FP-VFS-003", "FP-VFS-004", "FP-VFS-005"]
    # (a) canonical labels in VFS-FAULT-POINTS
    for r in fp:
        want = canon.get(r["fault_point_id"])
        if want and r.get("canonical_point", "") != want:
            c17.append(f"{r['fault_point_id']}: canonical_point {r.get('canonical_point')!r} != {want!r}")
    # (b) set equality across the four surfaces
    INC = {"APPLICABLE", "REQUIRES-INSTRUMENTATION"}
    binding_sets = {r["model_operation"]: {c for c in fp_ids
                    if base_enum(r.get(c, "")) in INC} for r in binding}
    fp_applicable = {}
    for r in fp:
        toks = {t.strip() for t in r.get("operations_applicable", "").split(";") if t.strip()}
        bad = toks - model_ops
        if bad:
            c17.append(f"{r['fault_point_id']}: non-operation applicability tokens {sorted(bad)}")
        fp_applicable[r["fault_point_id"]] = toks & model_ops
    fp_sets = {op: {fid for fid in fp_ids if op in fp_applicable.get(fid, set())} for op in model_ops}
    def included_fps(cell):
        # a segment naming a collapse is an exclusion, not an inclusion
        inc = set()
        for seg in cell.split(";"):
            tok = re.findall(r"FP-VFS-\d+", seg)
            if tok and "collapses" not in seg.lower():
                inc.update(tok)
        return inc
    mapping_sets = {r["model_operation"]: included_fps(r.get("fault_points", "")) for r in op}
    rac_sets = {}
    for r in rc:
        ms = r.get("model_surface", "")
        for o in sorted(model_ops):
            if re.search(rf"\b{o}\b", ms):
                rac_sets.setdefault(o, set()).update(included_fps(r.get("fault_boundary", "")))
    for o in sorted(model_ops):
        sets = {"binding": binding_sets.get(o, set()), "fault-points": fp_sets.get(o, set()),
                "operation-mapping": mapping_sets.get(o, set()),
                "contract-rules": rac_sets.get(o, set())}
        ref = sets["binding"]
        for name, s in sets.items():
            if s != ref:
                c17.append(f"{o}: fault set {name} {sorted(s)} != binding {sorted(ref)}")
    check("C17", not c17, f"{len(c17)} fault-binding violations: {c17[:4]}")

    # ---------- C18 live entry-point availability ----------
    c18 = []
    eps = surface.get("entry_points", []) if not surface_errs else []
    by_sym = {e["symbol"]: e for e in eps}
    for name, want_cfg, want_prod in [
            ("VfsClient::register_handle_as_fd", "test", False),
            ("VfsClient::set_next_request_id", "test", False)]:
        e = by_sym.get(name)
        if e is None:
            c18.append(f"{name}: missing from SOURCE-SURFACE entry_points")
        else:
            if e.get("cfg") != want_cfg:
                c18.append(f"{name}: cfg {e.get('cfg')!r} != {want_cfg!r}")
            if e.get("production_available") != want_prod:
                c18.append(f"{name}: production_available {e.get('production_available')} != {want_prod}")
    for r in live:
        pa = r.get("production_available", "")
        dep = base_enum(r.get("implementation_dependency", ""))
        if pa == "true" and r.get("cfg_predicate", "") != "none":
            c18.append(f"{r['model_operation']}: production row with cfg_predicate {r.get('cfg_predicate')!r}")
        if dep == "AVAILABLE" and pa != "true":
            c18.append(f"{r['model_operation']}: AVAILABLE but production_available={pa!r}")
        if dep == "BLOCKED-ON-LIVE-SURFACE" and pa != "false":
            c18.append(f"{r['model_operation']}: BLOCKED-ON-LIVE-SURFACE but production_available={pa!r}")
        # production rows must map to a production entry in SOURCE-SURFACE when a direct symbol exists
        sym = r.get("live_symbol", "")
        m = re.match(r"^([A-Za-z]+::[A-Za-z_]+)", sym)
        if pa == "true" and m:
            key = m.group(1)
            matches = [e for s, e in by_sym.items() if s.endswith(key.split("::")[1])]
            if matches and all(e.get("production_available") is False for e in matches):
                c18.append(f"{r['model_operation']}: live_symbol {key} resolves to test-only entries")
    check("C18", not c18, f"{len(c18)} entry-point violations: {c18[:4]}")

    # ---------- C19 replay semantics ----------
    c19 = []
    op_by = {r["model_operation"]: r for r in op}
    markers = ("existing delivery_id", "NO second mutation", "find_offer",
               "CONTRACT-VIOLATION", "new request_id")
    offercopy_txt = op_by.get("OfferCopy", {}).get("idempotency_replay", "")
    for o in ("OfferCopy", "OfferMove"):
        txt = op_by.get(o, {}).get("idempotency_replay", "")
        if o == "OfferMove" and "identical to OfferCopy" in txt:
            if "find_offer" not in txt or any(mk not in offercopy_txt for mk in markers):
                c19.append("OfferMove replay: cross-references OfferCopy but the referenced "
                           "markers are incomplete")
        else:
            for marker in markers:
                if marker not in txt:
                    c19.append(f"{o} replay: marker missing: {marker!r}")
        if "non-idempotent" in txt.lower():
            c19.append(f"{o} replay: marked non-idempotent (same request_id must dedup)")
    claim_txt = op_by.get("ClaimDelivery", {}).get("idempotency_replay", "")
    for marker in ("IDEMPOTENT TERMINAL REPLAY", "NOT a contract violation",
                   "NotFound", "InternalError"):
        if marker not in claim_txt:
            c19.append(f"ClaimDelivery replay: marker missing: {marker!r}")
    if re.search(r"second claim[^.]*contract violation", claim_txt, re.I) and "NOT a contract violation" not in claim_txt:
        c19.append("ClaimDelivery replay: second claim asserted as violation")
    d4_rows, _ = load(v3c, "D4-REQUIRED-ID-INTERFACE.tsv", schemas)
    d4_007 = next((r for r in d4_rows if r["interface_id"] == "D4-IF-007"), None)
    if d4_007 is None:
        c19.append("D4-IF-007 row missing")
    else:
        blob = " ".join(d4_007.values())
        if "#[cfg(test)]" not in blob or "MUST NOT" not in blob:
            c19.append("D4-IF-007: test-only setter not flagged (must state #[cfg(test)] and MUST NOT)")
    check("C19", not c19, f"{len(c19)} replay violations: {c19[:4]}")

    # ---------- C20 transaction classification ----------
    c20 = []
    rb_by = {r["model_operation"]: r for r in rb}
    tx_by = {r["operation_path"]: r for r in trans}
    def is_empty_write(cell):
        return cell.strip().lower().startswith("(none")
    mode_rows = ["ClaimDelivery.Copy", "ClaimDelivery.Move",
                 "CancelDelivery.Copy", "CancelDelivery.Move"]
    for mr in mode_rows:
        if mr not in tx_by:
            c20.append(f"required mode row missing: {mr}")
        elif is_empty_write(tx_by[mr].get("ordered_write_2", "")):
            c20.append(f"mode row {mr}: ordered_write_2 empty (mode must have real writes)")
    for key, r in tx_by.items():
        base_op = key.split(".")[0]
        cls = base_enum(rb_by.get(base_op, {}).get("commit_classification", ""))
        if not is_empty_write(r.get("ordered_write_2", "")) and cls == "C1-SINGLE-MUTATION-ATOMIC":
            c20.append(f"{key}: multi-resource (ordered_write_2 non-empty) but {base_op} is C1")
    for o in ("CancelDelivery", "ClaimDelivery"):
        cls = base_enum(rb_by.get(o, {}).get("commit_classification", ""))
        if cls == "C1-SINGLE-MUTATION-ATOMIC":
            c20.append(f"{o}: classified C1 (must be C3 without a source-backed future atomic primitive)")
    # FP-VFS-003 applicability agrees with partial-state windows
    fp003_ops = fp_applicable.get("FP-VFS-003", set())
    for o in fp003_ops:
        rows = [r for k, r in tx_by.items() if k.split(".")[0] == o]
        if not rows:
            c20.append(f"FP-VFS-003 applicable to {o} but no transaction row")
            continue
        if all(r.get("partial_states", "").strip().lower().startswith("c1: none") for r in rows):
            c20.append(f"FP-VFS-003 applicable to {o} but transaction rows declare no partial window")
    check("C20", not c20, f"{len(c20)} transaction violations: {c20[:4]}")

    # ---------- C21 cleanup semantics ----------
    c21 = []
    cl = op_by.get("CleanupProcess", {})
    mom = cl.get("model_outcome_mapping", "")
    ec = cl.get("error_classes", "")
    if "ProcessNotBound" in mom:
        c21.append("CleanupProcess: ProcessNotBound present in model_outcome_mapping")
    if "ProcessNotBound" in ec and "(none)" not in ec and "no ProcessNotBound" not in ec:
        c21.append("CleanupProcess: ProcessNotBound listed as a live error class")
    if "InternalError" in ec and "no InternalError" not in ec and "(none)" not in ec:
        c21.append("CleanupProcess: InternalError listed as a live error class")
    ign, _ = load(v3c, "IGNORED-FIELDS.tsv", schemas)
    fdc = next((r for r in ign if "failed_delivery_cancellations" in r["field"]), None)
    if fdc is None:
        c21.append("IGNORED-FIELDS: failed_delivery_cancellations row missing")
    elif base_enum(fdc.get("classification", "")) == "IGNORE-WITH-PROOF":
        c21.append("failed_delivery_cancellations classified IGNORE-WITH-PROOF (must be COMPARE)")
    for marker in ("complete-success precondition", "FATAL-INFRASTRUCTURE", "early"):
        if marker not in mom + " " + cl.get("idempotency_replay", ""):
            c21.append(f"CleanupProcess policy: marker missing: {marker!r}")
    cl_tx = tx_by.get("CleanupProcess", {})
    cl_rb = rb_by.get("CleanupProcess", {})
    if "early" not in (cl_tx.get("commit_point", "") + cl_tx.get("ordered_write_2", "")
                       + cl_rb.get("first_mutation", "") + cl_rb.get("commit_point", "")):
        c21.append("CleanupProcess early-return barrier not covered in transaction/rollback rows")
    check("C21", not c21, f"{len(c21)} cleanup violations: {c21[:4]}")

    # ---------- C22 source-reference symbol identity ----------
    c22 = []
    critical = {
        "register_handle_as_fd": None, "set_next_request_id": None,
        "cleanup_process": None, "find_offer": None,
        "replay_claimed_handle": None, "commit_prepared_allocation": None,
        "cancel_handle_delivery": None, "cancel_moved_handle": None,
    }
    for e in eps:
        for k in critical:
            if e["symbol"].endswith("::" + k) or (" " + k) in e["symbol"] or e["symbol"].endswith(k):
                if e["start_line"] and e["end_line"] and e.get("blob"):
                    critical[k] = e
    for k, e in critical.items():
        if e is None:
            c22.append(f"critical symbol {k}: not span-verified in SOURCE-SURFACE entry_points")
    # span containment for cited ranges
    def span_of(sym):
        e = critical.get(sym)
        return (e["start_line"], e["end_line"]) if e else None
    ranges = [
        ("commit_prepared_allocation", 1870, 1880),
        ("replay_claimed_handle", 3295, 3366),
        ("cleanup_process", 3671, 3778),
        ("cancel_handle_delivery", 3062, 3157),
        ("cancel_moved_handle", 3198, 3264),
        ("register_handle_as_fd", 940, 951),
        ("set_next_request_id", 925, 927),
    ]
    for sym, a, b in ranges:
        sp = span_of(sym)
        if sp and not (sp[0] <= a and b <= sp[1]):
            c22.append(f"{sym}: cited {a}-{b} outside verified span {sp[0]}-{sp[1]}")
    # find_offer dedup ranges inside the offer transactions
    od = span_of("find_offer")
    for a, b, host in [(2675, 2683, "offer_delegated_handle_with_request"),
                       (2858, 2866, "offer_moved_handle_with_request")]:
        he = next((e for s, e in by_sym.items() if s.endswith(host)), None)
        if he and not (he["start_line"] <= a and b <= he["end_line"]):
            c22.append(f"find_offer dedup {a}-{b} outside {host} span {he['start_line']}-{he['end_line']}")
    # stale delivery-allocation reference forbidden
    for name in ["OPERATION-TRANSACTION-SURFACE.tsv", "ROLLBACK-COMMIT-POINTS.tsv",
                 "VFS-FAULT-POINTS.tsv", "OPERATION-MAPPING.tsv"]:
        text = raw(f"{v3c}/{name}")
        if "512-520" in text:
            c22.append(f"{name}: stale delivery-allocation reference security.rs:512-520")
    check("C22", not c22, f"{len(c22)} source-reference violations: {c22[:4]}")

    # ---------- C23 exact model-operation/source binding ----------
    c23 = []
    bindings = surface.get("operation_bindings", []) if not surface_errs else []
    catalog = {e.get("symbol"): e for e in surface.get("entry_points", []) + surface.get("supporting_source_facts", [])}
    if len(bindings) != 12:
        c23.append(f"operation_bindings count {len(bindings)} != 12")
    bnames = [b.get("model_operation") for b in bindings]
    if set(bnames) != model_ops or len(bnames) != len(set(bnames)):
        c23.append(f"binding operation set mismatch: missing={sorted(model_ops-set(bnames))} extra={sorted(set(bnames)-model_ops)}")
    for b in bindings:
        kind = b.get("mapping_kind")
        sig = b.get("signature", "")
        syms = b.get("live_symbols", [])
        if kind not in {"DIRECT", "COMPOSED", "FUTURE"}:
            c23.append(f"{b.get('model_operation')}: invalid mapping_kind {kind!r}")
        if "..." in sig or "VfsResult<...>" in sig:
            c23.append(f"{b.get('model_operation')}: signature contains placeholder")
        if kind == "DIRECT" and not syms:
            c23.append(f"{b.get('model_operation')}: direct binding has no live symbol")
        if kind == "COMPOSED" and not syms:
            c23.append(f"{b.get('model_operation')}: composed binding has no live symbols")
        if kind == "FUTURE" and (syms or not b.get("future_surface")):
            c23.append(f"{b.get('model_operation')}: future binding has live symbols or no future surface")
        for sym in syms:
            if sym not in catalog:
                c23.append(f"{b.get('model_operation')}: source symbol {sym} has no exact catalog entry")
        if kind == "DIRECT" and syms and syms[0] in catalog:
            canonical_sig = lambda value: re.sub(r"\s+|,\s*([)])", lambda m: ")" if m.group(1) else "", value or "")
            if canonical_sig(sig) != canonical_sig(catalog[syms[0]].get("signature")):
                c23.append(f"{b.get('model_operation')}: direct signature does not equal catalog signature")
    check("C23", not c23, f"{len(c23)} operation/source binding violations: {c23[:4]}")

    # ---------- C24 BindProcessContext composed semantics ----------
    c24 = []
    bind_b = next((b for b in bindings if b.get("model_operation") == "BindProcessContext"), None)
    bind_steps = [r for r in tables["COMPOSED-OPERATION-SURFACE.tsv"]
                  if r.get("model_operation") == "BindProcessContext"]
    bind_op = op_by.get("BindProcessContext", {})
    if not bind_b or bind_b.get("mapping_kind") != "COMPOSED":
        c24.append("BindProcessContext is not exactly one COMPOSED binding")
    if [int(r["step_ordinal"]) for r in bind_steps] != list(range(1, 8)):
        c24.append("BindProcessContext composed steps are not ordered 1..7")
    required_bind_symbols = {
        "VfsServer::process_namespaces", "ProcessNamespaceMap::contains_process",
        "VfsServer::process_security", "ProcessSecurityMap::context_table",
        "SecurityContextTable::resolve_context", "ProcessSecurityBindingTable::resolve_process_context",
        "VfsServer::process_security_mut", "ProcessSecurityMap::binding_table_mut",
        "ProcessSecurityBindingTable::bind_process_context"}
    if bind_b is None or not required_bind_symbols.issubset(set(bind_b.get("live_symbols", []))):
        c24.append("BindProcessContext source symbol composition is incomplete")
    step_text = " ".join(" ".join(r.values()) for r in bind_steps)
    for marker in ("contains_process", "resolve_context", "resolve_process_context", "bind_process_context", "precheck", "duplicate"):
        if marker.lower() not in step_text.lower():
            c24.append(f"BindProcessContext composed surface lacks {marker}")
    if "AlreadyExists" not in step_text:
        c24.append("BindProcessContext composed surface lacks AlreadyExists on the direct binder step")
    step_symbols = [r.get("live_symbol", "") for r in bind_steps]
    live_set = set(bind_b.get("live_symbols", [])) if bind_b else set()
    for s in step_symbols:
        if s and s not in live_set:
            c24.append(f"BindProcessContext step symbol {s} has no source-binding live symbol")
    if "AlreadyExists" not in bind_op.get("error_classes", "") or "InternalError" not in bind_op.get("error_classes", ""):
        c24.append("BindProcessContext direct error set lacks AlreadyExists/InternalError")
    if "NotFound" not in bind_op.get("error_classes", ""):
        c24.append("BindProcessContext composed precheck errors do not include NotFound")
    if "ProcessSecurityBindingTable::bind_process_context" not in bind_op.get("server_client_methods", ""):
        c24.append("BindProcessContext operation mapping does not name the actual direct binder")
    if "VfsServer::bind_process_context" in " ".join(bind_op.values()):
        c24.append("BindProcessContext contains forbidden fake VfsServer binder")
    check("C24", not c24, f"{len(c24)} BindProcessContext violations: {c24[:4]}")

    # ---------- C25 shared security-context lifecycle ----------
    c25 = []
    sec_rows = tables["SECURITY-CONTEXT-LIFECYCLE.tsv"]
    if len(sec_rows) != 1:
        c25.append(f"security lifecycle rows={len(sec_rows)}; expected one authoritative row")
    else:
        sr = sec_rows[0]
        if sr.get("context_kind") != "SHARED" or sr.get("privately_owned") != "false":
            c25.append("lifecycle is not SHARED with privately_owned=false")
        blob = " ".join(sr.values())
        for marker in ("multiple pids", "CleanupProcess", "RemoveSecurityContext", "context-scoped"):
            if marker.lower() not in blob.lower():
                c25.append(f"shared lifecycle lacks {marker}")
        if "auto-reclaim" not in blob.lower() or "explicit" not in blob.lower():
            c25.append("shared lifecycle does not state cleanup/explicit retirement distinction")
    setup_live = next((r for r in live if r.get("model_operation") == "SetupSecurityContext"), {})
    if "create_shared_context" not in setup_live.get("live_symbol", ""):
        c25.append("SetupSecurityContext does not use create_shared_context")
    if "context-scoped" not in op_by.get("SetProcessCreds", {}).get("wire_or_admin_path", "") + " " + op_by.get("SetProcessCreds", {}).get("snapshot_observable_effects", ""):
        c25.append("SetProcessCreds is not documented as context-scoped")
    if not any("affected pid" in " ".join(r.values()).lower() for r in tables["D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"]):
        c25.append("D3 snapshot contract lacks affected pid propagation")
    if "process_creds[pid]" in raw(f"{v3c}/OPERATION-MAPPING.tsv") and "no isolated process_creds" not in raw(f"{v3c}/OPERATION-MAPPING.tsv"):
        c25.append("operation mapping retains isolated process_creds semantics")
    check("C25", not c25, f"{len(c25)} security-context lifecycle violations: {c25[:4]}")

    # ---------- C26 future InsertHandle surface ----------
    c26 = []
    ins = tables["INSERT-HANDLE-FUTURE-SURFACE.tsv"]
    if len(ins) != 1:
        c26.append(f"InsertHandle future rows={len(ins)}; expected one")
    else:
        ir = ins[0]
        iblob = " ".join(ir.values())
        exact_sig = "pub fn install_handle<T: VfsTransport>(&mut self, server: &mut VfsServer, client: &mut VfsClient<T>, ids: &mut dyn ValidationVfsIdRegistry, pid: ProcessId, model_object: ModelObjectId, rights: VfsRights, flags: OpenFlags, mode: FileMode) -> VfsResult<ValidationFixtureInstall>"
        if ir.get("exact_signature") != exact_sig:
            c26.append("InsertHandle future signature is not exact")
        for marker in ("ValidationVfsFixtureHarness", "&mut VfsServer", "&mut VfsClient<T>", "&mut dyn ValidationVfsIdRegistry", "model_object", "driver", "server", "client", "D4", "close driver handle", "BLOCKED-ON-LIVE-SURFACE"):
            if marker.lower() not in iblob.lower():
                c26.append(f"InsertHandle future surface lacks {marker}")
        if "duplicate" not in iblob.lower() or "pid, model_object" not in iblob:
            c26.append("InsertHandle future surface lacks duplicate-key semantics")
    if "VfsServer-only" in " ".join(" ".join(r.values()) for r in ins):
        c26.append("InsertHandle future surface is server-only")
    if "ValidationVfsIdRegistry" not in op_by.get("InsertHandle", {}).get("server_client_methods", ""):
        c26.append("InsertHandle operation mapping lacks harness owner")
    check("C26", not c26, f"{len(c26)} InsertHandle future-surface violations: {c26[:4]}")

    # ---------- C27 D4 object identity and request-id ownership ----------
    c27 = []
    ign_rows = tables["IGNORED-FIELDS.tsv"]
    req = next((r for r in ign_rows if r.get("field", "").startswith("VfsMessageHeader.request_id")), None)
    obj = next((r for r in ign_rows if r.get("field", "").startswith("ModelObjectId") or "object" in r.get("field", "").lower()), None)
    if req is None or "D4-IF-007" not in req.get("classification", ""):
        c27.append("request_id is not D4-IF-007 dependent")
    else:
        rb = " ".join(req.values())
        for marker in ("#[cfg(test)]", "MUST NOT", "production"):
            if marker.lower() not in rb.lower():
                c27.append(f"request_id evidence lacks {marker}")
    d4_007 = next((r for r in tables["D4-REQUIRED-ID-INTERFACE.tsv"] if r.get("interface_id") == "D4-IF-007"), {})
    d4_010 = next((r for r in tables["D4-REQUIRED-ID-INTERFACE.tsv"] if r.get("interface_id") == "D4-IF-010"), {})
    if "D4-IF-007" not in " ".join(d4_007.values()) or "set_next_request_id" not in " ".join(d4_007.values()):
        c27.append("D4-IF-007 allocator/setter boundary is incomplete")
    d4_010_blob = " ".join(d4_010.values()).lower()
    if "model_object" not in " ".join(d4_010.values()) + " " + " ".join(" ".join(r.values()) for r in ins):
        c27.append("D4-IF-010 does not normalize model_object")
    if "ignored" in d4_010_blob and "not ignored" not in d4_010_blob:
        c27.append("D4-IF-010 incorrectly ignores object identity")
    check("C27", not c27, f"{len(c27)} D4 identity/request-id violations: {c27[:4]}")

    # ---------- C28 delivery receipt lifecycle ----------
    c28 = []
    life = tables["DELIVERY-RECEIPT-LIFECYCLE.tsv"]
    expected_life = [("Copy", "Pending", "true", "false"), ("Copy", "Claimed", "true", "false"),
                     ("Copy", "Claimed", "true", "true"), ("Copy", "Cancelled", "true", "false"),
                     ("Move", "Pending", "false", "false"), ("Move", "Claimed", "false", "false"),
                     ("Move", "Claimed", "false", "true"), ("Move", "Claimed", "true", "false"),
                     ("Move", "Cancelled", "false", "true"), ("Move", "Cancelled", "false", "true")]
    present = {(r.get("mode"), r.get("state"), r.get("source_ack"), r.get("target_ack")) for r in life}
    for key in expected_life:
        need = 2 if key == ("Move", "Cancelled", "false", "true") else 1
        if sum(1 for r in life if (r.get("mode"), r.get("state"), r.get("source_ack"), r.get("target_ack")) == key) < need:
            c28.append(f"missing receipt lifecycle tuple {key}")
    life_txt = " ".join(" ".join(r.values()) for r in life).lower()
    for marker in ("deletes every copy", "both ack", "source cleanup", "absent"):
        if marker not in life_txt:
            c28.append(f"receipt lifecycle lacks {marker}")
    cleanup_life = [r for r in life if "source cleanup" in r.get("trigger", "").lower()]
    if not cleanup_life or not any("absent" in r.get("record_after_trigger", "").lower() for r in cleanup_life):
        c28.append("Move Cancelled source cleanup does not prove receipt absence")
    if not any("deletes the receipt when the other ack is already true" in r.get("record_after_trigger", "").lower() for r in life):
        c28.append("Move dual-ACK deletion rule is missing")
    for iid in ("D3-IF-005", "D3-IF-007"):
        if iid not in " ".join(" ".join(r.values()) for r in tables["D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"]):
            c28.append(f"receipt lifecycle dependency {iid} missing")
    check("C28", not c28, f"{len(c28)} receipt-lifecycle violations: {c28[:4]}")

    # ---------- C29 replay classification ----------
    c29 = []
    allowed_replay = {"TRANSPORT-IDEMPOTENT-SAME-REQUEST", "TERMINAL-IDEMPOTENT",
                      "SEMANTIC-REEXECUTION-NEW-ID", "PAYLOAD-MISMATCH-CONTRACT-VIOLATION",
                      "NONREPLAYABLE", "SNAPSHOT-RECONCILE-ONLY"}
    replay = tables["REPLAY-CLASSIFICATION.tsv"]
    for r in replay:
        if r.get("replay_class") not in allowed_replay:
            c29.append(f"{r.get('surface')} {r.get('operation')}: invalid replay class")
    replay_blob = " ".join(" ".join(r.values()) for r in replay)
    for marker in ("OfferCopy", "OfferMove", "ClaimDelivery", "AcknowledgeHandleMove", "AcknowledgeHandleClaim", "PAYLOAD-MISMATCH-CONTRACT-VIOLATION", "NO second mutation"):
        if marker not in replay_blob and marker not in " ".join(op_by.get("OfferCopy", {}).values()):
            c29.append(f"replay catalogue lacks {marker}")
    if len({r.get("operation_or_opcode") for r in replay if r.get("surface") == "MODEL"} & model_ops) != 12:
        c29.append("replay catalogue does not cover all model operations")
    check("C29", not c29, f"{len(c29)} replay-classification violations: {c29[:4]}")

    # ---------- C30 cancel error branches ----------
    c30 = []
    cancel = tables["CANCEL-ERROR-BRANCHES.tsv"]
    if not cancel:
        c30.append("cancel error branch table is empty")
    cancel_blob = " ".join(" ".join(r.values()) for r in cancel)
    for mode in ("Copy", "Move"):
        if not any(r.get("mode") == mode and "wire" in r.get("precondition", "") for r in cancel):
            c30.append(f"{mode}: wire validation branch missing")
    if "PermissionDenied" in " ".join(r.get("live_error", "") for r in cancel):
        c30.append("PermissionDenied appears as a direct live cancel error")
    for marker in ("NotFound", "Unsupported", "InternalError", "InvalidOpcode", "InvalidMessageSize"):
        if marker not in cancel_blob:
            c30.append(f"cancel branch lacks {marker}")
    if "adapter-side ownership" not in cancel_blob:
        c30.append("cancel table lacks named adapter-side ownership precheck")
    check("C30", not c30, f"{len(c30)} cancel-branch violations: {c30[:4]}")

    # ---------- C31 pre-delete D3 observation contract ----------
    c31 = []
    d3_blob = " ".join(" ".join(r.values()) for r in tables["D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"])
    if "pre-cleanup receipt hook" not in d3_blob or "MUST NOT require a cancelled record after source cleanup" not in d3_blob:
        c31.append("D3 cleanup row lacks pre-delete/absent receipt observation semantics")
    if "D3-IF-005" not in d3_blob or "pre-delete" not in d3_blob.lower():
        c31.append("D3-IF-005 does not name pre-delete terminal visibility")
    if "pre-delete" not in " ".join(" ".join(r.values()) for r in tables["DELIVERY-RECEIPT-LIFECYCLE.tsv"]).lower():
        c31.append("receipt lifecycle lacks pre-delete observation point")
    check("C31", not c31, f"{len(c31)} D3 observation violations: {c31[:4]}")

    # ---------- C32 source symbol/catalogue integrity ----------
    c32 = []
    for sym, ce in catalog.items():
        if not re.fullmatch(r"[A-Za-z0-9_]+::[A-Za-z0-9_]+", sym or ""):
            c32.append(f"invalid source symbol spelling {sym!r}")
        path = ce.get("path", "")
        if not path.startswith("crates/") or not path.endswith(".rs"):
            c32.append(f"{sym}: invalid source path {path!r}")
        line = ce.get("line", ce.get("start_line"))
        if not isinstance(line, int) or line <= 0:
            c32.append(f"{sym}: invalid source line")
        if "..." in ce.get("signature", ""):
            c32.append(f"{sym}: source signature contains ellipsis")
    for b in bindings:
        for sym in b.get("live_symbols", []):
            if sym not in catalog:
                c32.append(f"{b.get('model_operation')}: unmatched live symbol {sym}")
    check("C32", not c32, f"{len(c32)} source-catalogue violations: {c32[:4]}")

    verifier_source = Path(__file__).read_text(encoding="utf-8")
    required_call = "\n        rb1_" + "r1_checks(v3c, args, results)\n"
    if required_call not in verifier_source:
        results.append(("RB1-R1-C13", False, "no-bypass gate: RB1 verifier call is absent"))
    else:
        rb1_r1_checks(v3c, args, results)

    failed = [r for r in results if not r[1]]
    for cid, ok, detail in results:
        print(f"{'PASS' if ok else 'FAIL'} {cid} {detail}")
    print(f"verdict: {'PASS' if not failed else 'FAIL'} ({len(results)-len(failed)}/{len(results)} checks)")
    sys.exit(0 if not failed else 1)


def load_surface(v3c):
    errs = []
    try:
        text = raw(f"{v3c}/SOURCE-SURFACE.json")
        surface = json.loads(text)
    except Exception as e:
        return {}, [f"SOURCE-SURFACE.json unreadable: {e}"]
    try:
        want = raw(f"{v3c}/SOURCE-SURFACE.sha256").split()[0]
        got = hashlib.sha256(raw(f"{v3c}/SOURCE-SURFACE.json").encode()).hexdigest()
        if want != got:
            errs.append(f"SOURCE-SURFACE.sha256 mismatch: manifest {want} actual {got}")
    except Exception as e:
        errs.append(f"SOURCE-SURFACE.sha256 check failed: {e}")
    return surface, errs
if __name__ == "__main__":
    main()
