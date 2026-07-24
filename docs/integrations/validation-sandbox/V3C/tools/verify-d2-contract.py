#!/usr/bin/env python3
"""V3C D2 contract completeness verifier.

Verifies the frozen V3C contract tables against the extracted source facts
(sources.json from tools/extract-sources.py) and the pinned commits.

Checks:
  C1  all 12 model operations covered in OPERATION-MAPPING.tsv
  C2  all 18 live opcodes covered (OPERATION-MAPPING mapped set disjoint-union
      LIVE-ONLY-OPCODE-POLICY set); the six delivery opcodes listed individually
  C3  all 40 VfsError variants covered exactly once (OUTCOME-ERROR-MAPPING.tsv)
  C4  all model VfsOutcome variants covered
  C5  every operation row has commit/rollback and fault classifications
  C6  all normative rule ids unique, stable-pattern
  C7  no forbidden placeholder language (TBD / implementation-defined /
      best effort / as appropriate / etc.) outside rows explicitly declared
      BLOCKED-ON-D3 or BLOCKED-ON-D4 with a named dependency
  C8  every D3-IF-NNN dependency resolves to D3-REQUIRED-SNAPSHOT-INTERFACE.tsv
  C9  every D4-IF-NNN dependency resolves to D4-REQUIRED-ID-INTERFACE.tsv
  C10 Markdown/TSV rule and operation sets agree
  C11 referenced fully-qualified source paths and lines exist at the pinned
      commits (bare filename mentions are informational and skipped)

Negative controls (--mutate): missing-op, missing-opcode, missing-error,
dup-rule, bad-d3-dep, bad-d4-dep, forbidden-tbd — each must make the
verifier FAIL.
"""
import argparse, json, re, subprocess, sys

FORBIDDEN = ["tbd", "implementation-defined", "best effort", "as appropriate", " etc.", "etc. "]
DELIVERY = {"OfferHandle", "ClaimHandle", "CancelHandle",
            "ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}

def read_tsv(path):
    lines = open(path).read().splitlines()
    hdr = lines[0].split("\t")
    return hdr, [dict(zip(hdr, l.split("\t"))) for l in lines[1:] if l.strip()]

def raw(path):
    return open(path).read()

def mutate(kind, v3c):
    """Apply a negative-control mutation to the in-memory file map."""
    files = {name: raw(f"{v3c}/{name}") for name in [
        "OPERATION-MAPPING.tsv", "LIVE-ONLY-OPCODE-POLICY.tsv",
        "OUTCOME-ERROR-MAPPING.tsv", "REAL-VFS-ADAPTER-CONTRACT.tsv"]}
    if kind == "missing-op":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        lines = [l for l in lines if not l.startswith("OfferCopy\t")]
        files["OPERATION-MAPPING.tsv"] = "\n".join(lines)
    elif kind == "missing-opcode":
        lines = files["LIVE-ONLY-OPCODE-POLICY.tsv"].splitlines()
        lines = [l for l in lines if not l.startswith("Read\t")]
        files["LIVE-ONLY-OPCODE-POLICY.tsv"] = "\n".join(lines)
    elif kind == "missing-error":
        lines = files["OUTCOME-ERROR-MAPPING.tsv"].splitlines()
        lines = [l for l in lines if not l.startswith("VfsError::Revoked\t")]
        files["OUTCOME-ERROR-MAPPING.tsv"] = "\n".join(lines)
    elif kind == "dup-rule":
        files["REAL-VFS-ADAPTER-CONTRACT.tsv"] += \
            "RAC-SCOPE-01\tSCOPE\tx\tx\tduplicated rule id\tx\tx\tx\tx\tx\tx\tACTIVE\n"
    elif kind == "bad-d3-dep":
        files["OPERATION-MAPPING.tsv"] = files["OPERATION-MAPPING.tsv"].replace(
            "D3-IF-001", "D3-IF-999", 1)
    elif kind == "bad-d4-dep":
        files["OPERATION-MAPPING.tsv"] = files["OPERATION-MAPPING.tsv"].replace(
            "D4-IF-001", "D4-IF-999", 1)
    elif kind == "forbidden-tbd":
        lines = files["OPERATION-MAPPING.tsv"].splitlines()
        lines[1] = lines[1] + "\tTBD"  # append placeholder into a non-blocked row
        files["OPERATION-MAPPING.tsv"] = "\n".join(lines)
    else:
        raise SystemExit(f"unknown mutation {kind}")
    return files

def parse(text, name):
    lines = text.splitlines()
    hdr = lines[0].split("\t")
    return hdr, [dict(zip(hdr, l.split("\t"))) for l in lines[1:] if l.strip()]

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--v3c-dir", required=True)
    ap.add_argument("--sources", required=True)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--mutate", default=None)
    args = ap.parse_args()

    if args.mutate:
        M = mutate(args.mutate, args.v3c_dir)
        op_hdr, ops = parse(M["OPERATION-MAPPING.tsv"], "op")
        pol_hdr, pol = parse(M["LIVE-ONLY-OPCODE-POLICY.tsv"], "pol")
        oe_hdr, oe = parse(M["OUTCOME-ERROR-MAPPING.tsv"], "oe")
        rc_hdr, rc = parse(M["REAL-VFS-ADAPTER-CONTRACT.tsv"], "rc")
    else:
        ops_hdr, ops = read_tsv(f"{args.v3c_dir}/OPERATION-MAPPING.tsv")
        pol_hdr, pol = read_tsv(f"{args.v3c_dir}/LIVE-ONLY-OPCODE-POLICY.tsv")
        oe_hdr, oe = read_tsv(f"{args.v3c_dir}/OUTCOME-ERROR-MAPPING.tsv")
        rc_hdr, rc = read_tsv(f"{args.v3c_dir}/REAL-VFS-ADAPTER-CONTRACT.tsv")
    rb_hdr, rb = read_tsv(f"{args.v3c_dir}/ROLLBACK-COMMIT-POINTS.tsv")
    fp_hdr, fp = read_tsv(f"{args.v3c_dir}/VFS-FAULT-POINTS.tsv")
    d3_hdr, d3 = read_tsv(f"{args.v3c_dir}/D3-REQUIRED-SNAPSHOT-INTERFACE.tsv")
    d4_hdr, d4 = read_tsv(f"{args.v3c_dir}/D4-REQUIRED-ID-INTERFACE.tsv")
    src = json.load(open(args.sources))

    results = []
    def check(cid, ok, detail):
        results.append((cid, ok, detail))

    # C1 — 12 model operations
    model_ops = set(src["model_operations"])
    mapped_ops = {r["model_operation"] for r in ops}
    check("C1", model_ops == mapped_ops and len(model_ops) == 12,
          f"model={len(model_ops)} mapped={len(mapped_ops)} missing={sorted(model_ops-mapped_ops)} extra={sorted(mapped_ops-model_ops)}")

    # C2 — 18 opcodes
    all_opcodes = set(src["opcodes"].keys())
    mapped_opcodes = set()
    for r in ops:
        m = re.search(r"wire opcode ([A-Za-z]+)", r["wire_or_admin_path"])
        if m:
            mapped_opcodes.add(m.group(1))
    policy_opcodes = {r["opcode"] for r in pol}
    union = mapped_opcodes | policy_opcodes
    disjoint = not (mapped_opcodes & policy_opcodes)
    delivery_individual = DELIVERY.issubset(union) and all(
        sum(1 for r in pol if r["opcode"] == d) + sum(1 for o in mapped_opcodes if o == d) >= 1
        for d in DELIVERY)
    check("C2", union == all_opcodes and disjoint and delivery_individual and len(all_opcodes) == 18,
          f"union={len(union)} mapped={sorted(mapped_opcodes)} policy={len(policy_opcodes)} missing={sorted(all_opcodes-union)} disjoint={disjoint} delivery_individual={delivery_individual}")

    # C3 — 40 errors exactly once
    err_names = [e["name"] for e in src["errors"]]
    oe_names = [r["live_result_or_error"].replace("VfsError::", "") for r in oe
                if r["live_result_or_error"].startswith("VfsError::")]
    dupes = sorted({n for n in oe_names if oe_names.count(n) > 1})
    missing = sorted(set(err_names) - set(oe_names))
    check("C3", len(err_names) == 40 and sorted(oe_names) == sorted(err_names) and not dupes,
          f"src_errors={len(err_names)} rows={len(oe_names)} dupes={dupes} missing={missing}")

    # C4 — model outcomes covered
    outcomes = set(src["model_outcomes"])
    oe_text = " ".join(r["model_outcome"] + " " + r["live_result_or_error"] for r in oe)
    covered = {o for o in outcomes if o in oe_text}
    check("C4", outcomes == covered, f"outcomes={len(outcomes)} covered={len(covered)} missing={sorted(outcomes-covered)}")

    # C5 — commit/rollback/fault classifications per operation
    rb_ops = {r["model_operation"] for r in rb if r.get("commit_classification", "").strip()}
    fp_covered = set()
    for r in fp:
        for tok in re.findall(r"[A-Za-z]+", r["operations_applicable"]):
            if tok in model_ops:
                fp_covered.add(tok)
    op_faults_ok = all(r["fault_points"].strip() for r in ops)
    check("C5", rb_ops == model_ops and fp_covered == model_ops and op_faults_ok,
          f"rollback_rows={len(rb_ops)} fault_covered={len(fp_covered)} op_fault_cells_ok={op_faults_ok}")

    # C6 — unique stable rule ids
    ids = [r["rule_id"] for r in rc]
    pat = re.compile(r"^RAC-[A-Z0-9]+-\d+$")
    bad = [i for i in ids if not pat.match(i)]
    dup = sorted({i for i in ids if ids.count(i) > 1})
    check("C6", not bad and not dup and len(ids) == len(set(ids)),
          f"rules={len(ids)} bad_pattern={bad} dupes={dup}")

    # C7 — forbidden placeholders
    scan_files = ["OPERATION-MAPPING.tsv", "LIVE-ONLY-OPCODE-POLICY.tsv",
                  "OUTCOME-ERROR-MAPPING.tsv", "ACTOR-RIGHTS-CONTRACT.tsv",
                  "VFS-FAULT-POINTS.tsv", "ROLLBACK-COMMIT-POINTS.tsv",
                  "ADAPTER-DETERMINISM.tsv", "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv",
                  "D4-REQUIRED-ID-INTERFACE.tsv", "IGNORED-FIELDS.tsv",
                  "REAL-VFS-ADAPTER-CONTRACT.tsv"]
    hits = []
    for name in scan_files:
        if args.mutate and name in M:
            text = M[name]
        else:
            text = raw(f"{args.v3c_dir}/{name}")
        for ln_no, ln in enumerate(text.splitlines()[1:], 2):
            cells = ln.split("\t")
            blocked = any("BLOCKED-ON-D3" in c or "BLOCKED-ON-D4" in c for c in cells)
            named_dep = bool(re.search(r"D[34]-IF-\d+", ln))
            low = ln.lower()
            for word in FORBIDDEN:
                if word in low and not (blocked and named_dep):
                    hits.append(f"{name}:{ln_no}:{word}")
    check("C7", not hits, f"placeholder_hits={hits[:5]}{'...' if len(hits) > 5 else ''} total={len(hits)}")

    # C8 — D3 dependency resolution
    d3_ids = {r["interface_id"] for r in d3}
    d3_refs = set()
    for name in scan_files:
        text = M[name] if (args.mutate and name in M) else raw(f"{args.v3c_dir}/{name}")
        d3_refs |= set(re.findall(r"D3-IF-\d+", text))
    unresolved3 = sorted(d3_refs - d3_ids)
    check("C8", not unresolved3, f"d3_refs={len(d3_refs)} defined={len(d3_ids)} unresolved={unresolved3}")

    # C9 — D4 dependency resolution
    d4_ids = {r["interface_id"] for r in d4}
    d4_refs = set()
    for name in scan_files:
        text = M[name] if (args.mutate and name in M) else raw(f"{args.v3c_dir}/{name}")
        d4_refs |= set(re.findall(r"D4-IF-\d+", text))
    unresolved4 = sorted(d4_refs - d4_ids)
    check("C9", not unresolved4, f"d4_refs={len(d4_refs)} defined={len(d4_ids)} unresolved={unresolved4}")

    # C10 — MD/TSV agreement
    contract_md = raw(f"{args.v3c_dir}/REAL-VFS-ADAPTER-CONTRACT.md")
    op_md = raw(f"{args.v3c_dir}/OPERATION-MAPPING.md")
    md_missing_rules = [i for i in set(ids) if i not in contract_md]
    md_missing_ops = [o for o in model_ops if o not in op_md]
    check("C10", not md_missing_rules and not md_missing_ops,
          f"md_missing_rules={md_missing_rules} md_missing_ops={md_missing_ops}")

    # C11 — source path/line existence at pinned commits
    def lines_in(repo, commit, path):
        r = subprocess.run(["/usr/bin/git", "-C", repo, "show", f"{commit}:{path}"],
                           capture_output=True)
        return r.stdout.decode("utf-8", "replace").count("\n") + 1 if r.returncode == 0 else None
    refs = set()
    for name in scan_files + ["OUTCOME-ERROR-MAPPING.tsv"]:
        text = M[name] if (args.mutate and name in M) else raw(f"{args.v3c_dir}/{name}")
        refs |= set(re.findall(r"(crates/[A-Za-z0-9_/-]+\.rs):(\d+)(?:-(\d+))?", text))
    bad_refs = []
    for path, start, end in sorted(refs):
        repo = args.target_repo if path.startswith("crates/veridian-vfs-core") else args.source_repo
        commit = args.target_commit if path.startswith("crates/veridian-vfs-core") else args.source_commit
        n = lines_in(repo, commit, path)
        if n is None:
            bad_refs.append(f"{path}: MISSING FILE")
        elif int(start) > n or (end and int(end) > n):
            bad_refs.append(f"{path}:{start}-{end}: line out of range (file has {n})")
    check("C11", not bad_refs, f"checked={len(refs)} bad={bad_refs[:5]} total_bad={len(bad_refs)}")

    failed = [r for r in results if not r[1]]
    for cid, ok, detail in results:
        print(f"{'PASS' if ok else 'FAIL'} {cid} {detail}")
    print(f"verdict: {'PASS' if not failed else 'FAIL'} ({len(results)-len(failed)}/{len(results)} checks)"
          + (f" [mutation={args.mutate}]" if args.mutate else ""))
    sys.exit(0 if not failed else 1)

if __name__ == "__main__":
    main()
