# CORR-W25-CAP2 -- corrective leg

Lane `corr-w25-cap2` (branch `corr/w25-cap2`), forked at
`wave1-integration` tip `36f352764`, healing the two OPEN findings
minted by `w25-audit-cap2` (the second-pass hostile audit of
`kernel/src/cap/` record machinery; verdict 0c/1M/0m/1n) on
`kernel/src/cap/space.rs`. PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-CAP2-1 | M | CLOSED -- the narrowed-bound ledger is extent-keyed. `SharedNarrowBound` gains `pub leaf_pages: u32` naming the demoted leaf's span `[gpa, gpa + leaf_pages*4096)`; `narrow_bound_record` merges on the same-key triple `(owner, gpa, leaf_pages)` so two protects naming different pages of one leaf intersect one record; `sharedframe_protect` writes one record per distinct in-scope leaf -- the target's covering installs plus every live descendant's `sharedframe_page_installs` gather, all keyed under the target window's handle so the chain consult bounds the child's re-installs identically -- still records-first before any PTE or install record moves, with a fresh-record capacity pre-count refusing `shared-frame narrowed-bound record capacity reached` ahead of the first write; `sharedframe_effective_bound` consults OVERLAP in both directions (`b.gpa.wrapping_sub(gpa) < leaf_pages*4096 \|\| gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64*4096`), and `narrowed_bound_for` folds every extent covering the queried page. The audit's escape -- protect an interior page of a huge leaf, unmap, install 4 KiB WRITE at another page of the demoted extent -- now refuses `InvalidMapping`; the bound persists under the demoted leaf's whole extent. |
| F-CAP2-2 | n | CLOSED -- `cap_owns_phys`'s untyped arm reads `p.wrapping_sub(base) < untyped.size()`, the file's own `frame_id_covering_phys` wrap-safe convention; a wrap-crossing untyped reports its pages owned and `size()`'s 0-saturation for `size_bits >= 64` matches the sibling arm's `size_bits < 64` guard. The vmm.rs ownership gate callers fail closed again. |

## Discipline kept

- Minimal production heals on `kernel/src/cap/space.rs` only; no
  speculative refactors; every heal is the shape the armed defect
  pin names (verified: `defect_cap2_1` flips via `span_in_struct` +
  `span_param` + `single_page_call_gone`, `defect_cap2_2` via the
  `wrapping_sub` region check).
- Frozen surfaces verbatim: the `defect_cap2_*` fn bodies in
  `r_audit_cap2.rs`, every other corr/rev/audit pin file, and all
  prior finding texts are byte-untouched. Sanctioned
  `Re-aim (corr-w25-cap2)` edits: the audit pin's
  `defective_sites_verbatim_at_pin` (healed-site literals),
  `lexical_spine_recount` (spine/cap dir_loc) and
  `census_re_derived_at_pin_point` (TRACK-U rows, decls, src
  dir_loc); three w5-family pins whose needles asserted the
  pre-heal consult/record literals -- `r_w5_sharedframe_rights_
  narrowing.rs:834` (the single-page call site),
  `r_rev_w5_sharedframe_rights_narrowing.rs:264` and
  `r_corr_w5_sharedframe_rights_narrowing.rs:270-271` (the
  exact+interior consult pair) -- all re-aimed to the healed
  literals the code now carries.
- Ledger: the two `| F-CAP2-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-cap2 | MERGED |`
  (assignee + status cells only).
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-cap2)` in `docs/tracku/AUDIT_CAP2.md`.
- Residual disclosed: ambient pins asserting
  `dir_loc(kernel/src) == 175_826` / cap-subtree `20_658` /
  `wc_loc(space.rs) == 17_873` in sibling files
  (`r_rev_corr_lsr_rev1`, `r_corr_w25_lsr_rev1`,
  `r_rev_corr_vcpu_lifecycle_order`, `r_fix_w25_cap_lifecycle`)
  read stale under the +115-line heal -- per lane convention
  ambient census drift is re-aimed by the integrator at merge,
  not by this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- own pin green; `defect_cap2_1`/`defect_cap2_2` flipped green;
  `r_audit_cap2` suite all-green post-heal.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean.
- `rustfmt --edition 2021` on the own pin file only.
- Marker scan + US-ASCII on every authored surface.
