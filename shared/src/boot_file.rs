//! Bounded metadata and exact-read handling shared by the UEFI loader and host tests.

pub const MAX_KERNEL_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_INITRD_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_INITRAMFS_FILE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootFileKind {
    Kernel,
    Initrd,
    Initramfs,
}

impl BootFileKind {
    pub const fn max_bytes(self) -> u64 {
        match self {
            Self::Kernel => MAX_KERNEL_FILE_BYTES,
            Self::Initrd => MAX_INITRD_FILE_BYTES,
            Self::Initramfs => MAX_INITRAMFS_FILE_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferError {
    Empty,
    TooLarge { size: u64, maximum: u64 },
    AddressSpaceOverflow,
}

pub fn checked_file_len(file_size: u64, maximum: u64) -> Result<usize, BufferError> {
    if file_size == 0 {
        return Err(BufferError::Empty);
    }
    let size = usize::try_from(file_size).map_err(|_| BufferError::AddressSpaceOverflow)?;
    if file_size > maximum {
        return Err(BufferError::TooLarge {
            size: file_size,
            maximum,
        });
    }
    Ok(size)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExactReadError {
    Io,
    ShortRead { expected: usize, actual: usize },
    InvalidReadCount { requested: usize, actual: usize },
}

pub fn read_exact(
    buffer: &mut [u8],
    mut read: impl FnMut(&mut [u8]) -> Option<usize>,
) -> Result<(), ExactReadError> {
    let mut filled = 0;
    while filled < buffer.len() {
        let remaining = &mut buffer[filled..];
        let requested = remaining.len();
        let count = read(remaining).ok_or(ExactReadError::Io)?;
        if count == 0 {
            return Err(ExactReadError::ShortRead {
                expected: buffer.len(),
                actual: filled,
            });
        }
        if count > requested {
            return Err(ExactReadError::InvalidReadCount {
                requested,
                actual: count,
            });
        }
        filled += count;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_and_unrepresentable_or_oversized_metadata() {
        assert_eq!(checked_file_len(0, 16), Err(BufferError::Empty));
        let huge = checked_file_len(u64::MAX, MAX_INITRAMFS_FILE_BYTES);
        assert!(matches!(
            huge,
            Err(BufferError::TooLarge { .. } | BufferError::AddressSpaceOverflow)
        ));
        #[cfg(target_pointer_width = "32")]
        assert_eq!(
            checked_file_len(u64::MAX, u64::MAX),
            Err(BufferError::AddressSpaceOverflow)
        );
    }

    #[test]
    fn accepts_limit_and_rejects_the_next_byte() {
        assert_eq!(checked_file_len(16, 16), Ok(16));
        assert_eq!(
            checked_file_len(17, 16),
            Err(BufferError::TooLarge {
                size: 17,
                maximum: 16
            })
        );
    }

    #[test]
    fn configured_file_limits_cover_the_current_profile() {
        assert_eq!(BootFileKind::Kernel.max_bytes(), 64 * 1024 * 1024);
        assert_eq!(BootFileKind::Initrd.max_bytes(), 64 * 1024 * 1024);
        assert_eq!(BootFileKind::Initramfs.max_bytes(), 128 * 1024 * 1024);
        assert_eq!(
            checked_file_len(MAX_KERNEL_FILE_BYTES, MAX_KERNEL_FILE_BYTES),
            Ok(MAX_KERNEL_FILE_BYTES as usize)
        );
        assert!(matches!(
            checked_file_len(MAX_KERNEL_FILE_BYTES + 1, MAX_KERNEL_FILE_BYTES),
            Err(BufferError::TooLarge { .. })
        ));
    }

    #[test]
    fn exact_read_accepts_fragmented_reads() {
        let mut output = [0; 5];
        let mut chunks = [&b"ab"[..], &b"cde"[..]].into_iter();
        read_exact(&mut output, |dst| {
            let chunk = chunks.next()?;
            dst[..chunk.len()].copy_from_slice(chunk);
            Some(chunk.len())
        })
        .unwrap();
        assert_eq!(&output, b"abcde");
    }

    #[test]
    fn exact_read_rejects_truncation_and_io_failure() {
        let mut output = [0; 4];
        let mut first = true;
        assert_eq!(
            read_exact(&mut output, |dst| {
                if first {
                    first = false;
                    dst[..2].copy_from_slice(b"ab");
                    Some(2)
                } else {
                    Some(0)
                }
            }),
            Err(ExactReadError::ShortRead {
                expected: 4,
                actual: 2
            })
        );
        assert_eq!(read_exact(&mut output, |_| None), Err(ExactReadError::Io));
    }

    #[test]
    fn exact_read_rejects_an_impossible_firmware_count() {
        let mut output = [0; 4];
        assert_eq!(
            read_exact(&mut output, |_| Some(5)),
            Err(ExactReadError::InvalidReadCount {
                requested: 4,
                actual: 5
            })
        );
    }
}
