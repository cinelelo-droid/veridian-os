# W4 lane: SharedFrame 1 GiB-backed window installs (A-D1-5)

Lane `feat/w4-sharedframe-1gib`, base `wave1/integration` @ `255f702b`.
REVISE `0c/0M/0m/5n` (`rev/w4-sharedframe-1gib`) — all five findings
closed at `corr/w4-sharedframe-1gib`.

## Problem

A-D1-2 landed the 2 MiB huge-leaf leg and named **1 GiB PDPTE-PS
installs** as an out-of-scope item. The map door's flag alphabet
refused bit 4 as unknown; the Frame retype gate admitted
`size_bits` 12/21 only; `SHAREDFRAME_MAX_PAGES = 1024` (4 MiB) could
not express a window large enough to delegate a whole 1 GiB extent;
and the VMM had no PDPT-PS install path — a caller mapping a
1 GiB-backed guest-RAM region would need 262144 door calls and
262144 record pairs.

## Design choice

Same amendment shape as A-D1-2: **`SHAREDFRAME_MAP_1G` (bit 4)** is
defined **door-scoped** — deliberately *not* folded into
`FRAME_MAP_KNOWN_BITS`, so `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_ANON`/DMA
doors keep refusing bit 4 as unknown. Bits 3 and 4 are mutually
exclusive (a caller naming both asked for two different leaves over
one extent). Registers and the `RAX = 0 / RDX = hpa` contract are
unchanged; flags absent ⇒ 4 KiB semantics byte-identical — an §8
field-value amendment, not a new row. Reserved row 67 stays
reserved.

## What landed

- `sharedframe_map` gains a gigantic leg behind the flag: the window
  position (`gpa_base + page_index·4 KiB`) and `user_vaddr` must be
  1 GiB-aligned, `page_index + 262144 ≤ len_pages`, and the whole
  262144-page extent must re-resolve contiguously through the bound
  gmem's **current non-UC** interval table — UC/IoMem granules
  refuse like holes, and a mid-extent hit on any granularity
  refuses. The extent base must be a live 1 GiB `FrameObject`
  (`FRAME_OBJECT_SIZE_BITS_1G = 30`) — the Frame retype gate admits
  `size_bits == 30`, the same pattern the 2 MiB lane used.
- `SHAREDFRAME_MAX_PAGES` lifts `1024 → 524288` (2 GiB): the
  smallest bound that keeps `page_index + 262144 <= len_pages`
  meaningful for an interior leaf while staying a tight ceiling on
  a delegated window's span — a two-leaf window (leaf at position
  262144) is served.
- One `map_gigantic_page` PDPT-PS leaf commits (same
  shootdown/rollback contract as `map_page`/`map_huge_page`; a
  present PDPTE — interior 4 KiB translation, committed 2 MiB leaf,
  present-but-empty PD, or prior gigantic leaf — refuses inside the
  VMM), plus the paired `FrameMapping`/`SharedInstall` records keyed
  at the leaf base, inside the same `CAP_SPACE` hold — capacities
  checked pre-leaf, a record failure unwinds the leaf.
- `SYS_SHAREDFRAME_UNMAP` needs no change: the sweep's
  `translate(leaf base) == phys_base` consult is
  granularity-agnostic and `unmap_page` on the leaf base or any
  interior address clears the whole PDPTE. Batch semantics count
  leaves; an interior address of a gigantic leaf resolves to
  base+offset and lands on the same PDPTE, so a smaller install can
  never be silently carved inside a committed gigantic leaf.
- Production `map_page_no_flush`/`map_huge_page` refuse a present
  PDPT-PS leaf unconditionally — there is no gigantic split arm
  (unlike the PD-PS kernel-half split). The host model mirrors all
  of it (`GIGANTIC_TRANSLATIONS`, `map_gigantic_page`, interior
  refusals in `map_page`/`map_huge_page`, whole-leaf
  unmap/destroy/reset).
- A bound window's install plants the domain-side `DmaMapping` at
  `len = leaf_size` and overlap-probes the full leaf extent
  (corrective re-aim corr-w4-sharedframe-1gib — the claim row
  covers every page a leaf install makes DMA-translatable, not one
  4 KiB seed).

## Before/after pins

| shape | before | after |
|---|---|---|
| `map_flags = bit4` | `InvalidArgument("unknown map flags")` | gigantic-leg gate set |
| `map_flags = bit3\|bit4` | refused (bit4 unknown) | `InvalidArgument` mutual exclusion |
| extent > window / unaligned gpa·vaddr | refused (implied) | typed refusals before resolution |
| gmem UC or gap inside extent | n/a | refuse, no leaf |
| backing object | must be live 4 KiB/2 MiB frame | must be live 1 GiB frame (gigantic leg) |
| Frame retype `size_bits` | 12 or 21 | 12, 21 or 30 |
| `len_pages` bound | ≤ 1024 | ≤ 524288 |
| install | 1 PTE + 2 records | 1 PDPT-PS leaf + 2 records, leaf-base keys |
| unmap batch | n/a | 1 leaf removed, records cleared, idempotent |

Pins: `kernel/tests/r01a-host/src/r_w4_sharedframe_1gib.rs` (11 tests
— TRACK-U census 472, install/dual-record/interior-translation,
refusal shapes incl. mutual exclusion + bit-5 unknown, derive bound
lift, contiguity/UC/hole, leaf collisions incl. model-parity
refusals, mixed-granularity unmap, capacity-before-leaf,
source/amendment/manifest, bookkeeping).

## Evidence class

**host-model** — the r01a model vmm mirrors `map_gigantic_page`
(`GIGANTIC_TRANSLATIONS`, interior resolves, leaf-collision
refusals, whole-leaf unmap/destroy). No TCG/KVM leg — same class as
w3-sharedframe-2mib.

## Out of scope (named in A-D1-5)

UC/IoMem-backed extents; nested/shadow sharing; a
protect/reprotect consult on a gigantic install (the protect door
is page-exact); a revoke consult finer than a whole leaf;
DMA-domain binding of installs.

## Production-latent backing gate (disclosed)

The gigantic leg's backing gate — `phys_base` of a live 1 GiB
`FrameObject` (`size_bits == 30`) — is **production-latent** today:
every served commit path into `gmem.mappings` is 4 KiB-granular
(`gmem_map` plants `map_4k`, `gmem_map_range` refuses
`size_bits != FRAME_OBJECT_SIZE_BITS_4K` per slot, `map_iomem`
commits UC intervals the resolver skips), so no served door can
mint the >4 KiB non-UC interval `resolve(gpa)` would need to
return a 1 GiB frame's `phys_base`. The leg is refusable but not
yet installable through production doors — only the host model
exercises it (`gmem.map_range` direct, bypassing the 4 KiB
doors); the identical staged shape A-D1-2's 2 MiB leg carries.
The retype alphabet's `30` class is mintable today but cannot
land behind a leaf until a large-frame commit path exists.
