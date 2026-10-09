# Review: virtio-dev audit fix chain (hostile re-verification)

- Chain under review: audit lane `lane/w25-audit-virtio-dev` merged
  PR #724 at `6dde870e8` (lane head `f6e82ff4d`, doc
  `docs/tracku/reviews/w25-virtio-dev.md`, pinned base `0e07b96d4`);
  fix lane `fix/w25-virtio-dev` merged PR #727 at `00b80bb9e` (lane
  head `30062b651`, doc `docs/tracku/FIX_W25_VIRTIO_DEV.md`); plus the
  integrator's post-merge re-aims `c64338e53` (defect pins flipped to
  healed state, scope 60685->60737) and `56bb0c814` (NEEDS_RESET
  50->51) on `kernel/tests/r01a-host/src/r_audit_virtio_dev.rs`.
- Reviewed at merged tip `875fdaec6d654d1e09d52e30f38560015b2e53ea`
  on `wave1-integration`.
- This lane: `lane/rev-w25-virtio-dev`, BASE `875fdaec6`, doc
  `docs/tracku/reviews/rev-w25-virtio-dev.md`, pin
  `kernel/tests/r01a-host/src/r_rev_w25_virtio_dev.rs`, evidence
  `kernel/logs/rev-w25-virtio-dev/`, sidecar
  `kernel/logs/solo-integration/rev-w25-virtio-dev.cmd.txt`.

## VERDICT: CLEAN -- 0c / 0M / 0m / 5n

Every merge is byte-honest, all four heals close their findings at
the merged tip, and the integrator's re-aims are semantically the
healed state with exact recounts. Five nit-class findings (records
restatement drift, a drifted ledger site cell, two re-aim needle
fidelity nits, one residual scope gap) are logged as F-VR-1..5 for a
corr leg; none moves a verdict.

## Hostile method

No claim trusted. Every heal site re-read at the merged tip; both
merge junctions diffed byte-level against the lane heads; the scope
census and NEEDS_RESET recount re-run on this lane's own copy of the
25-file scope list (not the audit pin's SCOPE); every declared
record surface opened and cross-checked against evidence logs.

1. **Byte-honesty of both merges.** `git diff b684ed094..6dde870e8`
   (audit lane tip -> merge) and `git diff 6adc7b67c..00b80bb9e` (fix
   lane tip -> merge) on every lane-owned file: byte-identical -- the
   merges grafted nothing onto and dropped nothing from the lane
   surfaces (each content->tip delta is only the records commit's own
   LANE_HEAD freeze). Union junctions (`.gitignore`, `TRACK-U`, lib.rs,
   AUDIT_FINDINGS) are purely additive and chronological; the only
   foreign bytes in the fix merge window are the base-side
   audit-merge-26-w1 records riding the union. Across
   `4e2ff5df8..875fdaec6` the whole `vmm_smoke/` drift is exactly the
   fix lane's declared four files: queue.rs, console.rs, pci.rs,
   linux_leg.rs.
2. **F-VD-1** (`SPEC_MAX_TOTAL_BYTES` unenforced): healed. Both
   chain-walk legs enforce the bound post-`checked_add` --
   `walk_indirect_table` queue.rs:755-763 and the `walk_chain` direct
   leg :838-846, `> SPEC_MAX_TOTAL_BYTES -> VirtqError::TotalBytesOverflow`
   (exactly 2 comparison sites). Kernel mirrors `chain.rs:1191-1198`
   (`> max_bytes -> ByteLimit`) and `packed/chain.rs:919-929` share
   the same post-accumulate comparison point and bound-exceeded
   error class.
3. **F-VD-2** (mmio effect-before-retire): healed on the named
   surface. `w11_mmio_service` (linux_leg.rs:2833+) stages every
   write arm's device effect -- `staged: Option<(u64,u8)>`, 5 sites
   covering Write/WriteImm/Rmw and both Xchg paths -- and the single
   `dev.write(off, v, size)` commits at :2998-3000 only after the
   `!apply_ok` bail (:2986) and the RIP `vcpu_reg_write` (:2989)
   succeed. The match arm block carries no `dev.write`; all 6
   `insn::Op` variants are covered. `Mmio::read` stays `&self` pure
   (:2796; hpet/ioapic/lapic impls carry no mutation), so the staging
   change cannot break read paths. Residual family found -- F-VR-5.
4. **F-VD-3** (empty-wire early-out precedes engine check): healed.
   console.rs:374-378 `self.dev.queue_engine(Q_RX).is_none()` gates
   before `rx_len == 0` at :379 and returns
   `fail(Transport(NotifyUnconfiguredQueue { qid: Q_RX }))`; `fail()`
   at :598 latches `self.dev.set_needs_reset()`. Matches the
   net.rs:493-499 reference order verbatim.
5. **F-VD-4** (no BUS_MASTER gate): healed. msix_decide's Disabled
   conjunct gains `self.command() & PCI_COMMAND_BUS_MASTER == 0`
   (pci.rs:1471, in the gate at :1466-1474; `PCI_COMMAND_BUS_MASTER
   = 4` at :76; `command()` accessor :828).
6. **Re-aims.** The three flipped defect asserts are semantically
   the healed state: F-VD-1 asserts the bound comparison present,
   F-VD-3 asserts `engine_contact < empty_first` with the re-aimed
   `queue_engine(Q_RX)` needle (tagged `Re-aim (fix-w25-virtio-dev)`),
   F-VD-4 asserts `BUS_MASTER` in the msix_decide window. Scope
   recount on this lane's own 25-file list: 60,737 lines exactly
   (+52 = queue +12, pci +7, console +9, linux_leg +24 -- the four
   fix files only). NEEDS_RESET recounts 51 (+1 = the gate comment's
   literal; the behavioral emit rides `fail()` -> `set_needs_reset`,
   whose site count stayed 14 -- the +1 is honest).
7. **Records.** TRACK-U END row `| w25-virtio-dev |`, lib.rs x3
   (sorted MODS + sorted ROWS + END decl), `.gitignore` negation
   block, sidecar, and 5 evidence logs all present; AUDIT_FINDINGS
   F-VD rows flipped OPEN -> MERGED #727 honestly (SUSPECT annotation
   preserved). Audit lane records equally intact.

## Findings

All nit-class; verdict stays CLEAN.

- **F-VR-1 (n) -- test-count restatement drift.** The durable records
  restate the fix pin's test count as 8: `FIX_W25_VIRTIO_DEV.md`
  gates claim "PASS (8/8)", the TRACK-U `| w25-virtio-dev |` row says
  "8 tests" and "(8/8)", and the fix commit subject says "8
  finding/re-derivation + 3 frozen-window pins". The module carries
  10 `#[test]` fns; own-pins.log and the sidecar honestly record
  "10 passed". Verdict-neutral stale restatement (pre-split count).
  Site: `docs/tracku/FIX_W25_VIRTIO_DEV.md` gates section;
  `TRACK-U-NATIVE-USERLAND.md` `| w25-virtio-dev |` row.
- **F-VR-2 (n) -- drifted site cell in the findings ledger.**
  AUDIT_FINDINGS F-VD-2's site cell names
  `kernel/src/boot/linux_leg.rs:2880-2990` -- a path that does not
  exist (the real file is `vmm_smoke/src/linux_leg.rs`; the fix doc
  and sidecar disclose the drift but the ledger cell was never
  re-anchored). F-M26-1 class. Site: `docs/tracku/AUDIT_FINDINGS.md`
  F-VD-2 row.
- **F-VR-3 (n) -- F-VD-4 re-aim needles a comment-satisfiable
  token.** The flipped assert is `body.contains("BUS_MASTER")`; the
  gate's own `//` comment at pci.rs:1467-1469 ("gates delivery on
  PCI_COMMAND.BUS_MASTER") sits inside the pinned 6000-char window,
  so the assert is satisfiable by the comment alone even if the
  conjunct were removed. The real conjunct is covered only by the
  fix pin's `PCI_COMMAND_BUS_MASTER == 0` needle. Corrected state:
  the audit pin needles `PCI_COMMAND_BUS_MASTER == 0`. Site:
  `kernel/tests/r01a-host/src/r_audit_virtio_dev.rs`
  defect_state_pins F-VD-4 block.
- **F-VR-4 (n) -- F-VD-1 re-aim is presence-only.** The flipped
  assert `q.contains("total_bytes > SPEC_MAX_TOTAL_BYTES")` greens on
  a single site while the pin comment claims "both chain-walk legs"
  -- a one-leg heal or one-leg regression is invisible to it. The
  two-site coverage lives only in the fix pin's `count() == 2`.
  Corrected state: the audit pin counts comparison sites. Site:
  same fn, F-VD-1 block.
- **F-VR-5 (n) -- residual effect-before-retire family in the PIO
  `in` leg.** The audit's coverage table claims the MMIO/PIO
  interception layer is "F-VD-2 SUSPECT; else clean", but the `in`
  leg commits consuming device reads before the fallible
  `vcpu_reg_write(RAX)` retire at linux_leg.rs:23332:
  `uart_rx.reg_read` (RBR FIFO drain :22875), `pit.read_data(0/1)`
  (:22879/:22881), `pit2.read(1)` (:22883), `rtc.read_data()`
  (:22915), `pic.read_data` (:22934/:22938), `w11_cf8.read` (:23053),
  and the virtio `io_read` sites (:23209/:23237/:23264/:23298) whose
  pci.rs:1035-1038 ISR touch is read-to-clear (`self.isr = 0`). A
  failed writeback replays `in` and drops the consumed state (pending
  ISR bit, RX byte) -- the read-side mirror of F-VD-2, unnamed and
  unhealed. Same unproven-trigger caveat as F-VD-2 (no observed
  writeback failure), so n.

## Residuals

- F-VR-5's hazard is structural, not demonstrated: no writeback
  failure has been observed on the modeled exits (the same caveat
  the audit itself recorded for F-VD-2). A corr leg should either
  stage consuming reads behind the retire writeback or record the
  residual explicitly.
- F-VR-3/F-VR-4 are pin-fidelity nits: the fix pin's stronger
  needles already backstop the real healed state, so no coverage is
  actually lost at the merged tip.

## Corrective addendum (corr-w25-virtio-dev-rev)

Lane `corr-w25-virtio-dev-rev` (branch
`corr/w25-virtio-dev-rev`, branched off
`origin/wave1-integration` tip `62d4475e9` -- this review's own
merge; no fuse needed). All five findings CLOSED. The F-VR-5
heal is `vmm_smoke/src/linux_leg.rs` production bytes inside
the dispatch grant (linux_leg.rs; vmm_smoke/src/virtio/*.rs was
licensed "ONLY if needed" and stayed untouched -- the journal
consult already covers the io_read family). Every other heal
is a records or pin-file surface. Defect pins: all five
`defect_n_vdrev*` assertions flip green -- the healed states
they assert now hold on the bytes (defect_n_vdrev5 re-aimed in
place to the journal-guarded ordering its own comment
sanctions).

| id | status | closure |
| --- | --- | --- |
| F-VR-1 | CLOSED | FIX_W25_VIRTIO_DEV.md gate tail restated to the true count `PASS (10/10)`; the TRACK-U `| w25-virtio-dev |` row records `10 tests` + `(10/10)`; the fix lane's commit subject is an immutable record and keeps the historical "8 finding/re-derivation" wording -- disclosed as such in docs/tracku/CORR_W25_VIRTIO_DEV_REV.md |
| F-VR-2 | CLOSED | F-VD-2's site cell re-anchored to `vmm_smoke/src/linux_leg.rs:2880-2990`; the finding claim stays verbatim in the row and the drifted path is not re-quoted anywhere on it |
| F-VR-3 | CLOSED | the re-aimed F-VD-4 assert in r_audit_virtio_dev.rs now needles `PCI_COMMAND_BUS_MASTER == 0` -- the conjunct itself, no longer comment-satisfiable |
| F-VR-4 | CLOSED | the re-aimed F-VD-1 assert now counts `total_bytes > SPEC_MAX_TOTAL_BYTES` sites == 2 -- both chain-walk legs, like the fix pin |
| F-VR-5 | CLOSED | the `in` leg is journal-guarded by `w25in_stage`: (port,size,rip,value) is armed ahead of the fallible RAX retire, consulted at chain head so a failed-writeback replay serves the staged value without re-draining devices, and retired on writeback success; all ten consuming calls stay inside the guarded window (sibling pins keep their literals) -- the F-VD-2 `out` ordering mirrored for `in` |
