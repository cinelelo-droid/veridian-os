# rev-corr-ld2-residues -- hostile re-verification of the corr-w25-ld2-residues merge

Lane: `rev-corr-ld2-residues` (rev/corr-ld2-residues)
Class: RECORD-ONLY review -- zero kernel/src bytes; every assertion lands on git/text surfaces.
Subject merge: `a31b80b39` (PR #849; parents `7926c02b4` integration / `26b362ac5` lane tip; merge-base `bed02437b` = the lane-fused tip).
Reviewed at fused tip `b28d9e34f` (three merges on: corr-w25-sched-nits #851, corr-w25-u31r1-records #853, rev-corr-affinity-wake #854).

## VERDICT: SOUND -- 0c/0M/0m/0n

Zero findings minted. Every heal re-derived from the live sources (never from
the records); every disclosure verified against the merge tree and the live
tip; the union resolved strictly keep-both on every junction surface.

## What was re-derived (not trusted)

### F-LD2-2 (n) -- user-VA floor on every `load_elf` vaddr gate

`kernel/src/loader/elf.rs` declares `const MIN_USER_VA: u64 = 0x400000;` (:59,
alongside the retained `USER_SPACE_LIMIT = USER_CANONICAL_TOP + 1` ceiling).
Both gates now enforce BOTH bounds: a PT_LOAD start below the floor refuses
`if start_vaddr < MIN_USER_VA` (:281) strictly before the
`>= USER_SPACE_LIMIT` ceiling check, with the `end_vaddr` extension bound
kept; and `if header.e_entry < MIN_USER_VA` (:466) refuses an entry in the
unmapped NULL band even inside a surviving PF_X byte range, before the same
ceiling and the unchanged `!entry_in_exec_segment` arm. A `p_vaddr = 0`
segment can no longer arm the user NULL page and `e_entry = 0` no longer
passes. The armed `defect_ld2_2` flip traces to REAL literals (`MIN_USER_VA`,
`start_vaddr < `), not pin edits.

### F-LD2-4 (n) -- install-refusal arm unwinds the armed BootSet

`kernel/src/main.rs` `Err(returned)` arm (:1945) now calls
`crate::component::consumer::rollback_spawned(&returned)` BEFORE the
`"[CM] component registry install refused"` print. `rollback_spawned`
(consumer.rs:941) is promoted exactly `pub(crate)` -- not `pub` -- and
iterates the whole set through `teardown_booted_component`, which stays
file-private and still covers the full armed state in SYS_PROCESS_EXIT
order (delete_thread -> destroy_cspace_handle -> destroy_vspace at the
live re-derived generation). `install_booted_components` is install-once:
`registry.is_some()` returns `Err(set)` with the WHOLE set, so no partial
install can escape the unwind -- a refusal leaves zero live+armed residue
unreachable by the registry.

### F-LD2-5 (n) -- ustar prefix field consulted in the name-match arm

`kernel/src/component/ustar.rs` `find_file` computes
`let prefix_len = header[345..500].iter().position(|&b| b == 0).unwrap_or(155)`
(:75) inside the verbatim `&header[0..name_len] == name.as_bytes()` arm and
requires `if prefix_len == 0` (:80) before `found = Some(...)`. A member
stored as `sub/<name>` can neither alias a bare top-level lookup nor
duplicate-count against a real top-level twin -- prefix-blind matching is
impossible now. The name compare itself stands verbatim.

## Merge honesty

- **Identity**: two-parent merge, disclosed parents; merge-base `bed02437b`
  is the lane's own fused base; lane-tip -> merge kernel/src delta EMPTY
  (all four healed files byte-identical lane == merge -- the union graft
  carried the heals unharmed).
- **Union junctions**: .gitignore unioned both negation blocks
  (rev-audit-sched's + the corr lane's brace + unbraced twins + sidecar);
  TRACK-U union kept every row (merge-base 1_256 + rev-audit-sched +
  corr row = 1_258 at merge; 1_261 live with sched-nits + u31r1-records +
  rev-corr-affinity-wake fused, each exactly once); lib.rs union kept every
  decl (1_470 -> 1_472 at merge; 1_475 live). Zero base-only AND zero
  lane-only content lines dropped on TRACK-U/.gitignore/lib.rs/review doc;
  the ledger's only drops are the three superseded F-LD2-2/4/5 `OPEN` rows
  (status flips to `MERGED`, disclosed).
- **Ledger**: F-LD2-1..5 each exactly once, ALL `| MERGED |`; F-LD2-2/4/5
  rows read `| corr-w25-ld2-residues | MERGED |` at merge and live
  (F-LD2-1/3 `| corr-w25-ld2-bootinfo | MERGED |`).
- **Review addendum**: `## Corrective addendum (corr-w25-ld2-residues)` in
  `docs/tracku/reviews/w25-audit-loader.md` is marked, carries the
  `| id | status | closure |` header and the three CLOSED rows; the prior
  corr-w25-ld2-bootinfo addendum stands intact.
- **Census exact at merge**: TRACK-U rows 1_258 / `pub mod` decls 1_472 /
  `fn defect_` sites 1_618 / kernel/src dir_loc 175_319 / arch 21_661 --
  all recount exact at `a31b80b39`. Live recounts at `b28d9e34f`: rows
  1_261 / decls 1_475 / sites 1_623 (1_618 + the affinity-wake pin's five
  textual `fn defect_` references) / dir_loc 175_459 / arch 21_661 /
  loader 1_300 / component 18_509 / top-level 8_358 -- the R0_14 cells
  carry the merge's chain entries (loader 1,278 -> 1,300 +22; component
  18,495 -> 18,509 +14; top-level 8,345 -> 8,358 +13; total 175,270 ->
  175,319 +49, sched-nits +140 -> 175,459) matching the kernel/src numstat
  (+22 elf / +11 ustar / +3 consumer / +13 main).
- **Sidecar provenance**: `kernel/logs/solo-integration/corr-ld2-residues.cmd.txt`
  is non-empty with TIMESTAMP/RUNNER/BASE/BRANCH/VERDICT/COMMITS/SCOPE/
  FINDINGS/EXPECTED-RED/PAIRED ATTRIBUTION/GATES sections; BASE cites
  `bed02437b` (the real lane base), COMMITS cites `434f161e3` (the real
  records commit). The ten `kernel/logs/corr-w25-ld2-residues/` receipts
  exist and record defect_ld2_2/4/5 armed RED at base `bed02437b` and
  GREEN at lane head -- the flips are heal-caused (zero bytes to
  r_audit_loader2 in the lane window).
- **Markers**: zero `<<<<<<<`/`=======`/`>>>>>>>/`/`|||||||` lines authored
  across the merge diff and all reviewed blobs.

## Verified imprecision (disclosed, not minted)

Dispatch/doc prose describes the F-LD2-4 promotion as
"`teardown_booted_component` promoted `pub(crate)`" -- the promoted symbol
is `rollback_spawned` (consumer.rs:941), the per-component teardown LOOP
that calls `teardown_booted_component` (:911, still `fn` private). The
mechanism is true in substance -- the shared loop over
teardown_booted_component is what reached `pub(crate)` -- and no record
asserts the wrong line or the wrong visibility. Class: wording
imprecision only, below the minted-finding bar.

## Records produced by this lane

- `kernel/tests/r01a-host/src/r_rev_corr_ld2_residues.rs` -- 18 tests:
  merge identity + heal re-derivations x3 + byte-intact reach + union
  drop audit + ledger canonical + addendum append-only + census-at-merge
  + sidecar provenance + R0_14 live cells + corr records + markers +
  END chronology + LIVE census + records-only window + bookkeeping +
  US-ASCII + abi-freeze observer. Zero `fn defect_` definitions (0n).
- `docs/tracku/reviews/rev-corr-ld2-residues.md` (this doc).
- TRACK-U `| rev-corr-ld2-residues |` END row; lib.rs x3 admits (sorted
  MODS seat, pair-adjacent ROWS after `| corr-w25-ld2-residues |`, END
  decl + lane comment).
- `.gitignore` negations: `!kernel/logs/rev-corr-ld2-residues/**/*.{log,txt}`
  (+ unbraced twins) + `!kernel/logs/solo-integration/rev-corr-ld2-residues.cmd.txt`.
- Sidecar `kernel/logs/solo-integration/rev-corr-ld2-residues.cmd.txt`;
  evidence `kernel/logs/rev-corr-ld2-residues/`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_rev_corr_ld2_residues` -- own pin suite green.
- `cargo test --lib audit_loader2` -- defect_ld2_1..5 all GREEN live
  (frozen census cells red by design -- successor-drift class).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only; marker scan;
  US-ASCII on authored surfaces.

Verbatim tails in the sidecar.
