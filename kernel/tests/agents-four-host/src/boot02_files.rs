//! BOOT-02: reject file metadata before allocation and consume the complete file.
#[path = "../../../../bootloader/src/file_load.rs"]
mod production;

use production::{LoadError, checked_size, load_bounded};

#[test]
fn bootloader_uses_bounded_loading_instead_of_unchecked_preallocation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
    let compact: String = source.split_whitespace().collect();
    assert!(
        !compact.contains("alloc::vec![0u8;file_size]"),
        "F-BH2-6: firmware file size reaches an unbounded allocation"
    );
    assert!(compact.contains("file_load::load_bounded("));
    for cap in [
        "MAX_KERNEL_BYTES",
        "MAX_INITRD_BYTES",
        "MAX_INITRAMFS_BYTES",
    ] {
        assert!(source.contains(cap));
    }
    assert!(compact.contains("Err(file_load::LoadError::NotFound)=>None"));
    assert!(compact.contains("Err(error)=>panic!"));
}

#[test]
fn invalid_metadata_never_reaches_the_reader() {
    for (reported, limit, expected) in [
        (0, 8, LoadError::Empty),
        (9, 8, LoadError::TooLarge),
        (1, 0, LoadError::TooLarge),
        (u64::MAX, usize::MAX, LoadError::TooLarge),
    ] {
        assert_eq!(
            load_bounded(reported, limit, |_| panic!("invalid size reached I/O")),
            Err(expected)
        );
    }
}

#[test]
fn each_role_admits_its_limit_and_refuses_the_next_byte() {
    for limit in [
        production::MAX_KERNEL_BYTES,
        production::MAX_INITRD_BYTES,
        production::MAX_INITRAMFS_BYTES,
    ] {
        assert_eq!(checked_size(limit as u64, limit), Ok(limit));
        assert_eq!(
            checked_size(limit as u64 + 1, limit),
            Err(LoadError::TooLarge)
        );
    }
}

#[test]
fn exact_limit_reads_all_bytes_without_an_extra_read() {
    let mut calls = 0;
    let bytes = load_bounded(8, 8, |buffer| {
        calls += 1;
        assert_eq!(calls, 1);
        assert_eq!(buffer.len(), 8);
        buffer.copy_from_slice(b"abcdefgh");
        Ok(8)
    })
    .unwrap();
    assert_eq!(bytes, b"abcdefgh");
    assert_eq!(calls, 1);
}

#[test]
fn successful_short_reads_are_reassembled_exactly() {
    let source = b"abcdefghijk";
    let mut cursor = 0;
    let result = load_bounded(source.len() as u64, 32, |buffer| {
        let count = buffer.len().min(3);
        buffer[..count].copy_from_slice(&source[cursor..cursor + count]);
        cursor += count;
        Ok(count)
    })
    .unwrap();
    assert_eq!(result, source);
    assert_eq!(cursor, source.len());
}

#[test]
fn truncated_input_never_returns_a_zero_filled_tail() {
    let mut calls = 0;
    assert_eq!(
        load_bounded(8, 8, |buffer| {
            calls += 1;
            if calls == 1 {
                buffer[..2].copy_from_slice(b"ab");
                Ok(2)
            } else {
                Ok(0)
            }
        }),
        Err(LoadError::UnexpectedEof)
    );
    assert_eq!(calls, 2);
}

#[test]
fn read_error_after_progress_returns_only_the_error() {
    let mut calls = 0;
    assert_eq!(
        load_bounded(8, 8, |buffer| {
            calls += 1;
            if calls == 1 {
                buffer[0] = b'a';
                Ok(1)
            } else {
                Err(LoadError::Read)
            }
        }),
        Err(LoadError::Read)
    );
    assert_eq!(calls, 2);
}

#[test]
fn impossible_read_count_is_rejected_before_offset_arithmetic() {
    for count in [9, usize::MAX] {
        assert_eq!(
            load_bounded(8, 8, |_| Ok(count)),
            Err(LoadError::InvalidReadCount)
        );
    }
}

#[test]
fn allocation_capacity_failure_is_a_result() {
    assert_eq!(production::allocate(usize::MAX), Err(LoadError::Allocation));
}

#[test]
fn real_zero_bytes_are_valid_content() {
    assert_eq!(
        load_bounded(4, 8, |buffer| {
            buffer.fill(0);
            Ok(buffer.len())
        }),
        Ok(vec![0; 4])
    );
}
