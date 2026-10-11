# w25-audit-platform -- hostile deep audit of kernel/src/platform/

Lane `w25-audit-platform`, branch `audit/w25-platform`, forked at
wave1-integration tip `b459db3e6` (`b459db3e6f099d5ac88fd34e124af0ee7e73dd57`,
the integrator re-aim commit; recounted live at fork).

Scope: `kernel/src/platform/` -- 42_794 loc across 55 `.rs` files -- the
host/device integration boundary: `adapters/` (firmware/discovery
fragments, PCI enumeration, ACPI/DTB semantic decoders), `broker/`
(capability/service brokering: lifecycle, sessions, resource grants,
DMA-domain authority, claim bridge), and the top-level platform wiring
(`device_tree.rs` manifest inventory, `ownership.rs` claim/binding
tables, `wiring.rs` boot freeze/install, `iommu_wiring.rs` DMAR->inventory
join, plus the graph/model spine `mod.rs`/`id.rs`/`node.rs`/`graph.rs`/
`canonical.rs`/`builder.rs`/`relation.rs`/`query.rs`/`validation.rs`/
`attributes.rs`/`topology.rs`/`memory.rs`/`interrupt.rs`/`provenance.rs`/
`error.rs`). This is the code that translates kernel objects to
host/platform-facing calls -- audited for stale handles, ungated
transitions, missing revoke/teardown, order-of-commit bugs, and
unchecked input from the platform side.

Method: the whole subtree was read with judgment (not mechanical grep):
lifecycle state machines (`broker/lifecycle.rs`), lock domains
(`ownership.rs` CLAIM_TABLES leaf `CAP_SPACE -> PHASE2_BROKER ->
CLAIM_TABLES`, `wiring.rs` PHASE2_BROKER + verdict journals,
`device_tree.rs` REPUBLISHED_UNIT_IR overlay), capability handoffs
(`DriverSession` typestate, `MMIOGrant`/`IRQGrant` issue/match,
`DmaDomainAuthority`, `DeviceAttachmentToken`), door/endpoint arms
(`provision_device`, `deliver_dma_domain`, `issue_dma_attachment`,
`clear_dma_attachment`, `deliver_mmio`, `deliver_irq`, `bind_driver`,
`activate_device`, `revoke_device`, `release_provisioned`,
`bootstrap_devices`), teardown paths, error propagation, check-then-set
atomicity, and dead machinery. The adapters' parse surfaces were checked
for the same classes (bounded capability walks, cycle detection,
checked offsets in `pci_enumeration.rs`; transactional
`merge_fragment`/`compose_fragments`).

## Verdict

**0c / 1M / 3m / 1n** -- 5 findings minted (F-PLT-1..F-PLT-5), each
written into `docs/tracku/AUDIT_FINDINGS.md` under
`### w25-audit-platform findings` with `| fix lane pending | OPEN |`
tails, and each pinned by an armed-RED `defect_pltN_*` test in
`kernel/tests/r01a-host/src/r_audit_platform.rs` asserting the HEALED
shape (red at mint, flippable by a fix lane).

The architecture is sound in the large: compute-then-commit door
discipline is the stated convention, sessions are generation-checked,
the claim bridge is owner-scoped, adapter surfaces are fail-closed and
bounded. The findings are boundary inconsistencies where one door
diverges from its siblings' declared contract.

## Findings

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PLT-1 | M | `deliver_mmio` grants any page-aligned non-overlapping physical range -- the device's declared `mmio_windows()` and the join's `phys_deny` list are never consulted (broker.rs never mentions `mmio_windows`/`resources()`); sibling `deliver_irq` enforces `IrqNotDeclared`. Any Provisioned/Bound/Active device can be issued an MMIOGrant over kernel RAM, firmware regions, or another device's declared-but-ungranted BAR -- broker-validated authority over undeclared phys. | `kernel/src/platform/broker/broker.rs:365` | fix lane pending | OPEN |
| F-PLT-2 | m | `deliver_irq`'s declared-source gate consults only the record's primary `interrupt_source()` -- sources declared in `resources().irq_sources()` (the `LegacyIsaLine{gsi}` the DMAR join authors onto endpoints) are declared-but-undeliverable; MSI-graduated endpoints keep primary `PciMsi`, so an authored ISA line can never satisfy `device.interrupt_source() == source`. | `kernel/src/platform/broker/broker.rs:447` <!-- Re-aim (merge-rev-audit-platform integrator): re-point :440 -> :447 (F-AP-REV-1) --> | fix lane pending | OPEN |
| F-PLT-3 | m | `revoke_device` commits `states[index] = Revoked` and clears `issued_dma/issued_irq/attachment_issued/attachment_domain` BEFORE the fallible `attachment_epoch.checked_add(1)` -- on `u64::MAX` it returns `Err(DeviceCapacityExceeded)` with the revocation already committed and the `issued_mmio` scrub loop never reached (revoked device's rows stay attributed, still blocking the 64-slot table). Sibling `clear_dma_attachment` computes the bump first ("Fallible first: the epoch bump must succeed before any clear commits"). | `kernel/src/platform/broker/broker.rs:588` | fix lane pending | OPEN |
| F-PLT-4 | m | `DeviceBindingTable::rebind`'s defensive unwind calls `unbind(child_node, child_gen)` which drops EVERY binding on the child edge -- the "child edge is fresh" precondition is a comment, not a gate; on a non-fresh child a mid-loop `bind` failure (exact-duplicate) destroys bindings the operation never touched. | `kernel/src/platform/ownership.rs:559` | fix lane pending | OPEN |
| F-PLT-5 | n | `release_provisioned`'s F-9 epoch bump is `let _ = self.attachment_epoch[index].checked_add(1).map(...)` -- silently discards exhaustion where every sibling door reports `DeviceCapacityExceeded` typed; "every clearing door advances it" is silently violable on this door. | `kernel/src/platform/broker/broker.rs:648` | fix lane pending | OPEN |

### F-PLT-1 (M) -- `deliver_mmio` is an ungated phys-range grant

`kernel/src/platform/broker/broker.rs:365` -- the door's own doc names it
"The only path by which a device-facing MMIO region reaches a provider
(native or driver-domain)", validating only "the device lifecycle, the
range shape (page-aligned base, non-zero page-multiple length, no
overflow, within the physical address space), and enforces broker-wide
non-overlap". The manifest's declared `DeviceResources::mmio_windows()`
-- authored at the DMAR join (`author_mmio_window`) with phys-deny
consulted -- is never read, and `phys_deny` itself is never consulted at
grant time. `grep mmio_windows kernel/src/platform/broker/broker.rs` is
empty. The sibling IRQ door's declared-evidence check
(`device.interrupt_source_synthetic() || device.interrupt_source() != source
-> IrqNotDeclared`, broker.rs:447-449 <!-- Re-aim (merge-rev-audit-platform integrator): re-point gate cite :439-441 -> :447-449 (F-AP-REV-1) -->) has no MMIO counterpart: a
Provisioned/Bound/Active device asking for `[0x1000, 0x2000)` --
kernel-owned RAM -- receives a broker-validated `MMIOGrant` naming it
the device's region. Healed shape: `deliver_mmio` binds the granted
range to a declared `mmio_windows()` entry of that device (and/or a
phys-deny refusal) before recording -- e.g. an `MmioNotDeclared`-class
error like `IrqNotDeclared`.

### F-PLT-2 (m) -- `deliver_irq` consults only the primary source

`kernel/src/platform/broker/broker.rs:447` <!-- Re-aim (merge-rev-audit-platform integrator): re-point :440 -> :447 (F-AP-REV-1) --> -- the gate reads
`device.interrupt_source_synthetic() || device.interrupt_source() != source`.
`author_irq_source` appends declared evidence to
`resources().irq_sources()` (device_tree.rs:396), not the primary -- the
join's authored `LegacyIsaLine{gsi}` lives in the declared list while
the primary stays the synthetic `PciMsi{bdf,0}` placeholder (or the
graduated `PciMsi`). Either way `deliver_irq(id, LegacyIsaLine{gsi}, -)`
returns `IrqNotDeclared` on a source the manifest declares. Healed
shape: the gate accepts a `source` found among the record's
non-synthetic `irq_sources()` entries, not only the primary.

### F-PLT-3 (m) -- `revoke_device` commits before the fallible epoch bump

`kernel/src/platform/broker/broker.rs:588-616` -- `states[index] =
DeviceLifecycle::Revoked;`, `issued_dma/issued_irq/attachment_issued =
false`, `attachment_domain = None` commit at :590-594 <!-- Re-aim (merge-rev-audit-platform integrator): re-point :588-592 -> :590-594 (F-AP-REV-1) -->; the
`attachment_epoch[index].checked_add(1)` at :599-604 is fallible <!-- Re-aim (merge-rev-audit-platform integrator): re-point :588-592/:598-604 -> :590-594/:599-604 (F-AP-REV-1) --> -- on
`None` the door returns `Err(DeviceCapacityExceeded)` (a failed-looking
revoke that already revoked), and the `issued_mmio` scrub at :606-616
is never reached: the revoked device's rows stay attributed to
`session.id` forever, still counting against `MAX_ISSUED_MMIO` and still
shadowing overlap checks. Sibling `clear_dma_attachment` (broker.rs:348)
documents the convention this door violates: "Fallible first: the
epoch bump must succeed before any clear commits". Healed shape:
compute `next_epoch` (and run the mmio scrub) before any field commit --
or commit the bump unconditionally like `release_provisioned`'s
scrub, with the epoch handled consistently (see F-PLT-5).

### F-PLT-4 (m) -- `rebind`'s unwind destroys pre-existing child bindings

`kernel/src/platform/ownership.rs:540-560` -- the doc claims "Atomic:
capacity is preflighted and a mid-loop failure unwinds the child edge's
partial set", but the unwind is `let _ = self.unbind(child_node,
child_gen);` -- `unbind` drops EVERY binding on the child edge. The
comment admits "the child edge is fresh" -- an unenforced precondition:
`bind(child-)` fails on exact-duplicate, which is reachable only when
the child edge already carries one of the parent's bindings -- i.e.
exactly when the edge is NOT fresh -- and then the unwind deletes the
pre-existing bindings too, not just the rows this call added. Healed
shape: `rebind` gates on `bindings_of(child_node, child_gen).is_empty()`
(typed refusal) before copying, or unwinds only the entries it inserted.

### F-PLT-5 (n) -- `release_provisioned` silently swallows epoch overflow

`kernel/src/platform/broker/broker.rs:648` -- `let _ =
self.attachment_epoch[index].checked_add(1).map(|e| {
self.attachment_epoch[index] = e; });` -- the only clearing door that
does not report `DeviceCapacityExceeded` on epoch exhaustion
(`provision_device`/`clear_dma_attachment`/`revoke_device` all type it,
and `release_provisioned` returns `()` so it could not either). The
`let _ =` discard makes F-9's "every clearing door advances it"
silently violable on this door -- a consistency defect, not an
exploitable one (u64 epoch exhaustion is unreachable in practice).
Healed shape: the overflow arm is not a bare `let _ =` -- e.g. a
debug-visible assertion/saturating arm consistent with the declared
invariant.

## Census at pin point (fork literals + this lane's admits)

- TRACK-U `| ` rows: 1_275 at fork -> 1_276 after this lane's END row.
- lib.rs `pub mod ` decls: 1_489 at fork -> 1_490 after this lane's END decl.
- `fn defect_` sites across `kernel/tests/r01a-host/src/*.rs`: 1_676 at
  fork -> 1_681 after this pin's five `defect_plt*` fns (the census
  needle itself is assembled via `concat!` so it adds zero).
- `kernel/src` dir_loc (.rs-only, `lines()` count): 175_763 (record-only
  lane -- zero `kernel/src` bytes in the window).
- `kernel/src/platform` dir_loc: 42_794.
- Deep-walk spine (the 13 boundary files read line-by-line): 7_146 loc --
  `broker/{broker,authority,policy,registry,resource,session,lifecycle,
  error,mod}.rs` (1_977) + `ownership.rs` (924) + `device_tree.rs`
  (2_011) + `wiring.rs` (1_032) + `iommu_wiring.rs` (1_202).

## Evidence

`kernel/logs/w25-audit-platform/` -- `census.txt` (live recounts),
`sites.txt` (the five defective sites verbatim), `suite.log` (suite
receipt: greens green + armed defect reds). Sidecar
`kernel/logs/solo-integration/w25-audit-platform.cmd.txt` carries the
gate receipts verbatim.

## Corrective addendum (corr-w25-platform)

Lane `corr/w25-platform` (PR to `wave1-integration`, open -- do not
merge) heals all five findings. Every armed `defect_pltN_*` assert in
`kernel/tests/r01a-host/src/r_audit_platform.rs` now holds against the
healed tree.

| id | status | closure |
|----|--------|---------|
| F-PLT-1 | CLOSED | `deliver_mmio` resolves the manifest device and requires some declared `mmio_windows()` window to cover `[base, end)` -- `BrokerError::MmioNotDeclared` otherwise (new error variant, the MMIO counterpart of `IrqNotDeclared`). Broker fixtures, the virtio handoff grant and both boot-selftest manifests declare the exercised windows via `try_with_mmio_window`. |
| F-PLT-2 | CLOSED | `deliver_irq` accepts a non-synthetic primary OR any non-synthetic `resources().irq_sources()` entry whose `source() == source` -- the join's authored `LegacyIsaLine{gsi}` is deliverable. |
| F-PLT-3 | CLOSED | `revoke_device` computes `next_epoch` via `checked_add(1)` (defuse + `DeviceCapacityExceeded` on overflow) BEFORE the `Revoked` commit + issued-flag clears -- the `clear_dma_attachment` compute-then-commit convention, so a refused revoke commits nothing and the `issued_mmio` scrub is never skipped on the error arm. |
| F-PLT-4 | CLOSED | `rebind`'s unwind drops only the entries the call itself inserted (tracked in a `heapless::Vec` of `(device, claim_gen)` pushed per `bind`), never the child edge's whole binding set. |
| F-PLT-5 | CLOSED | `release_provisioned`'s overflow arm is `debug_assert!`-visible with a saturating `u64::MAX` store -- the epoch can never rewind; no bare `let _ =` discard remains. |

Defect pins: `defect_plt1_deliver_mmio_undeclared_windows`,
`defect_plt2_deliver_irq_ignores_declared_list`,
`defect_plt3_revoke_commits_before_epoch_bump`,
`defect_plt4_rebind_unwind_over_scopes`,
`defect_plt5_release_swallows_epoch_overflow` -- all GREEN at the lane
head. The verbatim/census record cells were re-aimed to the healed
literals under `// Re-aim (corr-w25-platform)` tags; defect fn bodies
stay byte-verbatim. Ledger rows F-PLT-1..5 flipped
`| fix lane pending | OPEN |` -> `| corr-w25-platform | MERGED |` by
the integrator convention (assignee + status cells only). Evidence:
`kernel/logs/corr-w25-platform/`; sidecar
`kernel/logs/solo-integration/corr-platform.cmd.txt`; host pin
`kernel/tests/r01a-host/src/r_corr_w25_platform.rs`.
