# W9 lane: IOMMU nested/shadow programming (A-D1-11 residual)

Lane `impl/w9-iommu-nested-shadow`, base `wave1/integration` @ `96a39d3e`.

## What landed

The A-D1-11 named deferred residual *'nested/shadow programming'* —
a `DmaDomain` programming its SLPT on a **nested** (first-level +
second-level) translation context rather than only second-level —
lands at the record class. Row 84's door family —
`SYS_SHAREDFRAME_DMA_PROGRAM` + the `sharedframe_map` commit leg and
the unbind/unmap/narrow twins — now maintains a
shadowed first-level ledger (`DmaDomain.fl_mappings`) mirroring the
second-level twin machinery, **capability-gated** so coverage
carrying no first-level arm takes the byte-identical
second-level-only path.

- **The record** — `kernel/src/iommu/domain.rs` adjoins `Gva`/`Gpa`/
  `FlMapping` beside the `Iova`/`Hpa`/`DmaMapping` twins plus
  `MAX_DMA_FL_MAPPINGS` (bounded like `mappings`). The record's
  claim tuple is `gva = install.user_vaddr -> gpa` at `len` and the
  install's effective perms — the first-level input keys on the
  install's user virtual address; its output (`gpa`) is the same
  address class the SL twin and the bound authority reason about.
  gpa reuse by a second gva is legal nesting, not a conflict.
- **`map_fl` / `unmap_fl` / `domain_fl_capable`** —
  `kernel/src/iommu/mod.rs`, `map_iova`/`unmap_iova`'s gate ladder
  verbatim: bounds → state (Blocked → `PermissionDenied`,
  ReadOnlyProbe → `UnsupportedMapping`) → **capability** —
  `ECAP.NEST && ECAP.ECS` on the covering unit of *every* live
  assignment's bdf, failing closed (`UnsupportedIommu`) — then
  bound-authority `authorize_mapping` over the translated
  `(gpa, len)` span → gva-overlap `AlreadyMapped` → capacity-first
  `push` (`CapacityFull`). `unmap_fl` drains by record keyed
  `(gpa, len)` — F-IOMMU-1-13 verbatim: neither capability nor
  authority is consulted, a subtractive op is always safe, and a
  record planted on capable coverage still drains if the device-set
  later re-points at a non-capable unit.
- **The door legs** — `sharedframe_dma_program`'s production and
  `cfg(test)` arms consult `domain_fl_capable(did)` and plant one
  `FlMapping` per live install when the bound domain's coverage
  carries the arm (production sweeps `installed()` exactly like its
  SL twin; the model runs the real consults so a fixture-free run
  is byte-identical). `sharedframe_map`'s commit leg plants through
  the recorded device-set with the same member-discriminating guard
  (`PermissionDenied` falls to the next member — a detached device;
  any other error fails closed) and unwinds PTE + frame record +
  claim row on refusal (`bound dma domain fl install refused`).
  `narrow_shared_dma_claim` drains + re-plants at the narrowed
  word. `sharedframe_dma_unbind`, `drop_shared_dma_record`,
  `dma_domain_unmap`, and the map commit-fail path drain by
  `(gpa, len)` in the same holds. `revoke_domain_mappings` drains
  the ledger per snapshot tuple then clears it.
- **Honest parked leg** — this rig's emulated VT-d reports
  `ECAP = 0x0000000000f00f4a`: `NEST(26)=0`, `ECS(24)=0`,
  `PASID(40)=0`, `SMTS(43)=0`. Real nested-program hardware
  semantics are not representable, so the shadow-FLPT leaf write
  and the context-entry nested pointer arm are **parked** — named
  here and in the §13 row, never fabricated. The landed surface is
  the shadow-table record + the door family that maintains it.

ABI surface: **zero wire-shape change** — same registers, same
RAX/RDX contract, same `SYS_ERR_DMA_*` alphabet, no row consumed,
dispatch census unchanged (arms = 85, members = 85, `SYS_*` names =
94 over 85 rows). Record class: the freeze doc carries the §13
record row; no `docs/ring0/decisions/` file is adjoined (pure
kernel-internal coverage widening on a served row).

## Out of scope (named honestly)

- The shadow-FLPT leaf write + context-entry nested pointer arm
  (parked — no hardware on this rig can execute it; the record leg
  is the honest residual a capable unit would drive).
- First-level **wiring of guest page-table walks** by the VMM
  (CR3/EPT-side nested gmem, per the A-D1-6 residual) — this lane's
  `gva` axis is the install's user VA, not a guest CR3 walk.
- AMD/other backends — `domain_fl_capable` consults Intel VT-d
  `ECAP` bits only and fails closed everywhere else.
- Door-family surfaces without a guest-VA axis (the SYS_DMA_MAP/
  UNMAP device-IOVA doors) — no first-level claim tuple exists
  there.

## Pins

`kernel/tests/r01a-host/src/r_w9_iommu_nested_shadow.rs` —
`tracker_census` (517 END rows); `map_fl_gate_battery` (bounds,
state, capability, authority, gva-overlap, capacity-first, drain
semantics on a local `IommuManager`); `program_door_plants_fl_twin`
(program → map commit → `FlMapping{gva,gpa,len,perms}` planted,
re-program idempotent); `noncapable_coverage_second_level_only`
(this rig's ECAP shape — door succeeds, ledger empty, out-of-band
`map_domain_fl` refuses `UnsupportedIommu`);
`unbind_drains_fl_twin`, `unmap_drains_fl_twin`,
`narrow_replants_fl_twin` (drains + re-plant in the same holds);
`fl_refusal_battery` (ledger capacity and authority-gap refusals
through the door, whole-commit unwind);
`mechanism_source_shapes`, `census_cells_and_bookkeeping`.

## Evidence

Sidecar `kernel/logs/solo-integration/w9-iommu-nested-shadow.cmd.txt`
carries the verbatim gate tails: host r01a suite,
`bash tools/check-abi-freeze.sh`,
`cargo check -p veridian-kernel --target x86_64-unknown-none`
(default and `--features iommu-program,virtio,r02b-i1-logical-topology`).
