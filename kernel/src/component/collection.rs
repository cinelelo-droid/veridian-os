//! Bounded multi-component manifest collection (S3b).
//!
//! `manifest.vcmf` holds up to [`MAX_COMPONENTS`] source-format manifest
//! documents in one fail-closed container:
//!
//! ```text
//! offset 0:  magic "VCMC" (4 bytes)
//! offset 4:  u8 frame_count (1..=MAX_COMPONENTS)
//! offset 5:  u8 component ABI major
//! offset 6:  u8 component ABI minor
//! offset 7:  u8 RootTask frame index (must be zero in ABI 1.0)
//! offset 8:  frame_count × u32 LE absolute offsets (strictly increasing)
//! then:      the source manifests, concatenated in offset order
//! ```
//!
//! Each frame is handed VERBATIM to the sealed source parser
//! (907M-run fuzz baseline) — the walker adds no new parsing surface,
//! it only validates offsets and slices. Frame N's bytes run from its
//! offset to the next offset (file end for the last frame).

use crate::component::types::{COMPONENT_ABI_V1, ComponentAbi, ComponentAbiVersion, ComponentRole};
use crate::component::validator::{MANIFEST_MAGIC, MAX_COMPONENTS, ManifestError};
use heapless::Vec as HVec;

/// Collection magic: distinguishes the multi-frame container from a bare
/// single-manifest file (which starts with the frame magic itself).
pub const COLLECTION_MAGIC: [u8; 4] = *b"VCMC";

const HEADER_LEN: usize = 8;
const OFFSET_ENTRY_LEN: usize = 4;

/// A validated frame: its byte slice inside the collection file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionFrame<'a> {
    pub bytes: &'a [u8],
    pub abi: ComponentAbi,
}

/// Walk a collection file, returning the frame slices in declared order.
///
/// Fail-closed: bad magic, reserved-byte violation, count of zero or over
/// [`MAX_COMPONENTS`], non-increasing or out-of-range offsets, a frame
/// that does not start with the manifest magic, or a truncated offset
/// table all reject the whole collection.
pub fn walk_collection<'a>(
    file: &'a [u8],
) -> Result<HVec<CollectionFrame<'a>, MAX_COMPONENTS>, ManifestError> {
    if file.len() < HEADER_LEN {
        return Err(ManifestError::ManifestTruncated);
    }
    if file[0..4] != COLLECTION_MAGIC {
        return Err(ManifestError::BadMagic);
    }
    let count = file[4] as usize;
    if count == 0 || count > MAX_COMPONENTS {
        return Err(ManifestError::CountOverflow);
    }
    let abi_version = ComponentAbiVersion::new(file[5], file[6]);
    if abi_version != COMPONENT_ABI_V1 {
        return Err(ManifestError::UnsupportedVersion);
    }
    let root_index = file[7] as usize;
    if root_index != 0 {
        return Err(ManifestError::RootTaskCountInvalid);
    }
    let table_end = HEADER_LEN + count * OFFSET_ENTRY_LEN;
    if file.len() < table_end {
        return Err(ManifestError::ManifestTruncated);
    }

    let mut offsets = [0usize; MAX_COMPONENTS];
    for i in 0..count {
        let entry = &file[HEADER_LEN + i * OFFSET_ENTRY_LEN..][..OFFSET_ENTRY_LEN];
        let off = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) as usize;
        offsets[i] = off;
    }

    let mut frames = HVec::new();
    for i in 0..count {
        let start = offsets[i];
        // Strictly increasing keeps every frame non-empty and the order
        // well-defined; start must also clear the offset table.
        let end = if i + 1 < count {
            offsets[i + 1]
        } else {
            file.len()
        };
        if start < table_end {
            return Err(ManifestError::ManifestTruncated);
        }
        if start >= end {
            return Err(ManifestError::ManifestTruncated);
        }
        if end > file.len() {
            return Err(ManifestError::ManifestTruncated);
        }
        let bytes = &file[start..end];
        // F-CMP-5: a frame shorter than the manifest header is a
        // truncation, not bad magic -- the combined gate
        // `bytes.len() < 6 || bytes[0..4] != MANIFEST_MAGIC` kept the
        // mislabel; the short frame now refuses as ManifestTruncated
        // before the magic compare runs.
        if bytes.len() < 6 {
            return Err(ManifestError::ManifestTruncated);
        }
        if bytes[0..4] != MANIFEST_MAGIC {
            return Err(ManifestError::BadMagic);
        }
        let role = if i == root_index {
            ComponentRole::RootTask
        } else {
            ComponentRole::Service
        };
        frames
            .push(CollectionFrame {
                bytes,
                abi: ComponentAbi::new(abi_version, role),
            })
            .map_err(|_| ManifestError::ArrayOverflow)?;
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal stand-in source manifest: magic + a version statement.
    fn fake_frame() -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(&MANIFEST_MAGIC);
        f.extend_from_slice(b"3.0\ncomponent_id \"x\"\n");
        f
    }

    fn build_collection(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend_from_slice(&COLLECTION_MAGIC);
        file.push(frames.len() as u8);
        file.extend_from_slice(&[1, 0, 0]);
        let table_len = HEADER_LEN + frames.len() * OFFSET_ENTRY_LEN;
        let mut offsets = Vec::new();
        let mut pos = table_len;
        for f in frames {
            offsets.push(pos as u32);
            pos += f.len();
        }
        for off in offsets {
            file.extend_from_slice(&off.to_le_bytes());
        }
        for f in frames {
            file.extend_from_slice(f);
        }
        file
    }

    #[test]
    fn walks_valid_multi_frame_collection() {
        let a = fake_frame();
        let mut b = fake_frame();
        b.extend_from_slice(b"extra\n");
        let file = build_collection(&[a.clone(), b.clone()]);
        let frames = walk_collection(&file).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].bytes, &a[..]);
        assert_eq!(frames[0].abi.version(), COMPONENT_ABI_V1);
        assert_eq!(frames[0].abi.role(), ComponentRole::RootTask);
        assert_eq!(frames[1].bytes, &b[..]);
        assert_eq!(frames[1].abi.role(), ComponentRole::Service);
    }

    #[test]
    fn rejects_bad_magic_and_short_file() {
        assert_eq!(
            walk_collection(b"XXXX\x01\x00\x00\x00"),
            Err(ManifestError::BadMagic)
        );
        assert_eq!(
            walk_collection(&COLLECTION_MAGIC[..3]),
            Err(ManifestError::ManifestTruncated)
        );
    }

    #[test]
    fn rejects_count_zero_unsupported_abi_and_invalid_root() {
        let mut zero = Vec::new();
        zero.extend_from_slice(&COLLECTION_MAGIC);
        zero.push(0);
        zero.extend_from_slice(&[1, 0, 0]);
        assert_eq!(walk_collection(&zero), Err(ManifestError::CountOverflow));

        let mut unsupported = Vec::new();
        unsupported.extend_from_slice(&COLLECTION_MAGIC);
        unsupported.push(1);
        unsupported.extend_from_slice(&[9, 0, 0]);
        assert_eq!(
            walk_collection(&unsupported),
            Err(ManifestError::UnsupportedVersion)
        );

        let mut invalid_root = Vec::new();
        invalid_root.extend_from_slice(&COLLECTION_MAGIC);
        invalid_root.push(1);
        invalid_root.extend_from_slice(&[1, 0, 1]);
        assert_eq!(
            walk_collection(&invalid_root),
            Err(ManifestError::RootTaskCountInvalid)
        );
    }

    #[test]
    fn rejects_non_increasing_and_out_of_range_offsets() {
        // Two frames declared with identical offsets.
        let a = fake_frame();
        let mut file = Vec::new();
        file.extend_from_slice(&COLLECTION_MAGIC);
        file.push(2);
        file.extend_from_slice(&[1, 0, 0]);
        let table_len = HEADER_LEN + 2 * OFFSET_ENTRY_LEN;
        file.extend_from_slice(&(table_len as u32).to_le_bytes());
        file.extend_from_slice(&(table_len as u32).to_le_bytes());
        file.extend_from_slice(&a);
        assert_eq!(
            walk_collection(&file),
            Err(ManifestError::ManifestTruncated)
        );

        // Offset beyond the file end.
        let mut far = Vec::new();
        far.extend_from_slice(&COLLECTION_MAGIC);
        far.push(1);
        far.extend_from_slice(&[1, 0, 0]);
        far.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        far.extend_from_slice(&a);
        assert_eq!(walk_collection(&far), Err(ManifestError::ManifestTruncated));
    }

    #[test]
    fn rejects_frame_without_manifest_magic() {
        let mut file = Vec::new();
        file.extend_from_slice(&COLLECTION_MAGIC);
        file.push(1);
        file.extend_from_slice(&[1, 0, 0]);
        let table_len = HEADER_LEN + OFFSET_ENTRY_LEN;
        file.extend_from_slice(&(table_len as u32).to_le_bytes());
        file.extend_from_slice(b"NOTAMANIFEST!");
        assert_eq!(walk_collection(&file), Err(ManifestError::BadMagic));
    }
}
