//! Bounded USTAR (initramfs) file lookup for the component boot pipeline.
//!
//! The initramfs is a ustar archive assembled by the boot image builder
//! (`init/src/loader.rs` staging). `find_file` resolves a component's ELF
//! slice by name without allocation: it walks 512-byte headers with
//! fail-closed bounds and octal-size parsing.

/// Minimum bytes for a ustar header to be inspectable.
const HEADER_LEN: usize = 512;
/// ustar magic at offset 257.
const USTAR_MAGIC: &[u8; 6] = b"ustar\0";

/// Parse an octal ASCII field (NUL/space terminated) with checked bounds.
fn parse_octal(field: &[u8]) -> Option<u64> {
    let mut value: u64 = 0;
    let mut seen = false;
    for &b in field {
        if b == 0 || b == b' ' {
            if seen {
                break;
            }
            continue;
        }
        if !(b'0'..=b'7').contains(&b) {
            return None;
        }
        seen = true;
        value = value.checked_mul(8)?.checked_add((b - b'0') as u64)?;
    }
    Some(value)
}

/// Look up `name` in the ustar archive and return its data slice.
///
/// Fail-closed: returns `None` on any malformed header, unterminated
/// archive, size overflow, missing entry, or a duplicate member name
/// (two same-named regular files are ambiguous — the scan refuses both
/// rather than silently taking the first). Regular files only
/// (typeflag `'0'`); hard/symlinks are not component payloads.
///
/// F-CP-7: the scan walks the WHOLE archive. An all-zero block is an
/// end-of-archive marker, not an entry — it is skipped, not halted on,
/// so a member written after an early EoA marker still resolves. A
/// pinned name that appears twice is ambiguous and fails closed.
pub fn find_file<'a>(archive: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let mut off = 0usize;
    let mut found: Option<&'a [u8]> = None;
    while off + HEADER_LEN <= archive.len() {
        let header = &archive[off..off + HEADER_LEN];
        // A fully-zero block is an end-of-archive marker, not an entry:
        // skip the block and keep scanning — members may still follow.
        if header.iter().all(|b| *b == 0) {
            off += HEADER_LEN;
            continue;
        }
        // Require the ustar magic: anything else is a malformed archive.
        if &header[257..263] != USTAR_MAGIC {
            return None;
        }
        let size = parse_octal(&header[124..136])? as usize;
        let data_off = off.checked_add(HEADER_LEN)?;
        let data_end = data_off.checked_add(size)?;
        // The entry's data must be fully contained in the archive.
        if data_end > archive.len() {
            return None;
        }
        let typeflag = header[156];
        if typeflag == b'0' || typeflag == 0 {
            let name_len = header[0..100].iter().position(|&b| b == 0).unwrap_or(100);
            // F-LD2-5: the ustar prefix field `header[345..500]` joins
            // the match gate -- a member stored as `sub/<name>` carries
            // the directory in the prefix field, so it must not alias
            // (or duplicate-count against) a bare `<name>` lookup;
            // only a prefix-free member is a top-level match.
            let prefix_len = header[345..500]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(155);
            if &header[0..name_len] == name.as_bytes() {
                if prefix_len == 0 {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(&archive[data_off..data_end]);
                }
            }
        }
        // Advance to the next header: data padded to a 512-byte boundary.
        let padded = (size + 511) & !511;
        off = data_off.checked_add(padded)?;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(name: &str, size: usize, typeflag: u8) -> [u8; 512] {
        let mut h = [0u8; 512];
        h[0..name.len()].copy_from_slice(name.as_bytes());
        let size_field = format!("{:011o}\0", size);
        h[124..124 + size_field.len()].copy_from_slice(size_field.as_bytes());
        h[156] = typeflag;
        h[257..263].copy_from_slice(USTAR_MAGIC);
        h
    }

    #[test]
    fn finds_file_and_pads_data() {
        let mut tar: Vec<u8> = Vec::new();
        tar.extend_from_slice(&header("a.elf", 5, b'0'));
        tar.extend_from_slice(b"hello");
        tar.extend_from_slice(&[0u8; 507]); // pad to 512
        tar.extend_from_slice(&header("b.elf", 2, b'0'));
        tar.extend_from_slice(b"xy");
        tar.extend_from_slice(&[0u8; 510]);
        assert_eq!(find_file(&tar, "a.elf"), Some(&b"hello"[..]));
        assert_eq!(find_file(&tar, "b.elf"), Some(&b"xy"[..]));
        assert_eq!(find_file(&tar, "missing"), None);
    }

    #[test]
    fn rejects_non_ustar_and_end_marker() {
        assert_eq!(find_file(b"not a tar at all", "x"), None);
        let mut tar: Vec<u8> = Vec::new();
        tar.extend_from_slice(&header("a.elf", 0, b'0'));
        tar.extend_from_slice(&[0u8; 1024]); // end-of-archive marker
        assert_eq!(find_file(&tar, "a.elf"), Some(&b""[..]));
        assert_eq!(find_file(&tar, "zzz"), None);
    }

    #[test]
    fn skips_directories_and_rejects_truncated() {
        let mut tar: Vec<u8> = Vec::new();
        tar.extend_from_slice(&header("dir/", 0, b'5'));
        tar.extend_from_slice(&header("a.elf", 4, b'0'));
        tar.extend_from_slice(b"abcd");
        tar.extend_from_slice(&[0u8; 508]);
        assert_eq!(find_file(&tar, "dir/"), None);
        assert_eq!(find_file(&tar, "a.elf"), Some(&b"abcd"[..]));
        // Truncated data region.
        let bad = &tar[..tar.len() - 600];
        assert_eq!(find_file(bad, "a.elf"), None);
    }

    #[test]
    fn member_after_early_end_marker_still_resolves() {
        // F-CP-7: a zero block before the last member must not end the
        // scan — the member after it resolves.
        let mut tar: Vec<u8> = Vec::new();
        tar.extend_from_slice(&header("a.elf", 3, b'0'));
        tar.extend_from_slice(b"abc");
        tar.extend_from_slice(&[0u8; 509]);
        tar.extend_from_slice(&[0u8; 1024]); // end-of-archive marker
        tar.extend_from_slice(&header("late.elf", 4, b'0'));
        tar.extend_from_slice(b"data");
        tar.extend_from_slice(&[0u8; 508]);
        assert_eq!(find_file(&tar, "late.elf"), Some(&b"data"[..]));
        assert_eq!(find_file(&tar, "a.elf"), Some(&b"abc"[..]));
    }

    #[test]
    fn duplicate_member_name_fails_closed() {
        // F-CP-7: two same-named regular files are ambiguous — refuse
        // both rather than silently taking the first.
        let mut tar: Vec<u8> = Vec::new();
        tar.extend_from_slice(&header("dup.elf", 1, b'0'));
        tar.extend_from_slice(b"a");
        tar.extend_from_slice(&[0u8; 511]);
        tar.extend_from_slice(&header("dup.elf", 1, b'0'));
        tar.extend_from_slice(b"b");
        tar.extend_from_slice(&[0u8; 511]);
        assert_eq!(find_file(&tar, "dup.elf"), None);
    }
}
