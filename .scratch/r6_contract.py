import io

p = 'shared/src/d3_contract.rs'
s = io.open(p, encoding='utf-8').read()

anchor = "pub const D3_VFS_RENAME: u64 = 0x4F;\n\n/// Bound on [`D3_VFS_CREATE`]'s declared byte length"
assert s.count(anchor) == 1, s.count(anchor)
new_block = """pub const D3_VFS_RENAME: u64 = 0x4F;
/// [`D3_VFS_RENAME`] request word6 flag bit0: REPLACE. Without the bit
/// an already-resolving destination name refuses [`D3_OP_ERR`] — the
/// flat layout's create uniqueness, the pre-extension behaviour. With
/// it the commit is a rename-over: the destination entry is removed
/// and the source entry renamed inside ONE candidate superblock
/// persisted through the provider, so the pair mutation is atomic at
/// the directory's write granularity — a single-sector commit, never
/// the delete+create window a client-side emulation would carry (a
/// crash there could strand the destination name while the source
/// kept its old name). The removed entry's extent is abandoned — the
/// layout carries no free-space map — and a live handle ON the
/// destination still refuses [`D3_OP_ERR`] (it would alias a shifted
/// entry, the DELETE gate); handles after the removed slot re-index
/// with the compaction.
pub const D3_VFS_RENAME_REPLACE: u64 = 0x1;

/// Client → `vfs` server: the COMMIT message of a rewrite stream —
/// words `[op, name0..name3, len]` (the [`D3_VFS_APPEND`] word shape:
/// the 32-byte ServiceName at words 1..5, the staged payload length
/// at word5). The client first SENDs `ceil(len / D3_CHUNK_BYTES)`
/// [`D3_VFS_WCHUNK`] messages filling the write stage — the staged
/// bytes ARE the entry's whole new content, so `len` is both the new
/// declared `byte_len` and the payload length. On this commit the
/// server calls the transport's rewrite backend — the in-place
/// answer to the truncate gap the fixed layout documented: the
/// candidate table's `byte_len` resizes to `len` (a shrink frees
/// nothing the layout can express — there is no free-space map, so
/// released tail sectors stay abandoned inside the allocation
/// high-water exactly like a deleted extent; a grow must satisfy the
/// APPEND intersection and recorded-device-extent bounds and its
/// newly claimed sectors are zero-filled before the table moves),
/// the candidate superblock persists through the provider BEFORE the
/// mounted table commits — the shrink-first ordering — and only then
/// does the staged payload land at file offset 0 through the WRITE
/// path's span writer. Ordering consequence (the documented crash
/// window): between the persist and the last payload sector a shrunk
/// file reads as the truncation of its own old content and a grown
/// file reads as old prefix + zeros — bounded stale reads of the
/// file's own former bytes, never another entry's bytes and never a
/// torn length. A `len` of 0 is a real truncate-to-empty. Live
/// handles observe the new `byte_len` at their next op (the POSIX
/// truncate visibility rule): a parked offset past the new length
/// reads EOF and writes refuse the ceiling. Success replies ONE
/// 8-word tagged message `[D3_VFS_TRUNCATE, 1, byte_len, file_type,
/// writable, 0, 0, 0]` — the [`D3_VFS_STAT`] reply shape reporting
/// the RESIZED entry; a name miss, read-only entry, a `len` past
/// [`D3_VFS_CREATE_MAX_BYTES`], an out-of-stage/coverage-broken
/// stream, an extent-collision or device-extent refusal on a grow,
/// or a device write failure replies [`D3_OP_ERR`]. While unmounted
/// the server replies [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_TRUNCATE: u64 = 0x50;

/// Bound on [`D3_VFS_CREATE`]'s declared byte length"""
s = s.replace(anchor, new_block)

old_ops = """            D3_VFS_APPEND,
            D3_VFS_VSTAT,
            D3_VFS_RENAME,
        ];"""
assert s.count(old_ops) == 1, s.count(old_ops)
new_ops = """            D3_VFS_APPEND,
            D3_VFS_VSTAT,
            D3_VFS_RENAME,
            D3_VFS_TRUNCATE,
        ];"""
s = s.replace(old_ops, new_ops)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('contract ok')
