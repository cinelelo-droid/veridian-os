# REVIEW-PDPT-1 — adversarial review of `a-pdpt-corr`

- **Lane:** pdpt-rev-1 (read-only on production)
- **Branch:** `rev/pdpt-1` off `origin/hoplite/parion-f1e092d0` (314577f7)
- **Under review:** `a-pdpt-corr` (branch `a/pdpt-corr`, commit `e7fd56e8`, merged `e91e73c9`, report `docs/a-pdpt-corr.md`, ledger `| a-pdpt-corr |`)
- **Claims under review:** CARRY 1 (a-mm-corr honest-bound: `map_huge_page` PDPT-PS leaf guard + full walker census) and CARRY 2 (vfs3-rev-1 N-2 abort-posture disposition, documented + pinned).
- **Verdict:** **CLOSE** — the corrective holds at merged truth; one minor pin-coverage gap, closed by this lane's own census. Tally `0c/0M/1m/2n`.

## Tally

0c / 0M / 1m / 2n

## What was independently verified

### CARRY 1 — PDPT-PS leaf arms survive merge-truth

`kernel/src/mm/vmm.rs` at tip, checked by hand (not via the corrective's own pins):

| Site | Descend | Arm | Posture |
|---|---|---|---|
| `setup_direct_map` :523 (`phys_to_ptr::<PageTable>(pd_phys)`) | :518 | `pte_huge(pdpt.entries[pdpt_idx])` → `panic!` | boot path, no `Result` — fail-closed halt, correct ordering (absent-arm alloc :502 → arm :518 → descend :523) |
| `map_page_no_flush` :633 | :630 | `return Err("present 1 GiB PDPT leaf (unsupported)")` | F-MM-1-3 arm, verbatim |
| `map_huge_page` :759 | :756 | same Err text | the corrective's addition — verbatim parity with :631, ordering: fresh-install :748 → arm :756 → descend :759 |
| `unmap_page_no_flush` :834 | :829 | `pte_huge(pdpt_entry)` → clear + `Some(leaf_phys)` | whole-leaf clear, no descend |
| `unmap_page_expect` :918 | :908 | `pte_huge(pdpt_entry)` → phys-match conditional clear | PhysMismatch on base mismatch; shootdown batched on `Unmapped` (:946-954) |
| `reprotect_page_expect` :1006 | :995 | `pte_huge(pdpt_entry)` → phys-match in-place re-flag, `HUGE_PAGE` re-set | W^X gate :971 precedes |
| `translate` :1075 | :1069 | `pte_huge` → leaf base + `checked_add(virt & 0x3FFFFFFF)` | read-only, checked arithmetic |
| `inspect_page` :1148 | :1133 | `pte_huge(pdpte)` → leaf report + `checked_add` | read-only |
| `audit_active_tables_vs_free_list` :1253 | :1248 | `pte_huge(e2)` → skip | leaf never pushed as table frame |
| `destroy_vspace` :1939 (`pd_phys` cast) | :1942 | `pd_entry & PTE_PS_BIT != 0` → `Err` | leaf frame never freed as table |

Descend-shape census at tip: `Self::table_at(PageTable::pte_addr(pdpt` = **7**, `phys_to_ptr::<PageTable>(pd_phys` = **1**, `Self::table_at(pd_phys)` = **1**, `pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable` = **1** — total **10**, matching the corrective's pin counts exactly. PD→PT descends (:845,:931,:1020,:1087,:1174) each carry their own `pte_huge(pd`-level arm first.

**Merge-survival (the named hotspot):** `git diff e7fd56e8 HEAD -- kernel/src/mm/vmm.rs` shows zero changes to any guard line — the mm-rrc chain merge `1963c5ce` (which carries the ECAM/MMIO TLB-shootdown fixes; vmm.rs was touched by `67c6aa59`/`5874822d`/`1963c5ce` post-e91e73c9) kept both corrective arms byte-identical. The `'present 1 GiB PDPT leaf (unsupported)'` string occurs exactly 3× at tip (panic + 2 Err arms).

**W^X on huge leaves:** panic gates at :586 (`map_page`), :716 (`map_huge_page`), :973 (`reprotect`) — `WRITABLE && !NO_EXECUTE` refused on every mint/re-flag path; the direct-map mint :544 carries `NO_EXECUTE`; the 2 MiB→512×4 KiB split arm :636-652 inherits leaf flags minus `HUGE_PAGE` and uses `checked_mul`/`checked_add`.

**Free-side:** unmap callers never free the returned leaf phys as a page table — `unmap_page_expect` is conditional on phys-match; `unmap_page`'s only freeing caller (T6 selftest, `syscall/mod.rs`:7072) frees the leaf base via typed `pmm.free` (refuse-typed, and unreachable for 1 GiB leaves today — see N-2); `destroy_vspace` refuses unowned huge leaves and consults `cap_space.cap_owns_phys` before any free.

**No split-without-shootdown / no double-map:** the only split (`map_page_no_flush` :636-652) replaces a 2 MiB leaf with a PT whose 512 PTEs preserve identical phys+flags — cached leaf translations remain semantically consistent; `map_huge_page` refuses a present PDE (`"2 MiB region already mapped"`); no path mints a PDPT leaf in-tree (reach is latent defense-in-depth, as the corrective itself states honestly).

**Second-level walkers (justification holds):** `svm.rs:843`/`vmx.rs` `ensure_table` carry F-VMM-1-1 `_PS != 0` → `Err` arms. VT-d SLPT walkers (`slpt_leaf`/`slpt_leaf_existing`) descend without a PS arm — justified: `encode_slpt_large_leaf_entry` exists exactly once (`intel_encoding.rs:721`) with **zero callers**, the whole surface is `#[cfg(feature = "iommu-program")]`-gated, and kernel-written dir entries mint only via `encode_slpt_dir_entry`. AMD-Vi identical shape: one `encode_page_dir_entry` mint (NextLevel=level, never 0) + one `encode_page_leaf_entry` leaf mint. The pin asserting mint-freedom keeps this justification load-bearing.

### CARRY 2 — vfs3 abort-posture pin is non-vacuous

`vfs_server/src/main.rs` is **byte-identical** since `e91e73c9` (`git diff` = empty). The LS loop (`D3_VFS_LS`) keeps the per-row `return d3_vfs_err(D3_VFS_ERR_IO)` after `d3_wire_name_ok` fails — verified the loop body is `continue;`-free and the abort comment (`deliberate fail-closed abort` / `ACK past an unservable row` / `skip-and-continue`) is present at :809-812. `r_pdpt_corr`'s `carry2_ls_abort_is_fail_closed` binds comment text + refusal ordering + the `continue;`-free flat slice — each needle is literal source text, so the pin trips on any weakening, a skip-rewrite, or comment deletion. Non-vacuous.

## Findings

### R-PDPT-1-1 (minor): descend census is vmm.rs-scoped, doc claims kernel/src

`carry1_walker_census_all_armed` counts the four descend patterns **inside vmm.rs only** (`vmm.matches(...)`), while the report claims the census covers "every PDPT->PD descend in kernel/src". `kernel/src/mm/mod.rs` already contains a PML4→PDPT dereference (`finalize_identity_teardown`, :277-284 — clears entries, never descends PDPT→PD), proving non-vmm.rs table walks exist. A future PDPT→PD descend written into any other kernel/src file would evade every count. **Reach:** pin-coverage gap only — zero such sites exist today (verified by kernel-wide grep). **Closed by this lane:** `r_pdpt_rev1`'s `kernel_src_pdpt_descend_census` walks all of kernel/src and pins the file set + total descend count.

### R-PDPT-1-2 (note): leaf-phys return is not leaf-aware at free-side callers

`unmap_page*` arms return a huge leaf's base phys to callers that treat it as a 4 KiB frame (`pmm.free(phys, 0)` at `syscall/mod.rs`:7072, T6 selftest). A real 1 GiB leaf would have only its head page reclaimed. **Latent** — nothing mints a PDPT leaf in-tree (the arms are defense-in-depth), and `pmm.free` is refuse-typed.

### R-PDPT-1-3 (note): PT-leaf overwrite is unconditional (preexisting)

`map_page_no_flush`'s final write `pt.entries[pt_idx] = …` overwrites a present 4 KiB leaf unconditionally — the remap semantic predates this corrective and is outside its scope (callers pre-check via `leaf_differs`/the frame door). Similarly the 1 GiB clear on a 4 KiB-granularity unmap API drops a whole 1 GiB region for one VA — consistent with fail-closed posture; unreachable today. Recorded for completeness.

## Gates

Host suite (`RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` from /tmp), `tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel` plus `--features virtio` and `--features bringup-self-tests`. Verbatim tails in `kernel/logs/solo-integration/pdpt-rev-1.cmd.txt`.

## Evidence pinning

`kernel/tests/r01a-host/src/r_pdpt_rev1.rs` pins: both arms verbatim + ordering, the kernel-wide descend census (closing R-PDPT-1-1), arm-before-descend ordering on all 10 sites, destroy_vspace's 3 refuse arms + cap-owns-before-free ordering, W^X triple + NO_EXECUTE huge mints, checked-arithmetic needles, second-level arms + mint-freedom counts, the vfs3 comment/ordering/continue-free posture, and merge-survival counts.
