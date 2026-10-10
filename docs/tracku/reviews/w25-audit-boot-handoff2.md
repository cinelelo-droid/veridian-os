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

## Verdict: 0c / 1M / 1m / 4n

## Findings

| ID | Sev | Finding | Site | Minimal heal |
|----|-----|---------|------|--------------|
| F-BH2-1 | M | `.bss` tail double-ownership: the boot-PT kernel window maps `kernel_size + KERNEL_STACK_SIZE + 64MiB` phys from `deposit_phys`, but only `kernel_pages = ceil(file_len/4096)` pages were claimed and pushed to `reserved_ranges`. kernel.bin carries no `.bss` (objcopy flat image; NOBITS), so the kernel's `.bss` (~2.3 MiB measured: `[PMM init] end phys 0x2c19000` span 0xA19000 vs ~7.9 MiB file) executes BSS-zero at `_start` on phys pages that were never claimed -- CONVENTIONAL -> imported into the PMM free pool while live as kernel `.bss` (double-owned frames), and post-claim loader allocs (initrd/initramfs/stack/PT/boot_info/exit-map, all `MaxAddress`-bounded) may legally land inside the tail and be zeroed before use. Masked while `deposit == 0x200000` by the stale `kernel_phys_range` (F-BH2-2); live on every relocated deposit. | `bootloader/src/main.rs:144` (push covers `kernel_pages*4096` only), `:213-216` (`kernel_pages` from file len), `bootloader/src/paging.rs:75-93` (total_size slack window), `kernel/src/main.rs:1678-1688` (BSS zero), `kernel/src/mm/pmm.rs:407-432` (stale range masks only at 0x200000) | Reserve+claim the whole mapped window (`[deposit, deposit + num_huge_pages*2MiB)`) or make the deposit claim span the full virtual image (file + `.bss`); recompute `kernel_phys_range` from `boot_info.kernel_phys_start` + link span. |
| F-BH2-2 | n | `kernel_phys_range` hardcodes `kernel_start_phys = 0x200000`: under a relocated deposit it reserves a foreign ~10 MiB window the kernel never occupies (over-reserve + false `[PMM init] kernel start phys` log) while doing nothing for the real image. `W25_BOOT_DEPOSIT.md` disclosed the hardcode as cosmetic ("no kernel-side consumer") -- it is consumed by `collect_reservations` as the first reservation. | `kernel/src/mm/pmm.rs:411-425` + `:449` | Derive start/end from `boot_info.kernel_phys_start` + the linker-provided span (or drop once F-BH2-1's claim covers the real window). |
| F-BH2-3 | m | Boot page tables carry `PRESENT\|WRITABLE\|HUGE` on every entry -- identity 4 GiB, kernel higher-half (`.text` included), `pd_extra` phys-0..1GiB window: no `NO_EXECUTE` anywhere. `init_from_current` adopts the boot PML4 as the running kernel CR3 and nothing re-tightens it (`finalize_identity_teardown` clears only identity PDPT[1..3]) -- kernel `.text` stays writable+executable forever and 0..1GiB remains a W+X identity alias (the AP trampoline needs only the 0x8000 page). The kernel's own `map_page_install` would `panic!` on this W+X shape. | `bootloader/src/paging.rs:93-94,103-109` + `kernel/src/mm/mod.rs:275-290` + `kernel/src/mm/vmm.rs:895-900` | NX (bit 63) on every writable mapping; drop WRITABLE on `.text` leaves (needs 4 KiB page-splitting of mixed sections, or accept a writable+NX data window); shrink the kept identity window to the trampoline page. |
| F-BH2-4 | n | `claim_deposit_span` abandons partially-claimed pages on a failed candidate -- claims accumulate into `failed` but claimed pages are never freed and never pushed to `reserved_ranges`; they persist as `LOADER_DATA`/`BootloaderReclaimable` and are withheld forever (bounded ~`kernel_pages` per failed candidate; reachable only on post-scan map drift). | `bootloader/src/main.rs:437-452` | Roll back the candidate's claimed pages with `free_pages` before falling through. |
| F-BH2-5 | n | `MemoryRegionKind::BootloaderReclaimable` is never reclaimed: `collect_reservations` pushes every non-`Usable` region as a reservation and no later pass imports `BOOT_SERVICES_*` pages -- the whole "reclaimable" class is withheld for the kernel's lifetime (bounded by firmware BS_* usage, MiBs-scale). | `kernel/src/mm/pmm.rs:451-458` (+ `shared/src/boot_info.rs:39,125`) | A `reclaim_boot` pass after the direct map is live (e.g. `pmm::reclaim_bootloader_pages`) that imports the `BootloaderReclaimable` windows minus `reserved_ranges`. |
| F-BH2-6 | n | `load_file` preallocates `vec![0u8; file_size]` straight from firmware-reported SFS metadata with no sanity bound -- an inflated/huge size aborts boot (fail-closed alloc OOM) or starves every later loader alloc; same shape for initrd/initramfs. | `bootloader/src/main.rs:571-574` | Bound `file_size` (e.g. `MAX_KERNEL_FILE` sanity cap / streaming read) before preallocating. |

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
  WRITABLE alias + `+64MiB` slack (A-BOOT-1-3), first-match
  RSDP/GOP (A-BOOT-1-4), free=0 wedge neighbor (A-BOOT-1-5),
  0x8000 trampoline + initrd `from_raw_parts` + DMAR RMRR
  (A-BOOT-1-6), `BootInfo` uninit-page `&mut` formation (all fields
  written before read), un-checked `first + len` on the exit-map
  buffer (asserted fail-closed downstream).

## Function coverage (audited / reason)

`main.rs`: `main`, `load_kernel_file`, `load_file`,
`claim_deposit_span`, `map_window_free`, `deposit_census`,
`dump_low_window`, `find_rsdp`, `get_framebuffer_info`,
`PendingReservedSink::push`, drain+conversion loops -- all audited.
`paging.rs`: `alloc_page_table`, `setup_page_tables` -- audited.
`boot_info.rs`: `empty`, `regions`, `add_region`, `add_reserved`,
`is_valid`, `MemoryRegion`/`MemoryRegionKind`/`FramebufferInfo`
contracts -- audited. Kernel traces: `_start` phases,
`mm::init`/`collect_reservations`/`import_region_window`/
`import_above_identity_window`/`verify_reservations`/
`kernel_phys_range`/`setup_direct_map`/`init_from_current`/
`finalize_identity_teardown` -- read-only.

## Limitations

- Boot-time-only paths: corruption reach under F-BH2-1 is
  alloc-order dependent (not an observed crash); `.bss` extent
  measured from `[PMM init]` log span 0xA19000 minus file size, not
  a fresh ELF link (build toolchain not runnable on-box).
- cfg arms not taken on-target were read but not executed
  (host `(0,0)` `kernel_phys_range`, feature-gated HPET window).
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
