# rev-audit-arch -- hostile re-verification of the w25-audit-arch merge (PR #875)

**VERDICT: SOUND -- 0c/0M/0m/1n.**

Reviewed object: merge `b3ecdc7b8a577d6f169c800eea406ffa85ac0216`
(PR #875, w25-audit-arch; parents `feb8f9ce8` integration tip /
`a0170f6b9` audit lane tip; merge-base `0fb12701d` = the audit's
own pinned base and lane fork, a proper ancestor of P1 -- real
three-way union, not a fast-forward; verdict at mint time
0c/0M/3m/2n, minting F-ARCH-1..5). Reviewed at fused tip
`42d94b9dbed537552eb73a31fb5f7c46bbb604fe` (the corr-w25-arch
merge, PR #877, itself landed between the reviewed merge and this
fork, following w25-audit-cap2 at PR #876 -- the five armed
`defect_arch*` pins are therefore GREEN live, their heals
verified below by real literals).

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Findings re-derivation (F-ARCH-1..5)

Each cited defect text verified REAL at the audit merge-time code
(blob `0fb12701d`; kernel/src is byte-identical on both edges --
neither side touched kernel/src):

- **F-ARCH-1 (m)** REAL. `vpid_alloc` at vmx.rs:445-448 reads
  verbatim `static NEXT_VPID: AtomicU64 = AtomicU64::new(0);` /
  `fn vpid_alloc() -> u16 {` /
  `(NEXT_VPID.fetch_add(1, Ordering::Relaxed) + 1).min(0xffff) as u16`;
  the `.min(0xffff)` clamp sits at :447 (every cited window --
  ledger `:447`, doc `:443-447`, sites.txt `:446-447` -- encloses
  it). The contract comment stands at :439-444 ("never reused
  within a boot ... no INVVPID is owed"; envelope carve-out
  :443). Allocation semantics re-derived: `fetch_add` returning
  `0xFFFE`/`0xFFFF`/later all yield `0xffff` -- the alias begins
  at allocation #65_536 exactly as claimed.
- **F-ARCH-2 (m)** REAL. vmxrun.rs:613 carries verbatim
  `let _ = vmx::vmwrite_field(0x4824, guest_intst & !0x7);` with
  `intst = guest_intst & !0x7;` at :615 inside the cited
  :613-615 window; the deliverability gate `intst & 0b0111 == 0`
  follows at :620. `vmwrite_field` returns
  `Result<(), VmxError>` at vmx.rs:2621 exactly. The `let _ =`
  is the file's sole unchecked vmwrite: all fourteen sibling
  calls at :870/:879/:881/:915/:984/:986/:989/:992/:1436-1439/
  :1595/:1597/:1602 propagate or and_then-chain.
- **F-ARCH-3 (m)** REAL. smp.rs:737-739 reads verbatim
  `while (inb(0x61) & 0x20) == 0 {` / `core::hint::spin_loop();`
  / `}` inside `calibrate_lapic_timer` -- no bound, no counter,
  no diagnostic. The file's own `icr_wait_idle` at :2411-2426
  enforces the convention verbatim (`spins >=
  ICR_DELIVERY_SPIN_LIMIT` :2416, `ICR_DELIVERY_TIMEOUTS`
  counter + serial drop log :2417-2421; limit const :2397).
- **F-ARCH-4 (n)** REAL. context.rs:466 carries
  `let res7 = core::arch::x86_64::__cpuid_count(7, 0);` with the
  PKU-present check `if res7.ecx & (1 << 3) == 0 {` at :467;
  the sibling `init_fpu` gate `let max_leaf =
  core::arch::x86_64::__cpuid(0).eax;` / `if max_leaf >= 7 {`
  stands verbatim at :387-388 exactly. Leaf-0 vendor bytes
  `ntel` (0x6c65746e) keep bit 3 of ecx SET -- the alias
  claim checks out; the CR4.PKE bit-22 second gate follows at
  :469-471.
- **F-ARCH-5 (n)** REAL. hpet_temp_enable.rs:310 carries
  verbatim `let _ = self.stores.push((offset, value));` inside
  `write_u64`; :268 carries `let _ = timer_cfgs.push(0);` inside
  `for _ in 0..timer_count`. Bounds verified: `stores:
  heapless::Vec<(u64, u64), 8>` :253, `timer_cfgs:
  heapless::Vec<u64, 32>` :252; the consumers `timer_cfgs.get`
  (:303, `.unwrap_or(0)` fallback) and `store_trace()` (fn at
  :340; test consumers :802/:807 inside the cited :802-808)
  stand as described.

## 2. Armed pins audit + healed-state re-derivation

All five `defect_arch*` pins in `r_audit_arch.rs` assert the
HEALED shape and are flippable-by-construction (absence/presence/
order asserts a real heal satisfies -- no unflippable traps);
fn bodies byte-verbatim lane-tip `a0170f6b9` -> merge
`b3ecdc7b8` -> this fork `42d94b9db` (zero integrator edits, the
corr's own "byte-verbatim" claim re-derived true).

corr-w25-arch (PR #877, tip `88b573e9c`) landed between the
reviewed merge and this fork -- the pins are GREEN live, each
healed literal re-derived on the worktree:

- **F-ARCH-1**: `fn vpid_alloc() -> Option<u16>` (:454),
  `if next >= 0xffff {` (:458), `Some((next + 1) as u16)` (:461),
  `VmxError::VpidTagSpaceExhausted` (:374) + the
  `vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,`
  arm at `Vmcs::new` (:720); `.min(0xffff)` gone from the fn.
- **F-ARCH-2**: `vmx::vmwrite_field(0x4824, guest_intst & !0x7)`
  now `.map_err(|e| vmx_err_to_vmm(e, "halt-swallow intst
  clear"))?` (:619-620) -- typed propagation like every sibling;
  `intst = guest_intst & !0x7;` clears only after success (:622).
- **F-ARCH-3**: the poll is bounded --
  `static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64` (:701)
  + `spins >= ICR_DELIVERY_SPIN_LIMIT` (:752) + counter bump +
  log (:753-756) inside `calibrate_lapic_timer`; `icr_wait_idle`
  idiom intact (:2418/:2437).
- **F-ARCH-4**: `pkru()` carries the sibling gate
  `let max_leaf = core::arch::x86_64::__cpuid(0).eax;` /
  `if max_leaf < 7 {` (:471-472) before `__cpuid_count(7, 0)`
  (:475).
- **F-ARCH-5**: `pub timer_cfgs_dropped: u64` (:258) +
  `pub stores_dropped: u64` (:259) counters exist and increment
  (`self.stores_dropped += 1;` :322, `timer_cfgs_dropped += 1;`
  :276); no `let _ =` discard remains on either push.

## 3. Union-honesty of the merge

- Merge-base `0fb12701d` is a proper ancestor of P1 `feb8f9ce8`
  (two intermediate landings: rev-corr-platform #874 + its
  integrator re-aim wave) -- real three-way graft.
- Lane window `0fb12701d`->`a0170f6b9` is exactly the ten
  disclosed records surfaces (+AUDIT_ARCH.md, +AUDIT_FINDINGS
  section, +r_audit_arch.rs, +lib.rs/TRACK-U/.gitignore admits,
  +sidecar, +3 evidence files); zero kernel/src bytes on either
  merge edge.
- P1->merge and P2->merge: ZERO dropped lines on every union
  junction (.gitignore, TRACK-U, lib.rs, AUDIT_FINDINGS) --
  byte-verified keep-both.
- The five audit-authored files (doc, sites.txt, census.txt,
  suite.log, sidecar) are byte-identical lane-tip -> merge.
- Every foreign-pin edit at the merge is a tagged integrator
  re-aim (`Re-aim (integrator, PR #875 merge)` on r_audit_arch's
  census cells; `Re-aim (corr-w25-platform)`/`PR #871`/`#873`/
  `#874`/`#875` chains on r_audit_platform etc.) -- every drop
  a classified supersession.
- Marker scan empty on both merge edges and inside the reviewed
  blobs at the merge.

## 4. Census-cell integrity (re-derived, `.lines()` convention)

| cell | merge-base | merge | this fork | records |
|------|-----------|-------|-----------|---------|
| TRACK-U rows | 1_279 | 1_281 | 1_283 | honest |
| `pub mod` decls | 1_493 | 1_495 | 1_497 | honest |
| `fn defect_` sites | 1_683 | 1_688 | 1_690 | honest |
| kernel/src dir_loc | 175_826 | 175_826 | 175_890 | honest |
| arch dir_loc | 21_661 | 21_661 | 21_725 | honest |
| arch .rs files | **25** | **25** | **25** | **"23" -- F-AAR-1** |
| spine (11 files) | 5_055 | 5_055 | 5_064 | honest |

Merge->fork drift fully successor-attributable: +2 rows / +2
decls (w25-audit-cap2 #876 + corr-w25-arch #877), +2 defect
sites (the two `defect_cap2*` pins; corr-w25-arch adds zero --
`corr_defect_*` naming), +64 src/arch (the five F-ARCH heals),
+9 spine (context.rs pkru gate).

## 5. Ledger hygiene

- `### w25-audit-arch findings` section present; F-ARCH-1..5
  unique, sequential; rows `| fix lane pending | OPEN |` at the
  merge blob, `| corr-w25-arch | MERGED |` live -- honest
  post-corr state.
- This review mints one row: `### rev-audit-arch findings` +
  `| F-AAR-1 | ... | fix lane pending | OPEN |`.

## 6. Minted finding

**F-AAR-1 (n)** -- records-precision defects on the arch audit
surfaces; every defect literal verified, but three claims
miscount or mis-anchor:

- (a) "23 `.rs` files" -- `kernel/src/arch/` holds **25** `.rs`
  files at the audited blob (and at merge and at this fork):
  the count conflates `hypervisor/` (3 files: backend.rs,
  cpu.rs, mod.rs) into a single sweep item. Carried on three
  surfaces: `AUDIT_ARCH.md` :6 ("21_661 loc across 23 `.rs`
  files"), `kernel/logs/w25-audit-arch/census.txt` ("23 .rs
  files under kernel/src/arch/"), and the TRACK-U row :1728
  (same claim) -- the TRACK-U body also says "the remaining 12
  files" where the sweep items are 12 but the files are 14.
  The loc figure 21_661 is exact; only the file count
  miscounts.
- (b) `store_trace()` supporting cite misses its decl by one
  line: AUDIT_ARCH.md F-ARCH-5 cites the consumer as
  `store_trace()` (:341) -- `pub fn store_trace` declares at
  :340 (:341 is the `&self.stores` body line). The defect
  cites themselves (:310/:268/:252/:253/:802-808) are exact.
- (c) F-ARCH-1's cite windows truncate the quoted block: the
  doc cites `vmx.rs:443-447` and sites.txt `:446-447`, but the
  quoted `fn vpid_alloc` block's closing `}` sits at :448 --
  one line outside both windows. Every defect literal
  (`.min(0xffff)` :447) still enclosed; cosmetic miss, same
  precision class as F-AP-REV-1.

Heal: re-point the claims -- "25 `.rs` files" (or recount the
sweep as files not items), `store_trace()` :340, cite windows
:443-448 / :446-448.

Armed-RED pin: `defect_n_aar1_arch_records_precision` in
`kernel/tests/r01a-host/src/r_rev_audit_arch.rs` -- re-derives
the real .rs count under kernel/src/arch at the base blob,
parses the store_trace cite from the doc, and checks every
quoted line of the F-ARCH-1 block against the cited windows;
stays red until a records-fix lane re-points the three claims.

## Ambient disclosures (verified, NOT minted)

- `r_audit_arch::census_re_derived_at_pin_point` and
  `r_audit_arch::lane_records_admitted` go ambient-red at this
  head once this lane's own admits land (+1 row/+1 decl/+1
  site): pure successor-drift, integrator-owned re-aim class
  every prior lane carries.
- TRACK-U row-count convention `wc -l` vs `.lines()` differs by
  one on unterminated files (kernel/src 175_825 vs 175_826);
  pin convention is normative -- the audit's census.txt
  discloses the same note honestly.
- The `}`-truncation in (c) touches only the cite windows;
  sites.txt's own line-level quotes of the defect literal are
  exact, so the ledger Site cell `vmx.rs:447` stands.

## Records

- Pin: `kernel/tests/r01a-host/src/r_rev_audit_arch.rs`
  (15 tests: merge identity, five-finding re-derivation at the
  pre-heal blob, healed-literal re-derivation live, defect-pin
  verbatim + armed + flippable + green, union junctions,
  ledger canonical, census at merge + fork attribution + live,
  markers, END chronology, records-only window, bookkeeping +
  US-ASCII, 1 armed defect pin, abi-freeze observed).
- Doc: this file. TRACK-U: `| rev-audit-arch |` END row,
  seated post-chain after `| corr-w25-arch |`.
- lib.rs: sorted MODS seat (`r_rev2_corr_echo_gate_defaults` <
  it < `r_rev_audit_component`), post-chain ROWS (after
  `| corr-w25-arch |`), END decl + lane comment.
- .gitignore: `!kernel/logs/rev-audit-arch/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/rev-audit-arch.cmd.txt`.
- Evidence: `kernel/logs/rev-audit-arch/`; sidecar:
  `kernel/logs/solo-integration/rev-audit-arch.cmd.txt`.
- Findings: `### rev-audit-arch findings` +1 row
  `| F-AAR-1 | ... | fix lane pending | OPEN |`.
