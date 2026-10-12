//! Strict preflight for runtime-installed, untrusted ELF64 images.
//! Enforces the native ELF64 header/table geometry and bounded mappings.
//! No allocations or mappings occur in this validator.

use veridian_shared::ddenv::DDENV_MAP_VADDR;

const PAGE: u64 = 4096;
const USER_END: u64 = 0x0000_8000_0000_0000;
const STACK_END: u64 = 0x0000_7FFF_FFFF_0000;
const STACK_BASE: u64 = STACK_END - 4 * PAGE;
const TELEMETRY: u64 = 0x0000_7FFF_FF00_0000;
const PH_MAX: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Malformed,
    TooLarge,
}

fn word<const N: usize>(image: &[u8], off: usize) -> Result<[u8; N], Error> {
    image
        .get(off..off.checked_add(N).ok_or(Error::Malformed)?)
        .ok_or(Error::Malformed)?
        .try_into()
        .map_err(|_| Error::Malformed)
}

pub fn validate(image: &[u8], page_budget: u64) -> Result<u64, Error> {
    let bad = Error::Malformed;
    if image.len() < 64
        || image[..7] != [0x7f, b'E', b'L', b'F', 2, 1, 1]
        || u16::from_le_bytes(word(image, 16)?) != 2
        || u16::from_le_bytes(word(image, 18)?) != 62
        || u32::from_le_bytes(word(image, 20)?) != 1
        || u16::from_le_bytes(word(image, 52)?) != 64
        || u16::from_le_bytes(word(image, 54)?) != 56
    {
        return Err(bad);
    }
    let entry = u64::from_le_bytes(word(image, 24)?);
    let table = usize::try_from(u64::from_le_bytes(word(image, 32)?)).map_err(|_| bad)?;
    let count = u16::from_le_bytes(word(image, 56)?) as usize;
    if !(1..=PH_MAX).contains(&count)
        || table < 64
        || table % 8 != 0
        || table.checked_add(count * 56).ok_or(bad)? > image.len()
    {
        return Err(bad);
    }
    let mut ranges = [(0, 0); PH_MAX];
    let mut loads = 0;
    let mut pages = 0u64;
    let mut entry_ok = false;
    for i in 0..count {
        let at = table + i * 56;
        let kind = u32::from_le_bytes(word(image, at)?);
        // A static native executable needs no dynamic linker. Other
        // metadata headers are ignored by the existing native loader.
        if kind == 2 || kind == 3 {
            return Err(bad);
        }
        if kind != 1 {
            continue;
        }
        let flags = u32::from_le_bytes(word(image, at + 4)?);
        let off = u64::from_le_bytes(word(image, at + 8)?);
        let va = u64::from_le_bytes(word(image, at + 16)?);
        let file = u64::from_le_bytes(word(image, at + 32)?);
        let mem = u64::from_le_bytes(word(image, at + 40)?);
        let align = u64::from_le_bytes(word(image, at + 48)?);
        if file > mem
            || off.checked_add(file).ok_or(bad)? > image.len() as u64
            || flags & !7 != 0
            || flags & 3 == 3
            || (align > 1 && (!align.is_power_of_two() || va % align != off % align))
        {
            return Err(bad);
        }
        if mem == 0 {
            continue;
        }
        let end = va.checked_add(mem).ok_or(bad)?;
        let lo = va & !(PAGE - 1);
        let hi = end.checked_add(PAGE - 1).ok_or(bad)? & !(PAGE - 1);
        if lo < PAGE
            || hi > USER_END
            || (lo < STACK_END && hi > STACK_BASE)
            || (lo < DDENV_MAP_VADDR + PAGE && hi > DDENV_MAP_VADDR)
            || (lo < TELEMETRY + PAGE && hi > TELEMETRY)
            || ranges[..loads].iter().any(|&(a, b)| lo < b && hi > a)
        {
            return Err(bad);
        }
        ranges[loads] = (lo, hi);
        loads += 1;
        pages = pages.checked_add((hi - lo) / PAGE).ok_or(bad)?;
        if pages > page_budget {
            return Err(Error::TooLarge);
        }
        // The entry must name file-backed executable bytes, not BSS.
        entry_ok |= flags & 1 != 0 && entry >= va && entry < va + file;
    }
    if loads == 0 || !entry_ok {
        return Err(bad);
    }
    Ok(pages)
}
