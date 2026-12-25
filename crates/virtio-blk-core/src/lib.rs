//! `virtio_blk_core` -- the admission rules of the `virtio-blk` provider,
//! in a target a host test can link.
//!
//! The provider is one `#![no_main]` binary: the PCI/virtqueue driver, the
//! mailbox door, the streaming door and the stage buffer all in a single
//! file that defines `#[panic_handler]`. A `bin` can therefore never be a
//! `cargo test` target on the host (`error[E0152]: found duplicate lang
//! item panic_impl`), so every range/offset verdict this provider makes
//! could only ever be exercised by a scripted TCG boot.
//!
//! The verdicts are the part worth testing and the part with no syscall
//! dependency: they are pure functions of the request words. This crate is
//! exactly those, and nothing else -- no `_start`, no panic handler, no
//! door, no port I/O. The binary keeps the device and calls in here, so a
//! host test now pins the same arithmetic the boot runs.
//!
//! Wire semantics are untouched. Each helper returns the refusal *tag* the
//! arms used to print with a literal, so the `[D3] ERR op=<op>
//! reason=<tag>` marker text on COM1 is unchanged; the tests assert the
//! tag strings verbatim.

// A host test links std (the harness needs it); the freestanding
// provider build never does. This is also what keeps the crate free of a
// `#[panic_handler]`, which is what made the binary unlinkable.
#![cfg_attr(not(test), no_std)]

use veridian_shared::d3_contract::D3_CHUNK_BYTES;
use veridian_shared::g3_contract as g3;

/// The one refusal tag the range and chunk arms have always emitted.
///
/// Held as a constant rather than repeated per arm so the marker text
/// cannot drift while the guard is refactored; `oversized_range_tag_is_unchanged`
/// pins the literal.
pub const OVERSIZED_RANGE: &str = "oversized-range";

/// Bytes of the provider's staging buffer.
///
/// The stage is the whole transfer window: a `LOAD_RANGE`/`STORE_RANGE`
/// reply and a `STORE_CHUNK` landing both have to fit inside it, so the
/// same number bounds a sector count and a chunk offset. It used to be the
/// literal `2048` in the buffer type plus three separate comparisons.
pub const STAGE_BYTES: usize = 2048;

/// Bytes covered by a range request of `count` sectors.
///
/// ADR-0009 section 1/3: a streaming request covers `1..=D3_MAX_SECTORS`
/// sectors, i.e. a buffer of exactly `count * 512` bytes, and that buffer
/// must fit the stage. The count bound is checked *before* the multiply:
/// `count as usize * 512` wraps for `count >= 2^55`, so a
/// compute-then-check order admits a wrapped length straight into
/// `stage[..len]` (F-39-2-B).
///
/// Returns the byte length on success, or [`OVERSIZED_RANGE`] on refusal --
/// the caller decides what a refusal means on its path (a bare `ERR` reply
/// on the mailbox door, a `D3_OP_ERR` value on the streaming door).
pub fn range_bytes(count: u64) -> Result<usize, &'static str> {
    if count == 0 || count > g3::D3_MAX_SECTORS {
        return Err(OVERSIZED_RANGE);
    }
    // Safe: `count <= D3_MAX_SECTORS`, so the product cannot wrap.
    let bytes = count as usize * g3::DATA_LEN as usize;
    if bytes > STAGE_BYTES {
        return Err(OVERSIZED_RANGE);
    }
    Ok(bytes)
}

/// Admit a `STORE_CHUNK` byte offset, returning it as a `usize`.
///
/// The chunk arms copy [`D3_CHUNK_DATA_WORDS`] words starting at `off`;
/// they bound the *end* of that copy, not `off` alone, and do it with
/// checked arithmetic because `off + D3_CHUNK_BYTES` wraps at
/// `off >= 2^64 - D3_CHUNK_BYTES` -- the wrap the pre-fix
/// compute-then-check admitted into `stage[off..]` (F-39-2-B).
///
/// Any byte offset that leaves room for the chunk is admissible: the wire
/// does not require `off` to be word- or chunk-aligned, and the copy loop
/// indexes the stage directly. That is behaviour the boot could not
/// distinguish, so `chunk_offset_admits_unaligned_offsets` pins it.
pub fn chunk_offset(off: usize) -> Result<usize, &'static str> {
    match off.checked_add(D3_CHUNK_BYTES) {
        Some(end) if end <= STAGE_BYTES => Ok(off),
        _ => Err(OVERSIZED_RANGE),
    }
}

/// Admit the whole stage as a sequence of chunk writes.
///
/// Convenience for callers and tests that walk the stage: yields each
/// offset the chunk arms would accept, in order, until the next chunk no
/// longer fits.
/// One pull step over the provider's armed stream: up to `max` (<= 8)
/// staged bytes at `off`, bounded by the armed length AND the stage, plus
/// the byte count. `None` at or past the end (the arm answers DONE).
///
/// Both pull ops advance the same cursor (`D3_OP_NEXT` by 8,
/// `D3_OP_NEXT_TAGGED` by 7), so a requester mixing them can leave `off`
/// unaligned: the last step is then a partial one, never a read past the
/// window.
pub fn stream_take(
    stage: &[u8; STAGE_BYTES],
    len: usize,
    off: usize,
    max: usize,
) -> Option<([u8; 8], usize)> {
    let len = len.min(STAGE_BYTES);
    if off >= len {
        return None;
    }
    let n = max.min(8).min(len - off);
    let mut b = [0u8; 8];
    b[..n].copy_from_slice(&stage[off..off + n]);
    Some((b, n))
}

#[cfg(test)]
fn chunk_walk() -> impl Iterator<Item = usize> {
    core::iter::successors(Some(0usize), |off| {
        chunk_offset(off + D3_CHUNK_BYTES).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use veridian_shared::d3_contract::D3_CHUNK_DATA_WORDS;

    /// Both pull ops over one window: a pure walk covers the window exactly,
    /// and a mixed walk ends in a partial word instead of reading past it.
    #[test]
    fn stream_take_covers_the_window_and_never_overruns() {
        let mut stage = [0u8; STAGE_BYTES];
        for (i, b) in stage.iter_mut().enumerate() {
            *b = (i * 7) as u8;
        }
        for step in [7usize, 8] {
            for len in [512usize, 1024, STAGE_BYTES] {
                let (mut off, mut seen) = (0, vec![]);
                while let Some((b, n)) = stream_take(&stage, len, off, step) {
                    seen.extend_from_slice(&b[..n]);
                    off += n;
                }
                assert_eq!(seen, stage[..len]);
            }
        }
        assert_eq!(stream_take(&stage, STAGE_BYTES, STAGE_BYTES - 4, 8).unwrap().1, 4);
        assert!(stream_take(&stage, STAGE_BYTES, STAGE_BYTES, 8).is_none());
        assert!(stream_take(&stage, usize::MAX, STAGE_BYTES + 1, 8).is_none());
        assert!(stream_take(&stage, 0, 0, 8).is_none());
    }

    /// The refusal tag is the exact string the pre-extraction arms printed;
    /// a COM1 harness matches on it.
    #[test]
    fn oversized_range_tag_is_unchanged() {
        assert_eq!(OVERSIZED_RANGE, "oversized-range");
        assert_eq!(range_bytes(0).unwrap_err(), "oversized-range");
        assert_eq!(chunk_offset(usize::MAX).unwrap_err(), "oversized-range");
    }

    /// The ABI's own numbers are the ones being applied: 512-byte sectors,
    /// a 4-sector ceiling, a 48-byte chunk -- and the ceiling transfers
    /// exactly the stage.
    #[test]
    fn bounds_track_the_abi_constants() {
        assert_eq!(g3::DATA_LEN as usize, 512);
        assert_eq!(D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS * 8);
        assert_eq!(D3_CHUNK_BYTES, 48);
        assert_eq!(
            g3::D3_MAX_SECTORS as usize * g3::DATA_LEN as usize,
            STAGE_BYTES,
            "a max-size range must fill the stage exactly"
        );
    }

    #[test]
    fn range_bytes_rejects_zero_sectors() {
        assert_eq!(range_bytes(0), Err(OVERSIZED_RANGE));
    }

    #[test]
    fn range_bytes_accepts_the_abi_max() {
        assert_eq!(range_bytes(g3::D3_MAX_SECTORS), Ok(2048));
        assert_eq!(range_bytes(1), Ok(512));
    }

    #[test]
    fn range_bytes_rejects_one_past_the_abi_max() {
        assert_eq!(
            range_bytes(g3::D3_MAX_SECTORS + 1),
            Err(OVERSIZED_RANGE)
        );
    }

    /// F-39-2-B: the count bound precedes the multiply. These counts wrap
    /// `count * 512` into a small number, so an implementation that
    /// multiplied first would return `Ok` (and then slice the stage out of
    /// bounds). Both legs must refuse.
    #[test]
    fn range_bytes_bounds_before_the_multiply() {
        for count in [1u64 << 55, u64::MAX / 512, u64::MAX] {
            assert_eq!(
                range_bytes(count),
                Err(OVERSIZED_RANGE),
                "count={count} must be refused by the bound, not by a wrapped product"
            );
        }
    }

    /// Every admitted count maps to `count * 512` bytes with no overlap and
    /// no gap -- the property the streaming door relies on when it sets
    /// `STREAM_LEN = byte_len`.
    #[test]
    fn range_bytes_is_exactly_count_sectors() {
        for count in 1..=g3::D3_MAX_SECTORS {
            let bytes = range_bytes(count).expect("admitted");
            assert_eq!(bytes, count as usize * 512);
        }
        // It is the *largest* admitted range that fills the stage, not the
        // sum of the admitted sizes (which is 5120): the stage holds one
        // transfer, so the ceiling and the buffer have to agree exactly.
        assert_eq!(range_bytes(g3::D3_MAX_SECTORS), Ok(STAGE_BYTES));
    }

    #[test]
    fn chunk_offset_admits_the_last_fitting_chunk() {
        let last = STAGE_BYTES - D3_CHUNK_BYTES;
        assert_eq!(chunk_offset(last), Ok(last));
        assert_eq!(chunk_offset(0), Ok(0));
    }

    #[test]
    fn chunk_offset_rejects_the_first_chunk_that_does_not_fit() {
        let first_bad = STAGE_BYTES - D3_CHUNK_BYTES + 1;
        assert_eq!(chunk_offset(first_bad), Err(OVERSIZED_RANGE));
        assert_eq!(chunk_offset(STAGE_BYTES), Err(OVERSIZED_RANGE));
    }

    /// The wrap class: `off + 48` overflows for these offsets, so a
    /// compute-then-check reads a negative bound as "fits".
    #[test]
    fn chunk_offset_rejects_wrapping_offsets() {
        for off in [
            usize::MAX,
            usize::MAX - D3_CHUNK_BYTES + 1,
            usize::MAX - D3_CHUNK_BYTES,
        ] {
            assert_eq!(
                chunk_offset(off),
                Err(OVERSIZED_RANGE),
                "off={off} must be refused, not wrapped"
            );
        }
    }

    /// The wire carries a byte offset, not a word or chunk index: every
    /// offset with room for the chunk is admitted, aligned or not. The boot
    /// could not tell these apart, so pin it here.
    #[test]
    fn chunk_offset_admits_unaligned_offsets() {
        // 2000 + 48 == 2048 is the largest unaligned offset that fits, and
        // it does fit exactly; 2041 does not, because the copy's *end* is
        // what the arm bounds.
        for off in [1usize, 3, 7, 23, 2000] {
            assert_eq!(chunk_offset(off), Ok(off));
        }
        assert_eq!(chunk_offset(2041), Err(OVERSIZED_RANGE));
    }

    /// A chunk copy stays inside the stage for every admitted offset and
    /// covers it completely when the offsets are walked from zero -- the
    /// invariant the STORE_CHUNK/LOAD_CHUNK arms rely on.
    #[test]
    fn chunk_walk_tiles_the_stage_without_overrunning_it() {
        let offsets: Vec<usize> = chunk_walk().collect();
        assert!(!offsets.is_empty());
        assert_eq!(offsets[0], 0);
        for (i, off) in offsets.iter().copied().enumerate() {
            let end = off + D3_CHUNK_BYTES;
            assert!(end <= STAGE_BYTES, "chunk {i} at {off} ends past the stage");
            if let Some(next) = offsets.get(i + 1) {
                assert_eq!(*next, end, "walk must be contiguous");
            } else {
                // The last chunk is the last one that fits.
                assert!(chunk_offset(end).is_err(), "walk stopped early at {end}");
                assert!(end <= STAGE_BYTES);
            }
        }
        // A walk from zero steps by whole chunks, so it covers the stage
        // floor(STAGE_BYTES / D3_CHUNK_BYTES) times and leaves a 32-byte
        // tail that no whole chunk can start in.
        assert_eq!(offsets.len(), STAGE_BYTES / D3_CHUNK_BYTES);
    }
}
