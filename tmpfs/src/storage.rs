//! U42 bounded RAM storage. File extents share one 64 KiB arena in
//! 4 KiB pages. A growth is admitted in full before any byte changes.
//! The provider keeps name/handle/generation/permission authority.

pub const ARENA_BYTES: usize = 64 * 1024;
pub const FILES: usize = 8;
pub const PAGE_BYTES: usize = 4096;
pub const PAGES: usize = ARENA_BYTES / PAGE_BYTES;
// Zero means unmapped; a live entry encodes physical page + 1.
// The all-zero constructor keeps the complete arena in native BSS.
const NONE: u8 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    BadFile,
    FileTooLarge,
    Sparse,
    NoSpace,
    Inconsistent,
}

// Metadata is 200 bytes on x86_64, in addition to the unchanged
// 65,536 data bytes. No heap, extra untyped grant, or shared mapping.
#[derive(Clone, Eq, PartialEq)]
pub struct Arena {
    bytes: [u8; ARENA_BYTES],
    map: [[u8; PAGES]; FILES],
    len: [usize; FILES],
    used: u16,
}

impl Arena {
    pub const fn new() -> Self {
        Self {
            bytes: [0; ARENA_BYTES],
            map: [[NONE; PAGES]; FILES],
            len: [0; FILES],
            used: 0,
        }
    }

    pub fn len(&self, file: usize) -> Result<usize, Error> {
        self.len.get(file).copied().ok_or(Error::BadFile)
    }

    fn pages(len: usize) -> usize {
        len.div_ceil(PAGE_BYTES)
    }

    fn check(&self, file: usize) -> Result<(), Error> {
        let len = self.len(file)?;
        for logical in 0..Self::pages(len) {
            let encoded = self.map[file][logical] as usize;
            if encoded == 0 || encoded > PAGES || self.used & (1 << (encoded - 1)) == 0 {
                return Err(Error::Inconsistent);
            }
        }
        Ok(())
    }

    /// Contiguous overwrite/append. A refused operation preserves
    /// length, allocation, all files' data, and every free page.
    pub fn write(&mut self, file: usize, offset: usize, data: &[u8]) -> Result<(), Error> {
        self.check(file)?;
        if offset > self.len[file] {
            return Err(Error::Sparse);
        }
        let end = offset
            .checked_add(data.len())
            .filter(|end| *end <= ARENA_BYTES)
            .ok_or(Error::FileTooLarge)?;
        if data.is_empty() {
            return Ok(());
        }
        let old_pages = Self::pages(self.len[file]);
        let new_pages = Self::pages(end.max(self.len[file]));
        let needed = new_pages - old_pages;
        if needed > PAGES - self.used.count_ones() as usize {
            return Err(Error::NoSpace);
        }
        // Admission is complete. Allocation and the data copy below
        // have fixed bounds and no fallible step or partial refusal.
        for logical in old_pages..new_pages {
            let page = (0..PAGES)
                .find(|page| self.used & (1 << page) == 0)
                .expect("preflight admits every required page");
            self.bytes[page * PAGE_BYTES..(page + 1) * PAGE_BYTES].fill(0);
            self.map[file][logical] = page as u8 + 1;
            self.used |= 1 << page;
        }
        let mut copied = 0;
        while copied < data.len() {
            let position = offset + copied;
            let page = self.map[file][position / PAGE_BYTES] as usize - 1;
            let within = position % PAGE_BYTES;
            let take = (PAGE_BYTES - within).min(data.len() - copied);
            let physical = page * PAGE_BYTES + within;
            self.bytes[physical..physical + take].copy_from_slice(&data[copied..copied + take]);
            copied += take;
        }
        self.len[file] = self.len[file].max(end);
        Ok(())
    }

    /// EOF clamps the returned count. No unallocated tail is read.
    pub fn read(&self, file: usize, offset: usize, output: &mut [u8]) -> Result<usize, Error> {
        self.check(file)?;
        let count = self.len[file].saturating_sub(offset).min(output.len());
        let mut copied = 0;
        while copied < count {
            let position = offset + copied;
            let page = self.map[file][position / PAGE_BYTES] as usize - 1;
            let within = position % PAGE_BYTES;
            let take = (PAGE_BYTES - within).min(count - copied);
            let physical = page * PAGE_BYTES + within;
            output[copied..copied + take].copy_from_slice(&self.bytes[physical..physical + take]);
            copied += take;
        }
        Ok(count)
    }

    /// Truncate/delete releases every owned page, after erasing the
    /// whole page (including padding beyond the old visible length).
    pub fn release(&mut self, file: usize) -> Result<(), Error> {
        self.check(file)?;
        for logical in 0..Self::pages(self.len[file]) {
            let page = self.map[file][logical] as usize - 1;
            self.bytes[page * PAGE_BYTES..(page + 1) * PAGE_BYTES].fill(0);
            self.used &= !(1 << page);
            self.map[file][logical] = NONE;
        }
        self.len[file] = 0;
        Ok(())
    }
}

const _: () = assert!(PAGES == 16 && FILES == 8 && ARENA_BYTES == 65_536);

#[cfg(test)]
mod tests {
    use super::*;

    fn contents(arena: &Arena, file: usize) -> Vec<u8> {
        let mut output = vec![0; arena.len(file).unwrap()];
        assert_eq!(arena.read(file, 0, &mut output), Ok(output.len()));
        output
    }

    #[test]
    fn empty_files_reserve_no_data_pages() {
        let arena = Arena::new();
        assert_eq!(arena.used, 0);
        for file in 0..FILES {
            assert_eq!(arena.len(file), Ok(0));
            assert!(contents(&arena, file).is_empty());
        }
        assert_eq!(core::mem::size_of::<Arena>(), ARENA_BYTES + 200);
    }

    #[test]
    fn one_file_can_grow_beyond_the_old_eight_kib_limit() {
        let mut arena = Arena::new();
        let bytes: Vec<u8> = (0..12_345).map(|n| (n % 251) as u8).collect();
        arena.write(0, 0, &bytes).unwrap();
        assert_eq!(contents(&arena, 0), bytes);
        assert_eq!(arena.used.count_ones(), 4);
    }

    #[test]
    fn one_file_can_use_the_whole_arena_but_no_more() {
        let mut arena = Arena::new();
        let bytes = vec![0xA5; ARENA_BYTES];
        arena.write(0, 0, &bytes).unwrap();
        assert_eq!(contents(&arena, 0), bytes);
        assert_eq!(arena.used, u16::MAX);
        let before = arena.clone();
        assert_eq!(arena.write(0, ARENA_BYTES, b"x"), Err(Error::FileTooLarge));
        assert!(arena == before);
    }

    #[test]
    fn global_exhaustion_is_distinct_from_a_file_size_refusal() {
        let mut arena = Arena::new();
        for file in 0..FILES {
            arena.write(file, 0, &vec![file as u8; 8192]).unwrap();
        }
        let before = arena.clone();
        assert_eq!(arena.write(0, 8192, b"x"), Err(Error::NoSpace));
        assert!(arena == before);
    }

    #[test]
    fn growth_needing_two_pages_with_only_one_free_changes_nothing() {
        let mut arena = Arena::new();
        arena.write(0, 0, &vec![1; PAGE_BYTES - 1]).unwrap();
        arena.write(1, 0, &vec![2; 14 * PAGE_BYTES]).unwrap();
        let before = arena.clone();
        assert_eq!(
            arena.write(0, PAGE_BYTES - 1, &vec![3; PAGE_BYTES + 2]),
            Err(Error::NoSpace)
        );
        assert!(arena == before);
    }

    #[test]
    fn overwrite_at_full_capacity_needs_no_free_page() {
        let mut arena = Arena::new();
        arena.write(0, 0, &vec![1; ARENA_BYTES]).unwrap();
        arena.write(0, PAGE_BYTES - 3, b"abcdef").unwrap();
        let bytes = contents(&arena, 0);
        assert_eq!(&bytes[PAGE_BYTES - 3..PAGE_BYTES + 3], b"abcdef");
        assert_eq!(bytes[PAGE_BYTES - 4], 1);
        assert_eq!(bytes[PAGE_BYTES + 3], 1);
        assert_eq!(arena.len(0), Ok(ARENA_BYTES));
    }

    #[test]
    fn files_remain_isolated_when_extents_are_fragmented() {
        let mut arena = Arena::new();
        arena.write(0, 0, &vec![1; PAGE_BYTES]).unwrap();
        arena.write(1, 0, &vec![2; PAGE_BYTES]).unwrap();
        arena.write(0, PAGE_BYTES, &vec![3; PAGE_BYTES]).unwrap();
        arena.write(2, 0, &vec![4; PAGE_BYTES]).unwrap();
        arena.release(1).unwrap();
        arena
            .write(0, 2 * PAGE_BYTES, &vec![5; PAGE_BYTES])
            .unwrap();
        assert_eq!(
            contents(&arena, 0),
            [
                vec![1; PAGE_BYTES],
                vec![3; PAGE_BYTES],
                vec![5; PAGE_BYTES]
            ]
            .concat()
        );
        assert_eq!(contents(&arena, 2), vec![4; PAGE_BYTES]);
    }

    #[test]
    fn release_scrubs_whole_pages_before_reuse() {
        let mut arena = Arena::new();
        arena.write(0, 0, &vec![0xCC; PAGE_BYTES + 1]).unwrap();
        arena.release(0).unwrap();
        assert_eq!(arena.len(0), Ok(0));
        assert_eq!(arena.used, 0);
        assert!(arena.bytes.iter().all(|byte| *byte == 0));
        arena.write(1, 0, b"q").unwrap();
        assert_eq!(contents(&arena, 1), b"q");
        assert!(arena.bytes[1..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn release_of_one_file_preserves_all_other_owners() {
        let mut arena = Arena::new();
        arena.write(0, 0, &vec![1; 5000]).unwrap();
        arena.write(1, 0, &vec![2; 9000]).unwrap();
        arena.release(0).unwrap();
        assert_eq!(contents(&arena, 1), vec![2; 9000]);
        assert_eq!(arena.used.count_ones(), 3);
        arena.release(0).unwrap();
        assert_eq!(arena.used.count_ones(), 3);
    }

    #[test]
    fn sparse_write_refuses_before_allocating() {
        let mut arena = Arena::new();
        let before = arena.clone();
        assert_eq!(arena.write(0, 1, b"x"), Err(Error::Sparse));
        assert!(arena == before);
    }

    #[test]
    fn empty_write_is_a_noop_and_eof_reads_keep_the_output_tail() {
        let mut arena = Arena::new();
        arena.write(0, 0, b"").unwrap();
        assert_eq!(arena.used, 0);
        arena.write(0, 0, b"abc").unwrap();
        let mut out = [0xEE; 6];
        assert_eq!(arena.read(0, 1, &mut out), Ok(2));
        assert_eq!(out, [b'b', b'c', 0xEE, 0xEE, 0xEE, 0xEE]);
        assert_eq!(arena.read(0, usize::MAX, &mut out), Ok(0));
    }

    #[test]
    fn invalid_slot_and_overflow_never_mutate_data() {
        let mut arena = Arena::new();
        let before = arena.clone();
        assert_eq!(arena.write(FILES, 0, b"x"), Err(Error::BadFile));
        assert_eq!(arena.release(FILES), Err(Error::BadFile));
        assert_eq!(arena.read(FILES, 0, &mut [0; 1]), Err(Error::BadFile));
        assert!(arena == before);
        arena.write(0, 0, b"x").unwrap();
        let before = arena.clone();
        assert_eq!(
            arena.write(0, 0, &vec![0; ARENA_BYTES + 1]),
            Err(Error::FileTooLarge)
        );
        assert_eq!(arena.write(0, usize::MAX, b"x"), Err(Error::Sparse));
        assert!(arena == before);
    }

    #[test]
    fn mixed_operations_match_an_independent_byte_vector_model() {
        let mut arena = Arena::new();
        let mut files: [Vec<u8>; FILES] = core::array::from_fn(|_| Vec::new());
        let mut seed = 0x1234_5678u32;
        for step in 0..1200 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let file = (seed as usize >> 12) % FILES;
            if seed % 7 == 0 {
                arena.release(file).unwrap();
                files[file].clear();
            } else {
                let offset = if seed & 1 == 0 {
                    files[file].len()
                } else {
                    files[file].len() / 2
                };
                let count = (seed as usize >> 4) % 6000 + 1;
                let bytes = vec![step as u8; count];
                let end = offset + count;
                let old = files[file].len().div_ceil(PAGE_BYTES);
                let total: usize = files.iter().map(|f| f.len().div_ceil(PAGE_BYTES)).sum();
                let result = arena.write(file, offset, &bytes);
                if end > ARENA_BYTES {
                    assert_eq!(result, Err(Error::FileTooLarge));
                } else if total - old + end.max(files[file].len()).div_ceil(PAGE_BYTES) > PAGES {
                    assert_eq!(result, Err(Error::NoSpace));
                } else {
                    result.unwrap();
                    files[file].resize(end.max(files[file].len()), 0);
                    files[file][offset..end].copy_from_slice(&bytes);
                }
            }
            for index in 0..FILES {
                assert_eq!(
                    contents(&arena, index),
                    files[index],
                    "step {step}, file {index}"
                );
            }
        }
    }
}
