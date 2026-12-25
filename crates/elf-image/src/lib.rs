//! `elf_image` -- strict validation of an untrusted ELF program image.
//!
//! The process manager loads two kinds of program: members of the boot
//! image (built with the system) and files of the writable `disk:`
//! namespace. The second kind is untrusted input, so before any kernel
//! object exists for it the whole image must satisfy [`validate`].
//!
//! The rules are stricter than what the loader needs to be memory safe:
//! an image either has exactly the shape the loader maps, or it is
//! refused. There is no "ignore and continue" for a segment the loader
//! could not honour (dynamic linking, TLS).
//!
//! Pure: no `unsafe`, no allocation, no syscalls. The caller must own the
//! bytes (nobody else may write them) from this check until the last use.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

const EHDR: usize = 64;
const PHDR: usize = 56;
const PAGE: u64 = 4096;

const PT_NULL: u32 = 0;
const PT_LOAD: u32 = 1;
const PT_NOTE: u32 = 4;
const PT_PHDR: u32 = 6;
/// `PT_GNU_EH_FRAME`, `PT_GNU_STACK`, `PT_GNU_RELRO`, `PT_GNU_PROPERTY`:
/// descriptive only; the loader never grants anything because of them
/// (the stack is always non-executable).
const PT_GNU: core::ops::RangeInclusive<u32> = 0x6474_e550..=0x6474_e553;

const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

/// Program headers accepted at most (bounds the pairwise overlap check).
pub const MAX_PHDRS: usize = 16;

/// What the loader can map.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Lowest address a segment may start at (page aligned).
    pub vaddr_min: u64,
    /// One past the highest address a segment may reach (page aligned).
    pub vaddr_max: u64,
    /// Pages all PT_LOAD segments may take together.
    pub max_pages: u64,
}

/// A validated image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    pub entry: u64,
    /// PT_LOAD pages -- the same count the loader stages.
    pub pages: u64,
}

/// Why an image was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Shorter than an ELF header.
    Truncated,
    Magic,
    /// Not ELFCLASS64 / little endian / version 1 / SysV-or-none ABI.
    Ident,
    /// Not `ET_EXEC`.
    Type,
    /// Not x86-64.
    Machine,
    /// Header sizes or version field do not match ELF64.
    Header,
    /// Program header table missing, too long or outside the file.
    PhTable,
    /// A program header type the loader does not implement.
    SegmentType,
    /// `p_filesz > p_memsz`, empty, or file range outside the file.
    SegmentBounds,
    /// Segment address range outside the allowed window (or wrapping).
    SegmentRange,
    /// `p_align`/`p_offset`/`p_vaddr` incoherent.
    SegmentAlign,
    /// Writable and executable, not readable, or unknown flag bits.
    SegmentFlags,
    /// Two segments touch the same page.
    Overlap,
    /// Entry point not inside the file-backed part of an executable segment.
    Entry,
    /// Well formed, but needs more pages than the program budget.
    TooManyPages,
}

impl Refusal {
    /// Short tag for a log line.
    pub fn tag(self) -> &'static str {
        match self {
            Refusal::Truncated => "truncated",
            Refusal::Magic => "magic",
            Refusal::Ident => "ident",
            Refusal::Type => "type",
            Refusal::Machine => "machine",
            Refusal::Header => "header",
            Refusal::PhTable => "ph-table",
            Refusal::SegmentType => "segment-type",
            Refusal::SegmentBounds => "segment-bounds",
            Refusal::SegmentRange => "segment-range",
            Refusal::SegmentAlign => "segment-align",
            Refusal::SegmentFlags => "segment-flags",
            Refusal::Overlap => "overlap",
            Refusal::Entry => "entry",
            Refusal::TooManyPages => "too-many-pages",
        }
    }
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut w = [0u8; 8];
    w.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(w)
}

/// Validate a whole image held in memory. On `Ok` every PT_LOAD segment is
/// inside the file, inside `[vaddr_min, vaddr_max)`, page-disjoint from the
/// others, never writable and executable, and the entry point is code that
/// came from the file.
pub fn validate(image: &[u8], limits: &Limits) -> Result<Image, Refusal> {
    if image.len() < EHDR {
        return Err(Refusal::Truncated);
    }
    if image[..4] != [0x7f, b'E', b'L', b'F'] {
        return Err(Refusal::Magic);
    }
    // class 64, little endian, version 1, OSABI 0 (SysV) or 3 (GNU).
    if image[4] != 2 || image[5] != 1 || image[6] != 1 || !matches!(image[7], 0 | 3) {
        return Err(Refusal::Ident);
    }
    if u16_at(image, 16) != 2 {
        return Err(Refusal::Type);
    }
    if u16_at(image, 18) != 62 {
        return Err(Refusal::Machine);
    }
    if u32_at(image, 20) != 1
        || u16_at(image, 52) as usize != EHDR
        || u16_at(image, 54) as usize != PHDR
    {
        return Err(Refusal::Header);
    }
    let entry = u64_at(image, 24);
    let phoff = u64_at(image, 32);
    let phnum = u16_at(image, 56) as usize;
    if phnum == 0 || phnum > MAX_PHDRS || phoff < EHDR as u64 {
        return Err(Refusal::PhTable);
    }
    match phoff.checked_add((phnum * PHDR) as u64) {
        Some(end) if end <= image.len() as u64 => {}
        _ => return Err(Refusal::PhTable),
    }
    let phoff = phoff as usize; // <= image.len()

    // Page spans of the accepted segments: [first, end).
    let mut spans = [(0u64, 0u64); MAX_PHDRS];
    let mut loads = 0usize;
    let mut pages = 0u64;
    let mut entry_ok = false;
    for i in 0..phnum {
        let p = &image[phoff + i * PHDR..phoff + (i + 1) * PHDR];
        let kind = u32_at(p, 0);
        match kind {
            PT_LOAD => {}
            PT_NULL | PT_NOTE | PT_PHDR => continue,
            k if PT_GNU.contains(&k) => continue,
            _ => return Err(Refusal::SegmentType),
        }
        let flags = u32_at(p, 4);
        let offset = u64_at(p, 8);
        let vaddr = u64_at(p, 16);
        let filesz = u64_at(p, 32);
        let memsz = u64_at(p, 40);
        let align = u64_at(p, 48);

        if flags & !(PF_R | PF_W | PF_X) != 0
            || flags & PF_R == 0
            || flags & (PF_W | PF_X) == (PF_W | PF_X)
        {
            return Err(Refusal::SegmentFlags);
        }
        if memsz == 0 || filesz > memsz {
            return Err(Refusal::SegmentBounds);
        }
        match offset.checked_add(filesz) {
            Some(end) if end <= image.len() as u64 => {}
            _ => return Err(Refusal::SegmentBounds),
        }
        if align > 1
            && (!align.is_power_of_two() || vaddr % align != offset % align)
        {
            return Err(Refusal::SegmentAlign);
        }
        let end = match vaddr.checked_add(memsz) {
            Some(end) if vaddr >= limits.vaddr_min && end <= limits.vaddr_max => end,
            _ => return Err(Refusal::SegmentRange),
        };
        let first = vaddr / PAGE;
        let last = end.div_ceil(PAGE);
        if spans[..loads].iter().any(|&(a, b)| first < b && a < last) {
            return Err(Refusal::Overlap);
        }
        spans[loads] = (first, last);
        loads += 1;
        pages += last - first; // <= MAX_PHDRS * vaddr_max / PAGE: no overflow
        if flags & PF_X != 0 && entry >= vaddr && entry - vaddr < filesz {
            entry_ok = true;
        }
    }
    if !entry_ok {
        return Err(Refusal::Entry);
    }
    if pages > limits.max_pages {
        return Err(Refusal::TooManyPages);
    }
    Ok(Image { entry, pages })
}

#[cfg(test)]
mod tests;
