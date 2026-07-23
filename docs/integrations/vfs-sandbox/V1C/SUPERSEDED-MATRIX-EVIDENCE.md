# Superseded VFS-1C Matrix Evidence

The ORIGINAL VFS-1C workspace-matrix comparison
(`WORKSPACE-MATRIX-COMPARISON.json` as committed in `fde527d…`) is
**SUPERSEDED** and must not be cited as authoritative.

## Defects in the original

1. **Mislabelled commits.** The original comparison JSON recorded
   `baseline_commit = f560b7acdf6a3417456d6e76ad03be668c26b3b6` and
   `candidate_commit = 34184060afb347f9ffee77ca9bfb4436b1d63dcc` — those are
   the VFS-1B baseline/candidate commits. The VFS-1C normalizer was derived
   from the VFS-1B.R1 script by textual substitution, which replaced the log
   prefixes and paths but left the VFS-1B commit labels embedded in the
   emitted JSON. The underlying raw logs (`v1c-mx-*`) WERE produced on
   VFS-1C worktrees at 90c3523/5077710, so the results were correct but the
   machine-readable identification was wrong.
2. **Missing explicit worktree authentication.** The original run created
   detached simulation worktrees but did not capture per-worktree
   `rev-parse HEAD`/`HEAD^{tree}`/status/manifest-blob proofs before running
   cargo, so the results were bound to path names, not to authenticated
   commit identities.

## Status of the original evidence

NOT deleted. The original captures remain committed and indexed, reclassified
in `EVIDENCE-INDEX.tsv` and `COMMANDS.txt` as:

- `v1c-meta-base`, `v1c-meta-cand`, `v1c-mx-*-base`, `v1c-mx-*-cand` →
  **VFS-1C ORIGINAL MATRIX — SUPERSEDED by VFS-1C.R1** (superseded history).

## Final authority (VFS-1C.R1)

The authoritative matrix evidence is, exclusively:

1. `MATRIX-WORKTREE-PROVENANCE.tsv` + logs `v1c-r1-provenance-baseline.*` /
   `v1c-r1-provenance-candidate.*` — fresh worktrees authenticated at
   baseline `90c3523e6da94e0e2c25109ed8790df9540932e7` (tree
   `29683e6c4e66b486ecf837b7713856d5602e88a9`, shell blob
   `988a8273…` = VFS-1B shell) and candidate
   `5077710dd7701cc60efd1788a3257be0a58a5b64` (tree
   `303147fe585e746c6022c8aebbb36fa368f3c6c1`, shell blob
   `a73792dc…` = VFS-1C shell); both clean; root manifest blobs equal.
2. The rerun raw logs `v1c-r1-mx-<pkg>-{base,cand}.*` and
   `v1c-r1-meta-{base,cand}.*`, executed ON those authenticated worktrees
   with fresh empty target directories.
3. The regenerated per-side JSONs `BASELINE-WORKSPACE-MATRIX.json` (side
   baseline, commit 90c3523…, 15 rows) and `CANDIDATE-WORKSPACE-MATRIX.json`
   (side candidate, commit 5077710…, 15 rows).
4. The regenerated `WORKSPACE-MATRIX-COMPARISON.json` naming baseline
   `90c3523…` and candidate `5077710…`: candidate_only_compile_errors_total
   0, all exit classifications equal, no package worse on candidate, all
   normalized diagnostics identical, verdict PASS.
5. The reproducible path-independent normalizer `tools/normalize-matrix.py`
   (CLI-driven; validates commit arguments against
   MATRIX-WORKTREE-PROVENANCE.tsv; hash in TOOLS_HASHES.sha256 and in
   `logs/v1c-r1-normalize.raw.log`).

Material results are unchanged by the rebinding (the original rerun's raw
results were correct); what changed is commit binding, authentication,
schema completeness, and reproducibility.
