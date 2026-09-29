# REVIEW — `w5-sharedframe-uc-iomem` (A-D1-7 UC/IoMem-backed SharedFrame pages)

- **Lane under review:** `feat/w5-sharedframe-uc-iomem` @ `8aaf0679` (PR #64, base `wave1/integration`)
- **Review branch:** `rev/w5-sharedframe-uc-iomem` — read-only on production files and the lane's own files; findings pinned expected-red in `kernel/tests/r01a-host/src/r_rev_w5_sharedframe_uc_iomem.rs`
- **Verdict: REVISE — 0c/0M/3m/1n**

## Method

Independent re-derivation of every committed claim, no reliance on the lane's own pins or sidecar. The lane's pin file was read for scope only; every green assertion below was re-checked from source or re-executed on independently-built fixtures.

1. **Resolver + coverage sweep re-derived at source.** `sharedframe_derive` (space.rs:7010) sweeps `iv.covers_gpa(gpa)` per page — class-blind, no `!iv.uc`, honest wording ("committed guest memory"), `SHAREDFRAME_MAX_PAGES`=1024 bound + `gpa_range_within_limit` retained. `sharedframe_map`'s resolver returns `(iv.hpa_base + off, iv.uc)` for ANY covering interval; the huge leg's 511-iteration re-resolve carries `u == first_uc` — the uniform-type conjunct is a real per-page consult against the CURRENT interval table, not the interval row's word. Frame-registry identity (`phys_base + size_bits` in `self.frames`) is class-blind — IoMem objects share `TableId::Frame` — so UC coverage without live backing refuses identically, and a 4 KiB request into a coarser chunk / huge request onto a 4 KiB object both fail the size_bits conjunct.
2. **UC PTE attribute plumbing verified end-to-end.** `init_pat()` writes IA32_PAT = `0x00070401_00070406` (PA4 = WC) on BSP (`arch::init`) AND on every AP (smp.rs:1909/2146 — the AP gap I suspected does not exist). PTE index {PAT,PCD,PWT}: `NO_CACHE|WRITE_THROUGH` → index 3 → PA3 = UC; bit-7-only → index 4 → PA4 = WC — on 4 KiB leaves. On PS leaves bit 7 is the PS bit, and the lane's new `PageFlags::PAT_LARGE` = bit 12 is the correct large-leaf PAT select — verified against both `map_huge_page`'s flag OR and `reprotect_page_expect`'s PD-PS/PDPT-PS arms (both write `phys | new_flags | HUGE_PAGE` verbatim). The sibling `SYS_VSPACE_MAP_FRAME` non-RAM leg (mod.rs:~3072) uses bit-7 `PAT` even on 2 MiB frames — a PRE-EXISTING silent no-op on PS leaves the lane's `PAT_LARGE` selection happens to out-correct; not charged.
3. **Host-model re-execution on independent fixtures.** The real claim path (`device_claim` → IoMem cap → `gmem_map_iomem` → UC interval → derive → map) lands a strong-UC leaf + paired records with the `uc` mark; the flag matrix (UC default → PWT|PCD; UC+WC → PAT on 4 KiB / PAT_LARGE on the PDE; WB+WC → accepted-but-unattributed, the row-30 precedent verbatim) re-runs clean. Refusal shapes held: uncovered hole, UC-without-live-backing, class seam mid-extent, interior-of-chunk granularity mismatch.
4. **Lifecycle audit — the brief's named suspect.** `sharedframe_unmap`'s sweep consults (`translate == phys_base`, paired-record drop, whole-PDE unmap) are attribute- and granularity-agnostic. `sweep_shared_installs`/`drop_shared_install_records`/`unmap_frame_translations`/`free_frame_object`/`reclaim_pins` never branch on `uc` and never need to: `free_frame_object`'s PMM return is `pmm_order`-gated and claim-minted IoMem objects carry `pmm_order: None` (MMIO phys can never reach the allocator); `reclaim_pins`'s `CapType::Frame | CapType::IoMem` arm consults only `dma_ref_count`. **No leaked RAM-shaped assumption found** — the sweeps are honestly class-blind.
5. **Amendment hygiene.** Twin diffs are doc-rows-only (the `SYS_SHAREDFRAME_DERIVE`/`_MAP` prose + the `//!` A-D1-7 note); `FRAME_MAP_KNOWN_BITS` still `WRITE|EXEC|WC` — `SHAREDFRAME_MAP_HUGE` stays deliberately outside it (that exclusion is exactly what F-1 trips on). `arms`/`members` unchanged, no reserved row consumed, §13 row + manifest hash row + R0_E1 re-scope all present, `tools/check-abi-freeze.sh` PASS at head. kernel/src recount is honest: 153_253 (+81).
6. **Gates re-run on this host:** host suite `7179 passed / 0 failed / 19 ignored` (exactly the lane's claim), `check-abi-freeze.sh` PASS, `cargo check -p veridian-kernel --target x86_64-unknown-none` clean (warnings only, all pre-existing classes). Verbatim tails in the sidecar.
7. **Merge seam inspected.** `git merge-tree` at integration tip `3b937ca3`: the PR conflicts across ~60 files including `space.rs`, `vmm.rs`, `lib.rs`, the manifest, and TRACK-U — the A-D1-5 giant leg (`SHAREDFRAME_MAP_1G`, bit 4) landed on integration after this branch's merge-base `1a04974c`. F-3 falls out of that inspection.

## Findings

### F-W5UC-REV-1 — a huge UC+WC leaf silently re-arms write-back on the second protect (severity: m)

`sharedframe_protect`'s per-install attribute arm selects the PAT bit from the **recorded** `m.map_flags`:

```rust
if (new_flags & FRAME_MAP_WC) != 0 {
    pte_flags | if (m.map_flags & SHAREDFRAME_MAP_HUGE) != 0 { PAT_LARGE } else { PAT }
} else { pte_flags | NO_CACHE | WRITE_THROUGH }
```

But `SharedFrameObject::update_install_flags` (space.rs:587-601) rewrites `m.map_flags = new_flags` wholesale — and `new_flags` is gated by `FRAME_MAP_KNOWN_BITS` = `WRITE|EXEC|WC`, a word that **cannot carry bit 3**. After the first successful protect, the record no longer names its own leaf size. The second protect reads `m.map_flags & SHAREDFRAME_MAP_HUGE == 0`, takes the `PAT` (bit 7) arm on a PD-PS leaf where bit 7 IS the PS bit — `PAT_LARGE` (bit 12) is never set — and `reprotect_page_expect` writes `phys | new_flags | HUGE_PAGE` wholesale, so the PAT index {12,4,3} falls to {0,0,0} → PA0 → **write-back**.

Concretely: install `HUGE|WC` (or `HUGE|WRITE|WC`), protect to `WC` — leaf stays WC, record loses HUGE — protect to `WC` again (an *equal-subset no-op* — `new_flags & !m.map_flags == 0` admits it) — the leaf silently lands WB while the stored record still reports the caller's WC word and the door reports a clean demote. The lane's own claims — "protect preserves memory type on demote", "a UC install never comes back write-back" (pin header, TRACK-U cell, A-D1-7 consequences) — fail on exactly the path they advertise. WB on device memory is not a cosmetic attribute loss. The defect pin drives the real doors end-to-end and asserts the leaf keeps `PAT_LARGE` through the second protect — expected-red today.

**Fix direction for the corr lane:** key the leaf-size select on something that survives record rewrites — the backing object's `size_bits` (the registry already stores it), or a stored leaf-granularity field on `SharedInstall` — so the recorded word's huge-ness is load-bearing nowhere it can be silently dropped.

### F-W5UC-REV-2 — a UC install on a DMA-bound window plants an unamended domain row (severity: m)

`sharedframe_map`'s bound arm (`if let Some(domain_handle) = bound_domain`, ~space.rs:7457) has no `uc` consult: a UC install on a bound window plants `DmaMapping{iova: gpa, frame_ref: <the IoMem object>, len: 4096, perms}` plus `dma_ref_count` on the IoMem object plus `ownership::mark_claim_active` on the bound claim — inside the same commit. A-D1-3's binding semantics were designed for guest-RAM installs ("installs become DMA-visible under the domain's claim ledger"); whether an iova→MMIO-hpa row belongs in a domain is precisely the composition A-D1-7 needed to name and did not — its out-of-scope list covers 1 GiB extents, nested sharing, rights widening, RAM-side WC, and other attribute variants, but never DMA-domain binding, while the lane's own PR prose calls "DMA-domain binding" a residual. The code commits semantics the amendment defers: an attached IOMMU would translate device DMA into MMIO phys; the claim ledger advances on an MMIO install; the domain frees the row only through the SharedFrame sweep that planted it. Undesigned and unpinned. The defect pin derives a window over UC coverage, binds a live domain, and asserts the UC install refuses — expected-red (it commits and plants the row). The alternative close — amending A-D1-7 to name the planted shape plus pins — is legitimate too; the pin encodes the conservative refusal.

### F-W5UC-REV-3 — the "A-D1-5 giant leg keeps its own bounds" claim is false at merged head, and names a symbol that never existed (severity: m)

A-D1-7's out-of-scope bullet reads "the A-D1-5 `SHAREDFRAME_MAP_GIANT` leg keeps its own bounds". Two defects: (a) `SHAREDFRAME_MAP_GIANT` does not exist anywhere — integration's const is `SHAREDFRAME_MAP_1G` (abi.rs:626 there); (b) the claim is false as a matter of composition: this lane's class-blind resolver does NOT keep the giant leg's bounds. At merged head (`SHAREDFRAME_MAX_PAGES` = 524288 for 1 GiB windows, `IOMEM_CHUNK_SIZE_BITS` = {12,21,30} and IoMem retype accepts size_bits 30, the `(hpa, uc)` resolver composing into `gigantic`), a 1 GiB UC extent resolves into a live 1 GiB IoMem object and installs — and then the WC arm's `if huge` is **false** for a gigantic install, taking `PAT` bit 7 on a PDPTE-PS leaf where bit 7 is the PS bit → `PAT_LARGE` never set → silent WB — F-1's defect class one level up, reachable via `map` alone, no protect needed. The uniform-type conjunct is likewise `huge`-gated only. The PR is merge-conflicted at today's integration tip (`git merge-tree`: space.rs/vmm.rs/lib.rs/manifest/TRACK-U all conflict), so a rebase is forced anyway — the resolution must extend the UC arms to `huge || gigantic` (or refuse UC gigantic installs) and the doc must name the real symbol or drop the claim. The defect pin asserts the doc names no phantom symbol and that `sharedframe_map`'s UC/WC arm covers the 1 GiB granularity — expected-red at this head.

### F-W5UC-REV-4 — the UC arm's comment names the nested-table layer for a host PTE (severity: n)

`sharedframe_map`'s UC arm comment reads "uncacheable by default (NPT PWT|PCD / EPT MT=UC)" (~space.rs:7389). The leaf installed is a host IA-32e PTE in the user VSpace — the attribute is the PAT index {PAT,PCD,PWT} on a host leaf, not an NPT/EPT memory type; nested-table types are the layer `gmem_map_iomem` programs (where the identical phrasing at ~6906 is correct). A transplant nit, but it misstates the mechanism this lane is defined by. The defect pin asserts the comment is re-aimed.

## Verified sound (no findings)

- Class-blind coverage/resolution is the honest mechanism — per-page re-resolve against the CURRENT table, uniform-type conjunct inside the huge loop only (correct scope on this head), frame-identity conjunct unchanged.
- PAT programming is real on every CPU (BSP `arch::init` + AP `smp.rs` sites); PA4=WC makes the bit-7-only index the WC select; `PAT_LARGE` bit 12 is the architecturally correct PS-leaf PAT position; `NO_CACHE|WRITE_THROUGH` lands index 3 = strong-UC on both leaf sizes (PCD/PWT live below bit 7 on every leaf level).
- Unmap/sweep/teardown/reclaim are class-blind with no RAM-shaped assumption; `pmm_order: None` on claim-minted IoMem keeps MMIO phys out of the PMM; the paired-record shape carries `uc` consistently.
- Zero wire drift verified: doc-row-only twin edits, KNOWN_BITS unchanged, census 81 arms / 84 members, manifest + §13 + R0_E1 all consistent; freeze gate passes at head.
- First protect on every UC variant keeps the memory type (the defect is strictly the SECOND protect on the huge+WC combination).
- `len: 4096` on bound-install rows for huge installs is stale at this head — but the bug predates the lane (merge-base) and is already fixed on integration (corr `d41f0881`, `len: leaf_size`); absorbed on rebase, not charged.

## Pins & gates

- Pins: `kernel/tests/r01a-host/src/r_rev_w5_sharedframe_uc_iomem.rs` — 6 verified-good pins + 4 `defect_*` expected-red pins (the fixed shapes above) + bookkeeping (own mod at END, own row at ledger END with verdict, census 153_253).
- Gates: host suite `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (green modulo the four defect pins + batched lane-head census drift — every `rows,478` cell goes expected-red by review-lane convention and is documented, not re-aimed), `bash tools/check-abi-freeze.sh` PASS, `cargo check -p veridian-kernel --target x86_64-unknown-none` clean — verbatim tails in `kernel/logs/solo-integration/rev-w5-sharedframe-uc-iomem.cmd.txt`.
- Corrective lane: `corr/w5-sharedframe-uc-iomem` (or the forced rebase) should close F-W5UC-REV-1 (leaf-size select off a survivable source), F-W5UC-REV-2 (refuse or amend+pin the bound UC install), F-W5UC-REV-3 (giant-leg UC arms + doc symbol) at the integration merge, and F-W5UC-REV-4 (comment re-aim); all four defect pins then flip green.

## Corrective addendum (corr-w5-sharedframe-uc-iomem)

All four findings closed on `corr/w5-sharedframe-uc-iomem` at the
merged head (`origin/wave1/integration` tip `3b937ca3` merged first —
the ~60-file conflict the finding text predicted — then fixed):

- **F-W5UC-REV-1 (m) — closed.** `sharedframe_protect`'s UC/WC
  leaf-size select keys on the backing object's `size_bits` —
  `PAT_LARGE` whenever the granularity is not
  `FRAME_OBJECT_SIZE_BITS_4K`. The select no longer reads
  `SharedInstall.map_flags`, so `update_install_flags`'s
  KNOWN_BITS-restricted rewrite can no longer drop the leaf-size bit
  the select needs. The corr pin's double-protect leg holds
  `PTE_RO|PAT_LARGE|PS` through install + two no-op protects while the
  recorded word shows bit 3 gone. The select covers every PS level —
  the PDPTE-PS arm is armed by the same backing-size consult.
- **F-W5UC-REV-2 (m) — closed by refusal.** `sharedframe_map` refuses
  a UC install on a DMA-bound window
  (`InvalidMapping("uc install on a dma-bound window")`) inside the
  `bound_domain` arm before any `DmaMapping`/`dma_ref_count`/
  claim-active edge commits; the corr pin re-executes bound-UC →
  refused with zero domain rows and zero refs, and bound-RAM → still
  installs. A-D1-7 names the bound and parks an iova→MMIO ledger row
  as a future amendment.
- **F-W5UC-REV-3 (m) — closed by extension.** Disposition: compose,
  not refuse. The UC arm reads `huge || gigantic` so `PAT_LARGE`
  (bit 12, the PAT select under every PS bit) arms on the gigantic
  leg too; the corr pin installs a 1 GiB UC window over a live
  `SIZE_BITS_1G` object and reads back the `PAT_LARGE`-armed PDPTE-PS
  word through a double protect (the host model gained the PDPT-PS
  `reprotect_page_expect` arm + the `map_gigantic_page` flag record
  to mirror production). The A-D1-7 text names the real
  `SHAREDFRAME_MAP_1G` symbol — `SHAREDFRAME_MAP_GIANT` is gone.
- **F-W5UC-REV-4 (n) — closed.** The map-door UC arm comment reads
  `PWT|PCD, host PAT index 3`; the NPT/EPT phrasing stays inside
  `gmem_map_iomem`'s door where it names the nested-table layer
  correctly.

Sidecar `kernel/logs/solo-integration/corr-w5-sharedframe-uc-iomem.cmd.txt`
carries the verbatim gate tails; all 4 `defect_*` pins flipped green
because the named code/text moved, not the pins.
