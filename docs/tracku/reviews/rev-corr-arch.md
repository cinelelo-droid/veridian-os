# rev-corr-arch -- hostile re-verification of the corr-w25-arch merge (PR #877)

**VERDICT: SOUND -- 0c/0M/0m/1n.**

Reviewed object: merge `42d94b9dbed537552eb73a31fb5f7c46bbb604fe`
(PR #877, corr-w25-arch; parents `36f352764` integration tip /
`88b573e9c` corr lane tip; merge-base `b3ecdc7b8` = the
w25-audit-arch merge itself -- the corr lane's own pinned fork, a
proper ancestor of P1 via the w25-audit-cap2 landing #876 -- real
three-way union, not a fast-forward). Reviewed at fused tip
`1f154357ba07dfe0981398e56300174572acefce` (the corr-w25-cap2
merge, PR #879; rev-audit-arch #878 landed in between -- all five
heals are LIVE, their literals re-derived below on the worktree).

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Merge identity

- `git rev-list --parents -n 1 42d94b9db` = `42d94b9db 36f352764
  88b573e9c` -- two-parent graft, P1 integration tip, P2 the corr
  lane tip. No extra parent, no grafted tail.
- `git merge-base 36f352764 88b573e9c` = `b3ecdc7b8` -- the
  w25-audit-arch merge (PR #875), i.e. the corr lane's own pinned
  fork, AND a proper ancestor of P1 (the w25-audit-cap2 merge
  #876 sits between). A real three-way union, not a fast-forward.
- Lane window `b3ecdc7b8..88b573e9c` = exactly the eighteen
  disclosed surfaces: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `docs/tracku/{AUDIT_ARCH,AUDIT_FINDINGS,CORR_W25_ARCH}.md`, four
  `kernel/logs/corr-w25-arch/` gate receipts, the corr sidecar,
  the five heal files under `kernel/src/arch/x86_64/`, `lib.rs`,
  `r_audit_arch.rs` (sanctioned re-aim), `r_corr_w25_arch.rs`.
  Zero other bytes.
- `kernel/src` on the merge edges: P1->merge empty, P2->merge
  empty (the heal files are carried verbatim, not re-written);
  the lane window touches exactly the five heal files and nothing
  else under `kernel/src`.
- `42d94b9db` and `1f154357b` are both ancestors of this fork's
  HEAD.

## 2. Heal literals re-derived REAL (merge blob + live tree)

All five F-ARCH closures re-derived twice: at the merge blob
(`git show 42d94b9db:<file>`) and on the live worktree at
`1f154357b`. Every literal below stands in both; the heal files
are byte-identical merge -> fork (the #879 wave touched only
`kernel/src/cap/space.rs`).

- **F-ARCH-1 (m) -- VPID clamp.** `fn vpid_alloc() -> Option<u16>`
  with `if next >= 0xffff {` -> `None` and `Some((next + 1) as
  u16)`; the `.min(0xffff)` clamp is gone from the fn window.
  `Vmcs::new` carries
  `vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,`
  and `VpidTagSpaceExhausted` is a real `VmxError` variant.
- **F-ARCH-2 (m) -- unchecked vmwrite + shadow.** The halt-swallow
  arm calls `vmx::vmwrite_field(0x4824, guest_intst & !0x7)` and
  propagates via `vmx_err_to_vmm(e, "halt-swallow intst clear")`;
  the `intst` shadow clear stands inside the success arm. Zero
  `let _ = vmx::vmwrite_field` occurrences remain in the file.
- **F-ARCH-3 (m) -- unbounded PIT-ch2 poll.** The poll keeps
  `while (inb(0x61) & 0x20) == 0 {` but is now bounded
  (`spins >= ICR_DELIVERY_SPIN_LIMIT`, the `icr_wait_idle`
  idiom at `1_000_000`), increments `PIT_CH2_TIMEOUTS`, logs the
  drop; `static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64`
  is real; the `LAPIC_TICKS_10MS` 0 sentinel survives so
  `setup_local_timer`'s `if ticks == 0 { panic! }` refusal stays
  observable.
- **F-ARCH-4 (n) -- ungated leaf-7 probe.** `pkru()` computes
  `let max_leaf = core::arch::x86_64::__cpuid(0).eax;` then
  `if max_leaf < 7 {` refuses before the `__cpuid_count(7, 0)`
  probe -- the sibling `init_fpu` gate convention.
- **F-ARCH-5 (n) -- silent trace discards.** `pub
  timer_cfgs_dropped: u64` and `pub stores_dropped: u64` fields
  count every refused push (`self.stores_dropped += 1;`,
  `timer_cfgs_dropped += 1;`); neither `let _ = self.stores.push`
  nor `let _ = timer_cfgs.push` survives.

Armed-pin audit: `defect_arch1..5` fn bodies byte-verbatim merge
-> tip (`fn_span` equality on `r_audit_arch.rs`); each asserts the
healed shape (flippable-by-construction, no unflippable traps);
each holds GREEN on the live healed text.

## 3. Union honesty

- Clean junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `lib.rs`, `docs/tracku/AUDIT_FINDINGS.md`): zero dropped lines
  in BOTH directions (`P1->merge` and `P2->merge` set-difference).
- Eleven pure authored surfaces byte-identical lane-tip -> merge:
  `AUDIT_ARCH.md`, `CORR_W25_ARCH.md`, the four
  `kernel/logs/corr-w25-arch/` receipts, the corr sidecar, and
  the five heal files.
- `r_audit_arch.rs` (union-resolved): P2->merge drops = exactly
  three lines, all stale census literals the integrator recount
  superseded (`assert_eq!(rows, 1_282`, `assert_eq!(decls,
  1_496`, `assert_eq!(defect_sites, 1_688`). P1->merge drops =
  exactly the lane-retired lines (the corr lane's own sanctioned
  rewrite of the pre-heal defect literals and its own re-aimed
  cells -- each is a member of the BASE->P2 removed set) UNION the
  same two stale values both parents carried. Every drop
  classified; nothing the lane kept was dropped by the merge.
- `r_corr_w25_arch.rs` (new on P2): its merge-time edits are the
  tagged re-aim wave only -- three census re-values
  (1_282->1_283, 1_496->1_497, 1_688+mine->1_690+mine) with
  `Re-aim (integrator, PR #877 merge)` comments, plus the
  pair-seat admit (`next_row.contains("| w25-audit-cap2 |") &&
  my_row == audit_row_idx + 2`) for the interleaved cap2 row.
- Integrator re-aim wave on nine sibling pins
  (`r_audit_cap2`, `r_audit_platform`, `r_corr_cvrev`,
  `r_corr_w25_platform`, `r_rev_audit_platform`,
  `r_rev_audit_virtio`, `r_rev_corr_cvrev`, `r_rev_corr_platform`,
  `r_rev_corr_virtio`): every changed line classified -- tagged
  re-aim comments, recounted census literals (1_283/1_497/1_690/
  175_890/21_725 in, 1_282/1_496/1_688/175_826/21_661 out), or
  disclosed admits (`successor_admits`, the `arch loc` needle
  strip, the `rev-corr-platform`/`corr-w25-arch`/`w25-audit-cap2`
  END-row alternates).
- Marker scan: no conflict-marker lines added on either merge
  edge; none inside the reviewed blobs at the merge.

## 4. Census-cell integrity (re-derived, `.lines()` convention)

| cell | base b3ecdc7b8 | merge 42d94b9db | fork 1f154357b |
|------|---------------:|----------------:|---------------:|
| TRACK-U `\| ` rows | 1_281 | 1_283 | 1_285 |
| lib.rs `pub mod ` decls | 1_495 | 1_497 | 1_499 |
| `fn defect_` sites | 1_688 | 1_690 | 1_691 |
| kernel/src dir_loc | 175_826 | 175_890 | 176_005 |
| kernel/src/arch dir_loc | 21_661 | 21_725 | 21_725 |
| audit spine (11 files) | 5_055 | 5_064 | 5_064 |

Drift decomposition, fully attributable:
- base -> merge: +2 rows (`| w25-audit-cap2 |` + `| corr-w25-arch
  |`), +2 decls (`r_audit_cap2` + `r_corr_w25_arch`), +2 sites
  (`defect_cap2_1`/`defect_cap2_2`), +64 src/arch (the five heals:
  +9 context.rs pkru gate = the spine delta, +55 across the other
  four), +9 spine.
- merge -> fork: +2 rows (`| rev-audit-arch |` + `| corr-w25-cap2
  |`), +2 decls (`r_rev_audit_arch` + `r_corr_w25_cap2`), +1 site
  (the rev-audit-arch armed pin `defect_n_aar1`), +115 src (the
  cap/space.rs heals of #879), +0 arch, +0 spine.

## 5. Ledger + admit hygiene

- F-ARCH dedupe: exactly five canonical `| F-ARCH-N |` rows,
  sequential F-ARCH-1..5, all `| corr-w25-arch | MERGED |`; no
  stale `| fix lane pending | OPEN |` copy survives (the dedupe
  deleted, not duplicated). The `F-ARCH-A*` rows of the older
  arch-diag family are a different id shape and unaffected.
- ROWS pair-seat: at merge, `| corr-w25-arch |` sits at
  `audit_idx + 2` with `| w25-audit-cap2 |` interleaved between
  `| w25-audit-arch |` and it -- the admit the integrator added
  discharges exactly that shape and still evaluates true live.
- `audit_doc_addendum` line-wise marked admit: every frozen base
  line of `AUDIT_ARCH.md` survives zip-wise except exactly three
  lines, each carrying a sanctioned `Re-aim (merge-rev-audit-arch
  integrator)` marker (the F-AAR-1 records-precision re-points:
  "23" -> "25" `.rs` files, cite windows `:443-447` ->
  `:443-448`, `store_trace()` `:341` -> `:340`).

## 6. Minted finding

**F-CAAR-1 (n) -- union-born duplicated census assert.** The
three-way resolution of `r_audit_arch.rs` at this merge kept BOTH
parents' defect-site census asserts: two identical
`assert_eq!(defect_sites, ..., "defect-site census drifted");`
lines stand consecutive in `census_re_derived_at_pin_point`
(:409/:411 at fork). Birth certificate: exactly one occurrence at
each parent (P1's cap2-re-aimed `1_690` line; P2's
comment-anchored stale `1_688` line, re-valued to `1_690` by the
union) and two consecutive at the merge; the #878 re-aim wave
then re-valued both together to `1_691`. Deterministic-harmless
-- the second assert is dead weight, never a wrong value; same
records-precision class as F-AAR-1. Heal: dedupe to a single
assert. Ledger row: `| F-CAAR-1 | n | ... | fix lane pending |
OPEN |`; armed pin `defect_n_caar1_census_assert_duplicated`
(RED until the dedupe lands).

## Ambient disclosures (verified, NOT minted)

- The #879 wave's census re-values on foreign pins land UNTAGGED
  on `r_audit_arch.rs`/`r_corr_w25_arch.rs` (values honest --
  1_285/1_499/176_005 all recount-verified -- but the `Re-aim
  (integrator, PR #879 merge)` marks that #877/#878 used are
  absent on those lines; `PR #879 merge` tags exist only inside
  the corr-w25-cap2 family's own records). Hygiene observation
  for the cap2 review chain; outside this merge's scope.
- `kernel/logs/w25-audit-arch/{census,sites}.txt` re-materialized
  in the #878 window (the rev-audit-arch lane regenerated the
  audit lane's evidence receipts -- attested, not a defect).

## Records

- Review doc: `docs/tracku/reviews/rev-corr-arch.md` (this file).
- Pin: `kernel/tests/r01a-host/src/r_rev_corr_arch.rs` -- 19
  tests, ONE armed defect pin
  (`defect_n_caar1_census_assert_duplicated`).
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` `### rev-corr-arch
  findings` + `| F-CAAR-1 | n | ... | fix lane pending | OPEN |`.
- TRACK-U: `| rev-corr-arch |` END row.
- lib.rs: sorted MODS seat (`r_rev_corr_affinity_wake` <
  `r_rev_corr_arch` < `r_rev_corr_cap_lifecycle_rev`), ROWS
  post-chain at the arch-chain segment end (after `|
  corr-w25-cap2 |`), END decl + lane comment.
- `.gitignore`: `!kernel/logs/rev-corr-arch/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/
  rev-corr-arch.cmd.txt`.
- Evidence: `kernel/logs/rev-corr-arch/`; sidecar
  `kernel/logs/solo-integration/rev-corr-arch.cmd.txt`.
- Gates: own-pin suite + `bash tools/check-abi-freeze.sh` +
  `rustfmt --edition 2021` on this pin + marker scan + US-ASCII;
  verbatim tails in the sidecar.
