# AUDIT-MERGE-3 — first-parent merge-fidelity audit, `a214625a^..11f7f9ac`

**Lane:** audit-merge-3 · **Branch:** `audit/merge-3` · **Scope:** every merge in `a214625a^..origin/hoplite/parion-f1e092d0` — first-parent and any chain-internal merges — **7 merges** plus one non-merge tip commit (`11f7f9ac`, a sidecar-only tail, verified single-file). `24e1a38b` (merge corr/class-2-r2) landed mid-audit and is included per the lane spec's late-arrival clause. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1/2, applied per merge (P1 = first parent, P2 = merged branch tip, B = merge-base):

1. **Added-line survival** — every line each side added over B, checked for presence in the merge result; losses enumerated and classified.
2. **Resolve-to-one-side census** — files touched by both sides where the result is byte-identical to one parent (wholesale resolution).
3. **File-drop census** — any file present in either parent absent from the result.
4. **Re-aim verification** — every merge-authored `Re-aim (…)` line that rationalizes a removal or re-measurement re-verified mechanically against the tree.
5. **Forward guards** — `disjunct_admission_census_exact` must not grow (recounted by the pin's own walk rule); r_audit_merge1's uart counts (4/1/2 = 7) and the r_u4 writer census re-verified at tip.

## Verdict — 0c/0M/0m/0n: all seven merges clean

| commit | merge | verdict | evidence |
|---|---|---|---|
| a214625a | merge audit/merge-2 (r_audit_merge1+2 audit reports/pins) | clean (marked re-aims) | zero file drops; divergences confined to TRACKER/lib.rs/r_audit_merge1/r_vfscore_r2_corr/r_wave4_r2_corr — each a `Re-aim (merge audit-merge)`-marked strengthening: surviving-sites pin rewritten to the restored 7-site census (verified 4/1/2), F-AM2-3-predicted convergent `successor_admits` hatch dedup. |
| a27754f6 | merge corr/conf-r2 (conf-r2-corr ×4 + rev/conf-r1) | clean | zero file drops; zero wholesale resolves on contested files; `tools/check_abi_scope.py` rewrite preserved byte-identical to P2; r_audit_merge2 END pins resolved to the equal-or-stronger `last_mod`+`successor_admits` form (marked `Re-aim (merge conf-r2)`); recount tuple re-measured (see 74005ea2 row for the verified mechanism). |
| 74005ea2 | merge rev/pdpt-1 (a-pdpt-corr review) | clean | zero file drops; one dropped branch line = recount tuple `148_753`→`148_786`, marked `Re-aim (merge pdpt-rev-1)` — verified byte-exact: `wave4-r2-corr` is the sole kernel/src commit in span, numstat +33/−0. |
| 3d440f82 | merge rev/wave4-r2 (wave4-r2-rev-1) | clean | zero file drops; the ONE contested wholesale resolve in the window (`r_audit_merge2.rs` => P1) is the sanctioned convergent hatch (P1's `last_mod` form subsumes the branch's variant); other drops are the branch's own marker text relabeled `Re-aim (merge wave4-r2-rev)`. |
| 7880e4e3 | merge rev/conf-r2 (conf-r2-rev-1 + nit) | clean | zero file drops; branch's `check-abi-freeze.sh`/`check_abi_scope.py` edits preserved byte-identical; the single dropped branch line is a comment rewrap — text survives verbatim in the merged block. |
| 6456edfa | merge plan/tracku-next (docs only) | clean | zero divergences from either parent — pure union. |
| 24e1a38b | merge corr/class-2-r2 (audit/class-2 + corr/class-2 + rev/class-2-corr + class2-r2-corr chain, 4 linear commits) | clean | zero file drops. **Contested production file `kernel/src/syscall/mod.rs` merged correctly** — the stale branch (cut at pre-wave4-r2 `5697bb55`) lacked the restored poll sites; the result keeps all of P1's restoration (0 P1 lines lost) — the exact W4CR-1 shape handled correctly this time. ~90 contested pin files are the kernel/src recount tuple `(246, 148_786, …)` re-measured to `148_993` with `Re-aim (merge class-2): recount at merged tip` — verified byte-exact (measured kernel/src LoC at the merge result = 148,993; the +33 over the chain's own 148,960 endpoint is exactly wave4-r2-corr's contribution). TRACKER `×N` row corrected to `×1`; R0_14 table cells re-derived under `Re-aim (merge class-2)` markers; §8 amendment rows for `MsiRoute.irte_owner_tag`/`orphan_msi_route` present in `ABI-FREEZE-1.0.md` (record-class, frozen surface honest). |

**Chain-internal merges:** none — every merged branch is linear over its merge-base (`git log --merges B..P2` empty for all seven).

**Production-loss census: zero.** No file under `kernel/src`, `shared`, `init`, `registry`, `shell`, `userland_rt`, `crates/`, or `tools/` was dropped, or merged to a state differing from both parents, in any merge — `kernel/src/syscall/mod.rs` at `24e1a38b` is the only contested production file in the window and it resolves to a full union.

## Findings

None. Every dropped line across the window is pin/doc text accounted for by a marked re-aim (restored-state census rewrite, convergent-hatch dedup, two byte-exact recount re-measures, marker relabels, comment rewrap, TRACKER `×N`→`×1` placeholder fix). Forward guards at tip `11f7f9ac`: disjunct census recounts **173** (the class-2 merge's ~90 recount re-aims are tuple re-measures — no `||` growth); uart survivor census **4/1/2 = 7** kernel-confined; r_u4 writer census unmodified and binding (host suite proves it each run).

## Pins added (`r_audit_merge3`, lib.rs END)

- `merge_survival_table` — binds the seven merge ids + clean verdicts + the zero-drop / one-wholesale-resolve census as literals.
- `uart_counts_hold_at_tip` — re-derives the 4/1/2 per-file counts + kernel-wide confinement to three files.
- `disjunct_census_unchanged` — the 173 census pin's binding text still present and still exact.
- `r_u4_writer_census_binding` — the mechanical writer→poll needles still present in r_u4.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/marker discipline.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel` — verbatim tails in `kernel/logs/solo-integration/audit-merge-3.cmd.txt`.
