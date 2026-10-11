# w25-audit-boot-handoff2 -- record-only deep audit

Lane: `devin/1791660162-w25-audit-boot-handoff2`, frozen base
`518bbb28e76019568d74edc9d7b8cde8e99a052c` (wave1/integration pin at
dispatch; remote tip has since advanced -- divergence is disclosure,
not a rebase trigger). Record-only: zero bytes of
`bootloader/`/`kernel/`/`shared/` production changed.

Production-read scope: `bootloader/src/main.rs` (681 loc),
`bootloader/src/paging.rs` (126), `shared/src/boot_info.rs` (235) --
spine 1,042 lines deep-walked function-by-function. Read-only
supporting traces: `kernel/src/main.rs` (`_start` phases 0..11a,
identity-teardown), `kernel/src/mm/{mod,pmm,vmm}.rs` (BootInfo
consumers: reservation collect, two-phase import, direct map,
finalize). Prior coverage deduped against `AUDIT-REPORT-BOOT-1.md`
(F-BOOT-1-1..12, A-BOOT-1-1..6), `W25_BOOT_DEPOSIT.md` residuals,
F-LD2-1..5 (reserved -- not re-minted), F-INIT-1-*, F-MEM-1-6.

## Verdict: 0c / 1M / 1m / 4n new + 1 reclassification

F-BH2-3 is a reclassification of canonical A-BOOT-1-3
(`AUDIT-REPORT-BOOT-1.md:661-678`) -- not a new finding; counted
separately.

## Findings

| ID | Sev | Finding | Site | Minimal heal |
|----|-----|---------|------|--------------|
| F-BH2-1 | M | The boot-PT kernel window maps `kernel_size + KERNEL_STACK_SIZE + 64MiB` phys from `deposit_phys`, but only `kernel_pages = ceil(file_len/4096)` pages are claimed and pushed to `reserved_ranges` -- the tail of the mapped window past the file image (link `.bss`/alignment, then the +64 MiB slack) is *always* unclaimed+unreserved, by construction. Consequence is conditional, not universal: a tail page becomes allocator-double-owned only when it is (a) firmware-`Usable`/CONVENTIONAL *and* (b) outside the stale `kernel_phys_range` reservation `[0x200000, 0x200000 + link-span)` ([2MiB, 2MiB+span); ~42 MiB on the carrier build, masking the head of the tail at `deposit == 0x200000` plus any relocated overlap of that window). Two consequence classes, both proven construction: tail bytes inside `[__bss_start, __bss_end)` -- only that subrange is BSS-ACTIVE -- are zeroed live at `_start` before `mm::init` and then imported free by `import_region_window` (frames in live use, double-owned); remaining tail bytes (alignment padding + the +64 MiB slack are a mapping alias, not BSS) are still `Usable`-imported free, and any PMM owner of those frames stays writable-aliased inside the adopted boot-PT kernel window -- stray writable alias per allocated frame. `MaxAddress`-bounded loader allocs land self-claimed pages in the tail (LOADER_DATA -> Reserved), which is consistent, not defective. Extent NOT freshly measured: the committed carrier log (`kernel/logs/w25-boot-deposit/carrier-release.host-smp1-m768.log`, frozen 518bbb28) shows deposit 0x1600000 (2326 pages), kernel file 9,526,128 bytes, `kernel start 0x200000 / end 0x2c2f000` -> link span 0x2a2f000 (~42.18 MiB, `__kernel_end` incl. `.bss`), i.e. ~33 MiB of file-vs-link tail *on that build* (alignment included); log spans differ across artifacts, so the precise current `.bss` is unmeasured. | `bootloader/src/main.rs:144` (push covers `kernel_pages*4096` only), `:213-216` (`kernel_pages` from file len), `bootloader/src/paging.rs:75-93` (total_size slack window), `kernel/src/main.rs:1678-1688` (BSS zero), `kernel/src/mm/pmm.rs:407-432` (stale range masks a window below 44 MiB only) | Reserve+claim the whole mapped window (`[deposit, deposit + num_huge_pages*2MiB)`) or make the deposit claim span the full virtual image (file + `.bss`); recompute `kernel_phys_range` from `boot_info.kernel_phys_start` + link span. |
| F-BH2-2 | n | `kernel_phys_range` hardcodes `kernel_start_phys = 0x200000`: the reservation is `[0x200000, 0x200000 + link-span)` (end = `__kernel_end - KERNEL_VMA + 0x200000` page-ceil; ~42.18 MiB on the carrier build), so under a relocated deposit it does not "reserve nothing" nor a foreign window the kernel never touches -- it produces a *surplus/deficit* vs the real base: bytes inside `[2MiB, 2MiB+span)` the relocated kernel does not occupy are withheld (surplus incl. a possible partial overlap of the real image when deposit < 2MiB+span, i.e. it CAN reserve real image bytes), while image bytes past `2MiB+span` or below `2MiB` go unreserved (deficit feeding F-BH2-1) -- plus a false `[PMM init] kernel start phys` log. `W25_BOOT_DEPOSIT.md` disclosed the hardcode as cosmetic ("no kernel-side consumer") -- it is consumed by `collect_reservations` as the first reservation. | `kernel/src/mm/pmm.rs:411-425` + `:449` | Derive start/end from `boot_info.kernel_phys_start` + the linker-provided span (or drop once F-BH2-1's claim covers the real window). |
| F-BH2-3 | (m) | **Reclassification of canonical A-BOOT-1-3** (`AUDIT-REPORT-BOOT-1.md:661-678`) -- not a new finding. The prior note already records: boot-table *leaf* PTEs carry `PRESENT\|WRITABLE\|HUGE_PAGE` (upper-level entries are `WRITABLE` without `HUGE`), no `NO_EXECUTE` anywhere, the `pd_extra` phys-0..1GiB writable alias, `PT_FRAMES` 24-slot stash, `num_huge_pages.min(512)` cap, +64 MiB slack. This lane's added fact (kernel-adoption context only): `init_from_current` adopts the boot PML4 as the running CR3 and nothing re-tightens it (`finalize_identity_teardown` clears only identity PDPT[1..3]), so kernel `.text` stays writable+executable forever and the kernel's own `map_page_install` would `panic!` on that W+X shape (vmm.rs:895-900). Tracked under A-BOOT-1-3; ledger row kept as a dedup receipt. | `bootloader/src/paging.rs:93-94,103-109` + `kernel/src/mm/mod.rs:275-290` + `kernel/src/mm/vmm.rs:895-900` | NX (bit 63) on writable mappings; drop WRITABLE on `.text` leaves; shrink the kept identity window to the trampoline page. |
| F-BH2-4 | n | `claim_deposit_span` leaks a failed candidate's already-claimed pages: on `allocate_pages` failure it pushes the *failing* phys into `failed` and falls through, but the pages claimed earlier for that candidate are never `free_pages`'d and never pushed to `reserved_ranges`. They remain firmware `LOADER_DATA`, which the exit-map conversion maps to `MemoryRegionKind::Reserved` (`main.rs:349-357`), so they are withheld from the PMM forever (bounded ~`kernel_pages` per failed candidate; reachable only on scan->alloc drift). | `bootloader/src/main.rs:437-452` | Roll back the candidate's claimed pages with `free_pages` before falling through. |
| F-BH2-5 | n | `MemoryRegionKind::BootloaderReclaimable` is never reclaimed: `collect_reservations` pushes every non-`Usable` region as a reservation and no later pass imports `BOOT_SERVICES_*` pages -- the whole "reclaimable" class (incl. the `BOOT_SERVICES_CODE` handoff-stub page) is withheld for the kernel's lifetime (bounded by firmware BS_* usage, MiBs-scale). | `kernel/src/mm/pmm.rs:451-458` (+ `shared/src/boot_info.rs:39,125`) | A `reclaim_boot` pass after the direct map is live (e.g. `pmm::reclaim_bootloader_pages`) that imports the `BootloaderReclaimable` windows minus `reserved_ranges`. |
| F-BH2-6 | n | `load_file` preallocates `vec![0u8; file_size]` straight from firmware-reported SFS metadata with no sanity bound -- an inflated/huge size aborts boot (fail-closed alloc OOM) or starves every later loader alloc; same shape for initrd/initramfs. | `bootloader/src/main.rs:571-574` | Bound `file_size` (e.g. `MAX_KERNEL_FILE` sanity cap / streaming read) before preallocating. |
| F-BH2-7 | m | `&mut BootInfo` is formed over uninitialized LOADER_DATA pages: `let boot_info = unsafe { &mut *(boot_info_phys as *mut BootInfo) }` (:283) points a live reference at firmware-recycled bytes -- no zeroing. `BootInfo` contains validity-invariant fields (enum `MemoryRegionKind`/`PixelFormat` `repr(u32)` discriminants inside `MemoryMap.entries`/`framebuffer`, `Option<FramebufferInfo>`/`Option<u64>` tags): arbitrary bytes are invalid values, so the reference formation alone is UB per the `MaybeUninit` contract (field-by-field init through `&raw mut` then `assume_init_mut`, or zero the pages first). Producer-side construction defect, independent of firmware correctness -- distinct from deferred F-BOOT-1-10 (foreign-writer ABI handshake). All listed fields are written before kernel reads them, and `reserved_count` is zeroed before `add_reserved`, but those writes post-date the already-UB `&mut`. | `bootloader/src/main.rs:283-306` + `shared/src/boot_info.rs:15-50,95-170` | Init via `MaybeUninit<BootInfo>`/`addr_of_mut!` field-by-field (or `write_bytes` zero + `unsafe`) before forming the reference; match the loader's own `HANDOFF_STUB` `copy_nonoverlapping` posture. |

## Honest negatives (verified-clean surfaces)

- UEFI map conversion is fail-closed everywhere it counted:
  `entry_count < MAX_MEMORY_MAP_ENTRIES` assert (:361-362,
  F-BOOT-1-5 healed), `add_region` in-bounds assert (boot_info.rs:84),
  `add_reserved` capacity/inversion asserts (drain :297-307 +
  exit-map :336-340), `PendingReservedSink` panic on the 25th push
  (:79-95, F-INIT-1-2). Exit-map reserve is `saturating_sub` +
  mask-aligned and asserted (:331-340).
- `regions()` clamps `entry_count` (boot_info.rs:76-79); `is_valid`
  checks magic, both counts, kernel/stack nonzero, initrd/initramfs
  Option pairing, and the full fb contract (:200-225, F-BOOT-1-7 +
  F-INIT-1-3 healed). Remaining unchecked values
  (`kernel_phys_start` provenance, kind discriminants, initrd phys
  bounds) sit under deferred-handshake F-BOOT-1-10 and reserved
  F-LD2-1/-3 -- not re-minted.
- `load_file` iterates ALL SFS handles (F-BOOT-1-9 healed) and honors
  short reads via `truncate` (:571-580, F-BOOT-1-8 healed); the open
  chain is `open_protocol_exclusive` -> `open_volume` -> open ->
  `into_regular_file` -> `get_info` -> read.
- `claim_deposit_span`'s selection is verified, not trusted:
  `map_window_free` requires every page inside CONVENTIONAL
  descriptors (:458-473), then every page is claimed with
  `AllocateType::Address` and the failures are fed to
  `deposit_census`/`dump_low_window` on the None path (F-BOOT-1-4
  healed).
- `setup_page_tables` zeroes every allocated table frame
  (`write_bytes`, paging.rs:49-51), stashes frames in `PT_FRAMES`
  (<=24, pushed to reserved_ranges), and the handoff stub runs from a
  claimed `MaxAddress(0xF_FFFF)` `BOOT_SERVICES_CODE` page
  (F-BOOT-1-2 healed); `call {stub}`/Win64 regs line up with the
  stub's `mov cr3,rcx; mov rsp,rdx; mov rdi,r8; jmp r9`.
- Kernel side: `collect_reservations` sorts + de-no-ops + fail-loud
  cap 512 with `checked_add` region ends (F-INIT-1-3); overlapping
  `Usable` regions are rejected (F-BOOT-1-6 healed);
  `verify_reservations` panics on `Err` and is re-run after phase-2;
  `phys_to_ptr` gates identity vs direct-map arms (F-BOOT-1-3);
  `DIRECT_MAP_PHYS_EXTENT` bounds phys-slice readers (F-BOOT-1-11);
  `finalize_identity_teardown` keeps PDPT[0] only; the `BOOT_INFO`
  direct-map alias is formed early but first-dereferenced after the
  map is live.
- Firmware-trust boundary (not minted): `desc.page_count*4096`
  unchecked (A-BOOT-1-1), `num_huge_pages.min(512)` + `pd_extra`
  WRITABLE alias + `+64MiB` slack + leaf `WRITABLE`-no-NX
  (A-BOOT-1-3, see F-BH2-3 dedup), first-match RSDP/GOP
  (A-BOOT-1-4), free=0 wedge neighbor (A-BOOT-1-5), 0x8000
  trampoline + initrd `from_raw_parts` + DMAR RMRR (A-BOOT-1-6),
  un-checked `first + len` on the exit-map buffer (asserted
  fail-closed downstream).

## Function coverage matrix

| Function (site) | Proof sites | Invariant / contract | Disposition | cfg notes |
|-----------------|-------------|----------------------|-------------|-----------|
| `main` (:98-345) | :144,:173,:182,:197,:210,:226,:231,:245,:257,:271,:276,:283,:288,:292,:297,:329,:349 | staged allocs -> deposit -> PT -> BootInfo -> EBS -> conversion | audited; F-BH2-1/4/7 sites | `--` |
| `load_kernel_file` (:542), `load_file` (:550) | :571-580 `vec![0u8; file_size]` + `truncate` | bounded read? none today | audited; F-BH2-6 site | `--` |
| `claim_deposit_span` (:410) | :412,:421,:437-452 | claim-or-drift; verified not trusted | audited; F-BH2-4 site | `--` |
| `map_window_free` (:458) | :462-473 | every page inside CONVENTIONAL | audited clean | `--` |
| `deposit_census` (:483), `dump_low_window` (:522) | :483-540 (census/dump helpers; `:550` `for handle in handles.iter()` is `load_file` SFS code, not diagnostic) | diagnosis on the claim-None path | audited clean | `--` |
| `find_rsdp` (:663), `get_framebuffer_info` (:587) | first-match GUID/GOP | first-match lottery | audited; A-BOOT-1-4 | `--` |
| `PendingReservedSink::push` (:79-95) | :144,:276,:286 | bounded 24 + panic 25th | audited; F-INIT-1-2 | `--` |
| conversion loops (:345-365) | :349-357 kind table | fail-closed asserts | audited; kind map feeds F-BH2-4/5 | `--` |
| `alloc_page_table` (:19), `table_at` (:51), `setup_page_tables` (:60) | :46 `write_bytes`, :75-93,:100-109 | zeroed frames; window sizing; `&mut [u64;512]` cast | audited; F-BH2-1/3 sites | `--` |
| `MemoryMap::empty` (:59), `FramebufferInfo` (:95-115), `PendingReservedSink` (:75-96) | boot_info.rs:59-95; main.rs:75-96 | const-empty map; fb contract fields; bounded sink + panic-25 | audited clean | `--` |
| `boot_info.rs` `empty`/`regions`/`add_region`/`add_reserved`/`is_valid` | :76-84,:200-225 | clamps + asserts | audited clean | `--` |
| `_start` + `mm::init` + `collect_reservations` + `import_*` + `verify_reservations` + `kernel_phys_range` + `setup_direct_map` + `init_from_current` + `finalize_identity_teardown` (kernel) | pmm.rs:407-458,:568,:648; vmm.rs:850-900 | reservation/import/teardown | read-only traces; F-BH2-1/2/5 consumer sites | identity vs direct-map arms gated by `phys_to_ptr` |

## Limitations

- Boot-time-only paths: F-BH2-1 corruption reach is alloc-order
  dependent (no observed crash); the `.bss`/tail extent is inferred
  from the committed carrier log of a *different* build
  (deposit 0x1600000, file 9,526,128, end 0x2c2f000 -> ~33 MiB
  file-vs-link tail incl. alignment) -- not a fresh ELF link
  (toolchain not runnable on-box); the precise current `.bss`
  remains unmeasured.
- cfg arms not taken on-target were read but not executed
  (host `(0,0)` `kernel_phys_range`, feature-gated HPET window).
- Defect pins assert *healed shapes lexically* (presence/absence of
  corrected literals), not dynamic proofs; their contracts are
  stated per-test in the pin.
- Firmware is a trust anchor per F-BOOT-1-10's deferred handshake;
  crafted-map attacks are out of scope by design and recorded as
  that class.

## Gates

Suite: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test
--manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
+ `--lib r_w25_audit_boot_handoff2`; `rustfmt --edition 2021
--check` on the pin; `bash tools/check-abi-freeze.sh`; paired
base/head failed-name `comm`. Expected-reds: `defect_bh2_*` while
OPEN -- counted separately in the sidecar.
