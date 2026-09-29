# W5 lane: SharedFrame UC/IoMem-backed window pages (A-D1-6)

Lane `feat/w5-sharedframe-uc-iomem`, base `wave1/integration`.

Status: reviewed REVISE (0c/0M/3m/1n) at `rev/w5-sharedframe-uc-iomem`
(docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md); all four findings
closed by the corrective lane `corr/w5-sharedframe-uc-iomem` — see
docs/tracku/CORR_W5_SHAREDFRAME_UC_IOMEM.md. The statements below
describe the corrected head unless a re-aim note says otherwise.

## What landed

The second half of A-D1-1's first out-of-scope residual — "2
MiB-backed windows and UC/IoMem-backed pages (map refuses today)" —
lands at `docs/ring0/decisions/A-D1-6-SHAREDFRAME-UC-IOMEM.md`. The
2 MiB half shipped at A-D1-2, the 1 GiB half at A-D1-5; this lane
makes a `SharedFrame` window able to be backed by **claim-minted
UC/IoMem memory** (the `SYS_GMEM_MAP_IOMEM` leaf over a
`SYS_DEVICE_CLAIM`-minted IoMem object) with real device-memory
semantics, no new wire bits:

- **Class-blind coverage.** `sharedframe_derive`'s per-page sweep
  still refuses holes verbatim, but a committed `uc=true` interval
  now satisfies it exactly like guest RAM — the non-UC predicate is
  gone. `sharedframe_map`'s resolver returns `(hpa, uc)` instead of
  skipping UC intervals, so a UC-covered page resolves to its IoMem
  leaf base. The unchanged phys_base+size_bits frame-registry
  consult then applies — IoMem objects live in the same `self.frames`
  table (`TableId::Frame` covers both), so UC coverage without a
  live backing object refuses identically to unbacked RAM, and the
  install granule stays the backing object's own `size_bits` (a 4 KiB
  install inside a coarser IoMem chunk refuses).
- **The leaf carries the memory type.** UC installs land
  `NO_CACHE|WRITE_THROUGH` (strong-UC, the MMIO-safe default);
  `FRAME_MAP_WC` selects PAT — bit 7 on a 4 KiB leaf, the new
  `PageFlags::PAT_LARGE` (bit 12) on a PDE since bit 7 is PS there.
  Same convention `SYS_VSPACE_MAP_FRAME` has always used for device
  pages. On RAM-backed installs `FRAME_MAP_WC` stays
  accepted-but-unattributed — the pre-amendment surface verbatim.
- **Huge extents demand ONE memory type.** The A-D1-2 contiguity scan
  gained `u == first_uc` — one PDE carries one cache attribute, so a
  RAM/UC seam mid-extent refuses with the same `InvalidMapping` shape
  as a gap.
- **Protect preserves the memory type.** `sharedframe_protect` now
  re-derives the leaf flags per install from `SharedInstall.uc` + the
  demoted `map_flags` — a UC leaf demotes to UC, a WC leaf stays WC
  when the word keeps `FRAME_MAP_WC` and degrades to strong-UC when it
  doesn't (dropping an attribute is a demotion; adding one is refused
  widening). The same arm re-flags PS leaves (`PAT_LARGE` when WC
  survives; corrective re-aim corr-w5-sharedframe-uc-iomem — the
  leaf-size select keys on the backing object's `size_bits`, which
  survives the `map_flags` rewrite, not on the stored word) — the
  model's `reprotect_page_expect` PS-leaf arms match production's.
- **The mark.** `SharedInstall.uc` is recorded at map time; the
  `FrameMapping` side is unchanged — the IoMem object it keys lives
  in the same registry under the same teardown consults.

**Wire surface: zero drift.** Same doors, same registers, same
`map_flags` alphabet (`KNOWN_BITS|HUGE` — `FRAME_MAP_WC` was already
in it and gains a real effect only on UC-backed installs), same
refusal classes, same dispatch census (`arms = 82`, `members = 84`),
no new cap type, no reserved row consumed. The twin ABI files' only
delta is doc rows.

## Evidence shape

Host-model only — no hardware claim; TCG evidence is never hardware
evidence either way. The acceptance leg runs the real mint path
end-to-end on the production `CapabilitySpace` arms: authored device
tree endpoint → `SYS_DEVICE_CLAIM` semantics mint the IoMem cap →
`gmem_map_iomem` commits the `uc=true` interval → `sharedframe_derive`
mints the window over it → `sharedframe_map` installs — RDX returns
the IoMem `phys_base`, the recorded leaf flags are the strong-UC word,
and both paired records key the IoMem object with `uc=true`. The unit
legs hand-build `GmemMapping` rows (the exact record shape
`gmem_map_iomem` commits) over live `test_create_frame{,_2m}` objects
to cover the flag matrix (UC default / UC+WC→PAT / UC+WC huge→
`PAT_LARGE` / WB+WC unchanged), the granularity refusal
(interior-of-chunk 4 KiB install), the uniform-type seam refusal,
protect's memory-type preservation on both leaf sizes, and unmap's
unchanged sweep. Sibling pins re-aimed in place where this lane moved
a pinned cell (derive message, contiguity needles, pre-leaf UC
refusal target, kernel/src LoC census) — each carries a `Re-aim
(w5-sharedframe-uc-iomem)` note naming the semantic flip.

## Out of scope (named honestly)

- ~~1 GiB UC extents~~ — **landed (corrective re-aim
  corr-w5-sharedframe-uc-iomem).** The 1 GiB half composes
  class-blindly: a uniform UC run over a live
  `FRAME_OBJECT_SIZE_BITS_1G` object installs one PDPTE-PS leaf and
  every UC arm covers it (`PAT_LARGE` is the PAT select on every PS
  leaf). The prior text named a `SHAREDFRAME_MAP_GIANT` symbol that
  never existed — the flag is `SHAREDFRAME_MAP_1G`.
- **`FRAME_MAP_WC` on RAM-backed installs** — deliberately
  un-attributed (row 30's "WC only affects non-RAM" precedent carries
  the same shape).
- **WT/WP/WB-IoMem attribute variants** — the leaf attribute space
  beyond {UC, WC} is not surfaced.
- **UC installs on DMA-bound windows** — refuse
  (corrective re-aim corr-w5-sharedframe-uc-iomem): A-D1-3's claim
  ledger was designed for guest-RAM rows only; composing an
  iova→MMIO row is a future amendment, not a silent commit.
- **Nested/shadow sharing + rights widening** — unchanged A-D1-1 /
  A-D1-4 residuals; the D-1 deferred list in R0_E1 is re-scoped
  accordingly.

## Ledger

TRACK-U END row appended (rows 477→478); lib.rs END decl + sorted
MODS/ROWS admits; kernel/src LoC 153_172→153_253 (+81 — space.rs UC
leg + protect per-install flags + vmm.rs `PAT_LARGE`); A-D1-6
amendment + §13 row + manifest rebake through `--amend`.
