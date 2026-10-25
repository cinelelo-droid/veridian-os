//! Validated ELF64 `PT_LOAD` planning for the init-loader spawn paths.
//!
//! Pure data-in/data-out module: no syscalls, no allocation, no `unsafe`.
//! Header and program-header fields are read by explicit byte offsets
//! (`from_le_bytes`), so neither alignment nor field ordering is trusted.
//!
//! Contract (mirrors the kernel-side loader `kernel/src/loader/elf.rs`):
//! - `e_phoff + e_phentsize * e_phnum` must fit inside the image (checked);
//! - every `PT_LOAD` must satisfy `p_offset + p_filesz <= image.len()`
//!   (checked) — the previous `spawn_virtio_driver` copy loop skipped this
//!   validation and could read past the end of the tar member;
//! - `p_filesz <= p_memsz`;
//! - `p_vaddr` must lie above the null page (`>= PAGE_SIZE`; the
//!   loader maps whole pages from `p_vaddr` rounded down) — the null
//!   page is unmappable
//!   (`SYS_VSPACE_MAP_FRAME` rejects `vaddr == 0`, so the kernel loader
//!   does too);
//! - `p_vaddr + p_memsz` must not wrap and the whole segment must stay
//!   below `user_space_limit` — the canonical user-half top + 1 shared by
//!   both loaders (`mm::user_range::USER_CANONICAL_TOP + 1`);
//! - `p_memsz == 0` segments are skipped (same as the kernel loader);
//! - `e_entry` must be non-zero and below `user_space_limit`.
//!
//! The loader consumes `LoadSegment::file_range_for_page` per mapped page;
//! every byte it copies is guaranteed in-bounds by construction.

/// `p_type` value for a loadable segment.
pub const PT_LOAD: u32 = 1;
/// `p_flags` execute bit.
pub const PF_X: u32 = 1;
/// `p_flags` write bit.
pub const PF_W: u32 = 2;

/// Loader page granularity — all binaries are linked with
/// `-z max-page-size=4096`, so PT_LOAD ranges are page-congruent.
pub const PAGE_SIZE: u64 = 4096;

const EHDR_SIZE: usize = 64;
const PHDR_SIZE: usize = 56;
const EM_X86_64: u16 = 0x3E;
const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfError {
    TooSmall,
    BadMagic,
    NotClass64,
    NotLittleEndian,
    NotX86_64,
    PhdrEntryTooSmall,
    PhdrTableOutOfBounds,
    SegmentFileOutOfBounds,
    SegmentAddressOverflow,
    SegmentBeyondUserLimit,
    SegmentNullVaddr,
    FileSzExceedsMemSz,
    BadEntryPoint,
}

/// A validated `PT_LOAD` program header. Invariants (established by
/// `ElfImage::parse`): `offset + filesz <= image len`, `filesz <= memsz`,
/// `vaddr >= PAGE_SIZE`, `vaddr + memsz` does not wrap, `memsz > 0`, and
/// `vaddr + memsz <= user_space_limit`.
#[derive(Debug, Clone, Copy)]
pub struct LoadSegment {
    pub vaddr: u64,
    pub offset: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub flags: u32,
}

impl LoadSegment {
    /// First page-aligned virtual address covered by the segment.
    pub fn start_page(&self) -> u64 {
        self.vaddr & !(PAGE_SIZE - 1)
    }

    /// End of the last covered page (exclusive). Cannot wrap:
    /// `vaddr + memsz <= user_space_limit` was checked at parse time.
    pub fn end_page(&self) -> u64 {
        (self.vaddr + self.memsz + (PAGE_SIZE - 1)) & !(PAGE_SIZE - 1)
    }

    /// Number of 4 KiB pages the segment occupies.
    pub fn page_count(&self) -> u64 {
        (self.end_page() - self.start_page()) / PAGE_SIZE
    }

    /// File-backed copy range intersecting `page_vaddr`, if any.
    ///
    /// Returns `(file_offset, copy_len, dst_page_offset)`:
    /// `copy_len` bytes from `image[file_offset..]` belong at
    /// `page_vaddr + dst_page_offset` in the target address space.
    /// `file_offset + copy_len <= image.len()` holds by construction.
    /// Bytes outside the returned range are zero-filled (covers `.bss`
    /// and NOLOAD sections such as the driver's `.g3_dma` window).
    pub fn file_range_for_page(&self, page_vaddr: u64) -> Option<(u64, usize, usize)> {
        let file_start = self.vaddr;
        let file_end = self.vaddr + self.filesz; // filesz <= memsz: no wrap
        let copy_start = core::cmp::max(file_start, page_vaddr);
        let copy_end = core::cmp::min(file_end, page_vaddr + PAGE_SIZE);
        if copy_start >= copy_end {
            return None;
        }
        Some((
            self.offset + (copy_start - self.vaddr),
            (copy_end - copy_start) as usize,
            (copy_start - page_vaddr) as usize,
        ))
    }
}

/// A fully validated ELF64 image: header + every `PT_LOAD` checked at
/// parse time, so iteration and page planning cannot fail afterwards.
#[derive(Debug, PartialEq, Eq)]
pub struct ElfImage<'a> {
    data: &'a [u8],
    entry: u64,
    phoff: usize,
    phentsize: usize,
    phnum: usize,
}

struct RawPhdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_filesz: u64,
    p_memsz: u64,
}

fn u16_at(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([data[off], data[off + 1]])
}

fn u32_at(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn u64_at(data: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        data[off],
        data[off + 1],
        data[off + 2],
        data[off + 3],
        data[off + 4],
        data[off + 5],
        data[off + 6],
        data[off + 7],
    ])
}

impl<'a> ElfImage<'a> {
    /// Parse and fully validate the ELF image. `user_space_limit` is the
    /// exclusive upper bound for segment virtual addresses and the entry
    /// point — both loaders pass `USER_CANONICAL_TOP + 1`
    /// (`0x0000_8000_0000_0000`), so anything at or above it is
    /// non-canonical or kernel-half.
    ///
    /// On `Ok` every `PT_LOAD` in the image satisfies the module-contract
    /// invariants — a malformed image rejects before the loader maps a
    /// single page, rather than partway through the segment loop.
    pub fn parse(data: &'a [u8], user_space_limit: u64) -> Result<Self, ElfError> {
        if data.len() < EHDR_SIZE {
            return Err(ElfError::TooSmall);
        }
        if data[0] != 0x7F || data[1] != b'E' || data[2] != b'L' || data[3] != b'F' {
            return Err(ElfError::BadMagic);
        }
        if data[4] != ELFCLASS64 {
            return Err(ElfError::NotClass64);
        }
        if data[5] != ELFDATA2LSB {
            return Err(ElfError::NotLittleEndian);
        }
        if u16_at(data, 18) != EM_X86_64 {
            return Err(ElfError::NotX86_64);
        }

        let entry = u64_at(data, 24);
        let phoff_u64 = u64_at(data, 32);
        let phentsize = u16_at(data, 54) as usize;
        let phnum = u16_at(data, 56) as usize;

        if phnum > 0 && phentsize < PHDR_SIZE {
            return Err(ElfError::PhdrEntryTooSmall);
        }
        let phoff = usize::try_from(phoff_u64).map_err(|_| ElfError::PhdrTableOutOfBounds)?;
        let table_end = phentsize
            .checked_mul(phnum)
            .and_then(|t| phoff.checked_add(t))
            .ok_or(ElfError::PhdrTableOutOfBounds)?;
        if table_end > data.len() {
            return Err(ElfError::PhdrTableOutOfBounds);
        }

        let image = ElfImage {
            data,
            entry,
            phoff,
            phentsize,
            phnum,
        };

        // Validate the entry point up front: the syscall layer rejects a
        // zero or kernel-half RIP anyway, so fail before any mapping.
        if entry == 0 || entry >= user_space_limit {
            return Err(ElfError::BadEntryPoint);
        }

        // Up-front per-segment validation so `load_segments()` is
        // infallible and no spawn dies with a half-mapped VSpace.
        for i in 0..phnum {
            let ph = read_phdr(data, phoff, phentsize, i);
            if ph.p_type != PT_LOAD || ph.p_memsz == 0 {
                continue;
            }
            validate_segment(&ph, data.len(), user_space_limit)?;
        }

        Ok(image)
    }

    /// ELF entry point (`e_entry`), validated `< user_space_limit`.
    pub fn entry(&self) -> u64 {
        self.entry
    }

    /// The raw image bytes (source for `LoadSegment::file_range_for_page`).
    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    /// Iterate the validated `PT_LOAD` segments (`p_memsz == 0` skipped).
    pub fn load_segments(&self) -> LoadSegments<'a> {
        LoadSegments {
            data: self.data,
            phoff: self.phoff,
            phentsize: self.phentsize,
            phnum: self.phnum,
            index: 0,
        }
    }
}

fn read_phdr(data: &[u8], phoff: usize, phentsize: usize, index: usize) -> RawPhdr {
    // `phoff + index * phentsize + PHDR_SIZE <= data.len()` was
    // established by the table-bounds check in `parse`.
    let base = phoff + index * phentsize;
    RawPhdr {
        p_type: u32_at(data, base),
        p_flags: u32_at(data, base + 4),
        p_offset: u64_at(data, base + 8),
        p_vaddr: u64_at(data, base + 16),
        p_filesz: u64_at(data, base + 32),
        p_memsz: u64_at(data, base + 40),
    }
}

fn validate_segment(
    ph: &RawPhdr,
    data_len: usize,
    user_space_limit: u64,
) -> Result<(), ElfError> {
    // File range must lie inside the image — this is the bound the old
    // `spawn_virtio_driver` copy loop was missing (out-of-bounds read).
    let file_end = ph
        .p_offset
        .checked_add(ph.p_filesz)
        .ok_or(ElfError::SegmentAddressOverflow)?;
    if file_end > data_len as u64 {
        return Err(ElfError::SegmentFileOutOfBounds);
    }
    if ph.p_filesz > ph.p_memsz {
        return Err(ElfError::FileSzExceedsMemSz);
    }
    // The null page is unmappable everywhere else in the system
    // (`SYS_VSPACE_MAP_FRAME`/`SYS_VSPACE_MAP_ANON` reject `vaddr == 0`
    // and the kernel loader does too) — reject at parse time so the
    // loader never maps page zero.
    // Page granularity: the loader maps from `start_page()` (vaddr
    // rounded down), so any vaddr below PAGE_SIZE would map page zero
    // just like vaddr 0 (found by tools/fuzz `kernel_elf`, which runs the
    // same image through both loaders).
    if ph.p_vaddr < PAGE_SIZE {
        return Err(ElfError::SegmentNullVaddr);
    }
    let seg_end = ph
        .p_vaddr
        .checked_add(ph.p_memsz)
        .ok_or(ElfError::SegmentAddressOverflow)?;
    if ph.p_vaddr >= user_space_limit || seg_end > user_space_limit {
        return Err(ElfError::SegmentBeyondUserLimit);
    }
    Ok(())
}

/// Iterator over an [`ElfImage`]'s validated `PT_LOAD` segments.
pub struct LoadSegments<'a> {
    data: &'a [u8],
    phoff: usize,
    phentsize: usize,
    phnum: usize,
    index: usize,
}

impl Iterator for LoadSegments<'_> {
    type Item = LoadSegment;

    fn next(&mut self) -> Option<LoadSegment> {
        while self.index < self.phnum {
            let ph = read_phdr(self.data, self.phoff, self.phentsize, self.index);
            self.index += 1;
            if ph.p_type == PT_LOAD && ph.p_memsz != 0 {
                return Some(LoadSegment {
                    vaddr: ph.p_vaddr,
                    offset: ph.p_offset,
                    filesz: ph.p_filesz,
                    memsz: ph.p_memsz,
                    flags: ph.p_flags,
                });
            }
        }
        None
    }
}
