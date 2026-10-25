//! # ELF Loader
//!
//! A minimal ELF64 parser to load the init process into a new VSpace.
//!
//! Uses static pre-allocated arrays to achieve zero-dynamic-allocation.

use crate::mm::address::{PhysAddr, VirtAddr, PAGE_SIZE};
use crate::mm::user_range::USER_CANONICAL_TOP;
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::serial_println;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Elf64Ehdr {
    e_ident: [u8; 16],
    e_type: u16,
    e_machine: u16,
    e_version: u32,
    e_entry: u64,
    e_phoff: u64,
    e_shoff: u64,
    e_flags: u32,
    e_ehsize: u16,
    e_phentsize: u16,
    e_phnum: u16,
    e_shentsize: u16,
    e_shnum: u16,
    e_shstrndx: u16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Elf64Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;

/// Exclusive upper bound for user-space virtual addresses: one past the
/// canonical 47-bit user top (`mm::user_range::USER_CANONICAL_TOP` — the
/// same bound `SYS_VSPACE_MAP_FRAME`/`SYS_VSPACE_MAP_ANON` enforce per
/// page and the init-side `elfplan` planner is given). Anything at or
/// above it is kernel-half or non-canonical: the previous
/// `0x8000_0000_0000_0000` limit admitted non-canonical vaddrs (e.g.
/// `0x0000_8000_0000_0000`) whose `pml4_index` aliases into the shared
/// kernel-half PML4 slots copied into the new VSpace.
const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;

/// Validate one `PT_LOAD` program header: file range inside the image,
/// `p_filesz <= p_memsz`, `p_vaddr` non-null and inside the canonical
/// user half, and `p_vaddr + p_memsz` neither wrapping nor crossing the
/// bound — the same contract `init/src/elfplan.rs::validate_segment`
/// enforces (plus the null-page rule `SYS_VSPACE_MAP_FRAME` applies at
/// `vaddr == 0`), and W^X: a segment may not be both `PF_W` and `PF_X`.
/// Returns the exclusive segment end on success.
fn validate_pt_load(phdr: &Elf64Phdr, elf_len: usize) -> Option<u64> {
    let seg_end_file = phdr.p_offset.checked_add(phdr.p_filesz)?;
    if seg_end_file as usize > elf_len {
        serial_println!("[ELF] PT_LOAD file range out of bounds");
        return None;
    }

    // A segment declaring more file bytes than memory bytes is
    // malformed — the surplus has no virtual address to land in.
    if phdr.p_filesz > phdr.p_memsz {
        serial_println!("[ELF] PT_LOAD filesz exceeds memsz");
        return None;
    }

    // vaddr 0 would install a user mapping over the null page — the
    // vspace syscalls reject it, the loader must too. Anything at or
    // above USER_SPACE_LIMIT is non-canonical or kernel-half and would
    // alias into the kernel PML4 entries shared with every VSpace.
    if phdr.p_vaddr == 0 || phdr.p_vaddr >= USER_SPACE_LIMIT {
        serial_println!("[ELF] PT_LOAD vaddr outside canonical user range");
        return None;
    }
    // The map loop rounds `p_vaddr` DOWN to its page, so any vaddr in
    // 1..PAGE_SIZE maps virtual page 0 just as `vaddr == 0` would — the
    // null-page rule has to hold for the page, not the byte (found by
    // tools/fuzz `kernel_elf`: p_vaddr = 6 mapped page 0).
    if phdr.p_vaddr & !(PAGE_SIZE as u64 - 1) == 0 {
        serial_println!("[ELF] PT_LOAD would map the null page");
        return None;
    }

    let end_vaddr = phdr.p_vaddr.checked_add(phdr.p_memsz)?;
    if end_vaddr > USER_SPACE_LIMIT {
        serial_println!("[ELF] PT_LOAD segment crosses canonical user bound");
        return None;
    }

    // W^X at the segment level: a PF_W|PF_X segment would reach
    // `map_page` with WRITABLE and no NO_EXECUTE, which
    // `map_page_no_flush` treats as a kernel-contract violation and
    // PANICS on (found by tools/fuzz `kernel_elf`). `merge_page_flags`
    // only guarded the overlap case; reject the single-segment case
    // here, in the pre-pass, before any frame is mapped — the same
    // outcome the init loader gets from SYS_VSPACE_MAP_FRAME's W^X
    // refusal.
    if (phdr.p_flags & PF_W) != 0 && (phdr.p_flags & PF_X) != 0 {
        serial_println!("[ELF] PT_LOAD is both writable and executable (W^X)");
        return None;
    }
    Some(end_vaddr)
}

#[derive(Clone, Copy)]
struct LoadedPage {
    vaddr_page: u64,
    phys: PhysAddr,
    flags: PageFlags,
}

fn segment_page_flags(p_flags: u32) -> PageFlags {
    let mut flags = PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED;
    if (p_flags & PF_W) != 0 {
        flags = flags.union(PageFlags::WRITABLE);
    }
    if (p_flags & PF_X) == 0 {
        flags = flags.union(PageFlags::NO_EXECUTE);
    }
    flags
}

fn merge_page_flags(current: PageFlags, incoming: PageFlags) -> Option<PageFlags> {
    let writable = current.contains(PageFlags::WRITABLE) || incoming.contains(PageFlags::WRITABLE);
    let executable =
        !current.contains(PageFlags::NO_EXECUTE) || !incoming.contains(PageFlags::NO_EXECUTE);

    // Keep W^X strict: a page may be writable OR executable, never both.
    if writable && executable {
        serial_println!("[ELF] W^X violation on overlapping PT_LOAD pages");
        return None;
    }

    let mut merged = PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED;
    if writable {
        merged = merged.union(PageFlags::WRITABLE);
    }
    if !executable {
        merged = merged.union(PageFlags::NO_EXECUTE);
    }
    Some(merged)
}

/// Load an ELF binary into the given page table.
/// Returns the entry point (RIP).
pub fn load_elf(elf_data: &[u8], pml4_phys: PhysAddr, cache_color: Option<usize>) -> Option<u64> {
    if elf_data.len() < core::mem::size_of::<Elf64Ehdr>() {
        serial_println!("[ELF] Binary too small to contain header");
        return None;
    }

    let header_ptr = elf_data.as_ptr() as *const Elf64Ehdr;
    // Use read_unaligned: the ELF buffer is byte-sliced and may not satisfy
    // the 8-byte alignment required for the C structs (D14/unsafe).
    let header = unsafe { core::ptr::read_unaligned(header_ptr) };

    // Check magic number "\x7FELF"
    if header.e_ident[0] != 0x7F
        || header.e_ident[1] != b'E'
        || header.e_ident[2] != b'L'
        || header.e_ident[3] != b'F'
    {
        serial_println!("[ELF] Invalid magic number");
        return None;
    }

    // ELFCLASS64 + little-endian only (parity with elfplan): a 32-bit or
    // big-endian header lays its fields out on different offsets, so
    // every later bound check would run against misread values.
    if header.e_ident[4] != ELFCLASS64 || header.e_ident[5] != ELFDATA2LSB {
        serial_println!("[ELF] Not a 64-bit little-endian binary");
        return None;
    }

    if header.e_machine != 0x3E {
        // x86_64
        serial_println!("[ELF] Not an x86_64 binary");
        return None;
    }

    let phdr_offset = header.e_phoff as usize;
    let phdr_size = header.e_phentsize as usize;
    let phdr_num = header.e_phnum as usize;
    let min_phdr_size = core::mem::size_of::<Elf64Phdr>();

    // Parity with elfplan: the entry size only matters when a table
    // exists to walk (phnum > 0).
    if phdr_num > 0 && phdr_size < min_phdr_size {
        serial_println!("[ELF] Program header entry smaller than Elf64Phdr");
        return None;
    }

    let table_size = phdr_size.checked_mul(phdr_num)?;
    let table_end = phdr_offset.checked_add(table_size)?;
    if table_end > elf_data.len() {
        serial_println!("[ELF] Program header table out of bounds");
        return None;
    }

    // Validate the entry point up front — parity with elfplan, and a
    // null or kernel-half RIP can never run. Rejecting before the
    // segment loop also fails before a single frame is mapped.
    if header.e_entry == 0 || header.e_entry >= USER_SPACE_LIMIT {
        serial_println!("[ELF] Entry point outside canonical user range");
        return None;
    }

    // Pre-validate every PT_LOAD before the first mapping — the same
    // reject-before-map ordering `ElfImage::parse` gives the init-side
    // loader, so a malformed late phdr cannot leave a half-mapped VSpace
    // behind. The map loop re-runs `validate_pt_load` per segment as
    // defense-in-depth (unreachable after this pass).
    //
    // `page_visits` bounds the map loop's total work: every PT_LOAD page
    // is visited once, and each visit scans `loaded_pages` (<= 512), so
    // N fully-overlapping 511-page segments cost N * 511 * 512 steps plus
    // a 4 KiB copy per file-backed visit — a 56 KiB image with 1000 such
    // phdrs took ~1.4 s of host CPU (tools/fuzz `kernel_elf`), and
    // e_phnum goes to 65535. A well-formed image visits each page once,
    // plus one shared boundary page per adjacent segment pair, so twice
    // the distinct-page cap never refuses a real binary.
    const MAX_PAGE_VISITS: usize = 2 * MAX_LOADED_PAGES;
    let mut page_visits: usize = 0;
    for i in 0..phdr_num {
        let entry_start = phdr_offset.checked_add(i.checked_mul(phdr_size)?)?;
        let entry_end = entry_start.checked_add(min_phdr_size)?;
        if entry_end > elf_data.len() {
            serial_println!("[ELF] Program header entry out of bounds");
            return None;
        }
        let phdr_ptr = unsafe { elf_data.as_ptr().add(entry_start) as *const Elf64Phdr };
        let phdr = unsafe { core::ptr::read_unaligned(phdr_ptr) };
        if phdr.p_type != PT_LOAD || phdr.p_memsz == 0 {
            continue;
        }
        let end_vaddr = validate_pt_load(&phdr, elf_data.len())?;

        // Kernel-only resource bound (no elfplan counterpart): the
        // fixed `loaded_pages` array must cover this segment's pages —
        // check it here too so an oversized segment rejects pre-map.
        let start_page = phdr.p_vaddr & !(PAGE_SIZE as u64 - 1);
        let end_page = end_vaddr.checked_add(PAGE_SIZE as u64 - 1)? & !(PAGE_SIZE as u64 - 1);
        let num_pages = ((end_page - start_page) / PAGE_SIZE as u64) as usize;
        if num_pages > MAX_LOADED_PAGES {
            serial_println!("[ELF] PT_LOAD segment too large ({} pages)", num_pages);
            return None;
        }
        page_visits = page_visits.checked_add(num_pages)?;
        if page_visits > MAX_PAGE_VISITS {
            serial_println!("[ELF] PT_LOAD segments overlap past the page-visit bound");
            return None;
        }
    }

    let mut vspace = PageTableManager::new_for_process(pml4_phys);

    // Use stack array to track loaded pages and avoid dynamic allocation
    const MAX_LOADED_PAGES: usize = 512;
    let mut loaded_pages: [Option<LoadedPage>; MAX_LOADED_PAGES] =
        [const { None }; MAX_LOADED_PAGES];
    let mut loaded_pages_count = 0;

    for i in 0..phdr_num {
        let entry_start = phdr_offset.checked_add(i.checked_mul(phdr_size)?)?;
        let entry_end = entry_start.checked_add(min_phdr_size)?;
        if entry_end > elf_data.len() {
            serial_println!("[ELF] Program header entry out of bounds");
            return None;
        }

        let phdr_ptr = unsafe { elf_data.as_ptr().add(entry_start) as *const Elf64Phdr };
        let phdr = unsafe { core::ptr::read_unaligned(phdr_ptr) };

        if phdr.p_type == PT_LOAD {
            if phdr.p_memsz == 0 {
                continue;
            }

            // Defense-in-depth: the pre-pass above already validated this
            // segment, so a None here is unreachable — but keep the map
            // path self-guarding so it can never install a bad mapping.
            let start_vaddr = phdr.p_vaddr;
            let end_vaddr = validate_pt_load(&phdr, elf_data.len())?;

            let seg_flags = segment_page_flags(phdr.p_flags);

            // Align to pages
            let start_page = start_vaddr & !(PAGE_SIZE as u64 - 1);
            let end_page = end_vaddr.checked_add(PAGE_SIZE as u64 - 1)? & !(PAGE_SIZE as u64 - 1);
            if end_page < start_page {
                serial_println!("[ELF] Segment wrap after page alignment");
                return None;
            }

            let num_pages = ((end_page - start_page) / PAGE_SIZE as u64) as usize;
            if num_pages > MAX_LOADED_PAGES {
                serial_println!("[ELF] PT_LOAD segment too large ({} pages)", num_pages);
                return None;
            }

            serial_println!(
                "[ELF] Loading segment: VAddr {:#x} - {:#x} ({} pages) flags: {:?}",
                start_vaddr,
                end_vaddr,
                num_pages,
                seg_flags
            );

            // Allocate/map pages once, and merge permissions when PT_LOAD segments overlap.
            for page in 0..num_pages {
                let vaddr_page = start_page
                    .checked_add((page as u64).checked_mul(PAGE_SIZE as u64)?)?
                    & !(PAGE_SIZE as u64 - 1);
                let vaddr = VirtAddr(vaddr_page);

                let mut existing_idx = None;
                for idx in 0..loaded_pages_count {
                    if let Some(ref p) = loaded_pages[idx] {
                        if p.vaddr_page == vaddr_page {
                            existing_idx = Some(idx);
                            break;
                        }
                    }
                }

                let phys = if let Some(idx) = existing_idx {
                    let existing = loaded_pages[idx].as_mut().unwrap();
                    let merged_flags = merge_page_flags(existing.flags, seg_flags)?;
                    if merged_flags.bits() != existing.flags.bits() {
                        // LANE-09 (mid-op OOM boundary): a table-alloc
                        // `None` inside map_page (e.g. a huge-page split)
                        // must refuse the LOAD, not panic the kernel —
                        // `load_elf` is `Option`-returning and
                        // `spawn_component`'s fail() already tears the
                        // doomed VSpace down. The old mapping stays
                        // intact, so nothing here needs rollback.
                        if vspace.map_page(vaddr, existing.phys, merged_flags).is_err() {
                            serial_println!("[ELF] segment remap: page table OOM");
                            return None;
                        }
                        existing.flags = merged_flags;
                    }
                    existing.phys
                } else {
                    // LANE-09 (mid-op OOM boundary): PMM `None` mid-load
                    // refuses the load instead of panicking. Frames for
                    // pages already mapped die with the doomed VSpace
                    // (destroy_vspace reclaims non-cap-owned leaves), so
                    // there is nothing to roll back here.
                    let Some(frame) = crate::mm::pmm::PMM
                        .lock()
                        .allocate_with_color(0, cache_color)
                    else {
                        serial_println!("[ELF] PMM exhausted mid-segment");
                        return None;
                    };

                    let direct_ptr = frame
                        .as_u64()
                        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)?
                        as *mut u8;
                    unsafe {
                        core::ptr::write_bytes(direct_ptr, 0, PAGE_SIZE as usize);
                    }

                    // On a table-alloc `None` the frame never became
                    // reachable from the VSpace — it has no PTE for the
                    // teardown walk to find — so it must be freed here
                    // or it leaks (same rule SYS_VSPACE_MAP_ANON's
                    // map-failure arm follows).
                    match vspace.map_page(vaddr, frame, seg_flags) {
                        Ok(()) => {}
                        Err(crate::mm::vmm::MapError::Refused(_)) => {
                            serial_println!("[ELF] segment map: page table OOM");
                            let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
                            return None;
                        }
                        Err(crate::mm::vmm::MapError::ShootdownFailed(_)) => {
                            // Unreachable on a never-scheduled VSpace —
                            // the shootdown targets only the initiator —
                            // but if it ever fired the frame must be
                            // RETAINED (stale-remote contract), not freed.
                            serial_println!("[ELF] segment map: shootdown failed; frame retained");
                            return None;
                        }
                    }
                    if loaded_pages_count >= MAX_LOADED_PAGES {
                        serial_println!(
                            "[ELF] loaded_pages array capacity exceeded (max 512 pages)"
                        );
                        return None;
                    }
                    loaded_pages[loaded_pages_count] = Some(LoadedPage {
                        vaddr_page,
                        phys: frame,
                        flags: seg_flags,
                    });
                    loaded_pages_count += 1;
                    frame
                };

                // Copy the segment slice that intersects this page.
                let file_start = vaddr_page;
                let file_end = file_start.checked_add(PAGE_SIZE as u64)?;
                let segment_file_start = phdr.p_vaddr;
                let segment_file_end = phdr.p_vaddr.checked_add(phdr.p_filesz)?;

                let copy_start = core::cmp::max(file_start, segment_file_start);
                let copy_end = core::cmp::min(file_end, segment_file_end);

                if copy_start < copy_end {
                    let copy_delta = copy_start.checked_sub(segment_file_start)?;
                    let file_offset = phdr.p_offset.checked_add(copy_delta)?;
                    let copy_size = (copy_end - copy_start) as usize;
                    let page_offset = (copy_start - file_start) as usize;
                    let src_end = (file_offset as usize).checked_add(copy_size)?;
                    if src_end > elf_data.len() {
                        serial_println!("[ELF] Segment copy range out of bounds");
                        return None;
                    }

                    let direct_vaddr = phys
                        .as_u64()
                        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)?
                        as *mut u8;
                    unsafe {
                        let dst = direct_vaddr.add(page_offset);
                        let src = elf_data.as_ptr().add(file_offset as usize);
                        core::ptr::copy_nonoverlapping(src, dst, copy_size);
                    }
                }
            }
        }
    }

    // `e_entry` was validated before the segment loop (non-zero, inside
    // the canonical user half — parity with elfplan).
    Some(header.e_entry)
}
