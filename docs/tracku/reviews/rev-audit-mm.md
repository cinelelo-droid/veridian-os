# rev-audit-mm -- hostile re-verification of the w25-audit-mm merge (PR #882)

**VERDICT: SOUND -- 0c/0M/0m/0n.**

Reviewed object: merge `6182be9390834327863dc90997de0a155ec4679c`
(PR #882, w25-audit-mm; parents `c7c29dac9` integration tip /
`bf22f25da` audit lane tip; merge-base == P1 EXACTLY -- the audit
lane forked off the integration tip itself, zero int-side drift
between fork and merge, a DEGENERATE union: the merge tree is
byte-identical to P2's). Reviewed at fused tip
`17eb2f7e7d4807e541d3fef47678d3299c3b9fb8` (post-#883
rev-corr-cap2 records-only landing).

Post-fork event disclosed ambiently: corr-w25-mm landed as PR #884
at tip `505584e2c2c5e2beceb0bb47cbd64a98a6162db3` while this lane
was being written. All five defects are healed byte-real at that
blob (section 3) and the armed pins flippable-green; on this
lane's worktree at fork `17eb2f7e7` the defects remain LIVE and
the pins honestly armed-red.

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Merge identity -- byte-clean degenerate union

- `git rev-list --parents -n 1 6182be939` = `6182be939 c7c29dac9
  bf22f25da` -- two-parent graft, P1 integration tip, P2 the audit
  lane tip. No extra parent, no grafted tail.
- `git merge-base c7c29dac9 bf22f25da` = `c7c29dac9` = P1 itself
  (the audit lane's pinned BASE, `r_audit_mm.rs:54`). Degenerate
  union: nothing landed on the int side between fork and merge, so
  `git rev-parse 6182be939^{tree}` == `bf22f25da^{tree}` =
  `64e1934e38d36cfbd9a3706130e18303a727d60d`. Not a fast-forward
  -- a real two-parent merge whose union collapses to P2.
- Lane window `c7c29dac9..bf22f25da` = exactly the thirteen
  disclosed records surfaces: `.gitignore`, `TRACK-U`,
  `AUDIT_FINDINGS.md`, `AUDIT_MM.md`, six
  `kernel/logs/w25-audit-mm/` receipts, the sidecar, `lib.rs`,
  `r_audit_mm.rs`. Zero other bytes; zero kernel/src bytes on the
  lane window or on either merge edge.
- All nine pure-authored records byte-identical lane-tip -> merge
  (sha-verbatim): `AUDIT_MM.md`, `r_audit_mm.rs`, the six
  `w25-audit-mm/` receipts, the sidecar. Junction files
  (`.gitignore`, `TRACK-U`, `lib.rs`, `AUDIT_FINDINGS`) keep-both
  zero line-set drops on BOTH edges (lane->merge vacuous, tree
  identical).
- Integrator janitorial: ZERO -- `git diff --name-only
  bf22f25da 6182be939` empty. No re-aim cells, dedupes, or
  re-seats to classify.
- Markers: zero conflict-marker `+` lines on either edge; zero
  marker lines inside the blobs the merge introduced.

## 2. The five findings were REAL defects at mint time (pre-heal blob)

Re-derived on `c7c29dac9` (pre-heal base, == P1) and again on
`6182be939` (the mm blobs are identical on both edges):

- **F-MM-1 (m).** `frame.rs:57` -- `start: PhysAddr::new(n *
  PAGE_SIZE),` inside `PhysFrame::from_number`: the multiply
  wraps in release for `n > 2^52`, then `PhysAddr::new`'s 52-bit
  mask truncates -- a huge frame number silently aliases a LOW
  physical page.
- **F-MM-2 (m).** `address.rs:296` -- `PhysAddr::new(self.0 -
  DIRECT_MAP_OFFSET)` (underflow below the direct-map base) and
  `:112` -- `VirtAddr::new_unchecked(self.0 + DIRECT_MAP_OFFSET)`
  (overflow past u64::MAX): both wrap in release, then the 52-bit
  mask yields a PLAUSIBLE phys; the documented "Panics" never
  fires (const fns, no checked arithmetic).
- **F-MM-3 (m).** `tlb.rs:541-543` -- `if
  !crate::arch::x86_64::smp::icr_wait_idle() {` + bare `return;`
  inside the non-topology `send_tlb_shootdown_ipi_apic` arm
  (`-> ()`), with the void caller at `:768`
  (`send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(
  Ordering::Acquire))`) proceeding to WaitingForAcks -- an
  un-IPI'd healthy remote burns the ack deadline and is
  quarantined as if dead; the topology arm already propagates
  `Result<(), TlbShootdownError>`.
- **F-MM-4 (n).** `tlb.rs:432` -- `ONLINE_TLB_CPUS.fetch_or(bit)`
  then `:442` unconditional `QUARANTINED_TLB_CPUS.fetch_and(!bit,
  Ordering::AcqRel);\n    true`, vs `mark_tlb_cpu_offline`'s
  two RMW legs at `:405-406` (`QUARANTINED |= bit` then
  `ONLINE &= !bit`): a mid-window mark has its eviction record
  erased -- CPU ends offline+unquarantined, the F-FTLB-REV-1
  re-check passes, boot re-add resurrects WITHOUT the flush.
- **F-MM-5 (n).** `address.rs:87` `Self((self.0 + PAGE_SIZE - 1) &
  !(PAGE_SIZE - 1))`, `:99` `Self((self.0 + align - 1) & !(align -
  1))`, `:259` `Self::new((self.0 + PAGE_SIZE - 1) & !(PAGE_SIZE -
  1))` -- the three unchecked round-up adds wrap to 0/low
  silently.

## 3. Heals landed byte-real post-fork (#884 blob)

At `505584e2c` (corr-w25-mm merge; NOT on this lane's fork):

- **F-MM-1.** `let start = match n.checked_mul(PAGE_SIZE)` with
  the panic arm -- checked, gated on the 52-bit space.
- **F-MM-2.** `match self.0.checked_sub(DIRECT_MAP_OFFSET)` /
  `match self.0.checked_add(DIRECT_MAP_OFFSET)` --
  checked_to_phys/checked_to_virt reuse with honest panics at the
  doors.
- **F-MM-3.** `unsafe fn send_tlb_shootdown_ipi_apic(apic_id: u8)
  -> Result<(), TlbShootdownError>` returning
  `Err(TlbShootdownError::UnsupportedCpu)` on icr timeout, and
  `send_tlb_shootdown_ipi` carrying the Result contract on the
  non-topology arm too.
- **F-MM-4.** ONLINE gate before the clear
  (`if ONLINE_TLB_CPUS.load(Acquire) & bit == 0 { return false; }`)
  + post-clear re-check re-arming the quarantine record
  (`fetch_or(bit)` + `return false`) -- eviction terminal, exactly
  the audit's prescribed shape.
- **F-MM-5.** `self.0.checked_add(PAGE_SIZE - 1)` (x2) /
  `self.0.checked_add(align - 1)` with panic-on-None on all three
  sites.

Every asserted-absent pre-heal needle is gone file-wide at the
heal tip: `n * PAGE_SIZE`, `self.0 - DIRECT_MAP_OFFSET`, `self.0 +
DIRECT_MAP_OFFSET`, `self.0 + PAGE_SIZE - 1`, `self.0 + align -
1`. The five defect fns are byte-verbatim lane -> merge -> this
fork (fn-body identical), each asserts "heal:", so flippable
green at #884 via real literals -- never a weakened assert.
At this lane's head the pins remain armed-red (heal post-dates
the fork).

## 4. Union tail-glue / junction multiset -- clean

- Line-set drops on `.gitignore`, `TRACK-U`, `lib.rs`,
  `AUDIT_FINDINGS`: ZERO on both merge edges (P2->M edge vacuous,
  trees identical).
- TRACK-U `^| ` recounted: 1_288 at merge, 1_289 at fork, 1_290
  at this lane's head (+1 this row).
- Every `| F-` ledger row standalone at column zero -- zero
  mid-line glues.
- F-MM-1..5 each exist exactly once, standalone
  `| fix lane pending | OPEN |` at this lane's head, headed by
  `### w25-audit-mm findings` (header heads its own F-MM-1 row --
  no F-A2R-REV-2 class disjoint). Ambient: at the #884 tip the
  five rows read `| corr-w25-mm | MERGED |` -- a post-fork flip,
  outside this verdict.
- `| w25-audit-mm |` TRACK-U row seated at END at merge; the
  audit pin's own asserts (9 green + 5 armed-red, 14 tests)
  re-derived verbatim from its bodies.

## 5. Census cells at merge -- recounted exact

| cell | merge 6182be939 | fork 17eb2f7e7 | this lane's head |
|------|-----------------|----------------|------------------|
| TRACK-U `^| ` rows | 1_288 | 1_289 | 1_290 (+1 END row) |
| lib.rs `pub mod` decls | 1_502 | 1_503 | 1_504 (+1 END decl) |
| `fn defect_` sites | 1_699 | 1_702 | 1_702 (own adds 0) |
| kernel/src dir_loc | 176_005 | 176_005 | 176_005 |
| arch dir_loc | -- | 21_725 | 21_725 |
| cap dir_loc | -- | 20_773 | 20_773 |
| mm dir_loc | 8_199 | 8_199 | 8_199 |

All merge cells recounted from the objects; the audit pin's
asserted tuple (1_288/1_502/1_699/176_005) is honest.
(Ambient: `kernel/src/test.rs` is UTF-16LE -- the dir_loc recipe
counts on bytes, matching the blob census.)

## Records written by this lane

- Doc: this file. TRACK-U: `| rev-audit-mm |` END row.
- AUDIT_FINDINGS.md: `### rev-audit-mm findings` section with a
  clean-records note -- zero findings minted.
- Pin: `kernel/tests/r01a-host/src/r_rev_audit_mm.rs` (16 tests,
  ZERO armed defect pins); lib.rs x3 (sorted MODS seat
  `r_rev_audit_ipc_threads` < it < `r_rev_audit_platform`, ROWS
  post-chain after `| w25-audit-mm |`, END decl + lane comment).
- Evidence: `kernel/logs/rev-audit-mm/` -- merge-identity.txt,
  records-identity.txt, union.txt, defects-preheal.txt,
  defects-live.txt, heals-postfork.txt, pins-verbatim.txt,
  census.txt, ledger.txt, markers.txt, us-ascii.txt, suite.txt,
  fmt.txt, abi-freeze.txt.
- Sidecar: `kernel/logs/solo-integration/rev-audit-mm.cmd.txt`.
- .gitignore: `!kernel/logs/rev-audit-mm/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/rev-audit-mm.cmd.txt`.
- kernel/src bytes touched: ZERO.
