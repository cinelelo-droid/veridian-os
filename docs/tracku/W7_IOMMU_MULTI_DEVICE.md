# W7 lane: SharedFrame DMA program — bound device-set (A-D1-11)

Lane `impl/w7-iommu-multi-device`, base `wave1/integration` @ `82c18000`.

## What landed

The §8 deferred-cell *"multi-device programming"* residual — named
verbatim in A-D1-8's out-of-scope block as *"Programming multiple
devices in one call — the door names one device; multi-device
windows are future ABI headroom"* — is now the door's defined
coverage on row 84. `SYS_SHAREDFRAME_DMA_PROGRAM` keeps its wire
shape byte-identical and widens its program coverage from the named
device to the whole **bound device-set**:

- **The anchor member** — RSI still names one VirtioDevice cap:
  every A-D1-8 gate is verbatim (cap resolution + READ, liveness,
  `assignment_domain(bdf) == bound DID`). The named device is the
  set's anchor member — always a member, its gates are the door's
  proof that the caller means this domain.
- **The bound device-set** — every device carrying the bound DID's
  live assignment, enumerated from `iommu::assigned_devices(did)`
  inside the same `CAP_SPACE` hold. The assignments ledger is the
  set's only provenance (the same table the anchor check consults
  through `assignment_domain`) — a stale handoff stamp can never
  mint a set member, and a detached device falls out of the set on
  the next program call.
- **Per-member programming** — `attach_and_program_device` runs per
  member (the same same-domain re-point the single-device arm
  used). The window stamps the bounded set —
  `SharedFrameObject.dma_programmed_devices`, an
  `[Option<u32>; MAX_DMA_PROGRAMMED_DEVICES]` of packed
  `seg<<16 | bus<<8 | dev<<3 | fn` records — only after every member
  succeeded; `MAX_DMA_PROGRAMMED_DEVICES = 4` bounds the claim
  domain's live membership (every member arrives through a
  VirtioDevice cap, and the VirtIO handoff table is bounded at 4).
  An over-bounded set refuses records-first
  (`InvalidState`, `SYS_ERR_DMA_DENIED` — the records never commit
  half a program).
- **Fail-closed member refusal, not transactional** — a member's
  refusal propagates its typed error and the set is left un-stamped
  (F-IOMMU-1-3 stays armed; later installs still refuse on the
  bound domain). Already-attached members' SLPT state persists —
  the idempotent re-run completes the remaining members.
- **The twins iterate the recorded set** — `SYS_SHAREDFRAME_MAP`'s
  commit-leg SLPT twin plants through the first still-assigned
  recorded member (the SLPT row is domain-shared; the member is the
  manager-side proof the domain is attached anywhere) and
  `narrow_shared_dma_claim`'s re-plant leg does the same;
  `PermissionDenied` on one member falls through to the next (a
  detached member), any other error fails closed — identical
  verdicts to the single-device shape when the set is `{anchor}`.
- **The map consult is set-emptiness** — `has_dma_program`
  (`iter().any(Some)`); `dma_programmed_device()` survives as the
  first-member projection for the w6-era consult surface.

ABI surface: **zero wire-shape change** — same registers, same
RAX/RDX contract, same `SYS_ERR_DMA_*` alphabet, no row consumed,
dispatch census unchanged (arms = 85, members = 85, `SYS_*` names =
94 over 85 rows). The §8 amendment
(`docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md`)
records the coverage widening; the §8 deferred cell keeps its
remaining residuals; the manifest was rebaked through the gated
`--amend` regen (`tools/check-abi-freeze.sh` PASS).

## Out of scope (named honestly in the amendment)

- **The parked arm** — profiles without `iommu-program`/`virtio`
  still report `SYS_ERR_DMA_UNSUPPORTED`; the claim-ledger
  discipline continues there.
- **Transactional member rollback** — planted context slots and
  SLPT rows persist past a mid-set refusal; re-run to completion.
- **Cross-domain sets** — the set is exactly the bound DID's live
  assignments; a device assigned to another domain is never a
  member.
- **Set members' cap-side authority** — non-anchor members carry no
  cap of their own; membership derives from the assignments ledger
  the attach door owns, not from this door's arguments.
- **True L2 nested gmem + EPT/NPT-side shadow sharing and rights
  widening** — still deferred (the §8 cell keeps them named).
- **Hardware legs under `cfg(test)`** — the test arm enumerates the
  handoff table's active DID-stamped entries (the attach stamp's
  host mirror) plus the anchor; the assignments ledger itself has
  no host fixture.

## Pins

`kernel/tests/r01a-host/src/r_w7_iommu_multi_device.rs` — 8 tests:
the TRACK-U census + END-row leg, the A-D1-8 refusal battery
verbatim (anchor-member gates under the widened arm), the
anchor-singleton stamp, the multi-member set with non-member
exclusions (different DID, revoked entry), F-IOMMU-1-3's
unprogrammed refusal + post-program claim-row commit, the
whole-set rebind clear, mechanism source shapes, and the
census/bookkeeping leg (freeze cells unchanged, manifest rebake,
R0_14 recount 155_375, sidecar fields, lane doc, lib.rs wiring).
