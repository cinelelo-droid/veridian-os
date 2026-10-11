# rev-audit-platform -- hostile re-verification of the w25-audit-platform merge (PR #870)

**VERDICT: SOUND -- 0c/0M/0m/1n.**

Reviewed object: merge `605c10c8617951d4a18eef70fb2fde2381e4562b`
(PR #870, w25-audit-platform; parents `b459db3e6` integration /
`44d0593bd` audit lane tip; merge-base `b459db3e6` = P1 = the
audit's own pinned base and lane fork; verdict at mint time
0c/1M/3m/1n, minting F-PLT-1..5). Reviewed at fused tip
`d24262f6d7f6e774205858c14d33f9c33d57f132` (post-#871
rev-audit-virtio). The corrective corr-w25-platform is in flight
on `origin/corr/w25-platform` (`5f693b70e`) but NOT merged at this
fork -- the five F-PLT rows still read `| fix lane pending |
OPEN |` and every defected literal is still live.

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Findings re-derivation (F-PLT-1..5)

Each cited defect text verified REAL at the audit merge-time code
(blob `b459db3e6`; kernel/src is byte-identical on both parents
and through the tip -- corr not landed):

- **F-PLT-1 (M)** REAL. `grep -c 'mmio_windows\|phys_deny'
  broker.rs` = 0 at the merge-time blob; `deliver_mmio` (fn
  anchor :365) validates lifecycle + shape (`if base % 4096 != 0
  || length == 0 || length % 4096 != 0`) + broker-issued
  non-overlap (`BrokerError::MmioRangeConflict`) only. Sibling
  `deliver_irq` enforces `IrqNotDeclared`.
- **F-PLT-2 (m)** REAL. The gate at :447-448 reads
  `device.interrupt_source_synthetic() || device.interrupt_source()
  != source -> IrqNotDeclared` -- only the primary consulted;
  `irq_sources` never appears in the door. `author_irq_source`
  appends declared evidence to `resources().irq_sources()`
  (record-level write `self.irq_sources[self.irq_count] =
  DeclaredInterruptSource::new(source, synthetic);` at
  device_tree.rs:396, door at :1599) -- an authored
  `LegacyIsaLine{gsi}` is declared-but-undeliverable.
- **F-PLT-3 (m)** REAL. `revoke_device` commits
  `states[index] = DeviceLifecycle::Revoked` + clears
  `issued_dma`/`issued_irq`/`attachment_issued`/`attachment_domain`
  at :590-594 BEFORE the fallible `attachment_epoch[index] =
  match ... checked_add(1)` at :599-604 (`None ->
  DeviceCapacityExceeded`); the `issued_mmio` scrub (:606-616)
  is never reached on the error arm. Sibling
  `clear_dma_attachment` documents the violated convention
  verbatim at :348 ("Fallible first: the epoch bump must
  succeed before any clear commits").
- **F-PLT-4 (m)** REAL. `rebind`'s unwind at ownership.rs:559 is
  verbatim `let _ = self.unbind(child_node, child_gen);` --
  `unbind` drops EVERY binding on the child edge; "the child edge
  is fresh" is a comment, not a gate (no `bindings_of(child_node`
  consult in the door); the doc's atomicity claim ("a mid-loop
  failure unwinds the child edge's partial set", :537-539)
  quoted accurately.
- **F-PLT-5 (n)** REAL. `release_provisioned` at :648 carries
  verbatim `let _ = self.attachment_epoch[index].checked_add(1)
  .map(|e| { ... });` -- the only clearing door not reporting
  `DeviceCapacityExceeded` on epoch exhaustion (it returns `()`).

Defected literals STILL live at the review tip: broker.rs and
ownership.rs blobs are byte-identical `b459db3e6` -> `d24262f6d`
(corr merge is not an ancestor of this fork; disclosed, not a
defect).

## 2. Armed pins audit

All five `defect_plt*` pins in `r_audit_platform.rs` assert the
HEALED shape and are flippable-by-construction (no
F-SAS-REV-1-class unflippable traps):

- `defect_plt1` -- `door.contains("mmio_windows")` presence
  assert; a real heal consulting declared windows flips it.
- `defect_plt2` -- `door.contains("irq_sources")` presence
  assert; flippable by consulting the declared list.
- `defect_plt3` -- `bump < commit` order assert; flippable by
  computing `next_epoch` before the field commits.
- `defect_plt4` -- `door.contains("bindings_of(child_node") ||
  !door.contains("unbind(child_node")` disjunct; flippable by
  gating or scoping the unwind.
- `defect_plt5` -- `!door.contains("let _ =
  self.attachment_epoch[index].checked_add(1)")` absence assert;
  flippable by removing the bare discard.

All five are correctly RED at this fork (defects still live);
the five defect fn bodies are byte-verbatim merge -> tip (zero
integrator edits on the pin).

## 3. Union-honesty of the merge

- merge-base == P1 == lane fork: the graft is a content
  fast-forward.
- P1 -> merge: exactly the ten disclosed records surfaces,
  +767/-0 -- ZERO dropped lines on TRACK-U, lib.rs, .gitignore,
  AUDIT_FINDINGS.
- P2 -> merge: tree-identical (empty name-only delta) -- zero
  union drops anywhere; the audit pin, doc, and all three
  receipts reached byte-intact.
- Zero kernel/src bytes authored by the audit on either edge.
- Marker scan clean on both edges and inside the reviewed
  blobs at the merge.

## 4. Census-cell integrity

- Audit merge blob: rows 1_276 / decls 1_490 / sites 1_681 /
  kernel/src 175_763 / platform 42_794 / spine 7_146 -- matches
  the audit pin's `census_re_derived_at_pin_point` asserts
  EXACTLY.
- Live at fork `d24262f6d`: rows 1_277 / decls 1_491 / sites
  1_682 / kernel/src 175_763 / platform 42_794 / spine 7_146.
  The +1/+1/+1 drift is fully successor-attributable to the
  #871 rev-audit-virtio admits (its END row, END decl, and
  single armed `defect_n_avrev1` pin); kernel/src and platform
  dir_loc are byte-stable (zero kernel/src landings since).
- The audit pin's `census_re_derived_at_pin_point` is thus
  ambient-red at this fork (integrator-owned successor-drift
  class, same disclosure prior lanes carry).

## 5. Ledger hygiene

- F-PLT-1..5: canonical, unique ids, sequential, honest
  `| fix lane pending | OPEN |` tails (corr-w25-platform in
  flight, not landed at this fork).
- `### w25-audit-platform findings` section present; no
  duplicate F-PLT ids elsewhere.

## 6. Minted finding

**F-AP-REV-1 (n)** -- broker.rs cite windows in the
platform-audit records miss the literals they quote:

- (a) `AUDIT_PLATFORM.md` F-PLT-1's parenthetical cites the
  sibling IRQ check as `broker.rs:439-441` -- the quoted gate
  `device.interrupt_source_synthetic() || device.
  interrupt_source() != source` sits at :447 and `IrqNotDeclared`
  at :448 (a 6-line miss).
- (b) F-PLT-2's cites anchor `broker.rs:440` (doc body
  ":440 -- the gate reads ...", ledger Site cell, sites.txt) --
  :440 is the `manifest.devices().find()` lookup, not the gate;
  the quoted gate sits at :447 (a 7-line miss).
- (c) F-PLT-3's doc claims the five commit writes "commit at
  :588-592" and `sites.txt` annotates them `:588`/`:589`/
  `:590`/`:591`/`:592` (plus `:598` fallible) -- the real
  writes are :590-594 (the match :599); every annotation is
  off by 2 lines (the outer cite `broker.rs:588-616` and the
  ledger Site anchor :588 enclose the mechanism and stand).

The mechanisms verify as described in every case; only the
cite windows are imprecise -- same records-precision class as
F-AV-REV-1 / F-SNL-REV-1 / F-AC-REV-1. Heal: re-point the
cites to enclose the quoted literals (:447-449 for the gate,
:590-594 for the commits, :599-604 for the bump) on the
pre-heal blob.

Armed-RED pin: `defect_n_aprev1_broker_cites_miss_literals` in
`kernel/tests/r01a-host/src/r_rev_audit_platform.rs` -- parses
each cite from the records and asserts its window encloses the
quoted literal on the base or live blob; flippable by
re-pointing the cites.

## Ambient disclosures (verified, NOT minted)

- `r_audit_platform::census_re_derived_at_pin_point` red at tip
  -- wants 1_276/1_490/1_681 vs live 1_278/1_492/1_683 after
  this lane's own admits: pure successor-drift
  (integrator-owned re-aim class).
- corr-w25-platform in flight (tip `5f693b70e`, not an ancestor
  of this fork): the F-PLT heals + flips land under it; when it
  merges, this lane's `defects_still_live_at_review_tip` +
  corr-non-ancestry asserts need the standard successor
  re-aim.
- TRACK-U row-count convention `wc -l` vs `.lines()` can differ
  by one on unterminated files; pin convention is normative.

## Records

- Pin: `kernel/tests/r01a-host/src/r_rev_audit_platform.rs`
  (15 tests: merge identity, five-finding re-derivation at the
  base blob, defects-still-live, defect-pin verbatim + armed +
  flippable, union junctions, ledger canonical, census at merge
  + live + ambient attribution, markers, END chronology,
  records-only window, bookkeeping + US-ASCII, 1 armed defect
  pin, abi-freeze observed).
- Doc: this file. TRACK-U: `| rev-audit-platform |` END row.
- lib.rs: sorted MODS seat (`r_rev_audit_ipc_threads` < it <
  `r_rev_audit_sched`), pair-adjacent ROWS (`| w25-audit-platform |`
  then this row), END decl + lane comment.
- .gitignore: `!kernel/logs/rev-audit-platform/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/rev-audit-platform.cmd.txt`.
- Evidence: `kernel/logs/rev-audit-platform/`; sidecar:
  `kernel/logs/solo-integration/rev-audit-platform.cmd.txt`.
- Findings: `### rev-audit-platform findings` +1 row
  `| F-AP-REV-1 | ... | fix lane pending | OPEN |`.
