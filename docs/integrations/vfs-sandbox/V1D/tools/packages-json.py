#!/usr/bin/env python3
"""VFS-1D path-independent workspace package-set extractor.

Builds <SIDE>-PACKAGES.json from a captured `cargo metadata --no-deps
--format-version 1` raw log. No paths or commits are hardcoded: everything
comes from CLI arguments. The metadata JSON is located inside the capture
(the first top-level '{' ... last '}'), so cargo stderr warnings in the
same capture do not break parsing.

Example:

python3 tools/packages-json.py \
  --metadata logs/v1d-meta-base.raw.log \
  --phase VFS-1D \
  --commit-key baseline_commit \
  --commit <40-hex> \
  --worktree /path/to/matrix-worktree \
  --source-log v1d-meta-base \
  --output BASELINE-PACKAGES.json
"""
import argparse, json, sys

def load_metadata(path):
    data = open(path, errors="replace").read()
    start = data.find("{")
    if start < 0:
        sys.exit(f"no JSON object found in {path}")
    obj, _ = json.JSONDecoder().raw_decode(data[start:])
    return obj

def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--metadata", required=True, help="raw log of cargo metadata")
    ap.add_argument("--phase", required=True)
    ap.add_argument("--commit-key", required=True,
                    help="JSON key for the commit, e.g. baseline_commit")
    ap.add_argument("--commit", required=True)
    ap.add_argument("--worktree", required=True)
    ap.add_argument("--source-log", required=True)
    ap.add_argument("--output", required=True)
    args = ap.parse_args()

    meta = load_metadata(args.metadata)
    root = meta["workspace_root"]
    members = []
    for pkg in meta["packages"]:
        manifest = pkg["manifest_path"]
        if not manifest.startswith(root + "/"):
            sys.exit(f"manifest {manifest} outside workspace root {root}")
        manifest = manifest[len(root) + 1:]
        kinds = sorted({k for t in pkg["targets"] for k in t["kind"]})
        names = sorted(t["name"] for t in pkg["targets"])
        deps = sorted(d["name"] for d in pkg["dependencies"])
        members.append({
            "name": pkg["name"],
            "version": pkg["version"],
            "manifest": manifest,
            "edition": pkg["edition"],
            "target_kinds": kinds,
            "target_names": names,
            "workspace_deps": deps,
            "features": sorted(pkg["features"].keys()),
        })
    members.sort(key=lambda m: m["name"])
    out = {
        "phase": args.phase,
        args.commit_key: args.commit,
        "worktree": args.worktree + " (fresh detached, provenance MATRIX-WORKTREE-PROVENANCE.tsv)",
        "source": f"cargo metadata --no-deps --format-version 1 (log {args.source_log})",
        "member_count": len(members),
        "members": members,
    }
    json.dump(out, open(args.output, "w"), indent=2)
    print(f"member_count: {len(members)}")
    print("members:", " ".join(m["name"] for m in members))

if __name__ == "__main__":
    main()
