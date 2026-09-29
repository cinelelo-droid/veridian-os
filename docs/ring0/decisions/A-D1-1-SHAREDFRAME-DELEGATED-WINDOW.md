# A-D1-1: SharedFrame delegated window — derive/map/unmap doors (w2-sharedframe-d1)

- **Date:** 2026-09-28
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment (the D-1
  deferred-1.x item, `docs/ring0/R0_14_DIRECTION_1.X.md`). Additive
  only: three new syscall rows **81–83** in previously
  `_`-arm `u64::MAX` space, activating the frozen-reserved
  `CapType::SharedFrame = 12` discriminant. No existing row's arg,
  out, error, or authority shape changed; every pre-amendment caller
  is byte-compatible (the rows could not be invoked at all).

## Context

D-1 was deferred at freeze: the SharedFrame capability existed as a
`CAP_TYPE_*` discriminant with no legitimate creation path, no door
surface, and an IPC-refusal note (`deposit_ipc_caps_leg` refused the
type outright pending "a separate transaction protocol"). The
deferred spec (`docs/ring0/RING0_ROADMAP.md` SharedFrame work item,
R0.8 §7.3, `docs/ring0/decisions/ADR-0002-SHAREDFRAME-LIFECYCLE.md`)
requires: legitimate public creation, authority, mapping and unmap
lifecycle, ownership, VMM-side rollback, and the relationship between
capability revocation and already-installed mappings.

This amendment lands the first self-contained slice, honoring
ADR-0002's provisional transfer rule verbatim: **IPC transfers the
capability only** — `SYS_SEND` never creates a mapping, selects a VA,
or touches an address space — and **revocation blocks future
operations but does not auto-remove installed mappings**.

## Semantics

- `SYS_SHAREDFRAME_DERIVE` (81) — RDI = GuestMemory CPtr (GRANT +
  valid CDT), RSI = dest CNode CPtr, RDX = dest slot, R10 = gpa_base
  (4 KiB-aligned), R9 = len_pages (1..=1024). Mints a `SharedFrame`
  cap — a GPA-scoped delegated *window* — as a CDT child of the gmem
  cap, into an empty destination slot (A-19-4 shape). The window must
  lie inside the bound gmem's *current committed guest-RAM coverage*
  (every page backed by a non-UC interval); no HPA is pinned at mint
  time. Derived rights follow `created_cap_rights(SharedFrame,
  gmem_cap.rights)` over the `R|W|G|V` family mask — EXECUTE is absent
  from the family and refused at the insert funnel.
- `SYS_SHAREDFRAME_MAP` (82) — RDI = SharedFrame CPtr (READ; +WRITE
  when `FRAME_MAP_WRITE`), RSI = target VSpace PML4 phys (0 = own),
  RDX = user vaddr, R10 = map flags (`FRAME_MAP_EXEC` refuses — a
  SharedFrame never installs executable translations), R9 = page
  index inside the window. Resolves the page's HPA through the bound
  gmem's *current* interval table — the backing must be the
  `phys_base` of a live 4 KiB `FrameObject` (2 MiB-backed and
  UC/IoMem-backed windows are out of this slice). The commit writes
  the PTE plus BOTH bookkeeping records inside one `CAP_SPACE` hold:
  a `FrameMapping` on the backing frame (so `free_frame_object`'s
  `unmap_frame_translations` tears the translation down if the frame
  dies) and a `SharedInstall` on the window (so `free_sharedframe`
  sweeps it when the window or its cap lineage dies). RAX = 0,
  RDX = installed HPA / MAX.
- `SYS_SHAREDFRAME_UNMAP` (83) — RDI = SharedFrame CPtr. The
  `owner_cspace_root` caller with WRITE sweeps every install of the
  window; a non-owner with REVOKE sweeps only the installs its own
  CSpace root recorded as `mapper_cspace_root`. Each removal runs the
  frame-teardown consult discipline (`unmap_frame_translations`
  verbatim): vspace-generation-exact owner consult, Destroyed ⇒ drop
  stale records, NeverRegistered ⇒ fail closed, live ⇒ translate →
  phys-match → unmap; shootdown failure marks the frame record
  pending and refuses. Idempotent; committed removals persist.
  RAX = 0, RDX = installs removed / MAX.
- **Ownership:** the object records the minting root generation-exact
  (`owner_cspace_root`, F-20-2 discipline). IPC deposit delivers a
  foreign-owner window only on a REVOKE-bearing cap — the Frame
  family's cross-root rule verbatim — ending the pre-amendment
  refuse-all.
- **Revocation vs installed mappings:** CDT revoke of the window cap
  (or gmem-cap revoke cascading to the child) frees the object
  through `free_sharedframe`, which sweeps every install under the
  same consult before the slot clears — `false` retains the object
  for the next reclaim pass. Source-gmem death ends the window's
  authority (map consults the live handle) but — per ADR-0002 — does
  not silently tear down an already-installed translation; the
  recorded sweep is the only removal path.
- **Rollback:** the VMM-side rollback is the same refuse-before-
  partial-commit shape the map doors carry: both record capacities
  are checked before the PTE commits, and a post-commit record
  failure unwinds the PTE inside the hold — a PTE without its
  bookkeeping records is never left standing.

## Surface touched

- `shared/src/syscall_abi.rs` — `SYS_SHAREDFRAME_DERIVE` 81,
  `SYS_SHAREDFRAME_MAP` 82, `SYS_SHAREDFRAME_UNMAP` 83 const rows
  adjoined past `SYS_TCB_EXIT_STATUS` 80; `//!` register-map rows +
  the A-D1-1 note. (`shared/src/syscall_abi.rs` const + doc drift.)
- `kernel/src/syscall/abi.rs` — the same three `pub const
  SYS_SHAREDFRAME_*` rows adjoined (twin parity).
- `kernel/src/syscall/mod.rs` — three new dispatch `match` arm +
  `body` rows (`SYS_SHAREDFRAME_DERIVE`, `SYS_SHAREDFRAME_MAP`,
  `SYS_SHAREDFRAME_UNMAP`) in previously `_`-arm space;
  `match-sites` unchanged.
- `docs/ring0/ABI-FREEZE-1.0.md` — §2 census cells (implemented-row
  enumeration, `SYS_*` names/rows, arm-pattern members, `_`-arm
  bound), §7 `syscall_abi.rs` verdict cell, §10 F-40-1-2 `_`-arm
  bound note, §13 amendment row for this record —
  `ABI-FREEZE-1.0.md` §2/§7/§10/§13 drift.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — cap-type row 12
  re-classified (registry-backed, `R|W|G|V` mask, minted by
  `SYS_SHAREDFRAME_DERIVE`), the non-registry paragraph's
  `SharedFrame` entry removed, the §Deferred ledger row re-scoped to
  the landed slice.
- `docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md` —
  this file.
- Kernel-internal (non-watched): `kernel/src/cap/capability.rs`
  (`TableId::SharedFrame`, `SHARED_FRAME_FAMILY` mask, predicate,
  registry routing), `kernel/src/cap/space.rs` (`shared_frames`
  registry table, `SharedFrameObject`/`SharedInstall` records, the
  three door bodies, `free_sharedframe`, IPC deposit rule lift,
  reclaim/`occupied_slot_at`/CDT dispatch arms).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 81 `SYS_SHAREDFRAME_DERIVE` | every field | **new** — additive allocation |
| 82 `SYS_SHAREDFRAME_MAP` | every field | **new** — additive allocation |
| 83 `SYS_SHAREDFRAME_UNMAP` | every field | **new** — additive allocation |
| `CapType::SharedFrame = 12` | discriminant binding | frozen-reserved, now activated (was: no doors, IPC-refused) |
| `_` arm | served range | narrows: ≥84 and undeclared numbers (was: ≥80-class tail) |
| every row 0–80 | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- 2 MiB-backed windows and UC/IoMem-backed pages (map refuses today).
- Nested/host-driven window over nested guest memory; EPT/NPT-side
  shadow sharing (the window delegates the *host-side* user mapping
  of guest-RAM contents — the R0.8 §7.3 backing mechanism).
- A SYS_SHAREDFRAME-protect/reprotect door (write→read downgrade of
  an installed page) — unmap + remap covers the first slice.
- DMA-domain binding of installed pages (installs are not DMA pins;
  `reclaim_pins` stays untouched).

## Disposition

§8 additive amendment: three new served rows in previously
`_`-arm `u64::MAX` space plus activation of the frozen-reserved
cap-type discriminant — the smallest self-contained real slice of
D-1 that mints, arms, and sweeps the object (no stubs). Every
pre-amendment wire shape is unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
