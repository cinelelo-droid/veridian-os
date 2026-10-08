#![allow(dead_code)]

/// A zero-allocation parser for the Ustar (TAR) archive format.
pub struct TarArchive<'a> {
    data: &'a [u8],
}

impl<'a> TarArchive<'a> {
    /// Creates a new TarArchive from a raw pointer and size.
    pub fn new(ptr: *const u8, size: usize) -> Self {
        let data = unsafe { core::slice::from_raw_parts(ptr, size) };
        Self { data }
    }

    /// The `(data_start, size)` span of the member whose header sits
    /// at `offset`, or `None` when the octal size field is malformed.
    ///
    /// F-TAR-1: the declared `size` is CLAMPED to the archive's real
    /// tail — a crafted member can name a size that overflows
    /// `data_start + size` or runs past the buffer; both collapse to
    /// "the bytes that actually remain" instead of a wrapped add or
    /// an out-of-bounds slice.
    fn member_span(&self, header: &[u8], offset: usize) -> Option<(usize, usize)> {
        let size = Self::parse_octal(&header[124..136])?;
        let data_start = offset.checked_add(512)?;
        let size = size.min(self.data.len().saturating_sub(data_start));
        Some((data_start, size))
    }

    /// Finds a file by exact name in the archive and returns its raw byte slice.
    pub fn find_file(&self, filename: &str) -> Option<&'a [u8]> {
        let mut offset = 0usize;

        while offset + 512 <= self.data.len() {
            let header = &self.data[offset..offset + 512];

            // A completely empty header (all zeros) marks the end of the archive.
            if header[0] == 0 {
                break;
            }

            // Extract the filename (up to 100 bytes, null-terminated)
            let name_bytes = &header[0..100];
            let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(100);

            // F-TAR-1: every span arithmetic is checked — a malformed
            // octal field or an advance that would wrap answers `None`
            // rather than producing a wrapped or panicking offset.
            let (data_start, size) = self.member_span(header, offset)?;

            if let Ok(current_name) = core::str::from_utf8(&name_bytes[..name_len]) {
                // If this is the file we are looking for, return its data slice
                if current_name == filename {
                    return self.data.get(data_start..data_start + size);
                }
            }

            // Calculate the offset of the next header
            // The data payload is padded to the next 512-byte boundary
            let padding = (512 - (size % 512)) % 512;
            offset = data_start.checked_add(size)?.checked_add(padding)?;
        }

        None
    }

    /// Visits every member as `(name, data)` in archive order — the
    /// delegation-pack builder's iteration surface (C-pm: init copies
    /// the `user-*.elf` members into pm-owned frames). Same parse
    /// discipline as `find_file`: the first malformed or
    /// non-advancing member ends the walk.
    pub fn visit_members(&self, mut f: impl FnMut(&str, &[u8])) {
        let mut offset = 0usize;
        while offset + 512 <= self.data.len() {
            let header = &self.data[offset..offset + 512];
            if header[0] == 0 {
                break;
            }
            let name_bytes = &header[0..100];
            let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(100);
            let Some((data_start, size)) = self.member_span(header, offset) else {
                break;
            };
            if let Ok(current_name) = core::str::from_utf8(&name_bytes[..name_len]) {
                if let Some(member) = self.data.get(data_start..data_start + size) {
                    f(current_name, member);
                }
            }
            let padding = (512 - (size % 512)) % 512;
            let Some(next) = data_start
                .checked_add(size)
                .and_then(|s| s.checked_add(padding))
            else {
                break;
            };
            offset = next;
        }
    }

    /// Parses a TAR ASCII octal string into a usize.
    /// Ignores leading spaces/zeros, stops at first null or space.
    ///
    /// F-TAR-1: every accumulate step is checked — a field wider than
    /// `usize` is malformed (`None`), never a silently wrapped value.
    fn parse_octal(bytes: &[u8]) -> Option<usize> {
        let mut result = 0usize;
        for &b in bytes {
            if b == b' ' || b == b'0' && result == 0 {
                // Skip leading spaces or zeros
                continue;
            }
            if b == 0 || b == b' ' {
                // Null terminator or trailing space
                break;
            }
            if (b'0'..=b'7').contains(&b) {
                result = result.checked_mul(8)?.checked_add((b - b'0') as usize)?;
            } else {
                // Invalid octal character
                break;
            }
        }
        Some(result)
    }
}
