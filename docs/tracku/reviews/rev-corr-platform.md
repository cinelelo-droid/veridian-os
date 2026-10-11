# rev-corr-platform -- hostile re-verification of the corr-w25-platform merge

**VERDICT: SOUND -- 0c/0M/0m/0n.** Merge identity byte-clean
(real two-parent graft, non-trivial union resolved with zero
foreign lines), all five F-PLT defect texts re-derived REAL at
the pre-heal blob and all five heals re-derived REAL on the live
blobs (never trusted records), the five `defect_pltN_*` pins
execute GREEN via real literals with fn bodies byte-verbatim
across fork / merge / tip, union drops all classified
supersessions, ledger canonical with cell-scoped MERGED flips,
integrator re-aim wave honest against live recount, markers
empty, zero ambient drift merge->tip. Zero findings minted --
AUDIT_FINDINGS.md untouched.

- Merge under review: `eee9276e5` (PR #872; parents `d24262f6d`
  integration tip / `5f693b70e` corr lane tip; merge-base
  `c65a3bfff` = the lane fork -- a proper ancestor of P1, so the
  union is real: P1 carried the #871 landing plus the
  integrator's F-AV-REV-1 cure and ambient re-aims that the lane
  never saw).
- Review tip: `729a8830c` (one commit on: the integrator's
  ambient re-aim wave for the #872 successors -- six pin files,
  every re-derived want honest).
- Scope: corrective heals of F-PLT-1..5, the five findings
  minted by `w25-audit-platform` (PR #870, merge `605c10c86`) on
  `kernel/src/platform/`: `broker/broker.rs`,
  `broker/error.rs`, `ownership.rs`, plus the F-PLT-1-mandated
  manifest updates in `virtio/boot_selftest.rs` and the
  `broker_delivery.rs` / `virtio_tests/handoff.rs` fixtures.
  Verified by re-derivation at the merge-base and live blobs at
  `729a8830c`.

## Merge identity

Two-parent graft, parents exactly as disclosed:

```
git rev-list --parents -n 1 eee9276e5
  eee9276e529f0... d24262f6d7f6... 5f693b70e169...
git merge-base d24262f6d 5f693b70e -> c65a3bfff726... (the lane fork)
git merge-base --is-ancestor c65a3bfff d24262f6d -> true
git merge-base --is-ancestor c65a3bfff 5f693b70e -> true
git merge-base --is-ancestor 528d0e43f 5f693b70e -> true
  (the corr lane's own frozen records commit sits on the P2 leg)
```

The base is NOT the first parent: P1 `d24262f6d` carries the
post-fork integrator work (F-AV-REV-1 cite cure, the
rev-audit-virtio ROW re-seat for the broken corr-cvrev pair, and
the #870/#871 successor re-aims) while P2 `5f693b70e` carries the
corr lane and its heals. The union is a genuine three-way merge:

- P2 -> merge: exactly the 20-file #871 landing set
  (`r_rev_audit_virtio.rs` + its evidence + sidecar + the
  AUDIT_VIRTIO / REV_AUDIT_VIRTIO docs + re-aimed sibling pins +
  the four shared surfaces). Zero of those files is
  corr-lane-authored -- every lane-authored file landed
  byte-intact (see below).
- P1 -> merge: exactly the 25-file corr landing set (4 healed
  `kernel/src` files + 2 fixture files + `r_corr_w25_platform.rs`
  + `CORR_W25_PLATFORM.md` + sidecar + 4 evidence receipts +
  re-aimed `r_audit_platform.rs` + re-aimed sibling pins + the
  four shared surfaces).
- Lane window `kernel/src`: exactly
  `{broker.rs, error.rs, ownership.rs, boot_selftest.rs}` --
  nothing else moved.

## F-PLT-1 (M) -- deliver_mmio declared-window gate -- REAL

Pre-heal (`c65a3bfff:kernel/src/platform/broker/broker.rs`): the
`deliver_mmio` door contains NO `mmio_windows` occurrence -- the
grant was issued for any claimed `[base, end)` against the
physmap alone.

Live: the door requires a declared window to cover the range:

```
device.resources().mmio_windows().any(|window|
    base >= window.phys() && end <= window.end())
    -> else Err(BrokerError::MmioNotDeclared)
```

and `kernel/src/platform/broker/error.rs` declares
`MmioNotDeclared` with its F-PLT-1 doc comment (the MMIO
counterpart of `IrqNotDeclared`). Caller manifests updated real:
`boot_selftest.rs`, `virtio_tests/handoff.rs` and
`phase2_tests/broker_delivery.rs` all carry `mmio_window`
declarations live. Armed pin `defect_plt1_deliver_mmio_undeclared_windows`
asserts `door.contains("mmio_windows")` -- re-derived TRUE.

## F-PLT-2 (m) -- deliver_irq non-synthetic irq_sources scan -- REAL

Pre-heal: the door was `if device.interrupt_source_synthetic()
|| device.interrupt_source() != source { return Err(IrqNotDeclared) }`
-- consulting only the primary, so a source carried
non-synthetically in `irq_sources()` (the join's `LegacyIsaLine{gsi}`
while the primary stayed the `PciMsi` placeholder) was refused.

Live: `let declared = (!device.interrupt_source_synthetic() &&
device.interrupt_source() == source) ||
device.resources().irq_sources().any(|entry| !entry.synthetic()
&& entry.source() == source)` -- the synthetic-primary refusal
and `IrqNotDeclared` retained. Pin `defect_plt2` asserts
`door.contains("irq_sources")` -- TRUE.

## F-PLT-3 (m) -- revoke_device compute-then-commit -- REAL

Pre-heal: `states[index] = DeviceLifecycle::Revoked` and the
attachment clears committed BEFORE
`attachment_epoch[index] = match ... checked_add(1)` -- an
overflow refused the revoke after the state was already mutated
(and skipped the `issued_mmio` scrub).

Live: `let next_epoch = ...checked_add(1)` (defuse +
`Err(DeviceCapacityExceeded)` on `None`) precedes
`states[index] = Revoked`, which precedes `let mut retained` --
the `clear_dma_attachment` compute-then-commit convention; all
five `session.bomb.defuse();` sites unchanged. Pin `defect_plt3`
asserts `bump < commit` -- re-derived TRUE.

## F-PLT-4 (m) -- rebind unwind scoped to own insertions -- REAL

Pre-heal (`c65a3bfff:kernel/src/platform/ownership.rs`): the
error arm was `let _ = self.unbind(child_node, child_gen);` --
deleting EVERY pre-existing binding of the CDT node, not just
the ones this call inserted.

Live: `let mut inserted: heapless::Vec<(device, claim_gen)>`,
each successful `bind` pushes a pair, and the unwind deletes
only records where `record.cdt_node == child_node &&
record.cdt_gen == child_gen &&
inserted.iter().any(|&(d, g)| ...)` -- own insertions only. No
`unbind(child_node` remains in the door. Pin `defect_plt4`
asserts `contains("bindings_of(child_node") || !contains("unbind(child_node")`
-- TRUE.

## F-PLT-5 (n) -- release_provisioned epoch assert + saturating store -- REAL

Pre-heal: `let _ = self.attachment_epoch[index].checked_add(1)
.map(|e| { self.attachment_epoch[index] = e; });` -- a silent
swallow: on overflow the epoch stayed, and could later rewind.

Live: `let next_epoch = ...checked_add(1);
debug_assert!(next_epoch.is_some(), "attachment epoch exhausted");
self.attachment_epoch[index] = next_epoch.unwrap_or(u64::MAX);`
-- debug-visible assert plus a saturating store that can never
rewind; the bare `let _ =` discard is gone. Pin `defect_plt5`
asserts `!contains("let _ = self.attachment_epoch[index].checked_add(1)")`
-- TRUE.

## Defect pins GREEN via real literals

All five `defect_pltN_*` fn bodies are byte-verbatim across
`c65a3bfff` / `eee9276e5` / `729a8830c` (sha-identical
extraction) -- zero re-aims needed, the cited code literals did
not move. The lane's own flip receipt
(`kernel/logs/corr-w25-platform/defect-flip.txt`) records all
five `... ok` plus `14 passed; 0 failed`; re-running
`cargo test --lib r_audit_platform` at this fork reproduces
14/14 green with the five defect pins among them.

## Union junctions

- `.gitignore` / `TRACK-U-NATIVE-USERLAND.md` / `lib.rs`: merge
  line set == P1 U P2 EXACTLY, zero dropped lines on either
  edge, zero foreign lines -- the keep-both union is clean.
- `AUDIT_FINDINGS.md`: P1->merge drops exactly the five
  superseded `| F-PLT-* | fix lane pending | OPEN |` rows
  (replaced by `| corr-w25-platform | MERGED |` rows -- body
  cells byte-identical, assignee + status cells only).
  P2->merge drops exactly the two F-VIO-1/F-VIO-6 rows whose
  teardown cite ended at `:668-677`; the live rows read
  `:668-678` and carry `<!-- Re-aim (merge-rev-audit-virtio
  integrator) -->` -- the integrator's own F-AV-REV-1 cure from
  P1. The F-AV-REV-1 row itself reads
  `| merge-rev-audit-virtio integrator | MERGED |`.
- `AUDIT_VIRTIO.md`: P2->merge drops the two stale
  `handoff.rs:675-677` cites; live reads `:675-678` (x2).
- Shared pins: `r_corr_cvrev` drops 3 stale census asserts,
  `r_rev_corr_cvrev` drops 3, `r_rev_corr_virtio` drops 4 (3
  census asserts + the `F-VIO-{n} row mutated` assert re-aimed
  to the cell-wise admit of marked site cells) -- every drop is
  a tagged supersession, every replacement matches live truth.
- Marker scan: zero `<<<<<<<` / `|||||||` / `=======` /
  `>>>>>>>` added on all three edges; none inside any junction
  blob at the merge.

## Integrator re-aim wave (729a8830c)

Name set == exactly the six pin files (`r_audit_platform`,
`r_corr_cvrev`, `r_corr_w25_platform`, `r_rev_audit_virtio`,
`r_rev_corr_cvrev`, `r_rev_corr_virtio`); zero `kernel/src`
bytes. Subject discloses `rows 1_278 / decls 1_492 / sites
1_682 / dir_loc 175_826 / virtio 15_440` -- every number
re-derives live. Each file carries an honestly attributed
`Re-aim (integrator, PR #871 merge)` or `(PR #872 merge)` tag
naming the true successor.

## Census

At the merge, re-derived: TRACK-U `| ` rows 1_278; `pub mod `
decls 1_492; `fn defect_` sites 1_682; kernel/src dir_loc
175_826 (platform 42_850, virtio 15_440, arch 21_661). The
heal's own delta was +63 src / +56 platform / +7 virtio vs the
base (175_763 / 42_794 / 15_433) -- matching the corr doc's
disclosure. Drift merge->tip is +0 on every cell: the wave
touched pin internals only. Live at this fork after this
lane's admits: rows 1_279 (+1 my END row), decls 1_493 (+1 my
END decl), sites 1_682 (+0 -- this pin's needle is assembled),
dir_loc cells unchanged (records-only).

## Findings

None. Every checked surface is sound; no `### rev-corr-platform
findings` section exists and no ledger row assigns work to this
lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_platform` -> see
  `kernel/logs/rev-corr-platform/suite.txt` (this lane's 18
  tests; sibling-filtered reds are ambient).
- `cargo test --lib r_audit_platform` -> 14/14 green at this
  fork, all five defect pins among them
  (`kernel/logs/rev-corr-platform/audit-suite.txt`).
- `bash tools/check-abi-freeze.sh` -> PASS
  (`kernel/logs/rev-corr-platform/abi-freeze.txt`).
- `rustfmt --edition 2021` on this pin only -> clean
  (`kernel/logs/rev-corr-platform/fmt.txt`); lib.rs / TRACK-U /
  .gitignore edits byte-mimic the surrounding style.
- Marker scan + US-ASCII: clean
  (`kernel/logs/rev-corr-platform/markers.txt`,
  `us-ascii.txt`).

Sidecar: `kernel/logs/solo-integration/rev-corr-platform.cmd.txt`.
