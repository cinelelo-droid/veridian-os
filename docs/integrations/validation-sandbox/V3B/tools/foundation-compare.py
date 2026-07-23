#!/usr/bin/env python3
"""V3B Generic Foundation integrity comparator.

Byte-compares the four validation foundation crates as committed in the
re-audit worktree (target tree) against the canonical validation source
(veridian-validation-v7.3r7-authoritative @ e2cf8307). No paths or commits
are hardcoded: everything comes from CLI arguments.

For each crate it emits one TSV row per source and target file:
  crate  rel_path  source_blob  target_blob  git_mode  match  classification

Classifications:
  imported-identical   present on both sides, blobs equal
  source-only-excluded present only in the canonical source package
                       (nested lock/config/sandbox docs are provenance, not
                       workspace-member files — same policy as prior rounds)
  target-only-ANOMALY  present only in the target (must be empty for exactness)

Exit 0 only if: no ANOMALY rows and every imported file is blob-identical.
"""
import argparse, subprocess, sys

CRATES = ["veridian-validation-core", "veridian-state-machine",
          "veridian-fault-injection", "veridian-trace"]

def git(cwd, *a):
    return subprocess.run(["/usr/bin/git", "-C", cwd] + list(a),
                          capture_output=True, check=True).stdout.decode()

def ls_tree(cwd, tree, prefix):
    out = git(cwd, "ls-tree", "-r", tree, "--", prefix) if prefix is not None \
          else git(cwd, "ls-tree", "-r", tree)
    d = {}
    for ln in out.splitlines():
        meta, path = ln.split("\t", 1)
        mode, typ, blob = meta.split()
        d[path] = (mode, blob)
    return d

def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--output", required=True)
    args = ap.parse_args()

    rows = ["crate\trel_path\tsource_blob\ttarget_blob\tgit_mode\tmatch\tclassification"]
    anomalies = 0
    imported = 0
    identical = 0
    for crate in CRATES:
        src_raw = ls_tree(args.source_repo, args.source_commit, f"crates/{crate}")
        src = {p[len(f"crates/{crate}/"):]: v for p, v in src_raw.items()}
        tgt_raw = ls_tree(args.target_repo, args.target_commit, f"crates/{crate}")
        tgt = {p[len(f"crates/{crate}/"):]: v for p, v in tgt_raw.items()}
        for rel in sorted(set(src) | set(tgt)):
            s = src.get(rel)
            t = tgt.get(rel)
            if s and t:
                match = s[1] == t[1]
                cls = "imported-identical" if match else "MODIFIED"
                imported += 1
                identical += int(match)
                if not match:
                    anomalies += 1
                rows.append(f"{crate}\t{rel}\t{s[1]}\t{t[1]}\t{t[0]}\t{str(match).lower()}\t{cls}")
            elif s:
                rows.append(f"{crate}\t{rel}\t{s[1]}\t-\t-\t-\tsource-only-excluded")
            else:
                anomalies += 1
                rows.append(f"{crate}\t{rel}\t-\t{t[1]}\t{t[0]}\tfalse\ttarget-only-ANOMALY")
    open(args.output, "w").write("\n".join(rows) + "\n")
    print(f"imported files: {imported} | blob-identical: {identical} | anomalies: {anomalies}")
    for crate in CRATES:
        n_src = len(ls_tree(args.source_repo, args.source_commit, f"crates/{crate}"))
        n_tgt = len(ls_tree(args.target_repo, args.target_commit, f"crates/{crate}"))
        print(f"{crate}: source files {n_src}, target files {n_tgt}")
    sys.exit(0 if anomalies == 0 else 1)

if __name__ == "__main__":
    main()
