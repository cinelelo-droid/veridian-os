# A-D1-5: SharedFrame 1 GiB-backed window installs (w4-sharedframe-1gib)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment: a
  previously-refused field value gains defined semantics on a served
  row. `SYS_SHAREDFRAME_MAP`'s `map_flags` arg admits bit 4,
  `SHAREDFRAME_MAP_1G`. No register layout changed: same five args,
  same RAX/RDX contract, flags absent ⇒ byte-identical 4 KiB
  semantics; every pre-amendment caller is byte-compatible, and every
  pre-amendment wire shape a caller could emit is interpreted
  identically.

## Context

A-D1-2 landed the 2 MiB huge-leaf leg and named **1 GiB PDPTE-PS
installs** as an out-of-scope item ("1 GiB PDPTE-PS installs
(`granule_bits == 30` extents exist in the gmem tracker; no served
door installs them and none is added)"). The map door's flag
alphabet refused bit 4 as unknown, the Frame retype gate admitted
`size_bits` 12/21 only, the `SYS_SHAREDFRAME_DERIVE` window bound
(`SHAREDFRAME_MAX_PAGES = 1024`, 4 MiB) could not express a window
large enough to delegate a whole 1 GiB extent, and the VMM had no
PDPT-PS install path (`map_page_no_flush`/`map_huge_page` refuse a
present 1 GiB leaf; boot DPM code maps 512×2 MiB per GiB, not a
single PDPT entry).

This amendment extends the same door again instead of taking
reserved row 67 (`SYS_SHAREDFRAME_MAP2`): the second leaf-size flag
keeps the wire shape honest — same registers, same returns — and
the caller explicitly names the leaf granularity it wants rather
than having the kernel surprise-install 262144 pages behind a
1-page request.

## Semantics

- `SHAREDFRAME_MAP_1G` (`shared/src/syscall_abi.rs`,
  `kernel/src/syscall/abi.rs` twin) — `map_flags` bit 4, honored only
  by `SYS_SHAREDFRAME_MAP`. Deliberately **not** folded into
  `FRAME_MAP_KNOWN_BITS`: sibling doors (`SYS_FRAME_MAP`,
  `SYS_VSPACE_MAP_ANON`, DMA map paths) keep refusing bit 4 as an
  unknown flag — the alphabet is door-scoped.
- Bits 3 and 4 are **mutually exclusive**: a caller naming both
  asked for two different leaves over one extent and refuses with
  `InvalidArgument` before any resolution.
- Set alone, the door requires: `page_index`'s window gpa
  (`gpa_base + page_index·4KiB`) 1 GiB-aligned; the whole
  262144-page extent inside the delegated window (`page_index +
  262144 <= len_pages`); `user_vaddr` 1 GiB-aligned. Every page of
  the extent re-resolves through the bound gmem's CURRENT non-UC
  interval table and the run must be contiguous — a gap, a
  UC/IoMem-backed page, or a run that leaves the frame's extent
  refuses outright.
- The resolved extent base must be the `phys_base` of a live
  **1 GiB** `FrameObject` (`FRAME_OBJECT_SIZE_BITS_1G = 30`) — the
  same "backing is a live frame cap object" discipline the 4 KiB
  and 2 MiB legs carry; a mid-extent hit on any granularity still
  refuses. The Frame retype gate (`SYS_RETYPE`,
  `validate_retype_request`) admits `size_bits == 30` so callers can
  mint the backing object — the same pattern A-D1-2 used for the
  2 MiB class. Disclosed **production-latent** (see *Out of
  scope*): no served door today commits the >4 KiB non-UC interval
  the resolve consult would need, so the gate can be minted but not
  yet landed behind a leaf.
- `SHAREDFRAME_MAX_PAGES` lifts `1024 → 524288` (2 GiB): the
  smallest bound that keeps the `page_index + 262144 <= len_pages`
  formula meaningful for an interior leaf (a 262144-page bound
  would restrict installs to position 0 only) while staying a tight
  ceiling on a delegated window's span.
- The commit writes ONE PDPT-PS leaf via `map_gigantic_page` — same
  shootdown + rollback contract as `map_page`/`map_huge_page`; a
  present PDPTE (interior 4 KiB translation, a committed 2 MiB
  leaf, a present-but-empty PD, or a prior gigantic leaf) refuses
  inside the VMM — plus BOTH bookkeeping records inside one
  `CAP_SPACE` hold, keyed at the leaf base: one `FrameMapping` on
  the backing frame and one `SharedInstall` on the window. Both
  record capacities are checked before the leaf commits; a
  post-commit record failure unwinds the leaf inside the hold.
- `SYS_SHAREDFRAME_UNMAP` needs no change: the sweep's
  translate(leaf base) == frame `phys_base` consult is
  granularity-agnostic — `unmap_page` on the leaf base (or any
  interior address) clears the whole PDPTE; one `SharedInstall`
  covers the whole 262144-page install, so the batch semantics
  ("RDX = installs removed") count leaves, not pages. Interior
  addresses of a gigantic leaf resolve to base+offset under
  `translate` and an interior unmap consult lands on the same
  PDPTE — a 4 KiB or 2 MiB install can never be silently carved
  inside a committed gigantic leaf, and a gigantic install over a
  span holding interior translations refuses (present PDPTE).
- Lifecycle unchanged: ADR-0002's rules carry verbatim — IPC moves
  the capability only (no mapping on `SYS_SEND`), and capability
  revocation blocks future operations while the recorded sweep —
  not revocation itself — removes installed leaves.
- Refusal discipline unchanged: `FRAME_MAP_EXEC` refuses, the
  WRITE-requires-cap-WRITE gate is flag-independent, the
  bound-gmem liveness consult is verbatim, and UC/IoMem-backed
  extent pages refuse (the resolution skips UC intervals).
- RAX = 0 / MAX; RDX = installed HPA (the leaf's phys base) —
  identical contract.

## Surface touched

- `shared/src/syscall_abi.rs` — `SHAREDFRAME_MAP_1G` const row;
  `FRAME_1G_SIZE_BITS` const row; `SYS_SHAREDFRAME_MAP` doc row;
  `SYS_SHAREDFRAME_DERIVE` doc row re-aimed (`len_pages` bound
  524288); `//!` A-D1-5 note adjoined. (const + doc drift.)
- `kernel/src/syscall/abi.rs` — `SHAREDFRAME_MAP_1G` twin const row;
  `FRAME_OBJECT_SIZE_BITS_1G` twin const row; `SYS_SHAREDFRAME_MAP`
  + `SYS_SHAREDFRAME_DERIVE` doc rows.
- `kernel/src/syscall/mod.rs` — unchanged: the row-82 arm validates
  4 KiB alignment only and calls `sharedframe_map` with the same
  six-argument shape; `body SYS_SHAREDFRAME_MAP` sha256 stable.
  Reserved row 67 untouched — no `SYS_SHAREDFRAME_MAP2`.
- `kernel/src/cap/space.rs` — `sharedframe_map` gains the gigantic
  leg (flag decode, mutual exclusion, alignment gates, 262144-page
  contiguous non-UC resolution, `FRAME_OBJECT_SIZE_BITS_1G` lookup,
  `map_gigantic_page` install); `SHAREDFRAME_MAX_PAGES` lifted;
  `validate_retype_request`'s Frame arm admits `size_bits 30`;
  `#[cfg(test)] test_create_frame_1g` helper. (Not a manifest row —
  kernel-internal.)
- `kernel/src/mm/vmm.rs` — `map_gigantic_page` (PDPT-PS install;
  same W^X/alignment/user-half/rollback contract as
  `map_huge_page`); `map_page_no_flush` and `map_huge_page` refuse a
  present PDPT-PS leaf unconditionally (there is no gigantic split
  arm, unlike the PD-PS kernel-half split). (Not a manifest row —
  kernel-internal.)
- `kernel/src/mm/address.rs` — `GIGANTIC_PAGE_SIZE`. (Not a
  manifest row — kernel-internal.)
- `docs/ring0/ABI-FREEZE-1.0.md` — §13 amendment row for this
  record (`ABI-FREEZE-1.0.md` §13 drift).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row
  re-scoped: 1 GiB-backed window installs landed; Frame retype
  `size_bits` alphabet 12/21 → 12/21/30.
- `docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md` — this
  file.
- `libveridian/src/syscalls.rs` — `sharedframe_map`/`sharedframe_
  derive` doc rows re-aimed (bit 4 + the lifted bound).
- Host-model (non-watched): `kernel/tests/r01a-host/src/lib.rs` —
  `GIGANTIC_TRANSLATIONS` table, `map_gigantic_page`, gigantic-leaf
  translate/unmap/destroy/reset parity, `map_page`/`map_huge_page`
  present-leaf refusals, `GIGANTIC_PAGE_SIZE` mirror.

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 82 `SYS_SHAREDFRAME_MAP` | `map_flags` arg | **extended** — bit 4 (`SHAREDFRAME_MAP_1G`) previously refused as unknown, now selects the 1 GiB leaf leg |
| 82 `SYS_SHAREDFRAME_MAP` | registers / returns / error shape | **unchanged** |
| 81 `SYS_SHAREDFRAME_DERIVE` | `len_pages` bound | **extended** — the delegated-window ceiling lifts 1024 → 524288 pages; previously-refused spans now serve, arg fields identical |
| 81 `SYS_SHAREDFRAME_DERIVE`, 83 `SYS_SHAREDFRAME_UNMAP` | every other field | **unchanged** |
| 67–69, 72, 78–79 reserved rows | — | **unchanged** |
| `arms = 82`, `members = 84`, `match-sites = 1` | dispatch census | **unchanged** — a field-value extension, not a new dispatch member |
| `SYS_RETYPE` Frame `size_bits` alphabet | 12/21 | **extended** — 12/21/30; same door, same arg |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- UC/IoMem-backed window extents — the resolution skips UC
  intervals; a UC granule inside the extent refuses like a hole.
  IoMem-backed delegated windows stay deferred.
- Nested/host-driven window over nested guest memory; EPT/NPT-side
  shadow sharing (deferred verbatim from A-D1-1).
- `SYS_SHAREDFRAME_PROTECT` on a gigantic install — the protect
  door is page-exact (`SharedInstall.gpa` selects one window page's
  installs); a 1 GiB leaf is installed wholesale and demoted
  wholesale (unmap + remap still covers it).
- A revoke/partial-granularity consult finer than a whole leaf —
  sweeps drop records keyed at the leaf base only.
- DMA-domain binding of installed leaves (unchanged from A-D1-1).
- The gigantic leg's backing gate is **production-latent** today:
  every served commit path into `gmem.mappings` is 4 KiB-granular
  (`gmem_map` plants `map_4k`, `gmem_map_range` refuses
  `size_bits != FRAME_OBJECT_SIZE_BITS_4K` per slot, `map_iomem`
  commits UC intervals the resolver skips), so no served door can
  mint the >4 KiB non-UC interval `resolve(gpa)` would need to
  return a 1 GiB frame's `phys_base` — PMM disjointness likewise
  keeps any 4 KiB interval's `hpa_base` from equalling it. The leg
  is refusable but not yet installable through production doors;
  only the host model exercises it (`gmem.map_range` direct,
  bypassing the 4 KiB doors) — the identical staged shape
  A-D1-2's 2 MiB leg carries. The retype alphabet's `30` class is
  mintable today but cannot land behind a leaf until a
  large-frame commit path exists.

## Disposition

§8 field-value amendment: a previously-refused flag bit gains
defined semantics on served row 82, and a previously-refused bound
value on row 81 — previously-refused input becoming defined is the
same class as an arg field gaining a value (the
A-19-5/`SYS_CNODE_REVOKE` precedent shape, and the A-D1-2 flag
precedent this lane extends), with all pre-amendment wire shapes
interpreted identically. Reserved rows untouched; dispatch census
unchanged. Manifest regenerated via `tools/freeze_manifest.py
--amend`.
