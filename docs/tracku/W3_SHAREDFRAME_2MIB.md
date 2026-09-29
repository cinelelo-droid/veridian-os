# W3 lane: SharedFrame 2 MiB-backed window installs (A-D1-2)

Lane `feat/w3-sharedframe-2mib`, base `wave1/integration` @ `759ecd37`.

## Problem

A-D1-1 landed the SharedFrame delegated window with **2 MiB-backed
windows** as its first named out-of-scope item. The map door required
the resolved HPA to be the `phys_base` of a live **4 KiB**
`FrameObject`, so a caller mapping a 2 MiB-backed guest-RAM extent
would need 512 door calls and 512 record pairs — and the VMM's huge
leaf (`map_huge_page`, same PD-PS install the G8 grant-provisioning
granularity uses) went unused by this surface.

## Design choice

A new `SYS_SHAREDFRAME_MAP2` row was the fallback, but the map door's
R10 `map_flags` arg keeps the wire shape honest: the caller names the
leaf granularity explicitly. **`SHAREDFRAME_MAP_HUGE` (bit 3)** is
defined **door-scoped** — deliberately *not* folded into
`FRAME_MAP_KNOWN_BITS`, so `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_ANON`/DMA
doors keep refusing bit 3 as unknown. Registers and the
`RAX = 0 / RDX = hpa` contract are unchanged; flag absent ⇒
4 KiB semantics byte-identical — an §8 field-value amendment (a
previously-refused value gaining defined semantics), not a new row.

## What landed

- `sharedframe_map` gains a huge leg behind the flag: the window
  position (`gpa_base + page_index·4 KiB`) and `user_vaddr` must be
  2 MiB-aligned, `page_index + 512 ≤ len_pages`, and the whole
  512-page extent must re-resolve contiguously through the bound
  gmem's **current non-UC** interval table — UC/IoMem granules refuse
  like holes, and a mid-extent hit on either granularity refuses.
  The extent base must be a live 2 MiB `FrameObject` — the same
  live-object backing discipline as the 4 KiB leg.
- One `map_huge_page` PD-PS leaf commits (same shootdown/rollback
  contract as `map_page`; a present PDE — interior 4 KiB page or a
  prior huge leaf — refuses inside the VMM), plus the paired
  `FrameMapping`/`SharedInstall` records keyed at the leaf base,
  inside the same `CAP_SPACE` hold — capacities checked pre-leaf, a
  record failure unwinds the leaf.
- `SYS_SHAREDFRAME_UNMAP` needs no change: the sweep's
  `translate(leaf base) == phys_base` consult is
  granularity-agnostic and `unmap_page` on the leaf base clears the
  whole PDE. Batch semantics count leaves; an interior address of a
  huge leaf resolves to base+offset and lands on the same PDE, so a
  4 KiB install can never be silently carved inside a committed huge
  leaf.

## Before/after pins

| shape | before | after |
|---|---|---|
| `map_flags = bit3` | `InvalidArgument("unknown map flags")` | huge-leg gate set |
| extent > window / unaligned gpa·vaddr | refused (implied) | typed refusals before resolution |
| gmem UC or gap inside extent | n/a | refuse, no leaf |
| backing object | must be live 4 KiB frame | must be live 2 MiB frame (huge leg) |
| install | 1 PTE + 2 records | 1 PD-PS leaf + 2 records, leaf-base keys |
| unmap batch | n/a | 1 leaf removed, records cleared, idempotent |

Pins: `kernel/tests/r01a-host/src/r_w3_sharedframe_2mib.rs` (10 tests —
TRACK-U census 460, install/dual-record/interior-translation, refusal
shapes, contiguity/UC, leaf collisions, mixed-granularity unmap,
capacity-before-leaf, source/amendment/manifest, bookkeeping).

## Evidence class

**host-model** — the r01a model vmm mirrors `map_huge_page`
(`HUGE_TRANSLATIONS`, interior resolves, leaf-collision refusal,
whole-leaf unmap/destroy). No TCG/KVM leg — same class as
w2-sharedframe-d1.

## Out of scope (named in A-D1-2)

UC/IoMem-backed extents; nested/shadow sharing; a protect door;
1 GiB PDPTE-PS installs; DMA-domain binding of installs.
