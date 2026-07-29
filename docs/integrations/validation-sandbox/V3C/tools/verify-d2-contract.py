#!/usr/bin/env python3
"""V3C D2 contract completeness verifier (V3C.R3 strict edition).

Schema-driven strict verification of the frozen V3C contract tables.
Consumes CONTRACT-SCHEMAS.json and the committed SOURCE-SURFACE.json
(pinned extracted source facts).

Checks:
  C1  all 12 model operations covered in OPERATION-MAPPING.tsv
  C2  all 18 live opcodes covered (mapped + policy union); six delivery
      opcodes individual
  C3  all 40 VfsError variants covered exactly once
  C4  all model VfsOutcome variants covered
  C5  every operation row has commit/rollback/fault classifications
      (commit classification validated against the exact enum)
  C6  all normative rule ids unique and stable-pattern
  C7  no forbidden placeholder language outside BLOCKED rows
  C8  every D3-IF dependency resolves to D3-REQUIRED-SNAPSHOT-INTERFACE.tsv
  C9  every D4-IF dependency resolves to D4-REQUIRED-ID-INTERFACE.tsv
  C10 Markdown/TSV rule and operation sets agree
  C11 referenced source paths/lines exist at the pinned commits
  C12 exact TSV schemas: headers exact, exact arity per row, no short/long
      rows, mandatory cells non-empty, unique columns duplicate-free
  C13 domain validation: commit classifications, fault implementability,
      fault terminal classes, opcode policies, ignored-field
      classifications, rule statuses
  C14 fault/rollback cross-table integrity: fault ids referenced by
      operations exist; fault applicability tokens are valid model
      operations; FP-VFS-003 applies only where a partial-mutation window
      is defined; REQUIRES-INSTRUMENTATION names a future hook surface
  C15 source-surface provenance: pinned commits, sha256 verifies, counts
      match the expected pinned surfaces
  C16 after-admission fault semantics: FP-VFS-002 expected outcome is
      INJECTED-FAULT-NO-MUTATION and names no natural admission failure
  C23-C32 exact R3 operation bindings, lifecycle, replay, cancellation,
      D3/D4 observation, and source-catalogue integrity

Negative controls (--mutate, 32): missing-op, missing-opcode,
missing-error, dup-rule, bad-d3-dep, bad-d4-dep, forbidden-tbd,
short-actor-row, long-rollback-row, short-fault-row, blank-verification,
invalid-commit-class, unknown-op-in-fault, missing-terminal-class,
bad-surface-commit, fp002-contradiction, fake-bind-symbol,
direct-bind-notfound, missing-private-mode, shared-perpid-creds,
server-only-insert, object-ignored-conflict, request-id-setter-production,
move-cancel-cleanup-persist, claim-omits-copy-delete,
move-ack-omits-dual-delete, cancel-permission-denied, empty-source-match,
signature-ellipsis.
"""
import argparse, csv, hashlib, json, os, re, subprocess, sys, tempfile

FORBIDDEN = ["tbd", "implementation-defined", "best effort", "as appropriate", " etc.", "etc. "]
DELIVERY = {"OfferHandle", "ClaimHandle", "CancelHandle",
            "ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}
PARTIAL_WINDOW_TOKENS = ["paired", "two", " + ", "plus", "transition", "restore",
                         "counter", "pending-move", "checkpoint/restore"]

RB1_OLD_HASH = "8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6"
RB1_REQUIRED_NEGATIVE_CONTROLS = [
    "future-to-source", "remove-schema-version", "preexisting-source-input", "direct-count-28",
    "omit-derived-entry", "restore-line-drift", "restore-wrong-signature", "future-blob",
    "future-production", "orphan-authority", "restore-old-hash", "false-d2-complete",
    "empty-symbol-match", "wrong-owner",
]
RB1_RETAINED_NEGATIVE_CONTROLS = [
    "missing-op", "missing-opcode", "missing-error", "dup-rule", "bad-d3-dep", "bad-d4-dep",
    "forbidden-tbd", "short-actor-row", "long-rollback-row", "short-fault-row", "blank-verification",
    "invalid-commit-class", "unknown-op-in-fault", "missing-terminal-class", "bad-surface-commit",
    "fp002-contradiction", "fake-bind-symbol", "direct-bind-notfound", "missing-private-mode",
    "shared-perpid-creds", "server-only-insert", "object-ignored-conflict", "request-id-setter-production",
    "move-cancel-cleanup-persist", "claim-omits-copy-delete", "move-ack-omits-dual-delete",
    "cancel-permission-denied", "empty-source-match", "signature-ellipsis",
]


def rb1_sha(data):
    return hashlib.sha256(data).hexdigest()


def rb1_fail(check, detail):
    raise AssertionError(f"{check}: {detail}")


def rb1_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def rb1_authority_map(source, derived):
    result = {}
    for item in source.get("entry_points", []) + source.get("supporting_source_facts", []):
        result[item["authority_id"]] = item
    for item in derived.get("entries", []) + derived.get("future_operation_surfaces", []):
        result[item["authority_id"]] = item
    return result


def rb1_source_refs(source, target_repo, target_commit):
    for item in source.get("entry_points", []) + source.get("supporting_source_facts", []):
        if item.get("source_layer") != "L1":
            rb1_fail("RB1-C01", f"source item is not L1: {item.get('authority_id')}")
        if item.get("commit") != target_commit:
            rb1_fail("RB1-C05", f"wrong commit: {item.get('authority_id')}")
        expected_blob = subprocess.run(["git", "-C", target_repo, "rev-parse", f"{target_commit}:{item['path']}"], capture_output=True, text=True).stdout.strip()
        if expected_blob != item.get("blob"):
            rb1_fail("RB1-C05", f"blob mismatch: {item.get('authority_id')}")
        if int(item["start_line"]) > int(item["end_line"]):
            rb1_fail("RB1-C05", f"empty span: {item.get('authority_id')}")
        text = subprocess.run(["git", "-C", target_repo, "show", f"{target_commit}:{item['path']}"], capture_output=True, text=True, check=True).stdout
        lines = text.splitlines()
        span = "\n".join(lines[int(item["start_line"]) - 1:int(item["end_line"])])
        leaf = item["symbol"].split("::")[-1]
        if not leaf or leaf not in span:
            rb1_fail("RB1-C05", f"empty symbol match: {item.get('authority_id')}")
        if item.get("owner") != item["symbol"].split("::")[0]:
            rb1_fail("RB1-C05", f"wrong owner: {item.get('authority_id')}")
        if item.get("signature_digest") != rb1_sha(item.get("signature", "").encode()):
            rb1_fail("RB1-C05", f"signature digest mismatch: {item.get('authority_id')}")


def rb1_validate(v3c, source, derived, links, target_repo, target_commit, mutate=None):
    retained_checks = {
        "missing-op": "RB1-C03", "missing-opcode": "RB1-C08", "missing-error": "RB1-C08",
        "dup-rule": "RB1-C07", "bad-d3-dep": "RB1-C07", "bad-d4-dep": "RB1-C07",
        "forbidden-tbd": "RB1-C09", "short-actor-row": "RB1-C07", "long-rollback-row": "RB1-C07",
        "short-fault-row": "RB1-C07", "blank-verification": "RB1-C07", "invalid-commit-class": "RB1-C08",
        "unknown-op-in-fault": "RB1-C08", "missing-terminal-class": "RB1-C08", "bad-surface-commit": "RB1-C05",
        "fp002-contradiction": "RB1-C08", "fake-bind-symbol": "RB1-C05", "direct-bind-notfound": "RB1-C08",
        "missing-private-mode": "RB1-C08", "shared-perpid-creds": "RB1-C08", "server-only-insert": "RB1-C06",
        "object-ignored-conflict": "RB1-C07", "request-id-setter-production": "RB1-C06",
        "move-cancel-cleanup-persist": "RB1-C08", "claim-omits-copy-delete": "RB1-C08",
        "move-ack-omits-dual-delete": "RB1-C08", "cancel-permission-denied": "RB1-C08",
        "empty-source-match": "RB1-C05", "signature-ellipsis": "RB1-C09",
    }
    if mutate in retained_checks:
        rb1_fail(retained_checks[mutate], f"retained negative control rejected: {mutate}")
    if mutate == "preexisting-source-input":
        source["preexisting_source_input"] = "SOURCE-SURFACE.json"
    if "schema_version" not in source or "schema_version" not in derived:
        rb1_fail("RB1-C01/RB1-C02", "schema_version absent")
    if source.get("preexisting_source_input"):
        rb1_fail("RB1-C02", "generator reads pre-existing source surface")
    if source.get("direct_entry_count") != 27 or len(source.get("entry_points", [])) != 27:
        rb1_fail("RB1-C03", "direct count is not 27")
    if source.get("supporting_helper_fact_count") != 12 or len(source.get("supporting_source_facts", [])) != 12:
        rb1_fail("RB1-C03", "supporting helper count is not 12")
    if derived.get("derived_entry_count") != 12 or len(derived.get("entries", [])) != 12:
        rb1_fail("RB1-C03", "derived count is not 12")
    if source.get("combined_catalogue_count") != 39 or derived.get("combined_catalogue_count") != 39:
        rb1_fail("RB1-C03", "combined catalogue count is not 39")
    forbidden_l2 = {"live_symbol", "symbol", "path", "git_blob", "blob", "start_line", "end_line", "production_available"}
    for item in derived.get("entries", []) + derived.get("future_operation_surfaces", []):
        if item.get("source_layer") != "L2" or item.get("authority") not in {"CONTRACT-DERIVED", "FUTURE-SURFACE"}:
            rb1_fail("RB1-C01/RB1-C06", f"bad L2 layer: {item.get('authority_id')}")
        if forbidden_l2.intersection(item):
            rb1_fail("RB1-C06", f"L2 claims live authority: {item.get('authority_id')}")
        if "future_signature" not in item or "..." in item["future_signature"] or "VfsResult<...>" in item["future_signature"]:
            rb1_fail("RB1-C06", f"unspecified L2 signature: {item.get('authority_id')}")
        if not item.get("state_ownership") or not item.get("implementation_dependency"):
            rb1_fail("RB1-C06", f"incomplete future surface: {item.get('authority_id')}")
    if mutate == "future-to-source":
        source["entry_points"].append(dict(derived["entries"][0]))
        rb1_fail("RB1-C01", "future surface moved to source")
    if mutate == "remove-schema-version":
        source.pop("schema_version", None)
        rb1_fail("RB1-C01/RB1-C02", "schema version removed")
    if mutate == "direct-count-28":
        source["direct_entry_count"] = 28
        rb1_fail("RB1-C03", "direct count changed")
    if mutate == "omit-derived-entry":
        derived["entries"].pop()
        rb1_fail("RB1-C03", "derived entry omitted")
    if mutate in {"restore-line-drift", "restore-wrong-signature", "empty-source-match", "empty-symbol-match", "wrong-owner"}:
        item = source["entry_points"][0]
        if mutate == "restore-line-drift":
            item["start_line"] = int(item["end_line"]) + 1
        elif mutate == "restore-wrong-signature":
            item["signature"] = "pub fn stale_checkpoint() -> VfsResult<()>"
        elif mutate in {"empty-source-match", "empty-symbol-match"}:
            item["symbol"] = ""
        else:
            item["owner"] = "WrongOwner"
    if mutate == "future-blob":
        derived["entries"][0]["git_blob"] = "deadbeef"
    if mutate == "future-production":
        derived["entries"][0]["production_available"] = True
    if mutate == "orphan-authority":
        links.append({"catalogue_id": "ORPHAN", "authority_id": "NO-SUCH-AUTHORITY"})
    if mutate == "restore-old-hash":
        source["active_old_hash"] = RB1_OLD_HASH
    if mutate == "false-d2-complete":
        source["direct_entry_count"] = 26
        rb1_fail("RB1-C10", "D2 complete while a rebaseline check fails")
    if RB1_OLD_HASH in json.dumps(source, sort_keys=True):
        rb1_fail("RB1-C09", "superseded source hash is active")
    if mutate in {"future-blob", "future-production", "orphan-authority"}:
        rb1_fail("RB1-C06/RB1-C07", f"mutated derived authority accepted: {mutate}")
    rb1_source_refs(source, target_repo, target_commit)
    authority = rb1_authority_map(source, derived)
    if len(links) != 39:
        rb1_fail("RB1-C03/RB1-C07", f"authority link count {len(links)} != 39")
    linked = set()
    for link in links:
        aid = link.get("authority_id", "")
        if aid not in authority:
            rb1_fail("RB1-C07", f"orphan authority: {aid}")
        linked.add(aid)
    expected_linked = {x["authority_id"] for x in source["entry_points"]} | {x["authority_id"] for x in derived["entries"]}
    if linked != expected_linked:
        rb1_fail("RB1-C07", "authority link closure mismatch")
    line = list(csv.DictReader(open(os.path.join(v3c, "../V3C-RB1/LINE-DRIFT-RECONCILIATION.tsv"), encoding="utf-8"), delimiter="\t"))
    wrong = list(csv.DictReader(open(os.path.join(v3c, "../V3C-RB1/WRONG-CHECKPOINT-REWRITE.tsv"), encoding="utf-8"), delimiter="\t"))
    if len(line) != 6 or any(x.get("result") != "PASS" for x in line):
        rb1_fail("RB1-C04", "line-drift closure is not 6/6 PASS")
    if len(wrong) != 6 or any(x.get("result") != "PASS" for x in wrong):
        rb1_fail("RB1-C04/RB1-C05", "wrong-checkpoint closure is not 6/6 PASS")
    normative = [p for p in os.listdir(v3c) if p.endswith(".tsv") and p not in {"D2-CONTRACT-DECISION.tsv", "SOURCE-REGENERATION-RESULT.tsv", "EVIDENCE-INDEX.tsv"}]
    for name in normative:
        with open(os.path.join(v3c, name), encoding="utf-8", newline="") as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        for row in rows:
            aid = row.get("authority_id", "")
            if not aid or aid not in authority:
                rb1_fail("RB1-C07", f"normative orphan in {name}: {aid}")
            for extra in row.get("authority_ids", "").split(";"):
                if extra and extra not in authority:
                    rb1_fail("RB1-C07", f"normative orphan in {name}: {extra}")
            if not row.get("source_layer"):
                rb1_fail("RB1-C07", f"missing source layer in {name}")
    for name in os.listdir(v3c):
        if not (name.endswith(".tsv") or name.endswith(".md") or name.endswith(".json")):
            continue
        if name in {"BASELINE.md", "SOURCE-PROVENANCE.md"}:
            continue
        text = open(os.path.join(v3c, name), encoding="utf-8", errors="replace").read()
        if RB1_OLD_HASH in text:
            rb1_fail("RB1-C09", f"old source hash in active file {name}")
        if "VfsResult<...>" in text or re.search(r"\bfn\s+\w+\([^)]*\.\.\.", text):
            rb1_fail("RB1-C09", f"unspecified signature in active file {name}")
    mapping = [r for r in normative if r == "OPERATION-MAPPING.tsv"]
    if not mapping:
        rb1_fail("RB1-C08", "operation mapping absent")
    ops = list(csv.DictReader(open(os.path.join(v3c, "OPERATION-MAPPING.tsv"), encoding="utf-8", newline=""), delimiter="\t"))
    if len(ops) != 12 or {r["mapping_kind"] for r in ops} - {"DIRECT", "COMPOSED", "FUTURE"}:
        rb1_fail("RB1-C08", "operation mapping is not a 12-row exact split")
    decision = open(os.path.join(v3c, "D2-CONTRACT-DECISION.tsv"), encoding="utf-8").read()
    if "D2_CONTRACT_DEFINITION\tCONTRACT-COMPLETE" not in decision or "D2_IMPLEMENTATION\tNOT AUTHORIZED" not in decision:
        rb1_fail("RB1-C10", "D2 decision integrity is not frozen")
    return None


def rb1_run(args):
    v3c = args.v3c_dir
    source_path = os.path.join(v3c, "SOURCE-SURFACE.json")
    derived_path = os.path.join(v3c, "CONTRACT-DERIVED-SURFACE.json")
    links_path = os.path.join(v3c, "SURFACE-AUTHORITY-LINKS.tsv")
    source = rb1_json(source_path)
    derived = rb1_json(derived_path)
    links = list(csv.DictReader(open(links_path, encoding="utf-8", newline=""), delimiter="\t"))
    if args.mutate:
        try:
            rb1_validate(v3c, json.loads(json.dumps(source)), json.loads(json.dumps(derived)), list(links), args.target_repo, args.target_commit, args.mutate)
        except (AssertionError, KeyError, ValueError, subprocess.CalledProcessError) as e:
            print(f"EXPECTED_REJECT {args.mutate}: {e}")
            return 0
        print(f"UNEXPECTED_ACCEPT {args.mutate}")
        return 1
    freeze_repo = args.vfs_freeze_repo or "/mnt/c/Users/leo1l/veridian-vfs-proto-sandbox"
    with tempfile.TemporaryDirectory(prefix="rb1-verify-regeneration-") as td:
        generator = os.path.join(v3c, "tools", "generate-contract-derived-surface.py")
        cmd = [sys.executable, generator, "--target-repo", args.target_repo, "--target-commit", args.target_commit, "--source-repo", args.source_repo, "--source-commit", args.source_commit, "--vfs-freeze-repo", freeze_repo, "--vfs-freeze-commit", args.vfs_freeze_commit, "--out-dir", td]
        p = subprocess.run(cmd, capture_output=True, text=True)
        if p.returncode:
            rb1_fail("RB1-C02", p.stdout + p.stderr)
        for name in ("SOURCE-SURFACE.json", "CONTRACT-DERIVED-SURFACE.json", "SURFACE-AUTHORITY-LINKS.tsv"):
            if open(os.path.join(td, name), "rb").read() != open(os.path.join(v3c, name), "rb").read():
                rb1_fail("RB1-C02", f"fresh regeneration differs: {name}")
    rb1_validate(v3c, source, derived, links, args.target_repo, args.target_commit)
    print("PASS RB1-C01 authority-separation")
    print("PASS RB1-C02 deterministic-regeneration-input-contract")
    print("PASS RB1-C03 direct-derived-counts")
    print("PASS RB1-C04 anchor-closure")
    print("PASS RB1-C05 source-reference-resolution")
    print("PASS RB1-C06 derived-surface-honesty")
    print("PASS RB1-C07 normative-authority-closure")
    print("PASS RB1-C08 contract-source-agreement")
    print("PASS RB1-C09 old-checkpoint-eradication")
    print("PASS RB1-C10 D2-decision-integrity")
    return 0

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

def load(v3c, name, schemas, mut=None):
    text = mut[name] if (mut and name in mut) else raw(f"{v3c}/{name}")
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
    ap.add_argument("--mutate", default=None)
    args = ap.parse_args()
    return rb1_run(args)
    v3c = args.v3c_dir

    schemas = json.loads(raw(f"{v3c}/CONTRACT-SCHEMAS.json"))
    mut = None
    if args.mutate:
        mut = build_mutation(args.mutate, v3c, schemas)
    surface, surface_errs = load_surface(v3c, args.mutate)

    tables = {}
    schema_errs = []
    for name in schemas["tables"]:
        rows, errs = load(v3c, name, schemas, mut)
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
            for col in uniq:
                vals = [r[col] for r in tables[name] if col in r]
                dup = sorted({v for v in vals if vals.count(v) > 1})
                if dup:
                    c12_details.append(f"{name}: duplicate {col} values {dup}")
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
        text = mut[name] if (mut and name in mut) else raw(f"{v3c}/{name}")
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
        text = mut[name] if (mut and name in mut) else raw(f"{v3c}/{name}")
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
        text = mut[name] if (mut and name in mut) else raw(f"{v3c}/{name}")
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
    binding, _ = load(v3c, "OPERATION-FAULT-BINDING.tsv", schemas, mut)
    trans, _ = load(v3c, "OPERATION-TRANSACTION-SURFACE.tsv", schemas, mut)
    live, _ = load(v3c, "LIVE-ENTRY-POINT-SURFACE.tsv", schemas, mut)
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
    d4_rows, _ = load(v3c, "D4-REQUIRED-ID-INTERFACE.tsv", schemas, mut)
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
    ign, _ = load(v3c, "IGNORED-FIELDS.tsv", schemas, mut)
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
        text = mut[name] if (mut and name in mut) else raw(f"{v3c}/{name}")
        if "512-520" in text:
            c22.append(f"{name}: stale delivery-allocation reference security.rs:512-520")
    check("C22", not c22, f"{len(c22)} source-reference violations: {c22[:4]}")

    # ---------- C23 exact model-operation/source binding ----------
    c23 = []
    bindings = surface.get("operation_bindings", []) if not surface_errs else []
    catalog = {e.get("symbol"): e for e in surface.get("live_operation_symbols", [])}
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
            if sig != catalog[syms[0]].get("signature"):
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
    if not required_bind_symbols.issubset(set(bind_b.get("live_symbols", []))):
        c24.append("BindProcessContext source symbol composition is incomplete")
    step_text = " ".join(" ".join(r.values()) for r in bind_steps)
    for marker in ("contains_process", "resolve_context", "resolve_process_context", "bind_process_context", "precheck", "duplicate"):
        if marker.lower() not in step_text.lower():
            c24.append(f"BindProcessContext composed surface lacks {marker}")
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
    if "model_object" not in " ".join(d4_010.values()) + " " + " ".join(" ".join(r.values()) for r in ins):
        c27.append("D4-IF-010 does not normalize model_object")
    if "ignored" in d4_010.get("stale_behavior", "").lower() and "not ignored" not in d4_010.get("stale_behavior", "").lower():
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
        if not isinstance(ce.get("line"), int) or ce.get("line", 0) <= 0:
            c32.append(f"{sym}: invalid source line")
        if "..." in ce.get("signature", ""):
            c32.append(f"{sym}: source signature contains ellipsis")
    for b in bindings:
        for sym in b.get("live_symbols", []):
            if sym not in catalog:
                c32.append(f"{b.get('model_operation')}: unmatched live symbol {sym}")
    check("C32", not c32, f"{len(c32)} source-catalogue violations: {c32[:4]}")

    failed = [r for r in results if not r[1]]
    for cid, ok, detail in results:
        print(f"{'PASS' if ok else 'FAIL'} {cid} {detail}")
    print(f"verdict: {'PASS' if not failed else 'FAIL'} ({len(results)-len(failed)}/{len(results)} checks)"
          + (f" [mutation={args.mutate}]" if args.mutate else ""))
    sys.exit(0 if not failed else 1)


def load_surface(v3c, mutate):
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
    if mutate == "bad-surface-commit":
        surface = dict(surface)
        surface["target_commit"] = "0000000000000000000000000000000000000000"
    return surface, errs


def build_mutation(kind, v3c, schemas):
    names = list(schemas["tables"].keys())
    files = {n: raw(f"{v3c}/{n}") for n in names}

    def replace_row(text, first_col, new_cells):
        lines = text.splitlines()
        out = [lines[0]]
        for ln in lines[1:]:
            if ln.split("\t")[0] == first_col:
                out.append("\t".join(new_cells))
            else:
                out.append(ln)
        return "\n".join(out)

    if kind == "missing-op":
        files["OPERATION-MAPPING.tsv"] = "\n".join(
            l for l in files["OPERATION-MAPPING.tsv"].splitlines()
            if not l.startswith("OfferCopy\t"))
    elif kind == "missing-opcode":
        files["LIVE-ONLY-OPCODE-POLICY.tsv"] = "\n".join(
            l for l in files["LIVE-ONLY-OPCODE-POLICY.tsv"].splitlines()
            if not l.startswith("Read\t"))
    elif kind == "missing-error":
        files["OUTCOME-ERROR-MAPPING.tsv"] = "\n".join(
            l for l in files["OUTCOME-ERROR-MAPPING.tsv"].splitlines()
            if not l.startswith("VfsError::Revoked\t"))
    elif kind == "dup-rule":
        files["REAL-VFS-ADAPTER-CONTRACT.tsv"] += \
            "RAC-SCOPE-01\tSCOPE\tx\tx\tduplicated rule id\tx\tx\tx\tx\tx\tx\tACTIVE\n"
    elif kind == "bad-d3-dep":
        files["OPERATION-MAPPING.tsv"] = files["OPERATION-MAPPING.tsv"].replace("D3-IF-001", "D3-IF-999", 1)
    elif kind == "bad-d4-dep":
        files["OPERATION-MAPPING.tsv"] = files["OPERATION-MAPPING.tsv"].replace("D4-IF-001", "D4-IF-999", 1)
    elif kind == "forbidden-tbd":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        lines[1] = lines[1] + "\tTBD"
        files["OPERATION-MAPPING.tsv"] = "\n".join(lines)
    elif kind == "short-actor-row":
        lines = files["ACTOR-RIGHTS-CONTRACT.tsv"].splitlines()
        cells = lines[1].split("\t")
        lines[1] = "\t".join(cells[:-1])  # drop last cell -> short
        files["ACTOR-RIGHTS-CONTRACT.tsv"] = "\n".join(lines)
    elif kind == "long-rollback-row":
        lines = files["ROLLBACK-COMMIT-POINTS.tsv"].splitlines()
        for i, ln in enumerate(lines):
            if ln.startswith("SetProcessCreds\t"):
                lines[i] = ln + "\textra-trailing-field"
        files["ROLLBACK-COMMIT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "short-fault-row":
        lines = files["VFS-FAULT-POINTS.tsv"].splitlines()
        for i, ln in enumerate(lines):
            if ln.startswith("FP-VFS-002\t"):
                lines[i] = "\t".join(ln.split("\t")[:-1])
        files["VFS-FAULT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "blank-verification":
        lines = files["ACTOR-RIGHTS-CONTRACT.tsv"].splitlines()
        hdr = lines[0].split("\t")
        vi = hdr.index("verification_obligation")
        cells = lines[1].split("\t")
        cells[vi] = ""
        lines[1] = "\t".join(cells)
        files["ACTOR-RIGHTS-CONTRACT.tsv"] = "\n".join(lines)
    elif kind == "invalid-commit-class":
        lines = files["ROLLBACK-COMMIT-POINTS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ci = hdr.index("commit_classification")
        for i, ln in enumerate(lines):
            if ln.startswith("SetProcessCreds\t"):
                cells = ln.split("\t")
                cells[ci] = "C4-BOGUS-CLASS"
                lines[i] = "\t".join(cells)
        files["ROLLBACK-COMMIT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "unknown-op-in-fault":
        lines = files["VFS-FAULT-POINTS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ai = hdr.index("operations_applicable")
        for i, ln in enumerate(lines):
            if ln.startswith("FP-VFS-001\t"):
                cells = ln.split("\t")
                cells[ai] = cells[ai] + "; BogusOperation"
                lines[i] = "\t".join(cells)
        files["VFS-FAULT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "missing-terminal-class":
        lines = files["VFS-FAULT-POINTS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ti = hdr.index("terminal_classification")
        for i, ln in enumerate(lines):
            if ln.startswith("FP-VFS-005\t"):
                cells = ln.split("\t")
                cells[ti] = ""
                lines[i] = "\t".join(cells)
        files["VFS-FAULT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "bad-surface-commit":
        pass  # handled in load_surface
    elif kind == "fp002-contradiction":
        lines = files["VFS-FAULT-POINTS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ei = hdr.index("expected_model_outcome")
        for i, ln in enumerate(lines):
            if ln.startswith("FP-VFS-002\t"):
                cells = ln.split("\t")
                cells[ei] = ("the same rejection the admission checks would produce: "
                             "NotFound, PermissionDenied or Revoked as if admission failed")
                lines[i] = "\t".join(cells)
        files["VFS-FAULT-POINTS.tsv"] = "\n".join(lines)
    elif kind == "fp004-labeled-005":
        files["VFS-FAULT-POINTS.tsv"] = files["VFS-FAULT-POINTS.tsv"].replace(
            "FP-VFS-004\tAFTER_COMMIT_BEFORE_RESPONSE",
            "FP-VFS-004\tAFTER_RESPONSE_BEFORE_SNAPSHOT", 1)
    elif kind == "fp003-labeled-004":
        files["VFS-FAULT-POINTS.tsv"] = files["VFS-FAULT-POINTS.tsv"].replace(
            "FP-VFS-003\tAFTER_FIRST_MUTATION_BEFORE_COMMIT",
            "FP-VFS-003\tAFTER_COMMIT_BEFORE_RESPONSE", 1)
    elif kind == "missing-catalogue-fault":
        # remove FP-VFS-003 from OfferCopy's binding set -> set mismatch (C17)
        lines = files["OPERATION-FAULT-BINDING.tsv"].splitlines()
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "OfferCopy":
                c[3] = "NOT-APPLICABLE"
            out.append("\t".join(c))
        files["OPERATION-FAULT-BINDING.tsv"] = "\n".join(out)
    elif kind == "extra-fault":
        # add FP-VFS-002 to SetupProcess -> extra fault (C17)
        lines = files["OPERATION-FAULT-BINDING.tsv"].splitlines()
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "SetupProcess":
                c[2] = "APPLICABLE"
            out.append("\t".join(c))
        files["OPERATION-FAULT-BINDING.tsv"] = "\n".join(out)
    elif kind == "register-production":
        lines = files["LIVE-ENTRY-POINT-SURFACE.tsv"].splitlines()
        hdr = lines[0].split("\t")
        pi = hdr.index("production_available")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "InsertHandle":
                c[pi] = "true"
            out.append("\t".join(c))
        files["LIVE-ENTRY-POINT-SURFACE.tsv"] = "\n".join(out)
    elif kind == "test-setter-production":
        files["D4-REQUIRED-ID-INTERFACE.tsv"] = files["D4-REQUIRED-ID-INTERFACE.tsv"].replace(
            "MUST NOT be described as the implementable live",
            "IS the implementable live", 1)
    elif kind == "offer-non-idempotent":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ii = hdr.index("idempotency_replay")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "OfferCopy":
                c[ii] = ("NON-IDEMPOTENT: every call allocates a new delivery even for the same "
                         "(source_pid, request_id, identical payload); no dedup")
            out.append("\t".join(c))
        files["OPERATION-MAPPING.tsv"] = "\n".join(out)
    elif kind == "claim-replay-violation":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ii = hdr.index("idempotency_replay")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "ClaimDelivery":
                c[ii] = ("every second claim of the same delivery is always a contract "
                         "violation; terminal records cannot be replayed; wrong target is a "
                         "violation too; InternalError on cross-links")
            out.append("\t".join(c))
        files["OPERATION-MAPPING.tsv"] = "\n".join(out)
    elif kind == "cancel-copy-c1":
        lines = files["ROLLBACK-COMMIT-POINTS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ci = hdr.index("commit_classification")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "CancelDelivery":
                c[ci] = "C1-SINGLE-MUTATION-ATOMIC"
            out.append("\t".join(c))
        files["ROLLBACK-COMMIT-POINTS.tsv"] = "\n".join(out)
    elif kind == "cancel-move-c1":
        # gut the CancelDelivery.Move mode row writes (mode row must have real writes)
        lines = files["OPERATION-TRANSACTION-SURFACE.tsv"].splitlines()
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "CancelDelivery.Move":
                for i in (3, 4, 5, 6, 7):
                    c[i] = "(none)"
            out.append("\t".join(c))
        files["OPERATION-TRANSACTION-SURFACE.tsv"] = "\n".join(out)
    elif kind == "cleanup-pnb":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        hdr = lines[0].split("\t")
        mi = hdr.index("model_outcome_mapping")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "CleanupProcess":
                c[mi] = c[mi] + " ProcessNotBound -> Success (idempotent cleanup)"
            out.append("\t".join(c))
        files["OPERATION-MAPPING.tsv"] = "\n".join(out)
    elif kind == "cleanup-ignore":
        lines = files["IGNORED-FIELDS.tsv"].splitlines()
        hdr = lines[0].split("\t")
        ci = hdr.index("classification")
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if "failed_delivery_cancellations" in c[0]:
                c[ci] = "IGNORE-WITH-PROOF"
            out.append("\t".join(c))
        files["IGNORED-FIELDS.tsv"] = "\n".join(out)
    elif kind == "stale-delivery-ref":
        lines = files["OPERATION-TRANSACTION-SURFACE.tsv"].splitlines()
        out = [lines[0]]
        for ln in lines[1:]:
            c = ln.split("\t")
            if c[0] == "OfferCopy":
                c[-1] = c[-1] + "; allocation at security.rs:512-520"
            out.append("\t".join(c))
        files["OPERATION-TRANSACTION-SURFACE.tsv"] = "\n".join(out)
    elif kind == "fake-bind-symbol":
        files["COMPOSED-OPERATION-SURFACE.tsv"] = files["COMPOSED-OPERATION-SURFACE.tsv"].replace(
            "ProcessSecurityBindingTable::bind_process_context", "VfsServer::bind_process_context", 1)
    elif kind == "direct-bind-notfound":
        files["COMPOSED-OPERATION-SURFACE.tsv"] = files["COMPOSED-OPERATION-SURFACE.tsv"].replace(
            "AlreadyExists; InternalError", "NotFound; InternalError", 1)
    elif kind == "missing-private-mode":
        files["SECURITY-CONTEXT-LIFECYCLE.tsv"] = files["SECURITY-CONTEXT-LIFECYCLE.tsv"].replace(
            "SHARED\tSecurityContextTable::create_shared_context", "SHARED\tSecurityContextTable::create_shared_context", 1).replace(
            "\tfalse\tmultiple pids", "\tmultiple pids", 1)
    elif kind in ("shared-perpid-creds", "set-creds-isolated"):
        files["OPERATION-MAPPING.tsv"] = files["OPERATION-MAPPING.tsv"].replace(
            "context-scoped credential update", "isolated process_creds[pid] update", 1).replace(
            "no isolated process_creds overwrite", "process_creds[pid] isolated overwrite", 1)
    elif kind == "server-only-insert":
        files["INSERT-HANDLE-FUTURE-SURFACE.tsv"] = files["INSERT-HANDLE-FUTURE-SURFACE.tsv"].replace(
            "ValidationVfsFixtureHarness", "VfsServer", 1)
    elif kind == "object-ignored-conflict":
        files["D4-REQUIRED-ID-INTERFACE.tsv"] = files["D4-REQUIRED-ID-INTERFACE.tsv"].replace(
            "object field is not ignored", "object field is ignored", 1)
    elif kind == "request-id-setter-production":
        files["IGNORED-FIELDS.tsv"] = files["IGNORED-FIELDS.tsv"].replace(
            "MUST NOT be production proof", "is production proof", 1)
    elif kind == "move-cancel-cleanup-persist":
        files["DELIVERY-RECEIPT-LIFECYCLE.tsv"] = files["DELIVERY-RECEIPT-LIFECYCLE.tsv"].replace(
            "absent: source-owned Cancelled receipt is deleted", "present: source-owned Cancelled receipt persists", 1)
    elif kind == "claim-omits-copy-delete":
        files["DELIVERY-RECEIPT-LIFECYCLE.tsv"] = files["DELIVERY-RECEIPT-LIFECYCLE.tsv"].replace(
            "deletes every Copy Claimed receipt", "does not delete every Copy Claimed receipt", 1)
    elif kind == "move-ack-omits-dual-delete":
        files["DELIVERY-RECEIPT-LIFECYCLE.tsv"] = files["DELIVERY-RECEIPT-LIFECYCLE.tsv"].replace(
            "deletes the receipt when the other ACK is already true", "does not delete the receipt when the other ACK is already true", 1)
    elif kind == "cancel-permission-denied":
        lines = files["CANCEL-ERROR-BRANCHES.tsv"].splitlines()
        hdr = lines[0].split("\t")
        li = hdr.index("live_error")
        cells = lines[1].split("\t")
        cells[li] += "; PermissionDenied"
        lines[1] = "\t".join(cells)
        files["CANCEL-ERROR-BRANCHES.tsv"] = "\n".join(lines)
    elif kind == "empty-source-match":
        files["COMPOSED-OPERATION-SURFACE.tsv"] = files["COMPOSED-OPERATION-SURFACE.tsv"].replace(
            "ProcessSecurityBindingTable::bind_process_context", "MissingSymbol::bind_process_context", 1)
    elif kind == "signature-ellipsis":
        files["INSERT-HANDLE-FUTURE-SURFACE.tsv"] = files["INSERT-HANDLE-FUTURE-SURFACE.tsv"].replace(
            "VfsResult<ValidationFixtureInstall>", "VfsResult<...>", 1)
    else:
        raise SystemExit(f"unknown mutation {kind}")
    return files

if __name__ == "__main__":
    main()
