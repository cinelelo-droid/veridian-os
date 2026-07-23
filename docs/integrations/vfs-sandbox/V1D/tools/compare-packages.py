#!/usr/bin/env python3
"""VFS-1D path-independent package-set comparison tool.

Compares BASELINE-PACKAGES.json and CANDIDATE-PACKAGES.json and validates
the root manifest/lock identities against MATRIX-WORKTREE-PROVENANCE.tsv.
No commits or paths are hardcoded.

Acceptance (exit 0 only if all hold):
  * member_count baseline == candidate == 16
  * member name sets identical
  * per-member manifest/edition/deps/features identical
    (target inventory MAY differ only for veridian-vfs-proto: the canonical
    sizes example is an expected, recorded gain)
  * root Cargo.toml blob equal on both sides (no manifest delta)
  * root Cargo.lock blob equal on both sides (no lockfile delta)
  * veridian-vfs-proto workspace_deps empty on both sides

Example:

python3 tools/compare-packages.py \
  --baseline BASELINE-PACKAGES.json \
  --candidate CANDIDATE-PACKAGES.json \
  --provenance MATRIX-WORKTREE-PROVENANCE.tsv \
  --output PACKAGE-SET-COMPARISON.json
"""
import argparse, json, sys

SELECTED = "veridian-vfs-proto"

def load_provenance(path):
    rows = {}
    lines = open(path).read().splitlines()
    hdr = lines[0].split("\t")
    for ln in lines[1:]:
        d = dict(zip(hdr, ln.split("\t")))
        rows[d["side"]] = d
    return rows

def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--baseline", required=True)
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--provenance", required=True)
    ap.add_argument("--output", required=True)
    args = ap.parse_args()

    base = json.load(open(args.baseline))
    cand = json.load(open(args.candidate))
    prov = load_provenance(args.provenance)

    bcom = base.get("baseline_commit"); ccom = cand.get("candidate_commit")
    for side, arg_commit in (("baseline", bcom), ("candidate", ccom)):
        if prov[side]["commit"] != arg_commit:
            sys.exit(f"{side} packages commit {arg_commit} != provenance {prov[side]['commit']}")

    bmap = {m["name"]: m for m in base["members"]}
    cmap = {m["name"]: m for m in cand["members"]}
    bset, cset = set(bmap), set(cmap)

    inventory_gains = {}
    per_member = []
    deltas = []
    for name in sorted(bset | cset):
        b, c = bmap.get(name), cmap.get(name)
        if b is None or c is None:
            deltas.append({"package": name, "delta": "member-added-or-removed"})
            continue
        row = {"package": name}
        for key in ("manifest", "edition", "workspace_deps", "features"):
            if b[key] != c[key]:
                deltas.append({"package": name, "field": key,
                               "baseline": b[key], "candidate": c[key]})
        if b["target_names"] != c["target_names"]:
            gained = sorted(set(c["target_names"]) - set(b["target_names"]))
            removed = sorted(set(b["target_names"]) - set(c["target_names"]))
            if name == SELECTED:
                inventory_gains[name] = {"gained": gained, "removed": removed}
                row["target_inventory_change"] = {"gained": gained, "removed": removed,
                                                  "expected": True}
            else:
                deltas.append({"package": name, "delta": "unexpected-target-inventory-change",
                               "gained": gained, "removed": removed})
        per_member.append(row)

    root_toml_equal = prov["baseline"]["cargo_toml_blob"] == prov["candidate"]["cargo_toml_blob"]
    root_lock_equal = prov["baseline"]["cargo_lock_blob"] == prov["candidate"]["cargo_lock_blob"]
    vfs = cmap.get(SELECTED, {})
    vfs_base = bmap.get(SELECTED, {})
    deps_empty = vfs.get("workspace_deps") == [] and vfs_base.get("workspace_deps") == []

    ok = (base["member_count"] == 16 and cand["member_count"] == 16
          and bset == cset and not deltas
          and root_toml_equal and root_lock_equal and deps_empty)

    out = {
        "phase": "VFS-1D",
        "baseline_commit": bcom,
        "candidate_commit": ccom,
        "provenance": "MATRIX-WORKTREE-PROVENANCE.tsv",
        "baseline_member_count": base["member_count"],
        "candidate_member_count": cand["member_count"],
        "member_sets_identical": bset == cset,
        "members_only_baseline": sorted(bset - cset),
        "members_only_candidate": sorted(cset - bset),
        "unexpected_member_deltas": deltas,
        "root_manifest_delta": "none" if root_toml_equal else "CHANGED",
        "root_lockfile_delta": "none" if root_lock_equal else "CHANGED",
        "root_manifest_blob": prov["baseline"]["cargo_toml_blob"],
        "root_lockfile_blob": prov["baseline"]["cargo_lock_blob"],
        "selected_package": SELECTED,
        "selected_package_deps_empty_both_sides": deps_empty,
        "selected_package_target_inventory": {
            "baseline": vfs_base.get("target_names"),
            "candidate": vfs.get("target_names"),
        },
        "expected_target_inventory_gains": inventory_gains,
        "verdict": "PASS" if ok else "FAIL",
    }
    json.dump(out, open(args.output, "w"), indent=2)
    for key in ("baseline_member_count", "candidate_member_count", "member_sets_identical",
                "root_manifest_delta", "root_lockfile_delta",
                "selected_package_deps_empty_both_sides", "verdict"):
        print(f"{key}: {out[key]}")
    print("expected_target_inventory_gains:", json.dumps(inventory_gains))
    sys.exit(0 if ok else 1)

if __name__ == "__main__":
    main()
