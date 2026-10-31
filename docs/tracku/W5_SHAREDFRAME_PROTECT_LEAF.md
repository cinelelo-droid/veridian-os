# W5 lane: SharedFrame protect on leaf installs (A-D1-4 scope close)

Lane `feat/w5-sharedframe-protect-leaf`, base `wave1/integration`.

## What landed

The A-D1-5 named out-of-scope item — "`SYS_SHAREDFRAME_PROTECT` on a
gigantic install — the protect door is page-exact
(`SharedInstall.gpa` selects one window page's installs); a 1 GiB leaf
is installed wholesale and demoted wholesale (unmap + remap still
covers it)" — is closed: the protect door now selects by **leaf
coverage**. `gpa` still names one window page (4 KiB-aligned, inside
`[gpa_base, gpa_end)`); an install is in scope when its committed leaf
covers that page:

- A 4 KiB install covers exactly one page — the A-D1-4 page-exact
  semantics are preserved verbatim (same-page name only).
- A `SHAREDFRAME_MAP_HUGE` (512-page) or `SHAREDFRAME_MAP_1G`
  (262144-page) install matches **any interior page** of the leaf and
  demotes **wholesale** — `reprotect_page_expect` already walks to the
  PD-PS/PDPT-PS leaf entry and re-flags it as one PTE; the whole leaf
  (every covered 4 KiB page's effective rights) tightens in one
  `PAGE_TABLE_EDIT_LOCK` hold with one Protect shootdown.

Wholesale is the only honest shape: the served translation IS one leaf
entry — a per-4 KiB-page demote inside a live leaf would have to split
the PTE, which is a different feature (leaf-splitting under installs).
The door refuses nothing new and silently widens nothing: the named
page's covering leaf is the atomic unit, and that is what the records
say.

## How selection works now

`SharedInstall` gained `leaf_pages: u32` — the leaf span recorded at
map (1 / 512 / 262144). It is bookkeeping on the record, not a lookup:
`map_flags` is rewritten by protect (the leaf-size bits drop out of it
on the first pass) and the backing frame may be dead at consult time,
so neither can carry the span. Selection is
`m.gpa <= gpa_base && gpa_base - m.gpa < m.leaf_pages * 4KiB`; for a 4
KiB install `leaf_pages == 1` collapses the check back to the A-D1-4
equality exactly.

Everything downstream is unchanged: classify (Destroyed → stale pair
drop, NeverRegistered → fail closed, pending-shootdown → retry leg
whose leaf-live consult `translate(leaf base) == frame phys_base`
already discriminates correctly at leaf granularity), the demote-only
subset gate over live installs (`FRAME_MAP_EXEC` and unknown bits
still refuse outright), the wedged-shootdown leg (leaf re-flagged,
record pending, committed demotion persisted, idempotent re-run), and
the paired-record `map_flags` rewrite in the same pass as the PTE.
Unmap afterwards sweeps the leaf records wholesale like before — leaf,
installs, and the flag row at the leaf base die together.

## Wire shape — zero drift, no amendment

The `gpa` argument's documented meaning ("the window page,
4 KiB-aligned, inside the minted span") already covers interior pages
of a leaf — the door's register layout, the in/out RDX convention, the
refusal classes, and row 78's consts are byte-identical in both ABI
twins, `kernel/src/syscall/mod.rs`'s dispatch arm, and libveridian's
wrapper. No new flag (apply-to-leaf / refuse-on-leaf) was needed: a
leaf-covering name is unambiguous (one page sits inside at most one
leaf install per vspace), and refusing on leaves would strand the only
short of unmap+remap demotion path A-D1-5 left. **No A-D1-7 was
filed** — §8 counts only arg/row/error/cap-type drift; the manifest is
untouched and `check-abi-freeze.sh` passes with the committed bake.

## Out of scope (named honestly)

- Rights widening — still refused; same deferred question as A-D1-4.
- Sub-leaf granularity — splitting a served 2 MiB/1 GiB leaf into 4 KiB
  records/PTEs under a live install is a different feature.
- Reprotect across shared windows — other windows' installs covering
  the same gmem pages stay untouched (records key to their window).

## Evidence shape

host-model only — no hardware claim. The pins run the production
`CapabilitySpace` door body verbatim; the model `PageTableManager`
gained leaf consults in `reprotect_page_expect` (PDPT leaf first, then
PD — production's walk order) plus `TRANSLATION_FLAGS` seeding at
leaf-map bases and removal at the removed leaf's base, so tests
observe the leaf's rights word itself. Pinned: interior- and
base-named wholesale demotes on 2 MiB and 1 GiB leaves, multi-vspace
installs of one leaf demoting together, page-exact 4 KiB regression,
coverage surviving a `map_flags` rewrite, every preserved refusal
shape, the wedged-shootdown and destroyed-owner leaf legs, and the
owner sweep removing a demoted leaf wholesale. On metal the same door
code runs the same leaf PTEs.
