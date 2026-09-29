# A-D1-7: `SYS_SHAREDFRAME_MAP` — UC/IoMem-backed window pages (row 82, unchanged wire shape)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. The A-D1-1
  out-of-scope residual "2 MiB-backed windows and UC/IoMem-backed
  pages (map refuses today)" splits: the 2 MiB half landed at A-D1-2,
  the 1 GiB half at A-D1-5; this amendment lands the **UC/IoMem-backed
  pages** half at lane `feat/w5-sharedframe-uc-iomem`. No syscall row,
  register discipline, `map_flags` bit, or cap type is created or
  altered — the change is semantic: the family's coverage/resolution
  consults go class-blind, and UC installs carry the device-memory
  cache attribute onto the leaf.

## Context

A-D1-1 (`A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md`) minted `SharedFrame`
windows over a `GuestMemory`'s committed coverage and explicitly
refused UC-backed pages — its `sharedframe_derive` sweep demanded
non-UC intervals and `sharedframe_map`'s resolver skipped them, so a
window over claim-minted MMIO was unreachable. That refusal was
honest at the time: the family had no cache-attribute story, and a
UC-backed leaf installed as write-back would have been wrong-by-default
for device memory. The pieces needed to land it correctly already
exist on the tree: `SYS_GMEM_MAP_IOMEM` (A-32-1) commits claim-minted
IoMem backing as `uc=true` tracker intervals; `SYS_VSPACE_MAP_FRAME`
(row 30) established the MMIO attribute convention —
PWT|PCD (`NO_CACHE|WRITE_THROUGH`) by default, the PAT select under
`FRAME_MAP_WC`; and IoMem objects share `self.frames` with Frame
objects (`TableId::Frame` covers both), so the map door's
phys_base+size_bits liveness identity is class-blind already.

## Semantics — what changes

- **`sharedframe_derive` is class-blind.** Its coverage sweep still
  demands per-page committed coverage of the whole window — the
  refusal is unchanged — but a committed `uc=true` interval now
  satisfies it exactly like guest RAM. The window's authority set is
  still a gpa range; nothing about the cap mint changes.
- **`sharedframe_map` resolves the class, not just the hpa.** The
  map-time resolver returns `(hpa, uc)` — first the interval covering
  the gpa wins whatever its type (UC intervals are no longer skipped),
  so the hpa a UC interval names is the leaf base. The same
  phys_base+size_bits frame-registry consult then applies: UC coverage
  without a live backing object at the leaf base refuses identically
  to an unbacked RAM page. The install granule stays the backing
  object's own `size_bits` — a 4 KiB install inside a coarser
  (2 MiB) IoMem chunk refuses, and a `SHAREDFRAME_MAP_HUGE` install
  onto a 4 KiB object refuses, exactly as before. The A-D1-5
  `SHAREDFRAME_MAP_1G` leg composes the same consults class-blindly:
  a UC interval covering a contiguous 262144-page run over a live
  1 GiB backing object installs ONE PDPT-PS leaf, and `FRAME_MAP_WC`
  arms `PAT_LARGE` there exactly as on a 2 MiB leaf (bit 12 is the
  PAT index select on every PS leaf).
- **The committed PTE carries the memory type.** UC-backed installs
  land with `NO_CACHE|WRITE_THROUGH` (strong UC, the MMIO-safe
  default); under `FRAME_MAP_WC` they take the PAT select — bit 7 on
  a 4 KiB leaf, `PageFlags::PAT_LARGE` (bit 12) on a PS leaf at either
  level (PD or PDPT), since bit 7 is the PS bit there. RAM-backed
  installs are byte-identical to
  A-D1-1..5 — `FRAME_MAP_WC` on a WB window page remains
  accepted-but-unattributed, the pre-amendment surface kept verbatim.
- **Huge extents demand ONE memory type.** The A-D1-2 contiguity scan
  gained a second conjunct: all 512 pages must resolve with the same
  `uc` — one PDE carries one cache attribute, so a RAM/UC seam
  mid-extent refuses with the same `InvalidMapping` shape as a gap.
  The A-D1-5 merge generalizes the scan to `leaf_pages`, so a
  262144-page gigantic extent obeys the identical conjunct.
- **UC installs on a DMA-bound window refuse.** A-D1-3's bound-window
  consult plants a domain-side `DmaMapping` + `dma_ref_count` for
  every install — an interaction designed for guest-RAM rows only.
  A UC install would plant a claim-ledger row against device memory
  with no designed semantics, so `sharedframe_map` refuses it
  (`"uc install on a dma-bound window"`) before any record commits;
  designing that ledger interaction is a future amendment.
- **`sharedframe_protect` preserves the memory type.** The A-D1-4
  rights rewrite rebuilt leaf flags from the demoted rights word
  alone, which would have silently re-armed a UC leaf write-back; it
  now re-derives per install from `SharedInstall.uc` + the demoted
  `map_flags` — UC installs keep UC (or WC, when `FRAME_MAP_WC`
  survives the subset gate; a demote that drops WC degrades the leaf
  to strong-UC — dropping an attribute is a demotion, adding it is
  refused widening). The same arm re-flags PS-leaf installs
  (`PAT_LARGE` when WC survives) — the model's `reprotect_page_expect`
  huge-leaf arm matches production's PDE/PDPT PS-leaf legs. The
  leaf-size select keys on the backing object's `size_bits`, not the
  stored `map_flags`: `update_install_flags` rewrites the stored word
  through the `FRAME_MAP_KNOWN_BITS` mask, which the door-scoped
  leaf-size flags (`SHAREDFRAME_MAP_HUGE`, `SHAREDFRAME_MAP_1G`) sit
  outside — a second protect would otherwise misread every PS install
  as a 4 KiB leaf and arm the bit-7 PAT, silently restoring
  write-back.
- **Paired records carry the mark.** `SharedInstall` gained a `uc`
  bool set at map time; the `FrameMapping` side is unchanged (the
  frame object it keys is the IoMem object — same registry, same
  consults, same teardown discipline).

## What does NOT change

No row's wire shape, register map, return contract, or error classes;
`FRAME_MAP_KNOWN_BITS` is untouched (`FRAME_MAP_WC` was already in the
alphabet — it gains an effect only on UC-backed installs);
`SHAREDFRAME_MAP_HUGE` gates only granularity; dispatch table,
reserved rows, and the twin const surfaces are byte-identical; no new
cap type (the IoMem object itself is the backing).

## Evidence (lane `w5-sharedframe-uc-iomem`)

Software-model evidence only — no hardware claim. Pins at
`kernel/tests/r01a-host/src/r_w5_sharedframe_uc_iomem.rs`: the
acceptance leg runs the real mint path (`SYS_DEVICE_CLAIM` → IoMem
cap → `gmem_map_iomem` UC interval → derive + map), asserting the UC
leaf flags and the paired records' `uc` mark + frame identity;
hand-built UC intervals cover the flag matrix (strong-UC default,
WC→PAT, WC→`PAT_LARGE` on the PDE), the granularity discipline
(interior-of-chunk refusal), the uniform-type seam refusal, protect's
memory-type preservation (4 KiB + huge), and unmap's unchanged sweep.
Sibling pins re-aimed in place: `r_rev_w2_sharedframe_d1` (the derive
sweep's non-UC predicate is gone — message re-aimed), `r_w3`/`r_rev_w3`
sharedframe-2mib (contiguity needle re-aimed to the uniform-type
conjunct; the pre-leaf UC refusal re-pointed at unbacked coverage;
the refusal-message strings now say "committed coverage"; kernel/src
LoC census). Doc: `docs/tracku/W5_SHAREDFRAME_UC_IOMEM.md`.

## Surface touched

`shared/src/syscall_abi.rs` — `[consts shared/src/syscall_abi.rs]`:
doc rows only — the `SYS_SHAREDFRAME_DERIVE`/`_MAP` rows' prose names
class-blind coverage + the UC leaf attribute; the `//!` amendment
note adjoins A-D1-7. No const changed.

`kernel/src/syscall/abi.rs` — `[consts kernel/src/syscall/abi.rs]`:
the identical twin doc rows (twin parity is `abi_gates`-asserted).

`kernel/src/cap/space.rs` (non-watched impl): `SharedInstall.uc`, the
class-blind derive sweep, the `(hpa, uc)` resolver + uniform-type huge
conjunct, the UC/WC PTE attribute leg, protect's per-install
re-derivation.

`kernel/src/mm/vmm.rs` (non-watched impl): `PageFlags::PAT_LARGE`.

`kernel/tests/r01a-host/src/lib.rs` (model): `map_huge_page` records
the leaf's flag word into `TRANSLATION_FLAGS` (the w3 lanes' gap —
huge installs had no flag record); `reprotect_page_expect` gained the
huge-leaf arm matching production's PS-leaf legs;
`unmap_page_locked`'s huge arm drops the flags record too.

`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — cap-type row 12 and the
**Deferred** cell re-scoped (UC/IoMem-backed pages no longer deferred;
the D-1 residual narrows to nested/shadow sharing + rights widening).

The freeze doc `ABI-FREEZE-1.0.md` — §13 record row for this
amendment; the regenerated manifest carries the doc-hash deltas.

`docs/ring0/decisions/` — this file adjoined.

## Referenced rows

Row 82 (`SYS_SHAREDFRAME_MAP` — amended in place, wire shape
unchanged); row 81 (`SYS_SHAREDFRAME_DERIVE` — doc row only); row 78
(`SYS_SHAREDFRAME_PROTECT`, A-D1-4 — per-install re-derivation); row
74 (`SYS_GMEM_MAP_IOMEM`, A-32-1 — the UC-interval commit door); row
30 (`SYS_VSPACE_MAP_FRAME` — the MMIO cache-attribute precedent);
row 70 (`SYS_DEVICE_CLAIM` — the IoMem mint door).

## Out of scope

- **UC installs on DMA-bound windows** — refused (`"uc install on a
  dma-bound window"`); designing the claim-ledger interaction for
  device-memory rows is a future amendment, not folded into this one.
- **Nested/shadow sharing** — unchanged A-D1-1 residual.
- **Rights widening** — unchanged A-D1-4 residual.
- **`FRAME_MAP_WC` on RAM-backed installs** — deliberately
  un-attributed, matching the pre-amendment surface (row 30's
  "WC only affects non-RAM" precedent carries the same shape).
- **Write-back IoMem / WP / WT attribute variants** — the leaf
  attribute space beyond {UC, WC} is not surfaced; the PAT-2..7 slots
  stay kernel-internal.

## Consequences

- A `SharedFrame` window over claim-minted MMIO pages is the first
  in-tree path that installs device memory through the delegated
  window — guest drivers programming an assigned device BAR through
  a window page get a real UC (or WC) leaf.
- Every prior lane's refusal shapes still hold; the six re-aimed pins
  name each cell whose semantics this amendment moved.
- §13 carries this record; the manifest is rebaked.
