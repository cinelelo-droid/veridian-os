#!/usr/bin/env python3
"""VFS-1D path-independent workspace-matrix normalizer/comparison tool.

Derived from the VFS-1C.R1 normalizer (identical material normalization
contract), with the phase parameterized (--phase) so no commit IDs, phases
or paths are hardcoded. Validates the commit arguments against
MATRIX-WORKTREE-PROVENANCE.tsv.

Example (from the V1D evidence directory):

python3 tools/normalize-matrix.py \
  --logs logs \
  --provenance MATRIX-WORKTREE-PROVENANCE.tsv \
  --packages-json BASELINE-PACKAGES.json \
  --baseline-commit f2c7e7b009d6bb0a9089a386dd197b6aa684cec8 \
  --candidate-commit a7da5b579e62968cfdafbd7d48bc24e7f9c8a210 \
  --phase VFS-1D \
  --prefix v1d-mx \
  --baseline-output BASELINE-WORKSPACE-MATRIX.json \
  --candidate-output CANDIDATE-WORKSPACE-MATRIX.json \
  --comparison-output WORKSPACE-MATRIX-COMPARISON.json

Normalization contract (material rules unchanged from VFS-1C.R1):
  * progress lines dropped: ^\\s*(Compiling|Checking|Downloading|Downloaded|
    Updating|Finished|Installing|Installed|Locking|Adding|Removing|Waiting|
    warning: build failed, waiting for other jobs to finish)
  * transient cargo cache-lock coordination lines dropped:
    ^\\s*Blocking waiting for file lock on .+$
  * each side's simulation worktree path -> <TREE>; each log's own
    CARGO_TARGET_DIR (read from its .environment.txt) -> <TARGET>
  * diagnostics compared as multisets (parallel error interleaving is
    run-order noise, not diagnostic content)
  * never dropped: error:/warning: lines, package compilation failures,
    rustc diagnostics, linker diagnostics, missing-file errors
"""
import argparse, json, re, sys

PROGRESS=re.compile(r'^\s*(Compiling|Checking|Downloading|Downloaded|Updating|'
                    r'Finished|Installing|Installed|Locking|Adding|Removing|'
                    r'Waiting|warning: build failed, waiting for other jobs to finish)')
FILELOCK=re.compile(r'^\s*Blocking waiting for file lock on .+$')

NORMALIZATION_CONTRACT=(
    "progress lines dropped; transient cargo cache-lock coordination lines "
    "matching ^\\s*Blocking waiting for file lock on .+$ dropped (not compiler "
    "diagnostics); simulation worktree paths -> <TREE>; per-log CARGO_TARGET_DIR "
    "(from its .environment.txt) -> <TARGET>. Never dropped: error:/warning: "
    "lines, package compilation failures, rustc/linker diagnostics, "
    "missing-file errors. Diagnostics compared as multisets (parallel error "
    "interleaving is run-order noise).")

def lane_for(pkg):
    if pkg["name"] == "veridian-bootloader":
        return "boot-uefi", "cargo check -p veridian-bootloader --target x86_64-unknown-uefi"
    deps = set(pkg.get("workspace_deps", []))
    if deps & {"goblin", "serde_json"}:
        return "host-only", f"cargo check -p {pkg['name']}"
    return "bare-metal", f"cargo check -p {pkg['name']} --target x86_64-unknown-none"

def load_provenance(path):
    rows={}
    lines=open(path).read().splitlines()
    hdr=lines[0].split('\t')
    for ln in lines[1:]:
        d=dict(zip(hdr, ln.split('\t')))
        rows[d['side']]=d
    return rows

def target_dir_of(logs, command_id):
    try:
        for ln in open(f"{logs}/{command_id}.environment.txt"):
            if ln.startswith("CARGO_TARGET_DIR="):
                return ln.split("=",1)[1].strip()
    except OSError:
        pass
    return None

def normalize(logs, command_id, tree_path):
    tdir=target_dir_of(logs, command_id)
    out=[]
    for ln in open(f"{logs}/{command_id}.raw.log", errors="replace").read().splitlines():
        if PROGRESS.match(ln) or FILELOCK.match(ln):
            continue
        if tree_path:
            ln=ln.replace(tree_path, '<TREE>')
        if tdir:
            ln=ln.replace(tdir, '<TARGET>')
        if ln.strip():
            out.append(ln.rstrip())
    return out

def classify(exit_code):
    return "ok" if exit_code == 0 else f"nonzero-{exit_code}"

def build_side(args, prov, packages, side, sfx):
    rows=[]
    for pkg in packages:
        if pkg["name"] == "veridian-vfs-proto":
            continue  # selected package is gated separately
        lane, command = lane_for(pkg)
        cid=f"{args.prefix}-{pkg['name']}-{sfx}"
        exit_code=int(open(f"{args.logs}/{cid}.exit").read().strip())
        recs=normalize(args.logs, cid, prov[side]['path'])
        rows.append({
            "package": pkg["name"],
            "lane": lane,
            "command_id": cid,
            "command": command,
            "exit": exit_code,
            "exit_classification": classify(exit_code),
            "normalized_records": recs,
            "compile_errors": sum(1 for r in recs if r.startswith("error")),
            "pre_existing_failure": exit_code != 0,
            "raw_log": f"logs/{cid}.raw.log",
        })
    return {
        "phase": args.phase,
        "side": side,
        "commit": prov[side]['commit'],
        "tree": prov[side]['tree'],
        "worktree": prov[side]['path'],
        "provenance_log": prov[side]['capture_log'],
        "package_count": len(rows),
        "normalization_contract": NORMALIZATION_CONTRACT,
        "rows": rows,
    }

def main():
    ap=argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--logs", required=True)
    ap.add_argument("--provenance", required=True)
    ap.add_argument("--packages-json", required=True)
    ap.add_argument("--baseline-commit", required=True)
    ap.add_argument("--candidate-commit", required=True)
    ap.add_argument("--phase", default="VFS-1D")
    ap.add_argument("--prefix", default="v1d-mx")
    ap.add_argument("--baseline-output", required=True)
    ap.add_argument("--candidate-output", required=True)
    ap.add_argument("--comparison-output", required=True)
    args=ap.parse_args()

    prov=load_provenance(args.provenance)
    for side, arg_commit in (("baseline", args.baseline_commit), ("candidate", args.candidate_commit)):
        if side not in prov:
            sys.exit(f"provenance missing side {side}")
        if prov[side]['commit'] != arg_commit:
            sys.exit(f"commit argument for {side} ({arg_commit}) does not match "
                     f"provenance ({prov[side]['commit']})")
    packages=json.load(open(args.packages_json))["members"]

    base=build_side(args, prov, packages, "baseline", "base")
    cand=build_side(args, prov, packages, "candidate", "cand")
    if base["package_count"] != cand["package_count"]:
        sys.exit("side package counts differ")

    by_pkg_b={r["package"]: r for r in base["rows"]}
    by_pkg_c={r["package"]: r for r in cand["rows"]}
    comp_rows=[]
    cot=0
    for name in sorted(by_pkg_b):
        rb, rc = by_pkg_b[name], by_pkg_c[name]
        sb, sc = set(rb["normalized_records"]), set(rc["normalized_records"])
        cand_only=sorted(sc - sb); base_only=sorted(sb - sc)
        cand_only_errors=[l for l in cand_only if l.startswith("error")]
        cot += len(cand_only_errors)
        identical = sorted(rb["normalized_records"]) == sorted(rc["normalized_records"])
        comp_rows.append({
            "package": name,
            "lane": rb["lane"],
            "command": rb["command"],
            "baseline_command_id": rb["command_id"],
            "candidate_command_id": rc["command_id"],
            "baseline_exit": rb["exit"],
            "candidate_exit": rc["exit"],
            "exit_classification_equal": rb["exit_classification"] == rc["exit_classification"],
            "candidate_only_compile_errors": len(cand_only_errors),
            "candidate_only_normalized_records": cand_only,
            "baseline_only_normalized_records": base_only,
            "normalized_diagnostics_identical": identical,
            "pre_existing_failure": rb["pre_existing_failure"],
            "logs": {"baseline": rb["raw_log"], "candidate": rc["raw_log"]},
        })

    verdict_ok = (cot == 0
                  and all(r["exit_classification_equal"] for r in comp_rows)
                  and all(not (r["baseline_exit"] == 0 and r["candidate_exit"] != 0) for r in comp_rows)
                  and all(r["normalized_diagnostics_identical"] for r in comp_rows))
    comp={
        "phase": args.phase,
        "baseline_commit": prov["baseline"]["commit"],
        "candidate_commit": prov["candidate"]["commit"],
        "baseline_tree": prov["baseline"]["tree"],
        "candidate_tree": prov["candidate"]["tree"],
        "provenance": "MATRIX-WORKTREE-PROVENANCE.tsv",
        "package_count": len(comp_rows),
        "normalization": NORMALIZATION_CONTRACT,
        "candidate_only_compile_errors_total": cot,
        "all_exit_classifications_equal": all(r["exit_classification_equal"] for r in comp_rows),
        "no_package_worse_on_candidate": all(not (r["baseline_exit"] == 0 and r["candidate_exit"] != 0) for r in comp_rows),
        "all_normalized_diagnostics_identical": all(r["normalized_diagnostics_identical"] for r in comp_rows),
        "verdict": "PASS" if verdict_ok else "FAIL",
        "known_pre_existing_failures_equal_both_sides": ["init", "veridian-kernel", "read_elf", "veridian-trace"],
        "rows": comp_rows,
    }
    json.dump(base, open(args.baseline_output, "w"), indent=2)
    json.dump(cand, open(args.candidate_output, "w"), indent=2)
    json.dump(comp, open(args.comparison_output, "w"), indent=2)
    print("package_count:", comp["package_count"])
    print("candidate_only_compile_errors_total:", comp["candidate_only_compile_errors_total"])
    print("all_exit_classifications_equal:", comp["all_exit_classifications_equal"])
    print("no_package_worse_on_candidate:", comp["no_package_worse_on_candidate"])
    print("all_normalized_diagnostics_identical:", comp["all_normalized_diagnostics_identical"])
    print("verdict:", comp["verdict"])
    for r in comp_rows:
        assert r["normalized_diagnostics_identical"], r["package"]
        assert r["candidate_only_normalized_records"] == [], r["package"]
        assert r["baseline_only_normalized_records"] == [], r["package"]
    print("per-row assertions: all rows normalized_diagnostics_identical=true, candidate_only=[], baseline_only=[]")
    sys.exit(0 if verdict_ok else 1)

if __name__ == "__main__":
    main()
