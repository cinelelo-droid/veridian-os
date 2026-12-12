//! # ELF Loader
//!
//! A minimal ELF64 parser to load the init process into a new VSpace.
//!
//! Uses static pre-allocated arrays to achieve zero-dynamic-allocation.

use crate::mm::address::{PhysAddr, VirtAddr, PAGE_SIZE};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::serial_println;
use spin::Mutex;

const MAX_LOADED_PAGES: usize = 2048;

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

#[derive(Clone, Copy)]
struct LoadedPage {
    vaddr_page: u64,
    phys: PhysAddr,
    flags: PageFlags,
}

struct OverlapTable {
    pages: [Option<LoadedPage>; MAX_LOADED_PAGES],
    count: usize,
}

static ELF_OVERLAP_TABLE: Mutex<OverlapTable> = Mutex::new(OverlapTable {
    pages: [const { None }; MAX_LOADED_PAGES],
    count: 0,
});

/// Serializes `load_elf` so only one overlap table is in use at a time.
static ELF_LOAD_SERIAL: Mutex<()> = Mutex::new(());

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

    let _load_serial = ELF_LOAD_SERIAL.lock();
    {
        let mut table = ELF_OVERLAP_TABLE.lock();
        table.count = 0;
    }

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

            let seg_end_file = phdr.p_offset.checked_add(phdr.p_filesz)?;
            if seg_end_file as usize > elf_data.len() {
                serial_println!("[ELF] PT_LOAD file range out of bounds");
                return None;
            }

            // Validate that the segment maps into user space (lower half).
            // Without this, a malicious ELF could map segments into the
            // kernel's upper-half address space, overlapping kernel mappings.
            const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000;
            let start_vaddr = phdr.p_vaddr;
            if start_vaddr >= USER_SPACE_LIMIT {
                serial_println!("[ELF] PT_LOAD vaddr in kernel space");
                return None;
            }

            let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?;
            if end_vaddr > USER_SPACE_LIMIT {
                serial_println!("[ELF] PT_LOAD segment extends into kernel space");
                return None;
            }

            let seg_flags = segment_page_flags(phdr.p_flags);

            // Align to pages
            let start_page = start_vaddr & !(PAGE_SIZE as u64 - 1);
            let end_page = end_vaddr
                .checked_add(PAGE_SIZE as u64 - 1)?
                & !(PAGE_SIZE as u64 - 1);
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

                enum PagePlan {
                    Existing {
                        idx: usize,
                        phys: PhysAddr,
                        merged_flags: PageFlags,
                        needs_remap: bool,
                    },
                    New,
                }

                let plan = {
                    let table = ELF_OVERLAP_TABLE.lock();
                    let mut existing_idx = None;
                    for idx in 0..table.count {
                        if let Some(ref p) = table.pages[idx] {
                            if p.vaddr_page == vaddr_page {
                                existing_idx = Some(idx);
                                break;
                            }
                        }
                    }

                    if let Some(idx) = existing_idx {
                        let existing = table.pages[idx].as_ref().unwrap();
                        let merged_flags = match merge_page_flags(existing.flags, seg_flags) {
                            Some(f) => f,
                            None => return None,
                        };
                        let needs_remap = merged_flags.bits() != existing.flags.bits();
                        PagePlan::Existing {
                            idx,
                            phys: existing.phys,
                            merged_flags,
                            needs_remap,
                        }
                    } else {
                        PagePlan::New
                    }
                };

                let phys = match plan {
                    PagePlan::Existing {
                        idx,
                        phys,
                        merged_flags,
                        needs_remap,
                    } => {
                        if needs_remap {
                            vspace
                                .map_page(vaddr, phys, merged_flags)
                                .expect("Failed to remap ELF segment page");
                        }
                        let mut table = ELF_OVERLAP_TABLE.lock();
                        table.pages[idx].as_mut().unwrap().flags = merged_flags;
                        phys
                    }
                    PagePlan::New => {
                        let frame = crate::mm::pmm::PMM
                            .lock()
                            .allocate_with_color(0, cache_color)
                            .expect("Failed to allocate physical frame for ELF segment");

                        let direct_ptr = frame
                            .as_u64()
                            .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)?
                            as *mut u8;
                        unsafe {
                            core::ptr::write_bytes(direct_ptr, 0, PAGE_SIZE as usize);
                        }

                        vspace
                            .map_page(vaddr, frame, seg_flags)
                            .expect("Failed to map ELF segment page");

                        let mut table = ELF_OVERLAP_TABLE.lock();
                        if table.count >= MAX_LOADED_PAGES {
                            serial_println!(
                                "[ELF] loaded_pages array capacity exceeded (max {} pages)",
                                MAX_LOADED_PAGES
                            );
                            return None;
                        }
                        let slot = table.count;
                        table.pages[slot] = Some(LoadedPage {
                            vaddr_page,
                            phys: frame,
                            flags: seg_flags,
                        });
                        table.count += 1;
                        frame
                    }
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

    // Validate entry point is in user space.
    const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000;
    if header.e_entry >= USER_SPACE_LIMIT {
        serial_println!("[ELF] Entry point in kernel space");
        return None;
    }

    Some(header.e_entry)
}
