#!/usr/bin/env python3
"""V3C D2 contract completeness verifier (V3C.R1 strict edition).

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

Negative controls (--mutate, 16): missing-op, missing-opcode,
missing-error, dup-rule, bad-d3-dep, bad-d4-dep, forbidden-tbd,
short-actor-row, long-rollback-row, short-fault-row, blank-verification,
invalid-commit-class, unknown-op-in-fault, missing-terminal-class,
bad-surface-commit, fp002-contradiction.
"""
import argparse, hashlib, json, re, subprocess, sys

FORBIDDEN = ["tbd", "implementation-defined", "best effort", "as appropriate", " etc.", "etc. "]
DELIVERY = {"OfferHandle", "ClaimHandle", "CancelHandle",
            "ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}
PARTIAL_WINDOW_TOKENS = ["paired", "two", " + ", "plus", "transition", "restore",
                         "counter", "pending-move", "checkpoint/restore"]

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
    ap.add_argument("--mutate", default=None)
    args = ap.parse_args()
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
    # FP-VFS-003 only where a partial-mutation window is defined
    partial_ops = set()
    for r in rb:
        text = " ".join([r.get("rollback_scope", ""), r.get("first_mutation", ""),
                         r.get("commit_point", ""), r.get("irreversible_effects", "")]).lower()
        if any(tok in text for tok in PARTIAL_WINDOW_TOKENS):
            partial_ops.add(r["model_operation"])
    fp003 = next((r for r in fp if r["fault_point_id"] == "FP-VFS-003"), None)
    if fp003:
        applied = {t.strip() for t in fp003["operations_applicable"].split(";") if t.strip()}
        stray = applied - partial_ops
        if stray:
            c14.append(f"FP-VFS-003 applied to {sorted(stray)} with no partial-mutation window in ROLLBACK-COMMIT-POINTS")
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
    else:
        raise SystemExit(f"unknown mutation {kind}")
    return files

if __name__ == "__main__":
    main()
