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

/// F-LO-1-1: the user-half boundary derives from the paging layer's
/// single constant (`USER_CANONICAL_TOP`), never a second literal that
/// can drift — the 2^63 bound this replaced let `[2^47, 2^63)` index
/// kernel-half PML4 slots. Exclusive bound: a vaddr `>=` this refuses.
const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;

/// F-LD2-2: the user-VA floor -- `[0, MIN_USER_VA)` is the low guard
/// band that stays unmapped (the conventional empty NULL/near-null
/// region; every shipped userland image links at `0x400000`). A
/// PT_LOAD or entry inside it arms fail-silent low pages -- a userland
/// null deref must fault, never land on a mapped page.
const MIN_USER_VA: u64 = 0x400000;

/// F-LO-1-3: true iff the page band `[start_page, end_page)` collides
/// with any VA window the loader reserves over (roottask path:
/// telemetry/inventory/stacks mapped first, initramfs mapped after the
/// ELF) or under (consumer path: the component stack band mapped before
/// the ELF) — a PT_LOAD claiming one is refused rather than orphaned or
/// clobbered. `initramfs_size` is caller-known, so it arrives as a
/// parameter (0 = no initramfs window); every other window derives from
/// the same constants the map legs use — a single literal truth.
fn vaddr_overlaps_reserved(start_page: u64, end_page: u64, initramfs_size: u64) -> bool {
    let overlaps = |base: u64, size: u64| -> bool {
        start_page < base.saturating_add(size) && end_page > base
    };
    if overlaps(crate::loader::TELEMETRY_USER_VA, PAGE_SIZE)
        || overlaps(veridian_shared::inventory::INVENTORY_MAP_VADDR, PAGE_SIZE)
        || overlaps(
            crate::loader::INITRAMFS_USER_VA,
            initramfs_size.saturating_add(PAGE_SIZE - 1) & !(PAGE_SIZE - 1),
        )
    {
        return true;
    }
    if crate::loader::USER_STACK_TOPS.iter().any(|&top| {
        overlaps(
            top - crate::loader::USER_STACK_PAGES * PAGE_SIZE,
            crate::loader::USER_STACK_PAGES * PAGE_SIZE,
        )
    }) {
        return true;
    }
    component_stack_overlaps(start_page, end_page)
}

/// The component stack band is reserved only under component-manifest
/// (the band's consts live beside the map leg that reserves it).
#[cfg(feature = "component-manifest")]
fn component_stack_overlaps(start_page: u64, end_page: u64) -> bool {
    let overlaps = |base: u64, size: u64| -> bool {
        start_page < base.saturating_add(size) && end_page > base
    };
    overlaps(
        crate::component::consumer::STACK_TOP
            - crate::component::consumer::STACK_PAGES * PAGE_SIZE,
        crate::component::consumer::STACK_PAGES * PAGE_SIZE,
    )
}

#[cfg(not(feature = "component-manifest"))]
fn component_stack_overlaps(_start_page: u64, _end_page: u64) -> bool {
    false
}

#[derive(Clone, Copy)]
struct LoadedPage {
    vaddr_page: u64,
    phys: PhysAddr,
    flags: PageFlags,
}

/// F-LO-1-2: refuse W+X at the mint — a writable+executable PTE is
/// exactly the shape `map_page`'s W^X panic! rejects, so it must never
/// reach the mapper (the same refusal merge_page_flags makes below).
fn segment_page_flags(p_flags: u32) -> Option<PageFlags> {
    if (p_flags & PF_W) != 0 && (p_flags & PF_X) != 0 {
        return None;
    }
    let mut flags = PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED;
    if (p_flags & PF_W) != 0 {
        flags = flags.union(PageFlags::WRITABLE);
    }
    if (p_flags & PF_X) == 0 {
        flags = flags.union(PageFlags::NO_EXECUTE);
    }
    Some(flags)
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
pub fn load_elf(
    elf_data: &[u8],
    pml4_phys: PhysAddr,
    cache_color: Option<usize>,
    initramfs_size: u64,
) -> Option<u64> {
    if elf_data.len() < core::mem::size_of::<Elf64Ehdr>() {
        serial_println!("[ELF] Binary too small to contain header");
        return None;
    }

    let header_ptr = elf_data.as_ptr() as *const Elf64Ehdr;
    // Use read_unaligned: the ELF buffer is byte-sliced and may not satisfy
    // the 8-byte alignment required for the C structs (D14/unsafe).
    // SAFETY: `header_ptr` names the window/frame mapped or bounded above.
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

    // F-LO-1-7: only ELF64 little-endian current-version EXEC/DYN —
    // class/data/version/type were never read, so a BE or ELF32 or
    // relocatable byte stream was parsed as an ELF64-LE executable.
    if header.e_ident[4] != 2
        || header.e_ident[5] != 1
        || header.e_ident[6] != 1
        || header.e_version != 1
        || (header.e_type != 2 && header.e_type != 3)
    {
        serial_println!("[ELF] Unsupported ELF class/data/version/type");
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

    if phdr_size < min_phdr_size {
        serial_println!("[ELF] Program header entry smaller than Elf64Phdr");
        return None;
    }

    let table_size = phdr_size.checked_mul(phdr_num)?;
    let table_end = phdr_offset.checked_add(table_size)?;
    if table_end > elf_data.len() {
        serial_println!("[ELF] Program header table out of bounds");
        return None;
    }

    let mut vspace = PageTableManager::new_for_process(pml4_phys);

    // Use stack array to track loaded pages and avoid dynamic allocation
    const MAX_LOADED_PAGES: usize = 512;
    let mut loaded_pages: [Option<LoadedPage>; MAX_LOADED_PAGES] =
        [const { None }; MAX_LOADED_PAGES];
    let mut loaded_pages_count = 0;
    // F-LD-4: armed only by a PT_LOAD that clears every gate below —
    // the entry gate then requires e_entry inside the segment's byte
    // range [p_vaddr, p_vaddr + p_memsz), not merely a mapped page.
    let mut entry_in_exec_segment = false;

    for i in 0..phdr_num {
        let entry_start = phdr_offset.checked_add(i.checked_mul(phdr_size)?)?;
        let entry_end = entry_start.checked_add(min_phdr_size)?;
        if entry_end > elf_data.len() {
            serial_println!("[ELF] Program header entry out of bounds");
            return None;
        }

        // SAFETY: `entry_start` is bounded by the out-of-bounds check above; stays inside `elf_data`.
        let phdr_ptr = unsafe { elf_data.as_ptr().add(entry_start) as *const Elf64Phdr };
        // SAFETY: `phdr_ptr` names the window/frame mapped or bounded above.
        let phdr = unsafe { core::ptr::read_unaligned(phdr_ptr) };

        if phdr.p_type == PT_LOAD {
            // F-LO-1-6: file bytes may never exceed the segment's
            // in-memory extent (ELF spec: filesz <= memsz); the parser
            // accepted the inverse and let extra file bytes land in
            // tail-page slack.
            if phdr.p_filesz > phdr.p_memsz {
                serial_println!("[ELF] PT_LOAD filesz exceeds memsz");
                return None;
            }
            if phdr.p_memsz == 0 {
                continue;
            }
            // F-LD-4: a PT_LOAD declaring `p_flags == 0` ("no access")
            // materializes nothing — skipping keeps its bytes uncopied
            // and its VA range unmapped, where the old flags arm read
            // "no access" as read-only data and silently widened it
            // into a user-readable mapping.
            if phdr.p_flags == 0 {
                continue;
            }

            let seg_end_file = phdr.p_offset.checked_add(phdr.p_filesz)?;
            if seg_end_file as usize > elf_data.len() {
                serial_println!("[ELF] PT_LOAD file range out of bounds");
                return None;
            }

            // Validate that the segment maps into user space (lower half).
            // Without this, a malicious ELF could map segments into the
            // kernel's upper-half address space, overlapping kernel mappings.
            let start_vaddr = phdr.p_vaddr;
            // F-LD2-2: the floor joins the ceiling -- a segment below
            // the user-VA floor maps the NULL/near-null band (a
            // `p_vaddr = 0` PT_LOAD arms the user NULL page).
            if start_vaddr < MIN_USER_VA {
                serial_println!("[ELF] PT_LOAD vaddr below user-space floor");
                return None;
            }
            if start_vaddr >= USER_SPACE_LIMIT {
                serial_println!("[ELF] PT_LOAD vaddr in kernel space");
                return None;
            }

            let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?;
            if end_vaddr > USER_SPACE_LIMIT {
                serial_println!("[ELF] PT_LOAD segment extends into kernel space");
                return None;
            }

            let seg_flags = segment_page_flags(phdr.p_flags)?;

            // Align to pages
            let start_page = start_vaddr & !(PAGE_SIZE as u64 - 1);
            let end_page = end_vaddr
                .checked_add(PAGE_SIZE as u64 - 1)?
                & !(PAGE_SIZE as u64 - 1);
            if end_page < start_page {
                serial_println!("[ELF] Segment wrap after page alignment");
                return None;
            }

            // F-LO-1-3: refuse a segment claiming a loader-reserved VA
            // window (telemetry/inventory/stacks/initramfs mapped over
            // the ELF, the component stack band mapped under it) —
            // otherwise a later map clobbers the segment's PTEs or the
            // segment's PTE write clobbers the reserved window.
            if vaddr_overlaps_reserved(start_page, end_page, initramfs_size) {
                serial_println!("[ELF] PT_LOAD collides with a reserved user VA window");
                return None;
            }

            let num_pages = ((end_page - start_page) / PAGE_SIZE as u64) as usize;
            if num_pages > MAX_LOADED_PAGES {
                serial_println!("[ELF] PT_LOAD segment too large ({} pages)", num_pages);
                return None;
            }

            // F-LD-4: exec-byte-range tracking for the entry gate
            // below — the entry must land inside [p_vaddr,
            // p_vaddr + p_memsz) of a segment that declares PF_X,
            // not merely inside a mapped page.
            if (phdr.p_flags & PF_X) != 0
                && header.e_entry >= phdr.p_vaddr
                && header.e_entry < end_vaddr
            {
                entry_in_exec_segment = true;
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
                        // F-LD-5: a refused remap propagates honestly —
                        // panic-on-alloc inside the parser turned
                        // unauthenticated initrd bytes into a boot panic.
                        if vspace
                            .map_page(vaddr, existing.phys, merged_flags)
                            .is_err()
                        {
                            serial_println!("[ELF] Failed to remap ELF segment page");
                            return None;
                        }
                        existing.flags = merged_flags;
                    }
                    existing.phys
                } else {
                    // F-LO-1-4: consult the bound BEFORE allocating,
                    // zeroing, and mapping — the array capacity check
                    // used to run after the page was already mapped,
                    // leaving an untracked mapped frame as residue.
                    if loaded_pages_count >= MAX_LOADED_PAGES {
                        serial_println!(
                            "[ELF] loaded_pages array capacity exceeded (max 512 pages)"
                        );
                        return None;
                    }
                    // F-LD-5: OOM inside load_elf propagates as None
                    // like every other refusal — the unauthenticated
                    // parser must not panic on a device-supplied ELF.
                    let Some(frame) = crate::mm::pmm::PMM
                        .lock()
                        .allocate_with_color(0, cache_color)
                    else {
                        serial_println!("[ELF] Failed to allocate physical frame for ELF segment");
                        return None;
                    };

                    let direct_ptr = frame
                        .as_u64()
                        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)?
                        as *mut u8;
                    // SAFETY: `direct_ptr` names the window/frame mapped or bounded above.
                    unsafe {
                        core::ptr::write_bytes(direct_ptr, 0, PAGE_SIZE as usize);
                    }

                    // F-LD-5: honest error — the frame is allocated
                    // but never mapped, unreachable by the destroy
                    // walk, so it returns to the PMM directly (the
                    // consumer stack leg does the same).
                    if vspace.map_page(vaddr, frame, seg_flags).is_err() {
                        serial_println!("[ELF] Failed to map ELF segment page");
                        let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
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
                    // SAFETY: `src` names the window/frame mapped or bounded above.
                    unsafe {
                        let dst = direct_vaddr.add(page_offset);
                        let src = elf_data.as_ptr().add(file_offset as usize);
                        core::ptr::copy_nonoverlapping(src, dst, copy_size);
                    }
                }
            }
        }
    }

    // Validate entry point is in user space.
    // F-LD2-2: the entry floor joins the ceiling -- an `e_entry` under
    // MIN_USER_VA lands in the unmapped NULL band even when it sits
    // inside a PF_X byte range (the exec-segment gate only proves the
    // range, not that the low page should exist).
    if header.e_entry < MIN_USER_VA {
        serial_println!("[ELF] Entry point below user-space floor");
        return None;
    }
    if header.e_entry >= USER_SPACE_LIMIT {
        serial_println!("[ELF] Entry point in kernel space");
        return None;
    }

    // F-LD-4 hardens F-LO-1-5: the entry must land inside the BYTE
    // range of a PT_LOAD that declares PF_X — the page-granular check
    // this replaces accepted entries into NX pages, W pages, and the
    // alignment-slack zeros before p_vaddr, which only faulted at
    // first fetch. A surviving flag also proves the entry page is
    // mapped executable: its segment cleared every gate above and the
    // W^X merge refuses the mixed alternative.
    if !entry_in_exec_segment {
        serial_println!("[ELF] Entry point outside every executable PT_LOAD byte range");
        return None;
    }

    Some(header.e_entry)
}
