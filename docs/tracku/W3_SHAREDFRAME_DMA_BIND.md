# W3 lane: SharedFrame DMA-domain binding (A-D1-3)

Lane `feat/w3-sharedframe-dma-bind`, base `wave1/integration` @ `759ecd37`.

## What landed

The A-D1-1 amendment's verbatim deferred item — *"DMA-domain binding of
installed pages (installs are not DMA pins; `reclaim_pins` stays
untouched)"* — is now a real door. `SYS_SHAREDFRAME_DMA_BIND` on ABI row
**79** (armed off the kept `SYS_DEVICE_RESERVED_79` alias, dual-name
convention) binds a derived SharedFrame window into a `DmaDomain`:

- `SYS_SHAREDFRAME_DMA_BIND = 79` — RDI = SharedFrame CPtr, RSI =
  DmaDomain CPtr → bind. Authority: the SharedFrame cap with **WRITE**
  AND the domain cap with **WRITE** (A16-D-5 verbatim — GRANT alone is
  never sufficient to mutate a domain); both caps resolve
  generation-exact and CDT-valid. RAX = 0, RDX = 0.
- **Sticky binding on the object** — `SharedFrameObject.dma_binding`
  records a generation-exact `ObjectHandle`. Same-domain re-bind is
  idempotent; a different LIVE domain refuses; a dead/recycled domain
  leaves a stale binding a later bind replaces.
- **Bind precedes install** — a window carrying live installs refuses;
  the per-page capacity/overlap checks live at map time.
- **Bound installs are DMA-visible** — on a bound window,
  `SYS_SHAREDFRAME_MAP` consults the domain: live (generation-exact),
  lifecycle `Created|Active`, and not IOMMU-stamped (F-IOMMU-1-3 — a
  DID-stamped domain diverges claim ledger from hardware context). The
  commit plants `DmaMapping{iova = installed page's GPA, frame_ref =
  backing frame id, len = 4096, perms = R|W}` onto the domain ledger
  plus the frame's `dma_ref_count` inside the same `CAP_SPACE` hold,
  recorded on the install as `SharedDmaInstall{domain, mapping}`.
  Refusals precede the PTE; a record failure unwinds it — no install
  without its records, no domain row without its install.
- **Cascades release the rows** — `SYS_SHAREDFRAME_UNMAP` and
  `free_sharedframe` run `drop_shared_dma_record` per install:
  exact-tuple + generation-exact position match on the recorded
  `(iova, frame_ref, len, perms)` and domain handle; removal decrements
  `dma_ref_count`. An independent domain-side `SYS_DMA_UNMAP` that
  pulled the row first makes the release a no-op — no double-release.

ABI surface: +1 row (79) on both twin ABI files, 1 dispatch arm, the
reserved alternation re-aimed `SYS_DEVICE_RESERVED_78|79` →
`SYS_DEVICE_RESERVED_78` alone. Census cells: `SYS_*` names 89→90 over
83 rows, arms 81→82, members stays 84 (the alternation loses one
member, the new arm gains one), reserved 5→4 — `[67, 68, 69, 78]`.
The §8 amendment records every drifted surface row; the manifest was
rebaked through the gated `--amend` regen.

## Out of scope (named honestly in the amendment)

- Hardware IOMMU programming of bound pages — the `iommu_domain` DID
  stamp is *consulted* (refused at bind/map), never programmed here.
- `reclaim_pins` — installs are still not DMA pins for reclaim; the
  domain row is a claim-ledger record, not a pin.
- Per-install perms — bound installs always plant R|W over 4 KiB.
- Binding an IOMMU-bound domain or during Quiescing/Faulted — refused.

## Pins

`kernel/tests/r01a-host/src/r_w3_sharedframe_dma_bind.rs` — TRACK-U
census (460 `| ` rows), bind refusal shapes (rights, types, cptrs,
stale/different-live domains), binding lifecycle (record, idempotent,
stale re-bind), bind-while-installs-live refusal, bound-install domain
record, unbound install's absence, unmap + destroy cascades, bound-map
refusals (full ledger, iova overlap, Quiescing, IOMMU-stamped, dead
domain), domain-side unmap no-double-release, source shapes, census
cells + bookkeeping; 11 tests.
