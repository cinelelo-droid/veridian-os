# AUDIT-REPORT-BOOT-1 — the thirteenth external adversarial audit cycle

**Lane:** `audit/boot-1` (audit-boot-1). Audited tree `871e1711` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_boot_audit1.rs`, the README tally row,
the `| audit-boot-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH cycles.

**Verdict:** `findings-filed` — **1c/2M/6m/3n** — F-BOOT-1-1..12 plus
notes A-BOOT-1-1..6. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| UEFI bootloader core — filesystem/kernel-image load, GOP capture, handoff allocations (initrd/initramfs/stack/BootInfo), reserved-range drain, memory-map snapshot + kind conversion, CR3/RSP/entry switch | `bootloader/src/main.rs` (`main`, `load_file`/`load_kernel_file`, `get_framebuffer_info`, `find_rsdp`, `PendingReservedSink`), `bootloader/Cargo.toml` (uefi 0.33) | `findings-filed` — F-BOOT-1-2, F-BOOT-1-4, F-BOOT-1-5, F-BOOT-1-7, F-BOOT-1-8, F-BOOT-1-9; A-BOOT-1-1, A-BOOT-1-4 |
| boot page-table builder — identity 4 GiB PD/PDPT, higher-half kernel window, extra heap window, PT-frame stash | `bootloader/src/paging.rs` (`alloc_page_table`, `table_at`, `setup_page_tables`, `PT_FRAMES`/`PT_FRAME_COUNT`) | `findings-filed` — F-BOOT-1-2 (unbounded AnyPages), F-BOOT-1-2 (loader-image identity window); A-BOOT-1-3 |
| BootInfo contract — struct layout, magic, memory-map projection, reserved_ranges, framebuffer descriptor | `shared/src/boot_info.rs` (`BootInfo`, `MemoryMap`/`MemoryRegion`/`MemoryRegionKind`, `FramebufferInfo`/`PixelFormat`, `regions`, `add_region`, `add_reserved`, `is_valid`) | `findings-filed` — F-BOOT-1-10, F-BOOT-1-12 |
| early kernel entry — `_start` boot-info validation, identity-pointer lifetime, stack switch, Phase-11a/Phase-14 contract reads | `kernel/src/main.rs` (`_start`, `BOOT_INFO`, `run_phase11a_probe`, Phase-14 initrd/initramfs) | `findings-filed` — F-BOOT-1-1 |
| memory init chain — PMM region import/clipping/free lists, verify_reservations, direct-map build, step-4.5 identity teardown, MMIO+fb mapping, total-physical bound | `kernel/src/mm/mod.rs` (`init`, `calculate_total_physical`), `kernel/src/mm/pmm.rs` (`phys_to_ptr`, `init_with_reservations`, `add_region`, `push_free`/`pop_free`, `verify_reservations`, `free_list_contains`, `finalize_detector`), `kernel/src/mm/vmm.rs` (`init_from_current`, `setup_direct_map`, `map_page_no_flush`) | `findings-filed` — F-BOOT-1-1, F-BOOT-1-3, F-BOOT-1-6; A-BOOT-1-5 |
| framebuffer console — pre-direct-map identity writes, stride math, direct-map switch | `kernel/src/framebuffer.rs` (`FramebufferConsole::new`, `clear`, `draw_glyph`, `scroll_up`, `enable_direct_map`) | `findings-filed` — F-BOOT-1-7 |
| SMP trampoline + AP handoff — 0x8000 payload copy, AP stack/CR3 payload, mmap conflict surface | `kernel/src/arch/x86_64/smp.rs` (trampoline copy :918-925, `ap_bootstrap_payload`, AP stack provisioning :984-985, payload_ptr :1018-1019) | `conformant` — the 0x8000 page can never be PMM-imported (the PMM's 1 MiB floor rejects every sub-1 MiB region fragment); A-BOOT-1-6 records the absence of an explicit map consult |
| ACPI handoff consumption — RSDP/sdt discovery, `phys_slice` bound | `kernel/src/acpi/{mod,rsdp,sdt,dmar}.rs` (`find`/`probe`/`discover_tables`/`phys_slice`/`parse_rmrr`) | `findings-filed` — F-BOOT-1-11; A-BOOT-1-6 |

## B. Surface dispositions

- **UEFI bootloader core** — the happy path is tidy: file open →
  `FileInfo` size → `alloc::vec![0u8; file_size]` → `read`; the
  `[guard][stack]` block is one contiguous LOADER_DATA allocation so
  underflow lands on dead loader pages (`main.rs:155-166`); every
  handoff allocation is pushed through `PENDING_RESERVED` and the
  drain asserts fail-closed on `add_reserved` overflow
  (`main.rs:197-215`) — that part of the contract is disciplined.
  The defects are in the parts nobody bounded: `AllocateType::AnyPages`
  has no ceiling anywhere (F-BOOT-1-2), the kernel image is written to
  an unclaimed physical range before the later allocations
  (F-BOOT-1-4), the map conversion silently truncates at the 256-entry
  cap (F-BOOT-1-5), `load_file` discards the read count (F-BOOT-1-8),
  and the filesystem handle is picked by `locate_handle_buffer(...)`
  `.first()` rather than the image's own FS (F-BOOT-1-9). GOP capture
  hardcodes `bytes_per_pixel: 4` and collapses PixelBitmask/BltOnly to
  `PixelFormat::Bgr` (`main.rs:341-356`) — half of the fb finding
  (F-BOOT-1-7).
- **Boot page-table builder** — 4 GiB of identity huge pages plus a
  higher-half window for the kernel image; `pml4[511]` → pdpt_idx 480
  covers `KERNEL_VIRT_BASE`; `table_at` derefs freshly allocated PT
  frames *by physical address under firmware page tables* — legal only
  because UEFI maps the bootloader's address space identity-ish and the
  frames are LOADER_DATA. Two silent caps live here
  (`PT_FRAMES` 24-slot stash, `num_huge_pages.min(512)`) and one extra
  writable 1 GiB alias of phys 0..1 GiB parked at `pdpt_idx + 1` —
  all recorded in A-BOOT-1-3; the AnyPages bound is F-BOOT-1-2.
- **BootInfo contract** — `repr(C)` throughout, `regions()` clamps
  `entry_count` (`boot_info.rs:76-79`), `add_region` asserts on
  overflow (:84), `add_reserved` returns false when full (:168-176)
  and the bootloader honors it fail-closed. The handshake itself is a
  single 64-bit magic (`is_valid()` at :184-186) — no version, no
  length, no checksum; `MemoryRegionKind`/`PixelFormat`/`Option`
  discriminants are trusted verbatim across the FFI line
  (F-BOOT-1-10) and the `stride` field's doc claims bytes while both
  sides carry pixels (F-BOOT-1-12).
- **Early kernel entry** — `_start` stores `boot_info +
  DIRECT_MAP_OFFSET` into `BOOT_INFO` (`main.rs:1283-1285`) but then
  keeps dereferencing the *identity* `boot_info` parameter all the way
  through Phase 14 (`is_valid` :1295, `framebuffer` :1308,
  `memory_map` :1328, `mm::init` :1352, `run_phase11a_probe` :1380,
  `initrd_start` :1446, `initramfs_*` :1462/:1512). The stack switch
  (`add rsp/rbp, DIRECT_MAP_OFFSET` :1357-1365) runs only *after*
  `mm::init` returns — but `mm::init` clears identity PDPTs 1-3
  *inside* itself (`mm/mod.rs:203-205`). The union is F-BOOT-1-1: the
  kernel saws off the limb it is standing on.
- **Memory init chain** — the reservation story is the strongest part
  of the surface: stack+initrd+initramfs+`reserved_ranges` assembled
  into a sorted 32-slot caller list with a fail-closed capacity assert
  (`mm/mod.rs:73-135`), the PMM clips every Usable region against it
  and non-Usable map labels are pushed as additional reservations
  (`pmm.rs:284-324` — defense in depth), the live-stack fallback
  carries the F-MEM-1-6 three-window fix (:89-112, verified intact).
  The failure modes are: the self-test's Err arm only logs
  (`mm/mod.rs:137-140` — fail-open tripwire, F-BOOT-1-6), there is no
  overlap/disjoint check on imported regions (F-BOOT-1-6), and every
  pre-direct-map frame deref assumes the 4 GiB identity window covers
  all managed memory (F-BOOT-1-3). `calculate_total_physical`
  (:305-327) rounds the map to whole GiB — conformant as a bound.
- **Framebuffer console** — `new()` binds `fb_ptr =
  info.address as *mut u32` and `clear()`s immediately under the
  identity map (`framebuffer.rs:117-135`); every write is
  `y * stride + x` pixels with no `info.size` bound check
  (:138-222); `enable_direct_map` retargets via unchecked
  `address + DIRECT_MAP_OFFSET` (:273-277). The aperture is mapped
  page-exact in `mm/mod.rs:173-187` — but `size` is trusted, never
  cross-checked against `stride * height * bpp`. F-BOOT-1-7.
- **SMP trampoline** — `0x8000` is written via the direct map
  (`smp.rs:918-925`), the payload's 16-bit asm hardcodes the same
  0x8000-relative offsets (:71-139), and the PMM's 1 MiB floor
  (`pmm.rs:348` `region.start < 0x10_0000`) guarantees the trampoline
  page can never be imported or handed out — the conflict class the
  commission asked about is structurally dead. The write itself has
  no map consult (A-BOOT-1-6). AP stacks are `KERNEL_STACKS` BSS tops
  (:984-985) — inside the kernel image reservation — conformant.
- **ACPI handoff consumption** — `rsdp::find` takes the BootInfo
  pointer, validates signature + OEM checksum + bounds-bounded table
  length (`rsdp.rs:19-49`); `phys_slice` goes through
  `checked_add(DIRECT_MAP_OFFSET)` (`acpi/mod.rs:213-222`) so the
  arithmetic is honest — but nothing checks the physical address is
  *inside the mapped span* (F-BOOT-1-11). DMAR RMRRs parse and feed
  the deny-coverage consult at the cap layer (`dmar.rs`, `cap/space.rs`
  `rmrr_covers`) — the PMM never cross-checks RMRR windows against
  Usable regions it imports; recorded under A-BOOT-1-6 as a
  defense-in-depth note rather than a live defect.

## Findings

#### F-BOOT-1-1 (c) — the kernel unmaps its own live stack and the identity `boot_info` pointer mid-init: `mm::init` step-4.5 clears PDPTs 1–3 while `_start` is still running on the identity-mapped boot stack, and the `add rsp` switch plus three later `boot_info` derefs only happen after

**surface:** `kernel/src/mm/mod.rs:189-207` (step-4.5 teardown),
`kernel/src/main.rs:1352` (`mm::init` call) vs `:1357-1365` (the
`add rsp`/`add rbp` conversion), `:1380` (`run_phase11a_probe`),
`:1446`/`:1462`/`:1512` (Phase-14 `boot_info` reads)

**stream:** early kernel entry + memory init chain

**reach:** every boot on a machine whose boot-time allocations land
at ≥1 GiB physical — i.e. any machine with more than ~1 GiB RAM,
because UEFI `AllocatePages(AnyPages)` allocates top-down
(`bootloader/src/main.rs:162`, `:184`). The commissioned TCG rigs
default to 256 MiB (`tools/run-*-tcg.sh --memory` default 256), so
the entire evidence corpus silently satisfies the bound and the
defect is invisible there — it is the normal case for real hardware,
not an edge.

**bound analysis:** the bootloader hands the kernel three
identity-mapped physical pointers: `rsp = stack_top`, `rdi =
boot_info_phys`, plus its own return/IP stream under `pml4[0]`
(`main.rs:274-290`, comment at :278-279 states the 4 GiB assumption).
The kernel stores a *direct-map* alias into `BOOT_INFO`
(`main.rs:1283-1285`) but never uses it in `_start` — the parameter
stays an identity pointer for the rest of the function
(`:1295`, `:1308`, `:1328`, `:1352`, `:1380`, `:1446`, `:1462`,
`:1512`). Inside `mm::init`, step 4.5 writes `pdpt.entries[1] = 0;`
`[2] = 0;` `[3] = 0;` (`mm/mod.rs:203-205`), shrinking identity
coverage to [0, 1 GiB) — while the call still returns on the
identity stack and the caller then dereferences `boot_info` through
identity at Phase-11a and Phase-14. So:

- stack phys ∈ [1 GiB, 4 GiB): the *first* stack touch after the
  clear — the `ret` sequence inside `init()`/`_start` or any spill —
  hits an unmapped VA → #PF inside `mm::init` or immediately after;
- stack < 1 GiB but BootInfo ≥ 1 GiB: init completes, then
  `run_phase11a_probe`'s `boot_info.rsdp_address` read
  (`acpi/rsdp.rs:19-29`) or Phase-14's `boot_info.initrd_start`
  (:1446) faults — later, quieter, equally fatal;
- ≥4 GiB placements never reach this code at all (F-BOOT-1-2's
  entry window).

There is no `invlpg`/TLB shootdown after the clears either — the code
relies on the fact that nothing has TLB-cached those entries yet on
this CPU; correct on the BSP only by accident of no-access-yet, and
still wrong because *future* accesses to the live stack will miss.

**severity + trigger sketch:** **critical.** A single `qemu -m 2G`
(or any ≥1.5 GiB memory map where OVMF top-down allocation lands the
stack block ≥1 GiB) turns a working boot into a guaranteed mid-init
#PF with no diagnostic. Mechanism is architectural — same page-walk
semantics under TCG — so the defect is a universal boot-blocker
masked only by the test rig's small RAM, not a timing edge.

**owner suggestion:** do the identity teardown only after the stack
and all remaining `boot_info` derefs are on the direct map — e.g.
switch `rsp`/`rbp` immediately after `setup_direct_map` (inside
`mm::init`, before step 4.5) and rebind `_start`'s `boot_info` to the
`BOOT_INFO` direct-map alias before Phase-11a; or defer clearing
PDPTs 1–3 to a point after Phase-14 reads. Ordering first, then
bound the allocations (F-BOOT-1-2). Audit lane does not fix.

#### F-BOOT-1-2 (M) — every handoff-critical allocation uses `AllocateType::AnyPages` with no `MaxAddress` bound, and the `mov cr3`→`mov rsp`→`jmp` switch assumes everything touched lives inside the 4 GiB identity window — including the bootloader's own executing image

**surface:** `bootloader/src/main.rs:111` (initrd), `:131`
(initramfs), `:162` (stack+guard block), `:184` (BootInfo),
`bootloader/src/paging.rs:20` (page-table frames), `:240-249`
(exit-map buffer — same allocator), `:274-290` (the switch)

**stream:** UEFI bootloader core + boot page-table builder

**reach:** any firmware allocation service that places pages above
4 GiB (or the execution image above 4 GiB) — every machine with RAM
extending past the 4 GiB line, which includes essentially all
contemporary hardware; on >1 GiB machines it compounds with
F-BOOT-1-1.

**bound analysis:** the handoff's correctness conditions are never
stated to the allocator: `AllocateType::AnyPages` lets UEFI return
any free page in the map. The switch sequence loads `cr3` with the
hand-built `pml4` (which identity-maps only 0–4 GiB, `paging.rs:56-69`),
then `mov rsp, stack_top` and `mov rdi, boot_info_phys` and `jmp
KERNEL_VIRT_BASE` (`main.rs:275-289` — the inline comment itself
asserts "accessible via the identity mapping (first 4 GiB)"). On a
>4 GiB machine OVMF-style top-down allocation routinely puts the
stack block, BootInfo frame, PT frames and the initrd/initramfs
payloads *above* the window — the `mov rsp` itself faults before the
jump. Additionally the bootloader executes the `mov cr3`→`jmp`
sequence under its *own* UEFI-loaded image, which the boot manager
may also have placed above 4 GiB — the new tables unmap its own
instruction stream between `mov cr3` and the jump landing. All of
this persists even after F-BOOT-1-1's ordering fix: the kernel can
only ever consume phys addresses the map it just built can see.

**severity + trigger sketch:** **major.** Guaranteed non-boot on
any firmware layout where the handoff objects or the loader image
land ≥4 GiB — silent (the fault happens before any kernel console
exists; the serial line is a kernel device). Trigger: `qemu -m 8G`.

**owner suggestion:** bound every handoff object:
`AllocateType::MaxAddress` (or `AtAddress` + claim) with a ceiling
matching what the kernel's entry path actually maps (4 GiB today —
and `alloc_page_table`/`get_framebuffer_info`-adjacent buffers the
same); for the loader-image problem, copy a tiny handoff stub +
`pml4`/`stack`/`boot_info` registers to a claimed <4 GiB page and
execute the `mov cr3` sequence from there. Audit lane does not fix.

#### F-BOOT-1-3 (M) — the PMM imports Usable regions ≥4 GiB and writes free-block headers into them via `phys_to_ptr`'s identity arm; `setup_direct_map` derefs the PML4 and zeroes PMM-allocated table frames the same way — managed memory is assumed below the identity window

**surface:** `kernel/src/mm/pmm.rs:185-192` (`phys_to_ptr` identity
arm pre-`DIRECT_MAP_READY`), `:536-543` (`push_free` writes
`(*block).next` into the free frame's own memory), `:502-523`
(`free_list_contains`), `:457-497` (`verify_reservations` walk),
`:348-391` (region clip loop); `kernel/src/mm/vmm.rs:343`
(`self.pml4_phys.as_u64() as *mut PageTable` identity deref),
`:367-368`/`:383-384` (`write_bytes` on PMM-allocated `pdpt`/`pd`
frames via `as_u64() as *mut u8`), `:374`/`:389` (identity derefs of
those tables)

**stream:** memory init chain

**reach:** any machine whose memory map contains Usable regions at
or above 4 GiB — again the ordinary case for ≥4 GiB RAM machines;
firmware page-table frames are bootloader allocations, so this
composes with F-BOOT-1-2's placement lottery.

**bound analysis:** `init_with_reservations` clips each Usable
region and calls `add_region`→`push_free`, which writes the
`FreeBlock` header *into the free frame itself* through
`phys_to_ptr` — which takes the `phys as *mut T` identity arm until
`set_direct_map_ready` fires (`pmm.rs:69-74`). The window covers
0–4 GiB only, so a Usable run above 4 GiB faults inside the very
loop that is meant to ingest it (or silently corrupts, if the page
is aliased). Immediately after, `setup_direct_map` — the code that
*builds* the map that would make >4 GiB reachable — derefs the
current PML4 and the PMM-allocated PDPT/PD frames through identity
pointers (`vmm.rs:343`, `:367`, `:374`, `:383`, `:389`); if the
bootloader's PT frames or the new PMM allocations sit ≥4 GiB, the
map never finishes building. Even `verify_reservations` and
`free_list_contains` — called pre-ready (`mm/mod.rs:136-140`,
pre-`set_direct_map_ready` at `:225`) — walk list nodes identity-side,
so the *checker* faults on the same addresses it is trying to audit.

**severity + trigger sketch:** **major.** >4 GiB of installed RAM →
deterministic #PF inside PMM init or direct-map construction, before
any diagnostic facility exists. Same mechanism as F-BOOT-1-2 but on
the kernel's managed side — the fix differs (see below), so it is
filed separately.

**owner suggestion:** two-phase import — ingest only the sub-4 GiB
window before the direct map exists (regions above it deferred to a
second `add_region` pass after `set_direct_map_ready`), or make
`phys_to_ptr` self-consistent by bringing the direct map up *before*
the free lists are populated; `setup_direct_map` should deref
already-built tables via the direct map as it grows, not via
identity. Audit lane does not fix.

#### F-BOOT-1-4 (m) — the kernel image is copied by a raw `ptr::copy_nonoverlapping` to physical 0x200000 *without claiming that range in the UEFI map* — every later `allocate_pages` call may legally return overlapping frames

**surface:** `bootloader/src/main.rs:87-90` (the copy), `:111`,
`:131`, `:162`, `:184`, `paging.rs:20` (the later allocations)

**stream:** UEFI bootloader core

**reach:** any firmware allocator whose free-list order returns a
fragment covering [2 MiB, 2 MiB + `kernel_size`) for a later request —
legal behavior under the UEFI spec since the range was never claimed
(the map still calls it free — typically `BOOT_SERVICES_*` or
`CONVENTIONAL`).

**bound analysis:** `KERNEL_PHYS_LOAD` is a fixed constant
(`main.rs:33`, mirrored by `KERNEL_LMA` in `kernel/linker.ld`) and
the kernel is deposited there by a raw write at :87-90. From the
firmware's point of view nothing happened — no `AllocatePages`
records the range. The initrd, initramfs, stack block, BootInfo and
all PT frames are allocated *after* the copy; any of them may
legally land on it, and the subsequent `copy_nonoverlapping` calls
(:115, `:135`) or PT `write_bytes` (`paging.rs:33`) then overwrite
live kernel image bytes. The image itself sits in the kernel
reservation the kernel-side PMM derives from the linker symbol
(`pmm.rs:258-274`), so the *end state* is consistent — the hazard
window is the bootloader-side write ordering. OVMF's top-down
allocation makes this unlikely on small RAM but it is a spec-level
violation, not a timing edge: nothing in the contract protects it.

**severity + trigger sketch:** **minor.** Requires a firmware
allocator that hands back a low fragment (OVMF top-down rarely does
on ≤4 GiB maps; netboot/mixed-memory firmwares differ). Silent
kernel-image corruption on the way to entry — a garbage tail or a
fault on a rewritten instruction, with no diagnostic anywhere.

**owner suggestion:** claim the range:
`allocate_pages(AllocateType::Address(0x200000), LOADER_DATA, pages)`
(fail-loud if unavailable) *before* writing, or place the kernel via
an allocated buffer and stop relying on a fixed physical address —
the page tables are built from `kernel_phys` anyway. Audit lane does not fix.

#### F-BOOT-1-5 (m) — the UEFI→`MemoryMap` conversion silently truncates at the 256-entry cap (`if entry_count < MAX` guard skips the tail) while its sibling `add_reserved` asserts fail-closed — a fragmented map loses its tail regions without any signal

**surface:** `bootloader/src/main.rs:264-269` (the guard +
`add_region` call), `shared/src/boot_info.rs:10`
(`MAX_MEMORY_MAP_ENTRIES = 256`), `:82-87` (`add_region`'s assert —
unreachable because the caller pre-guards)

**stream:** UEFI bootloader core + BootInfo contract

**reach:** any firmware returning more than 256 memory descriptors —
fragmented maps, many-device servers, heavily-carved reservation
layouts. Real machines cross this routinely.

**bound analysis:** `for desc in memory_map.entries()` projects each
descriptor to a `MemoryRegion`, but the `if entry_count <
MAX_MEMORY_MAP_ENTRIES as u32` guard at :264 makes overflow silent:
the tail descriptors are simply never imported — the kernel gets a
correctly-shaped but *truncated* map, reports "Total usable RAM"
from the prefix (`main.rs:1330-1334`), and the PMM never sees the
dropped regions. The `add_region` assert at `boot_info.rs:84` is
dead code by construction — the caller never lets it fire. This is
the exact opposite discipline from the reserved-ranges drain ten
lines above (`main.rs:197-215`), which *asserts* on capacity
overflow — same buffer-shape question, opposite answer.

**severity + trigger sketch:** **minor.** Dropped tail regions are
typically the *high* memory (UEFI descriptor order follows the map's
physical order on OVMF), so the kernel under-imports usable RAM; the
failure is invisible except as missing capacity — and if a dropped
region straddles a boundary the kernel later maps for MMIO-adjacent
use, bookkeeping drifts. No corruption, just a silent lie.

**owner suggestion:** fail closed like the reserved drain does
(assert / log-and-panic on overflow), or coalesce adjacent
same-kind descriptors on the way in — UEFI maps are mergeable and
256 entries of coalesced map cover real firmware fine. Audit lane does not fix.

#### F-BOOT-1-6 (m) — the PMM never validates that Usable regions are disjoint: an overlapping pair double-adds the same frames into the free lists, and `verify_reservations`' Err arm only prints — the boot proceeds on a corrupt allocator

**surface:** `kernel/src/mm/pmm.rs:369-391` (the clip+import loop —
no overlap consult between regions), `:407-450` (`add_region`/`push_free`
write-through), `kernel/src/mm/mod.rs:137-140` (the Err arm)

**stream:** memory init chain

**reach:** a malformed/malicious handoff — the BootInfo memory map is
trusted input, and the commissioning model includes a compromised
loader path; also any firmware that ever emits overlapping
CONVENTIONAL descriptors (a real firmware bug class, e.g. split
DASDs or hotplug overlaps on some platforms).

**bound analysis:** each region is clipped against the reserved list
and pushed onto `free_lists[color][order]`; `push_free` writes the
previous head into the block's own first qword (`pmm.rs:536-543`).
Two overlapping Usable regions both pass clipping (the reserved list
contains only bootloader claims, not previously-imported regions) —
the shared frames are pushed *twice*. The second push overwrites the
first write's `next` pointer, which either corrupts a list node,
creates a cycle, or wedges two colors on shared frames — every
variant ends in the same frames being handed to two owners.
`verify_reservations` can detect this (hop bound, reserved-intersect,
color check, `seen != total` accounting at :457-497) — but its only
consumer prints `"[PMM] RESERVATION SELF-TEST FAILED: {reason}"` and
`match`es on to normal boot (`mm/mod.rs:137-140`). The tripwire is
fail-open: detected corruption does not stop the allocator that will
double-issue frames into untyped retypes and process memory forever.

**severity + trigger sketch:** **minor.** Needs the malformed-map
trigger (firmware bug or hostile loader), but when it fires the
blast radius is total memory-safety collapse of the frame allocator
*and* the self-test that saw it coming waved it through. The
advisory-only Err arm is the real defect — the check exists, the
disposition doesn't.

**owner suggestion:** make the self-test's Err arm `panic!` — a
corrupt free list is a stop-boot condition, not a log line — and add
a disjointness assert in the import loop (regions are unsorted but
the reserved clip already builds an interval set; reject any Usable
region intersecting a previously-imported Usable region).
Audit lane does not fix.

#### F-BOOT-1-7 (m) — the framebuffer contract is never sanity-checked on either side: the bootloader hardcodes `bytes_per_pixel: 4` and collapses non-Bgr/Rgb formats to `Bgr`, and the kernel maps and writes `stride*height` pixels with no `≤ size` bound — OOB pixel writes land on post-aperture direct-map memory

**surface:** `bootloader/src/main.rs:341-356` (the capture),
`shared/src/boot_info.rs:93-118` (`FramebufferInfo`/`PixelFormat` —
only Bgr/Rgb exist), `kernel/src/mm/mod.rs:173-187` (per-page
aperture map), `kernel/src/framebuffer.rs:117-135` (`new`+`clear`
identity-side), `:138-222` (every write `y*stride+x`), `:273-277`
(`enable_direct_map` unchecked add)

**stream:** UEFI bootloader core + framebuffer console

**reach:** any GOP mode that isn't 32-bit Bgr/Rgb — PixelBitmask
modes (common on real-GPU firmware where the linear format is
reported via bitmask), BltOnly GOPs (headless server firmware), or a
stride/resolution whose product exceeds the BAR aperture size; and
any fb base ≥4 GiB.

**bound analysis:** `mode_info.pixel_format()` is folded to
`PixelFormat::Bgr` for every non-Bgr/Rgb value (`main.rs:341-345`) —
including `PixelBitmask` (whose channel positions are then lost) and
`BltOnly` (which has *no* addressable framebuffer at all — the base
register may be 0 or a private blit surface). `bytes_per_pixel: 4`
is asserted unconditionally at :356. On the kernel side `new()`
binds `fb_ptr = info.address as *mut u32` and immediately `clear()`s
through the identity map (`framebuffer.rs:122-147`) — that works
only if the fb base is <4 GiB (usually true; PCI BARs land in the
MMIO hole — but large-BAR GPUs put the aperture above 4 GiB) — and
`clear()`/`draw_glyph`/`scroll_up` all compute `offset = y*stride+x`
and write without ever comparing `offset*4` against `info.size`
(:138-222). `mm/mod.rs:180-184` maps exactly `size` bytes — so a
stride*height overshoot writes *past the mapped aperture* into
whatever direct-map VA follows it (arbitrary physical frames —
device memory, page tables, PMM free frames). `enable_direct_map`'s
unchecked `info.address + DIRECT_MAP_OFFSET` (:273-277) wraps into
the kernel half if `address` is large.

**severity + trigger sketch:** **minor.** On the QEMU/Bochs-class
fb (always Bgr/Rgb, aperture ≥ stride*height) it is conformant — the
defects are contract-shape, not reach. On real GPU firmware a
PixelBitmask or BltOnly GOP yields a garbage or dead console; an
adversarial/garbage `size` field turns console output into a
cross-physical-page write primitive.

**owner suggestion:** validate at the contract edge — bootloader
side, only claim Bgr/Rgb (return None otherwise) and derive
`bytes_per_pixel` from the mode, not a constant; kernel side, at
`new()`/map time assert `stride*height*bpp ≤ size` and
`address+size` doesn't wrap; check `size` is non-zero.
Audit lane does not fix.

#### F-BOOT-1-8 (m) — `load_file` discards `file.read`'s byte count — a firmware short read silently truncates kernel.bin, initrd, or initramfs and the kernel jumps into a zero-padded image

**surface:** `bootloader/src/main.rs:322-323` (`alloc::vec![0u8;
file_size]` + `file.read(&mut data).ok()?`), `:89`/`115`/`135` (the
consuming copies)

**stream:** UEFI bootloader core

**reach:** any firmware `EFI_FILE_PROTOCOL.Read` returning fewer than
`file_size` bytes with SUCCESS — legal per spec (short reads are
permitted; uefi-rs's `read` helper chunks at 1 MiB and *returns the
count*, which this caller throws away), plus the documented
large-read bug workaround path where a chunk may legitimately return
short.

**bound analysis:** `file.read(&mut data).ok()?` keeps `Ok(n)` only
as "not an error" — `data` is pre-zeroed (`alloc::vec![0u8; file_size]`),
so a short read produces a *perfectly-sized* buffer whose tail is
zeros. The kernel image copy at :89 then writes the truncated image to
0x200000; `kernel_size = kernel_data.len()` is the claimed size, not
the read size — the entry jump lands in a kernel that may be missing
its final bytes (a zero instruction stream executes as `add
[rax],al` — in the kernel image those are mapped-executable pages, so
the damage is arbitrary execution drift rather than a clean fault).
initrd/initramfs suffer the same silent tail-zero truncation into the
loader.

**severity + trigger sketch:** **minor.** Firmware-dependent, but
this is precisely the class of UEFI quirk the chunked-read helper
exists for; the failure is silent (image integrity is never
re-checked — no length assert, no hash, no signature on the handoff).

**owner suggestion:** `let n = file.read(&mut data).ok()?; assert_eq!(n, file_size, ...)`
—or loop `read` until `file_size` is consumed; the count is already
returned, it just needs checking. Audit lane does not fix.

#### F-BOOT-1-9 (m) — the filesystem handle is chosen by `locate_handle_buffer(ByProtocol(SimpleFileSystem)).first()` — on a machine with more than one FAT volume the kernel-bearing FS isn't necessarily index 0, and `open` failure wedges the boot

**surface:** `bootloader/src/main.rs:300-316` (`load_file`'s handle
selection + `open(...).ok()?`)

**stream:** UEFI bootloader core

**reach:** any machine exposing ≥2 SimpleFileSystem volumes — a
second ESP, a recovery partition, a data FAT volume enumerated first
by bus order. The kernel's file path is fixed
(`EFI/veridian/kernel.bin`), so only the volume holding the ESP has
it.

**bound analysis:** `locate_handle_buffer` returns every handle
supporting SimpleFileSystem; `.first()` picks index 0 by enumeration
order — not "the FS this loader came from". If index 0 is a recovery
FAT, `root.open(KERNEL_PATH)` fails → `.ok()?` → `load_kernel_file`'s
`.expect("[BOOT] Failed to load kernel file")` panics — a
firmware-order-dependent non-boot even though the kernel is present
on the disk. The correct primitive is
`boot::get_image_file_system(boot::image_handle())` (uefi-rs provides
it — the FS from which the image was loaded) or iterating handles
until `open` succeeds.

**severity + trigger sketch:** **minor.** Deterministic non-boot on
multi-volume machines; silent (panic before the kernel owns a
console — the uefi logger still works, so there is *some* message,
which is why this isn't the worst kind of failure).

**owner suggestion:** use `get_image_file_system(image_handle())` —
the ESP that loaded BOOTX64.EFI is the one staging kernel.bin by the
project's own release layout — or iterate the handle buffer until a
volume opens the file. Audit lane does not fix.

#### F-BOOT-1-10 (n) — the BootInfo handshake is a single 64-bit magic check: no version field, no size field, no checksum — enum discriminants (`MemoryRegionKind`, `PixelFormat`, `Option` tags) are trusted raw across the FFI boundary

**surface:** `shared/src/boot_info.rs:181-186` (`MAGIC` + `is_valid`),
`:27-44` (`MemoryRegionKind` `repr(u32)`), `:113-118` (`PixelFormat`),
`:127-161` (the `Option<…>` fields and `reserved_count`/`entry_count`)

**stream:** BootInfo contract

**reach:** any drift between the bootloader and kernel builds — the
ABI is frozen-by-convention (`check-abi-freeze.sh` covers the *syscall*
surface, not this one — BootInfo lives in `shared/` and is consumed
by both crates, so a same-tree build always agrees; the hazard is a
stale ESP's kernel.bin against a newer BOOTX64.EFI, or a memory
corruption writing a plausible magic).

**bound analysis:** `is_valid()` returns `self.magic == Self::MAGIC`
and nothing else — no version, no struct-length, no field checksum.
A mismatched pair produces plausible-looking garbage that reads as
valid: `entry_count`/`reserved_count` are clamped by their readers
(`regions()` at :76-79 caps the count, the PMM's `reserved[i]` loop
bounds by `reserved_count`) so the *arrays* can't overrun — the
in-struct values can still lie (a garbage `kernel_stack_top`
satisfies `stack_top != 0` and suppresses the `%rsp` fallback
reservation, `mm/mod.rs:82-112`; a garbage `initrd_start` feeds
`from_raw_parts` at `main.rs:1536`). `MemoryRegionKind` is a
`repr(u32)` enum — an out-of-range value (e.g. a new kind added by a
newer bootloader) is UB-adjacent to consume from Rust's perspective
and at minimum lands in the `_ => Reserved` projection
inconsistently with intent.

**severity + trigger sketch:** **nit/hardening.** The same-build
pair can't disagree today; the exposure is against future
bootloader/kernel skew and fault-injected corruption — the report
records the absence of a version/length handshake on a frozen-by-
convention ABI.

**owner suggestion:** add `version` + `struct_size` fields to
`BootInfo` (or a trailing CRC32 over the populated prefix), check
them in `is_valid`, and treat unknown `MemoryRegionKind` values as
`Reserved` on the kernel side. Audit lane does not fix.

#### F-BOOT-1-11 (n) — `phys_slice` trusts that every firmware-referenced physical address lies inside the GiB-rounded direct map — an RSDP/SDT in a Reserved hole above the last RAM-kind region reads an unmapped VA and faults the boot

**surface:** `kernel/src/acpi/mod.rs:213-222` (`phys_to_virt` +
`phys_slice`), `kernel/src/acpi/rsdp.rs:19-49` (`find`/`parse_at`),
`kernel/src/mm/mod.rs:305-327` (`calculate_total_physical`'s
kind-filtered bound)

**stream:** ACPI handoff consumption

**reach:** firmware that parks ACPI data in a Reserved/ACPI hole
above the last Usable/ACPI_RECLAIM/NVS region — real machines do
place tables in carve-outs near the top of 32-bit space or inside
firmware-reserved islands; `calculate_total_physical` only counts
{Usable, BootloaderReclaimable, AcpiReclaimable, AcpiNvs,
KernelAndModules} region ends (`mm/mod.rs:305-323`), so the direct
map can legitimately stop below such a table's address.

**bound analysis:** `phys_slice` forms `phys + DIRECT_MAP_OFFSET` via
`checked_add` (overflow-safe — good) and `from_raw_parts` on the
result with no check that `phys < total_physical`. The direct map
covers `[0, gib<<30)` where `gib` is the rounded-up bound — a table
physically above it maps to a *direct-map VA whose page was never
built* (`setup_direct_map` only spans `total_physical`,
`vmm.rs:343-400`). The RSDP case is nearly safe in practice (OVMF
puts it in ACPI_RECLAIM, which is counted) — but nothing enforces it,
and `sdt::table_bytes`/`discover_tables` apply the same trust to
every sub-table pointer the firmware hands out, including RMRR/DRHD
body pointers. A corrupt ACPI table's claimed phys reaches the same
unmapped window.

**severity + trigger sketch:** **nit.** Requires an unusual-but-real
firmware layout or a malformed table; the outcome is a clean #PF in
probe context (which the boot treats as fatal — probe errors are
log-and-continue, but a *fault* isn't an error return).

**owner suggestion:** bound-check `phys`/`phys+len` against the
direct map's coverage (expose `total_physical` or a
`direct_map_contains` helper) in `phys_to_virt`, returning
`AddressOverflow`-class errors instead of fabricating the slice.
Audit lane does not fix.

#### F-BOOT-1-12 (n) — `FramebufferInfo.stride` is documented "Number of bytes per scan line" while both producer and consumer carry it as *pixels* — the contract comment lies on a frozen ABI field

**surface:** `shared/src/boot_info.rs:102-103` (the field doc),
`bootloader/src/main.rs:339,355` (`mode_info.stride()` — uefi
returns pixels-per-scanline — stored verbatim), `kernel/src/framebuffer.rs`
(`*mut u32` arithmetic treats it as pixels: `y*stride+x` at :146/:185/:207/:209/:218)

**stream:** BootInfo contract + framebuffer console

**reach:** any future consumer written from the doc — the internal
pair agrees on pixels, so today's behavior is correct; the doc would
teach a new reader/writer the wrong unit (a byte-stride consumer
computes offsets 4× out of place and writes outside the aperture
instantly — the F-BOOT-1-7 bound-check would catch it only if it
existed).

**bound analysis:** the uefi-rs `ModeInfo::stride()` returns
`PixelsPerScanLine` semantics (in pixels), and the kernel's
`*mut u32` pointer arithmetic in `clear`/`draw_glyph`/`scroll_up`
confirms it — `offset = y * stride + x` then `fb_ptr.add(offset)` —
so the unit is pixels end-to-end. Only the comment at
`boot_info.rs:102` (`/// Number of bytes per scan line (may include
padding).`) claims bytes.

**severity + trigger sketch:** **nit.** Documentation defect on a
frozen-ABI field — zero live reach, nonzero future-contract risk.

**owner suggestion:** fix the comment to "pixels per scan line (may
exceed `width` for alignment padding)"; if byte semantics were
intended, multiply at the producer and keep the doc.
Audit lane does not fix.

## Notes

#### A-BOOT-1-1 (note) — unchecked map arithmetic in the conversion loop: `desc.page_count * 4096` can wrap into a *smaller* region (conservative direction) — recorded as unchecked-math residue, not a live defect

**note:** `bootloader/src/main.rs:267` computes `size:
desc.page_count * 4096` without `checked_mul`, and the kernel-side
clip computes `region_end = region.start + region.size` unchecked at
`pmm.rs:353`. A wrap produces a shrunken or zeroed region — the PMM
imports *less* than the truth, never more (the clip discards
inverted ranges at :355) — so the direction is benign, but the
arithmetic discipline is absent on trusted-input fields.

#### A-BOOT-1-2 (note) — `exit_boot_services` map-exit protocol is handled correctly by uefi-rs 0.33 internally; the residual is that an exploding map (>8-descriptor growth between calls) ends in a silent cold reset

**note:** the classic underprovisioned-buffer bug is not this lane's
problem: `uefi::boot::exit_boot_services(MemoryType::LOADER_DATA)`
(`main.rs:237`) internally allocates the map buffer with
`MemoryMapBackingMemory` (map_size + 8 entries of slack, matching
the Linux convention), retries `get_memory_map`+`exit_boot_services`
up to twice on the same buffer, and on persistent failure calls
`runtime::reset(ResetType::COLD, …)` (uefi-rs 0.33
`boot.rs`/`impl_.rs`, verified at the vendored-source level). The
silent-reset tail is the only residue — a firmware that grows the
map faster than the slack never produces a diagnostic before reset.
Separately: `helpers::init()` installs the panic logger/allocator and
`exit_boot_services` calls `helpers::exit()` first — the post-exit
code (map conversion + BootInfo writes) correctly uses no pool
allocations and no logging. Also: `SetVirtualAddressMap` is never
called — UEFI runtime services are unreachable post-exit by design,
which is a consistent posture (nothing consumes them).

#### A-BOOT-1-3 (note) — the boot page-table builder carries three silent caps and one extra writable alias: `PT_FRAMES` 24-slot stash, `num_huge_pages.min(512)`, `+64 MiB` of arbitrary-phys mapping, and `pd_extra` aliasing phys 0..1 GiB at the top slot WRITABLE

**note:** `paging.rs:24-31` silently stops recording PT frames once
24 are stashed (the handoff uses ~7 — unreachable today, unrecorded
if it ever grows); `:86-89` maps `kernel_size + stack_size + 64 MiB`
of physical memory starting at the kernel's phys base — i.e. ~64 MiB
of *arbitrary adjacent physical memory* writable in the higher half
beyond the image — and `.min(512)` silently truncates the window at
1 GiB (a >1 GiB kernel+stack would jump into unmapped VA);
`:101-108` maps phys 0..1 GiB *again* at `pdpt_idx + 1`
(`KERNEL_VIRT_BASE + 1 GiB`, `-1 GiB` canonical slot) WRITABLE — a
second writable alias of low memory that nothing references, present
only to "map additional 1 GiB for heap growth". Identity PTEs carry
WRITABLE and no NX bit anywhere (`paging.rs:9`, `:67`, `:91`,
`:107`) — fine for a boot trampoline but it is the state the kernel
inherits at entry (the kernel's own `NO_EXECUTE` flags only take
effect once NXE is armed later). None of these are load-bearing for
the defect findings — recorded as the builder's residual looseness.

#### A-BOOT-1-4 (note) — `find_rsdp` returns the first config-table entry matching ACPI1 *or* ACPI2 — no preference for the v2 table; `get_framebuffer_info` uses the same `.first()` handle lottery for GOP

**note:** `main.rs:373-377` returns on the first GUID match in
config-table order — a firmware exposing both ACPI v1 and v2 tables
whichever-order-first wins, preferring v1 if it appears earlier
(downgrades to the shorter RSDP/RSDT path; the kernel's parser
handles both so this is correctness-neutral, just
not-best-practice). GOP uses `.first()` on the handle buffer too
(:330-333) — benign choice among equivalent GPUs, unlike the FS case
(F-BOOT-1-9) where the choice is load-bearing.

#### A-BOOT-1-5 (note) — the standing `free=0` wedge (alloc_map carve/DetectorOffline family) is this surface's neighbor — verified in place per the mem-r1-corr corrective, not re-filed

**note:** the commission calls the `free=0`/`alloc_map == 0` wedge
the neighbor: `pmm.rs:597-640` (`alloc_map` bitmap reads) +
`finalize_detector` (`:683-742`) + the `DetectorOffline`→
`PmmError::Parked` conversion from the F-MEM-REV-1-3 corrective are
all present and shaped as the corrective describes (parked-frees
counter, never-silent, never-halt). PMM-boot edge behavior:
`init_with_reservations` returns a zero-free-frame allocator when
the map has no Usable regions → downstream `expect("[VMM] Failed to
allocate …")` wedges — that *is* the documented standing bound; no
new defect filed, no re-report.

#### A-BOOT-1-6 (note) — the 0x8000 trampoline write has no map consult (it doesn't need one — the 1 MiB floor is the guard); initrd/initramfs `from_raw_parts` slices trust `start+size` within the direct map; the PMM never cross-checks DMAR RMRR windows against imported Usable regions

**note:** `smp.rs:918-925` writes the AP trampoline to phys 0x8000
unconditionally — safe because `pmm.rs:348` floors every imported
region at 1 MiB so the page is never managed or allocated — but the
write doesn't consult the map at all (a firmware page genuinely
Reserved there is clobbered silently — harmless post-ExitBootServices
for boot services, worth noting for UEFI runtime-data pages that may
live <1 MiB). `main.rs:1536` builds `from_raw_parts(direct_ptr,
initrd_size)` after `checked_add` for the offset — the *end* of the
initrd vs the direct-map bound is unchecked (same family as
F-BOOT-1-11; initrd is LOADER_DATA inside the map in practice).
`cap/space.rs` consults `rmrr_covers` for deny coverage — the PMM
import never asks whether an imported Usable region overlaps a DMAR
RMRR window (firmware is *expected* to mark those Reserved; if it
doesn't, the PMM hands out frames a device DMAs into) — a
defense-in-depth gap worth a future cross-check, not a live defect
today.

## C. Coverage matrix

| commissioned area | probed? | outcome |
|---|---|---|
| UEFI bootloader — memory-map exit protocol (underprovisioned GetMemoryMap buffer), boot-services exit ordering, GOP/framebuffer sanity (pitch×height overflow), kernel entry contract | `main.rs` full file; uefi-rs 0.33 `boot.rs`/`impl_.rs`/`regular.rs` vendored-source semantics verified (8-entry slack + 2 attempts + COLD reset; chunked read returns the count); `paging.rs` full | `findings-filed` — F-BOOT-1-2 (unbounded AnyPages + loader-image window), F-BOOT-1-4 (unclaimed 0x200000), F-BOOT-1-5 (silent truncation), F-BOOT-1-7 (fb contract half), F-BOOT-1-8 (short read), F-BOOT-1-9 (first-handle FS); exit protocol itself `conformant` (A-BOOT-1-2) |
| BootInfo contract — struct layouts, field validation, malformed mmap count/type array, alignment/packing, version fields | `shared/src/boot_info.rs` full — repr(C) layouts, `regions()` clamp, `add_region`/`add_reserved` overflow arms, `is_valid`, all Option/enum discriminants | `findings-filed` — F-BOOT-1-10 (magic-only handshake), F-BOOT-1-12 (stride unit lie); clamps verified conformant |
| early kernel entry — mmap region validation (overlap/holes/PMM accounting vs region total), framebuffer bounds before mapping, trampoline/stack handoff | `main.rs` `_start` full path through Phase 14; `mm/{mod,pmm,vmm}.rs` init chain; `framebuffer.rs` full | `findings-filed` — F-BOOT-1-1 (self-unmapping teardown), F-BOOT-1-3 (identity-window derefs of managed memory), F-BOOT-1-6 (no disjointness + fail-open verify), F-BOOT-1-7 (fb bound half) |
| trampoline + stack setup — 0x8000 payload, AP-trampoline page conflicts with mmap regions, stack size vs declared bounds | `smp.rs` both copy sites (:918/:1459) + payload asm (:71-139) + AP stack path (:984-985); `pmm.rs:348` 1 MiB floor; `shared` `kernel_stack_top/size` fields vs `mm/mod.rs:82-112` reservation | `conformant` — the 0x8000 page is structurally unallocatable (1 MiB floor), BSS AP stacks sit inside the kernel reservation, `kernel_stack_*` fields are consulted and fall back fail-closed; A-BOOT-1-6 notes the absent map consult |
| boot-order side effects — what runs before the PMM is armed vs what touches frames early (bitmap base, alloc_map carve, `free=0` wedge neighbor) | `main.rs` Phase 0–7 ordering; `pmm.rs` `init_with_reservations`/`finalize_detector`/`alloc_map` reads; `vmm.rs` `setup_direct_map`; identity-vs-direct-map window audit end to end | `findings-filed` — F-BOOT-1-3 (pre-direct-map identity derefs); A-BOOT-1-5 records the `free=0`/DetectorOffline standing bound verified-in-place per commission |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-BOOT-1-1 | c | kernel step-4.5 clears identity PDPTs 1–3 while still executing on the identity boot stack and before three later identity `boot_info` derefs — any handoff object ≥1 GiB → mid-init #PF (every >1 GiB machine; masked by the 256 MiB TCG default) |
| F-BOOT-1-2 | M | every handoff allocation is unbounded `AnyPages` — stack/BootInfo/PTs/initrd/initramfs/loader-image can land ≥4 GiB → #PF at `mov cr3`/`mov rsp`/entry |
| F-BOOT-1-3 | M | PMM free-block headers + `setup_direct_map` table-frame derefs use the identity window for all managed phys — Usable regions or PT frames ≥4 GiB → #PF inside `init_with_reservations`/`setup_direct_map` |
| F-BOOT-1-4 | m | kernel image written raw to unclaimed 0x200000 — later `allocate_pages` calls may legally overlap → silent kernel-image corruption |
| F-BOOT-1-5 | m | memory-map conversion silently truncates at the 256-entry cap — fragmented maps lose their tail; sibling `add_reserved` asserts fail-closed |
| F-BOOT-1-6 | m | no overlap/disjoint validation on Usable regions → double-add onto free lists; `verify_reservations` Err arm logs and boots on a corrupt allocator |
| F-BOOT-1-7 | m | fb contract unchecked both sides — bpp hardcoded 4, Bitmask/BltOnly→Bgr, no `stride*height*bpp ≤ size` check → OOB writes past the mapped aperture; fb ≥4 GiB unreachable for Phase-3 console |
| F-BOOT-1-8 | m | `load_file` ignores `file.read`'s count — firmware short read silently zero-tails kernel.bin/initrd/initramfs |
| F-BOOT-1-9 | m | FS handle picked by `locate_handle_buffer(...).first()` — multi-volume machines can non-boot despite the kernel being present |
| F-BOOT-1-10 | n | BootInfo handshake is magic-only — no version/length/checksum; enum+Option discriminants trusted raw across the FFI line |
| F-BOOT-1-11 | n | `phys_slice` trusts firmware phys inside the GiB-rounded direct map — a table in a Reserved hole above the last RAM-kind region faults the boot |
| F-BOOT-1-12 | n | `FramebufferInfo.stride` doc says bytes; both sides carry pixels — contract comment lies on a frozen ABI field |
| A-BOOT-1-1 | n | `desc.page_count * 4096` + `region.start + region.size` unchecked — benign direction only, recorded |
| A-BOOT-1-2 | n | uefi-rs handles the underprovisioned-map protocol itself (slack + retry + reset); tail = silent COLD reset on map growth >8 descriptors; `SetVirtualAddressMap` intentionally never called |
| A-BOOT-1-3 | n | paging.rs residuals — PT_FRAMES 24-cap, `.min(512)` window cap, +64 MiB arbitrary-phys map, writable `pd_extra` alias of phys 0..1 GiB, no NX anywhere |
| A-BOOT-1-4 | n | `find_rsdp` first-match (no ACPI2 preference); GOP `.first()` lottery benign |
| A-BOOT-1-5 | n | `free=0`/DetectorOffline standing bound — mem-r1-corr parked-frees fix verified in place, not re-filed |
| A-BOOT-1-6 | n | 0x8000 write has no map consult (1 MiB floor is the real guard); initrd/initramfs slice ends unchecked vs direct map; no PMM↔RMRR cross-check |

## F. Context register

- Prior fixes verified in place, not re-reported:
  F-MEM-1-*/F-MEM-REV-1-* (the three-window `%rsp` fallback at
  `mm/mod.rs:89-112` is F-MEM-1-6's landed fix; `DetectorOffline`→
  `Parked` is F-MEM-REV-1-3), F-SCH-1-*/F-SCH-REV-1-*, F-39-2-*,
  F-LLM-1-*, the i1/i2 `dying`/`pending_exit` saga, F-VIRT-1-*.
  F-ARCH-1-* families are owned by the a-arch-corr lane — nothing in
  this surface re-touches them (the `smp.rs` AP paths were read for
  the trampoline question only; F-ARCH-1-1's GS ordering is marked
  covered-if-seen, not filed).
- Held carries: none — every filed defect's owner sits inside the
  read scope (`bootloader/`, `shared/`, `kernel/src/mm`,
  `kernel/src/main.rs`, `kernel/src/framebuffer.rs`,
  `kernel/src/acpi`).
- Threat posture: the commissioned adversary is a compromised loader
  or hostile firmware exercising the documented handoff — malformed
  memory maps (overlap, oversized count, wrapped sizes), malformed
  fb descriptors, short reads, multi-volume boot devices, and plain
  big-RAM machines (the >1 GiB/>4 GiB reaches need no adversary at
  all — ordinary hardware).
- TCG-only evidence; never claim hardware. The >1 GiB/>4 GiB
  reaches are arithmetic on UEFI's documented top-down allocation
  behavior plus the repo's own 256 MiB test default; the ordering and
  write-window claims are mechanism-pinned at source. QEMU/OVMF
  makes the TCG rigs' every allocation <1 GiB, which is *why* the
  shipped image boots — the report says this plainly instead of
  pretending the rigs exercise the fault window.

## G. Gaps

- **No live >1 GiB-boot reproduction** — the lane is read-only and
  the TCG rigs default to 256 MiB; F-BOOT-1-1's reach is derived
  from the documented UEFI allocator behavior (top-down AnyPages) +
  the in-tree teardown order, both shown verbatim — not from a boot
  log. A `qemu -m 2G` boot would confirm in seconds.
- **uefi-rs internals cited from vendored source, not the lockfile's
  exact rev** — `Cargo.toml` declares `uefi = "0.33"`; the
  `exit_boot_services`/`read` semantics were verified against the
  0.33.0 tag sources; a 0.33.x point-release delta inside the crate
  is possible in principle (the public contract the loader relies on
  — slack + retry + reset; chunked `read` returning a count — is
  stable across 0.33.x).
- **`setup_direct_map`'s interior page-table manipulation** was read
  at the identity-vs-direct-map level (the deref class that drives
  F-BOOT-1-3); its huge-page splitting correctness
  (`map_page_no_flush`'s split path) was sampled, not exhaustively
  traced — it's downstream of the earlier faults.
- **OVMF memory-map descriptor ordering** (which end of the map is
  dropped on F-BOOT-1-5 overflow) is stated from the OVMF convention;
  other firmware may order differently — the finding is order-
  agnostic (truncation is silent either way).
- **No `cargo test` on the kernel itself** — gates are the
  r01a-host pin suite + `check-abi-freeze.sh`, per convention.

## H. Recommendations

1. Reorder the identity teardown: switch `rsp`/`rbp` to the direct
   map *before* step 4.5 clears PDPTs 1–3 (inside `mm::init`, right
   after `setup_direct_map`), and rebind `_start`'s `boot_info` to
   the `BOOT_INFO` alias for all post-`mm::init` reads. (F-BOOT-1-1)
2. Bound every handoff allocation (`AllocateType::MaxAddress`, 4 GiB
   ceiling while the identity window is the contract), and run the
   `mov cr3`→entry sequence from a claimed <4 GiB stub page so the
   loader's own placement stops mattering. (F-BOOT-1-2)
3. Two-phase the PMM import — sub-4 GiB regions first, defer the
   rest until after `set_direct_map_ready`; make `setup_direct_map`
   deref via the growing direct map, not identity. (F-BOOT-1-3)
4. Claim [0x200000, +kernel_size) with `AllocateType::Address`
   before writing the image. (F-BOOT-1-4)
5. Fail closed on the 256-entry cap like `add_reserved` does (assert
   or coalesce same-kind neighbors). (F-BOOT-1-5)
6. `panic!` on `verify_reservations` Err — a corrupt free list is a
   stop-boot condition — and reject overlapping Usable imports at
   `add_region`. (F-BOOT-1-6)
7. Validate the fb contract at the edge: Bgr/Rgb only from the
   producer, `stride*height*bpp ≤ size` + wrap check at `new()`;
   fix the `stride` doc to pixels. (F-BOOT-1-7, F-BOOT-1-12)
8. `assert_eq!(n, file_size)` on the chunked read (or loop to fill).
   (F-BOOT-1-8)
9. Open the filesystem via `get_image_file_system(image_handle())`,
   not handle 0. (F-BOOT-1-9)
10. Add `version`+`struct_size` (or a CRC) to `BootInfo`; treat
    unknown `MemoryRegionKind` as `Reserved` kernel-side.
    (F-BOOT-1-10)
11. Bound `phys_slice` against the direct map's covered span.
    (F-BOOT-1-11)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-boot-1.cmd.txt`.
