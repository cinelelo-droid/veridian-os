import io

p = 'crates/veridian-vfs-core/src/block_transport.rs'
s = io.open(p, encoding='utf-8').read()

# ── 1. rename_entry -> rename_impl(,,false) + rename_entry_over ─────────────
old = """    /// `old_name` to `new_name` — a pure metadata mutation. VRD1FS
    /// carries the name inline in the superblock's 80-byte entry, so a
    /// rename rewrites that field in the candidate table and persists
    /// it through the writer BEFORE the live table commits (the
    /// [`Self::create_entry`]/[`Self::delete_entry`]/[`Self::append_entry`]
    /// ordering): a failed device write leaves the mounted table and
    /// the on-disk superblock in agreement, fail-closed. Nothing else
    /// moves — the extent keeps its `lba_start`/`byte_len`, the
    /// writable-mask bit rides the entry's flag inside the rebuilt
    /// superblock, and live handles are unaffected: reads/writes
    /// re-resolve `entries[open.entry]` per op and the slot index never
    /// changes (the POSIX rename-over-open-file semantics — no busy
    /// gate, no re-indexing, no aliasing hazard like the compacting
    /// delete). Monotone tail allocation is untouched: no copy means
    /// no fresh tail extent and no abandoned source extent inside the
    /// high-water, which a client-side copy+delete could never claim.
    ///
    /// Rejections — all before any sector moves: either name empty,
    /// over-long, non-ASCII, or '/'-carrying (`InvalidInput`); the
    /// source not in the table (`NotFound`); the destination name
    /// already present (`AlreadyExists` — the flat layout's create
    /// uniqueness carried into rename, so `mv` can never silently
    /// clobber and a rename to the SAME name refuses here too: the
    /// destination resolves — to the source itself). The writable
    /// mask does not gate rename (it governs data writes, not table
    /// mutations — [`Self::delete_entry`] checks no mask bit either).
    /// Returns the renamed entry's `(byte_len, writable)` for the
    /// wire's tagged reply. Mints and consumes no handle.
    pub fn rename_entry(&mut self, old_name: &[u8], new_name: &[u8]) -> VfsResult<(u64, bool)> {
        let old_name = old_name.strip_prefix(b"/").unwrap_or(old_name);
        let new_name = new_name.strip_prefix(b"/").unwrap_or(new_name);
        if new_name.is_empty()
            || new_name.len() > D1_NAME_LEN
            || new_name
                .iter()
                .any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        if old_name.is_empty() || old_name.len() > D1_NAME_LEN {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == old_name.len()
                    && entry.name[..old_name.len()] == *old_name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        if self.entries[..self.entry_count].iter().any(|entry| {
            entry.name_len as usize == new_name.len()
                && entry.name[..new_name.len()] == *new_name
        }) {
            return Err(VfsError::AlreadyExists);
        }
        let mut candidate = self.entries;
        candidate[index].name = [0; D1_NAME_LEN];
        candidate[index].name[..new_name.len()].copy_from_slice(new_name);
        candidate[index].name_len = new_name.len() as u8;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        let entry = self.entries[index];
        Ok((entry.byte_len, entry.writable))
    }
"""
assert s.count(old) == 1, s.count(old)
new = """    /// `old_name` to `new_name` — a pure metadata mutation. VRD1FS
    /// carries the name inline in the superblock's 80-byte entry, so a
    /// rename rewrites that field in the candidate table and persists
    /// it through the writer BEFORE the live table commits (the
    /// [`Self::create_entry`]/[`Self::delete_entry`]/[`Self::append_entry`]
    /// ordering): a failed device write leaves the mounted table and
    /// the on-disk superblock in agreement, fail-closed. Nothing else
    /// moves — the extent keeps its `lba_start`/`byte_len`, the
    /// writable-mask bit rides the entry's flag inside the rebuilt
    /// superblock, and live handles are unaffected: reads/writes
    /// re-resolve `entries[open.entry]` per op and the slot index never
    /// changes (the POSIX rename-over-open-file semantics — no busy
    /// gate, no re-indexing, no aliasing hazard like the compacting
    /// delete). Monotone tail allocation is untouched: no copy means
    /// no fresh tail extent and no abandoned source extent inside the
    /// high-water, which a client-side copy+delete could never claim.
    ///
    /// Rejections — all before any sector moves: either name empty,
    /// over-long, non-ASCII, or '/'-carrying (`InvalidInput`); the
    /// source not in the table (`NotFound`); the destination name
    /// already present (`AlreadyExists` — the flat layout's create
    /// uniqueness carried into rename, so `mv` can never silently
    /// clobber and a rename to the SAME name refuses here too: the
    /// destination resolves — to the source itself). The writable
    /// mask does not gate rename (it governs data writes, not table
    /// mutations — [`Self::delete_entry`] checks no mask bit either).
    /// Returns the renamed entry's `(byte_len, writable)` for the
    /// wire's tagged reply. Mints and consumes no handle.
    pub fn rename_entry(&mut self, old_name: &[u8], new_name: &[u8]) -> VfsResult<(u64, bool)> {
        self.rename_impl(old_name, new_name, false)
    }

    /// [`Self::rename_entry`] with the `D3_VFS_RENAME_REPLACE` flag:
    /// a destination name that already resolves is removed and the
    /// source renamed inside the SAME candidate table — ONE persisted
    /// superblock sector, so the pair mutation is atomic at the
    /// directory's write granularity (no delete+create window where a
    /// crash could strand the destination name while the source kept
    /// its old one). The removed entry's extent is abandoned — the
    /// layout carries no free-space map — and a live handle ON the
    /// destination refuses (`Busy`: it would alias a shifted entry,
    /// the [`Self::delete_entry`] gate); handles after the removed
    /// slot re-index with the compaction, and a handle on the renamed
    /// source keeps its (possibly shifted) slot. A self-rename under
    /// REPLACE is a no-op success (POSIX `mv f f`) rather than the
    /// plain rename's `AlreadyExists`. All other rejections are the
    /// plain rename's.
    pub fn rename_entry_over(
        &mut self,
        old_name: &[u8],
        new_name: &[u8],
    ) -> VfsResult<(u64, bool)> {
        self.rename_impl(old_name, new_name, true)
    }

    fn rename_impl(
        &mut self,
        old_name: &[u8],
        new_name: &[u8],
        replace: bool,
    ) -> VfsResult<(u64, bool)> {
        let old_name = old_name.strip_prefix(b"/").unwrap_or(old_name);
        let new_name = new_name.strip_prefix(b"/").unwrap_or(new_name);
        if new_name.is_empty()
            || new_name.len() > D1_NAME_LEN
            || new_name
                .iter()
                .any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        if old_name.is_empty() || old_name.len() > D1_NAME_LEN {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == old_name.len()
                    && entry.name[..old_name.len()] == *old_name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        let victim = self.entries[..self.entry_count].iter().position(|entry| {
            entry.name_len as usize == new_name.len()
                && entry.name[..new_name.len()] == *new_name
        });
        match victim {
            Some(v) if v == index => {
                // The destination resolves to the source itself: the
                // plain rename refuses (create uniqueness — mv can
                // never silently clobber), REPLACE no-ops it.
                if !replace {
                    return Err(VfsError::AlreadyExists);
                }
                let entry = self.entries[index];
                return Ok((entry.byte_len, entry.writable));
            }
            Some(v) if !replace => return Err(VfsError::AlreadyExists),
            Some(v) => {
                // Rename-over: a live handle on the victim refuses —
                // it would alias a shifted entry, the delete gate.
                if self
                    .handles
                    .iter()
                    .flatten()
                    .any(|open| open.entry as usize == v)
                {
                    return Err(VfsError::Busy);
                }
                // ONE candidate: rename the source AND compact the
                // victim away, then the single persisted sector makes
                // the pair atomic at the directory's write
                // granularity. The rename lands before the shift so
                // entries[v + 1..] (including the renamed source when
                // v < index) carry the new name into place.
                let mut candidate = self.entries;
                candidate[index].name = [0; D1_NAME_LEN];
                candidate[index].name[..new_name.len()].copy_from_slice(new_name);
                candidate[index].name_len = new_name.len() as u8;
                for slot in v..self.entry_count - 1 {
                    candidate[slot] = candidate[slot + 1];
                }
                candidate[self.entry_count - 1] = EMPTY_ENTRY;
                self.persist_entries(&candidate, self.entry_count - 1)?;
                self.entries = candidate;
                self.entry_count -= 1;
                for open in self.handles.iter_mut().flatten() {
                    if open.entry as usize > v {
                        open.entry -= 1;
                    }
                }
                let renamed = if v < index { index - 1 } else { index };
                let entry = self.entries[renamed];
                return Ok((entry.byte_len, entry.writable));
            }
            None => {}
        }
        let mut candidate = self.entries;
        candidate[index].name = [0; D1_NAME_LEN];
        candidate[index].name[..new_name.len()].copy_from_slice(new_name);
        candidate[index].name_len = new_name.len() as u8;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        let entry = self.entries[index];
        Ok((entry.byte_len, entry.writable))
    }

    /// The `D3_VFS_TRUNCATE` wire op's backend: an in-place REWRITE of
    /// the named entry — the truncate semantics the fixed layout
    /// documented as its overwrite gap. `byte_len` is a plain field
    /// of the 80-byte superblock entry, so it resizes through the same
    /// candidate-table mutation [`Self::append_entry`] grows by: a
    /// SHRINK claims no new space and frees nothing the layout can
    /// express — VRD1FS carries no free-space map, so the released
    /// tail sectors stay abandoned inside the allocation high-water
    /// exactly like a deleted extent (the `df` tail accounting stays
    /// honest about it). A GROW must satisfy the append constraints —
    /// the new extent must not intersect another live entry's extent
    /// and must fit inside a recorded device extent — and the newly
    /// claimed sectors are ZERO-FILLED before the table moves (the
    /// [`Self::create_entry`] discipline: a failed zeroing only ever
    /// scorches unclaimed space, and a crash after the persist can
    /// never surface abandoned-extent garbage inside the grown file).
    ///
    /// Ordering — shrink first, then the WRITE path: the candidate
    /// `byte_len` persists through the writer BEFORE the staged
    /// payload lands at file offset 0 through [`Self::write_span`].
    /// The documented crash window is the interval between the
    /// persist and the last payload sector: a shrunk file reads as
    /// the truncation of its own old content, a grown file reads as
    /// old prefix + zeros — bounded stale reads of the file's own
    /// former bytes, never another entry's bytes and never a torn
    /// length. A payload-write device failure after the persist
    /// reports the error honestly: `byte_len` stays committed and the
    /// content is partial — the same state a POSIX truncate+write
    /// leaves mid-flight.
    ///
    /// Rejections — all before any sector moves: name empty,
    /// over-long, non-ASCII, or '/'-carrying (`InvalidInput`); name
    /// not in the table (`NotFound`); writable-mask bit clear
    /// (`ReadOnly`); `payload.len()` past [`D1_CREATE_MAX_BYTES`]
    /// (`FileTooLarge`); a grow whose extent intersects a live
    /// neighbour or overruns a recorded `total_sectors` (`NoSpace`).
    /// An empty payload is a real truncate-to-empty (`byte_len` 0 —
    /// the mount probe tolerates it: zero sectors never intersect).
    /// Live handles are unaffected: they re-resolve
    /// `entries[open.entry]` per op, so a handle open across the
    /// rewrite observes the new `byte_len` — a parked offset past
    /// the new length reads EOF and writes refuse the ceiling (the
    /// POSIX truncate visibility rule). Mints and consumes no
    /// handle. Returns the entry's new `byte_len`.
    pub fn rewrite_entry(&mut self, name: &[u8], payload: &[u8]) -> VfsResult<u64> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty()
            || name.len() > D1_NAME_LEN
            || name.iter().any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        let entry = self.entries[index];
        if !entry.writable {
            return Err(VfsError::ReadOnly);
        }
        let new_len = payload.len() as u64;
        if new_len > D1_CREATE_MAX_BYTES {
            return Err(VfsError::FileTooLarge);
        }
        let old_sectors = entry
            .byte_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        let new_sectors = new_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        if new_sectors > old_sectors {
            // The grow arm — append's feasibility gate carried to a
            // length-preserving rewrite: the grown extent must not
            // intersect another live entry's extent, and must fit a
            // recorded device extent when the superblock carries one.
            let new_end = entry
                .lba_start
                .checked_add(new_sectors)
                .ok_or(VfsError::InvalidInput)?;
            for (other_index, other) in self.entries[..self.entry_count].iter().enumerate() {
                if other_index == index {
                    continue;
                }
                let other_sectors = other
                    .byte_len
                    .checked_add((D1_SECTOR_SIZE - 1) as u64)
                    .ok_or(VfsError::InvalidInput)?
                    / D1_SECTOR_SIZE as u64;
                let other_end = other
                    .lba_start
                    .checked_add(other_sectors)
                    .ok_or(VfsError::InvalidInput)?;
                if entry.lba_start < other_end && other.lba_start < new_end {
                    return Err(VfsError::NoSpace);
                }
            }
            if self.total_sectors != 0 && new_end > self.total_sectors {
                return Err(VfsError::NoSpace);
            }
            // Zero-fill the newly claimed sectors BEFORE the directory
            // moves — create's ordering: a failed zeroing only ever
            // scorches unclaimed space, and a crash between the
            // persist and the payload write shows zeros, never
            // abandoned-extent bytes. Batches stay under the provider
            // stage's whole-chunk coverage (the create_entry bound).
            const ZERO_BATCH_SECTORS: u64 = 3;
            let zeroed = [0u8; ZERO_BATCH_SECTORS as usize * D1_SECTOR_SIZE];
            let mut filled = old_sectors;
            while filled < new_sectors {
                let batch = core::cmp::min(ZERO_BATCH_SECTORS, new_sectors - filled);
                (self.write_sectors)(
                    entry.lba_start + filled,
                    &zeroed[..batch as usize * D1_SECTOR_SIZE],
                )?;
                filled += batch;
            }
        }
        // Shrink first: the resized byte_len persists through the
        // writer BEFORE the payload lands — a failed device write
        // leaves the mounted table and the on-disk superblock in
        // agreement (the metadata leg is fail-closed).
        let mut candidate = self.entries;
        candidate[index].byte_len = new_len;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        // ... then the WRITE path: the staged payload lands at offset
        // 0 inside the resized extent — boundary RMW + whole-sector
        // streaming, the send_write/append discipline.
        if !payload.is_empty() {
            self.write_span(entry.lba_start, 0, payload)?;
        }
        Ok(new_len)
    }
"""
s = s.replace(old, new)

# Update the module doc: not read-only anymore (r6 adds rewrite).
old_doc = """//! Read-only VFS transport backed by a fixed-layout D1 block image.
//!
//! The caller supplies the sector reader, so this module remains `no_std` and
//! does not depend on a particular disk driver. Sector zero contains the D1
//! superblock and up to [`D1_MAX_ENTRIES`] flat, regular-file entries."""
assert s.count(old_doc) == 1, s.count(old_doc)
new_doc = """//! VFS transport backed by a fixed-layout D1 block image.
//!
//! The caller supplies the sector accessors, so this module remains `no_std`
//! and does not depend on a particular disk driver. Sector zero contains the
//! D1 superblock and up to [`D1_MAX_ENTRIES`] flat, regular-file entries.
//! Reads are bounded streams over the declared extents; mutations are
//! table-level ops — create, delete, grow-append, rename/rename-over, and
//! the truncate-to-length in-place rewrite — each persisted through the
//! writer before the mounted table commits (fail-closed)."""
s = s.replace(old_doc, new_doc)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('transport ok')
