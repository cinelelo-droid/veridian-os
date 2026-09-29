# A-D1-2: SharedFrame 2 MiB-backed window installs (w3-sharedframe-2mib)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment: a
  previously-refused field value gains defined semantics on a served
  row. `SYS_SHAREDFRAME_MAP`'s `map_flags` arg admits bit 3,
  `SHAREDFRAME_MAP_HUGE`. No register layout changed: same five args,
  same RAX/RDX contract, flag absent ⇒ byte-identical 4 KiB
  semantics; every pre-amendment caller is byte-compatible, and every
  pre-amendment wire shape a caller could emit is interpreted
  identically.

## Context

A-D1-1 landed the SharedFrame delegated window with the 2 MiB-backed
install named as its first out-of-scope item ("2 MiB-backed windows
and UC/IoMem-backed pages (map refuses today)"). The map door
required the resolved HPA to be the `phys_base` of a live **4 KiB**
`FrameObject`, so a caller mapping a 2 MiB-backed guest-RAM region
needed 512 door calls and 512 `FrameMapping`/`SharedInstall` record
pairs — while the VMM's huge-leaf install path (`map_huge_page`, the
G8 grant-provisioning granularity) already existed for
`SYS_VSPACE_MAP_FRAME`'s `size_bits == 21` frames and the gmem
interval table already tracks `granule_bits == 21` extents.

This amendment extends the map door's own protocol instead of taking
reserved row 67 (`SYS_SHAREDFRAME_MAP2`): the flag keeps the wire
shape honest — same registers, same returns — and the caller
explicitly names the leaf granularity it wants rather than having
the kernel surprise-install 512 pages behind a 1-page request.

## Semantics

- `SHAREDFRAME_MAP_HUGE` (`shared/src/syscall_abi.rs`,
  `kernel/src/syscall/abi.rs` twin) — `map_flags` bit 3, honored only
  by `SYS_SHAREDFRAME_MAP`. Deliberately **not** folded into
  `FRAME_MAP_KNOWN_BITS`: sibling doors (`SYS_FRAME_MAP`,
  `SYS_VSPACE_MAP_ANON`, DMA map paths) keep refusing bit 3 as an
  unknown flag — the alphabet is door-scoped.
- Set, the door requires: `page_index`'s window gpa
  (`gpa_base + page_index·4KiB`) 2 MiB-aligned; the whole 512-page
  extent inside the delegated window (`page_index + 512 <=
  len_pages`); `user_vaddr` 2 MiB-aligned. Every page of the extent
  re-resolves through the bound gmem's CURRENT non-UC interval table
  and the run must be contiguous — a gap, a UC/IoMem-backed page, or
  a run that leaves the frame's extent refuses outright.
- The resolved extent base must be the `phys_base` of a live
  **2 MiB** `FrameObject` (`FRAME_OBJECT_SIZE_BITS_2M`) — the same
  "backing is a live frame cap object" discipline the 4 KiB leg
  carries; a mid-extent hit on either granularity still refuses.
- The commit writes ONE PD-PS leaf via `map_huge_page` — same
  shootdown + rollback contract as `map_page`; a present PDE
  (interior 4 KiB page or prior huge leaf) refuses inside the VMM —
  plus BOTH bookkeeping records inside one `CAP_SPACE` hold, keyed
  at the leaf base: one `FrameMapping` on the backing frame and one
  `SharedInstall` on the window. Both record capacities are checked
  before the leaf commits; a post-commit record failure unwinds the
  leaf inside the hold.
- `SYS_SHAREDFRAME_UNMAP` needs no change: the sweep's
  translate(leaf base) == frame `phys_base` consult is
  granularity-agnostic — `unmap_page` on the leaf base clears the
  whole PDE; one `SharedInstall` covers the whole 512-page install,
  so the batch semantics ("RDX = installs removed") count leaves,
  not pages. Interior addresses of a huge leaf resolve to
  base+offset under `translate` and an interior unmap consult lands
  on the same PDE — a 4 KiB install can never be silently carved
  inside a committed huge leaf, and a huge install over a span
  holding interior 4 KiB translations refuses (present PDE).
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

- `shared/src/syscall_abi.rs` — `SHAREDFRAME_MAP_HUGE` const row;
  `SYS_SHAREDFRAME_MAP` doc row; `//!` A-D1-2 note adjoined. (const
  + doc drift.)
- `kernel/src/syscall/abi.rs` — `SHAREDFRAME_MAP_HUGE` twin const
  row; `SYS_SHAREDFRAME_MAP` doc row.
- `kernel/src/syscall/mod.rs` — unchanged: the row-82 arm validates
  4 KiB alignment only and calls `sharedframe_map` with the same
  six-argument shape; `body SYS_SHAREDFRAME_MAP` sha256 stable.
  Reserved row 67 untouched — no `SYS_SHAREDFRAME_MAP2`.
- `kernel/src/cap/space.rs` — `sharedframe_map` gains the huge leg
  (flag decode, alignment gates, 512-page contiguous non-UC
  resolution, `FRAME_OBJECT_SIZE_BITS_2M` lookup, `map_huge_page`
  install); `#[cfg(test)] test_create_frame_2m` helper. (Not a
  manifest row — kernel-internal.)
- `docs/ring0/ABI-FREEZE-1.0.md` — §13 amendment row for this
  record (`ABI-FREEZE-1.0.md` §13 drift).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row
  re-scoped: 2 MiB-backed window installs landed.
- `docs/ring0/decisions/A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md` — this
  file.
- Host-model (non-watched): `kernel/tests/r01a-host/src/lib.rs` —
  `HUGE_TRANSLATIONS` table, `map_huge_page`, huge-leaf
  translate/unmap/destroy/reset parity, `HUGE_PAGE_SIZE` mirror.

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 82 `SYS_SHAREDFRAME_MAP` | `map_flags` arg | **extended** — bit 3 (`SHAREDFRAME_MAP_HUGE`) previously refused as unknown, now selects the 2 MiB leaf leg |
| 82 `SYS_SHAREDFRAME_MAP` | registers / returns / error shape | **unchanged** |
| 81 `SYS_SHAREDFRAME_DERIVE`, 83 `SYS_SHAREDFRAME_UNMAP` | every field | **unchanged** |
| 67–69, 72, 78–79 reserved rows | — | **unchanged** |
| `arms = 81`, `members = 84`, `match-sites = 1` | dispatch census | **unchanged** — a field-value extension, not a new dispatch member |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- UC/IoMem-backed window extents — the resolution skips UC
  intervals; a UC granule inside the extent refuses like a hole.
  IoMem-backed delegated windows stay deferred.
- Nested/host-driven window over nested guest memory; EPT/NPT-side
  shadow sharing (deferred verbatim from A-D1-1).
- A `SYS_SHAREDFRAME_PROTECT` door (write→read downgrade of an
  installed leaf); unmap + remap still covers it.
- 1 GiB PDPTE-PS installs (`granule_bits == 30` extents exist in the
  gmem tracker; no served door installs them and none is added).
- DMA-domain binding of installed leaves (unchanged from A-D1-1).

## Disposition

§8 field-value amendment: a previously-refused flag bit gains
defined semantics on served row 82 — previously-refused input
becoming defined is the same class as an arg field gaining a value
(the A-19-5/`SYS_CNODE_REVOKE` precedent shape), with all
pre-amendment wire shapes interpreted identically. Reserved rows
untouched; dispatch census unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
