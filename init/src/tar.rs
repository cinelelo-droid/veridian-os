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

    /// Finds a file by exact name in the archive and returns its raw byte slice.
    pub fn find_file(&self, filename: &str) -> Option<&'a [u8]> {
        let mut offset = 0;

        while offset + 512 <= self.data.len() {
            let header = &self.data[offset..offset + 512];

            // A completely empty header (all zeros) marks the end of the archive.
            if header[0] == 0 {
                break;
            }

            // Extract the filename (up to 100 bytes, null-terminated)
            let name_bytes = &header[0..100];
            let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(100);

            if let Ok(current_name) = core::str::from_utf8(&name_bytes[..name_len]) {
                // Parse the size from offset 124 (12 bytes, octal string)
                let size_bytes = &header[124..136];
                let size = Self::parse_octal(size_bytes);

                let data_start = offset + 512;

                // If this is the file we are looking for, return its data slice
                if current_name == filename {
                    if data_start + size <= self.data.len() {
                        return Some(&self.data[data_start..data_start + size]);
                    } else {
                        // File truncated
                        return None;
                    }
                }

                // Calculate the offset of the next header
                // The data payload is padded to the next 512-byte boundary
                let padding = (512 - (size % 512)) % 512;
                offset = data_start + size + padding;
            } else {
                // Invalid UTF-8 in filename, simply skip this entry assuming size 0 to be safe
                // or try to parse size anyway.
                let size_bytes = &header[124..136];
                let size = Self::parse_octal(size_bytes);
                let padding = (512 - (size % 512)) % 512;
                offset += 512 + size + padding;
            }
        }

        None
    }

    /// Visits every member as `(name, data)` in archive order — the
    /// delegation-pack builder's iteration surface (C-pm: init copies
    /// the `user-*.elf` members into pm-owned frames). Same parse
    /// discipline as `find_file`.
    pub fn visit_members(&self, mut f: impl FnMut(&str, &[u8])) {
        let mut offset = 0;
        while offset + 512 <= self.data.len() {
            let header = &self.data[offset..offset + 512];
            if header[0] == 0 {
                break;
            }
            let name_bytes = &header[0..100];
            let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(100);
            let size_bytes = &header[124..136];
            let size = Self::parse_octal(size_bytes);
            let data_start = offset + 512;
            let padding = (512 - (size % 512)) % 512;
            if let Ok(current_name) = core::str::from_utf8(&name_bytes[..name_len]) {
                if data_start + size <= self.data.len() {
                    f(current_name, &self.data[data_start..data_start + size]);
                }
            }
            offset = data_start + size + padding;
        }
    }

    /// Parses a TAR ASCII octal string into a usize.
    /// Ignores leading spaces/zeros, stops at first null or space.
    fn parse_octal(bytes: &[u8]) -> usize {
        let mut result = 0;
        for &b in bytes {
            if b == b' ' || b == b'0' && result == 0 {
                // Skip leading spaces or zeros
                continue;
            }
            if b == 0 || b == b' ' {
                // Null terminator or trailing space
                break;
            }
            if b >= b'0' && b <= b'7' {
                result = (result << 3) | (b - b'0') as usize;
            } else {
                // Invalid octal character
                break;
            }
        }
        result
    }
}
