# a-pdpt-corr — corrective wave for two documented carries

Base: `origin/hoplite/parion-f1e092d0` (post `a/mm-corr` + `vfs3/rev-1` merges).
Branch: `a/pdpt-corr`. Scope: `kernel/src/mm/vmm.rs` (+16 LoC, zero semantics change on reachable paths), `vfs_server/src/main.rs` (comment only), tests + docs.
Verdict: **both carries closed** — CARRY 1 fixed + censused, CARRY 2 documented + pinned.

## Carry dispositions (verbatim)

- **CARRY 1 (docs/a-mm-corr.md, "Carry (honestly bounded)")** — "`map_huge_page`'s
  PDPT walk has the same no-PS shape as the F-MM-1-3 hole (a present 1 GiB leaf
  there would route PD writes into the leaf's phys base). Latent — nothing
  in-tree mints PDPT leaves, the same classification the audit gave the finding
  it filed — so the arm was scoped to the sanctioned site and recorded here
  instead of silently expanded."
  → **APPLIED.** `map_huge_page` now carries the F-MM-1-3 arm verbatim
  (`if PageTable::pte_huge(pdpt.entries[pdpt_idx]) { return Err("present 1 GiB
  PDPT leaf (unsupported)"); }`), sited between the absent-arm `alloc` block and
  the `table_at` descend — byte-for-byte the `map_page_no_flush` shape, and the
  pin binds that ordering.
- **CARRY 2 (docs/vfs3-rev-1.md, finding N-2)** — "posture delta vs the tmpfs
  twin: one refused crafted-image name aborts the entire LS listing
  (listing-wide reach, stronger than tmpfs's can't-exist mint bound) —
  documented posture, the architect dispositiones."
  → **Ruled KEEP; DOCUMENT + PIN applied.** The refusal site now documents the
  disposition verbatim: the per-row `return` is a deliberate fail-closed abort —
  the whole listing must not ACK past an unservable row; never degrade to
  skip-and-continue. No behavior change. `r_pdpt_corr` pins the comment text,
  the refusal ordering, and a `continue`-free loop — a skip-and-continue
  rewrite trips the pin.

## Host walker census (PDPT→PD descend sites, kernel/src)

Every site that dereferences a PDPT entry's phys field as a `PageTable`:

| # | Site | Descend | Arm | Status |
|---|------|---------|-----|--------|
| 1 | `setup_direct_map` | `phys_to_ptr::<PageTable>(pd_phys)` (:453) | `pte_huge` → `panic!` (:448) | **armed this lane** (boot path has no `Result`; panic posture matches the sibling `.expect` arms) |
| 2 | `map_page_no_flush` | `table_at(pte_addr(pdpt.entries[pdpt_idx]))` (:563) | `Err("present 1 GiB PDPT leaf…")` (:559) | already armed (F-MM-1-3) |
| 3 | `map_huge_page` | `table_at(pte_addr(pdpt.entries[pdpt_idx]))` (:689) | `Err("present 1 GiB PDPT leaf…")` (:686) | **armed this lane** — verbatim parity |
| 4 | `unmap_page_no_flush` | `table_at(pte_addr(pdpt_entry))` (:761) | `pte_huge(pdpt_entry)` clear-leaf arm (:756) | already armed |
| 5 | `unmap_page_expect` | `table_at(pte_addr(pdpt_entry))` (:845) | `pte_huge(pdpt_entry)` arm (:835) | already armed |
| 6 | `reprotect_page_expect` | `table_at(pte_addr(pdpt_entry))` (:933) | `pte_huge(pdpt_entry)` arm (:922) | already armed |
| 7 | `translate` | `table_at(pte_addr(pdpt.entries[pdpt_idx]))` (:1002) | `pte_huge` → 1 GiB base arm (:996) | already armed |
| 8 | `inspect_page` | `table_at(pte_addr(pdpte))` (:1075) | `pte_huge(pdpte)` arm (:1060) | already armed |
| 9 | `audit_active_tables_vs_free_list` | `table_at(pd_phys)` (:1151) | `pte_huge(e2)` skip arm (:1147) | already armed |
| 10 | `destroy_vspace` | `(pd_phys + DIRECT_MAP_OFFSET) as *const PageTable` (:1844) | `pd_entry & PTE_PS_BIT != 0` → `Err` (:1840) | already armed |

Non-descend sites surveyed and excluded: `mm/mod.rs` writes
`pdpt.entries[1..3] = 0` (clears, never derefs) and `create_new_vspace` copies
PML4 slots only. The pin counts all four descend-expression shapes — a new
walker at any site trips the census even inside a function the slice list does
not name.

## Second-level walkers (different ISA formats — surveyed, justified unarmed)

- **NPT (`svm.rs`) / EPT (`vmx.rs`)**: all guest-physical descends pass through
  `ensure_table`, which carries the F-VMM-1-1 arm (`entry & {NPT,EPT}_PS != 0 →
  Err`) plus per-site arms — already safe, pinned.
- **Intel VT-d SLPT (`intel_vtd.rs` `slpt_leaf`/`slpt_leaf_existing`/`read_leaf_pte`)
  and AMD-Vi (`amd_vi.rs` `page_table_leaf`/`page_table_leaf_existing`/`read_leaf_pte`)**:
  not armed — **justified safe**. The tables are kernel-written only; the Intel
  large-leaf encoder (`encode_slpt_large_leaf_entry`, `SLPT_PS` bit) has zero
  call sites, and AMD dir entries are minted exclusively via
  `encode_page_dir_entry` (NextLevel=level, never 0) — no in-tree mint can
  produce an intermediate-level leaf. The whole surface is
  `#[cfg(feature = "iommu-program")]`-gated. The pin asserts the mint-freedom
  invariants, so a future large-leaf caller re-trips the census.

## Reach bound (honest)

The gap was latent defense-in-depth: nothing in-tree mints a user-half 1 GiB
leaf — `map_huge_page` mints PD-level (2 MiB) leaves only, the direct-map
1 GiB shape is kernel-half only, and the bootloader wires PML4[0]/[511], never
PML4[256]. `setup_direct_map`'s arm is formally unreachable (its PDPTs are
self-installed zeroed tables) and exists purely for invariant completeness —
the fix is the invariant, not a live bug.

## Re-aims

Every recount cell the +16-LoC kernel/src delta tripped re-measured at merged
truth (**246 files / 148,544 LoC / 571 lexical `unsafe` / 135 `asm!`**) and
marked `/* Re-aim (pdpt-corr): … */`, suite-driven one file per failure;
every tripped last-mod/last-row pin admits `pub mod r_pdpt_corr;` /
`| a-pdpt-corr |` as disjuncts.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib   → GREEN
bash tools/check-abi-freeze.sh                                                                          → PASS
cargo check -p veridian-kernel                                                                          → clean
```
