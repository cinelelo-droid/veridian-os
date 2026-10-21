import io

p = 'vfs_server/src/main.rs'
s = io.open(p, encoding='utf-8').read()

# ── imports ──────────────────────────────────────────────────────────
old = """    D3_VFS_APPEND, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_HELLO, D3_VFS_LIST,
    D3_VFS_LIST_ENTRY_BYTES, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME,
    D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC, D3_VFS_UNMOUNT, D3_VFS_VSTAT,
    D3_VFS_WCHUNK, D3_VFS_WRITE,"""
assert s.count(old) == 1, s.count(old)
new = """    D3_VFS_APPEND, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_HELLO, D3_VFS_LIST,
    D3_VFS_LIST_ENTRY_BYTES, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME,
    D3_VFS_RENAME_REPLACE, D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC,
    D3_VFS_TRUNCATE, D3_VFS_UNMOUNT, D3_VFS_VSTAT, D3_VFS_WCHUNK, D3_VFS_WRITE,"""
s = s.replace(old, new)

# ── RENAME arm: replace flag at word6, rename_entry_over ─────────────
old = """                let old_name = name_from_words(&out[5..9]);
                let old_len = old_name
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(32);
                let len = out[9] as usize;
                let staged = unsafe { WRITE_STAGED };
                let result = if len > 0 && len <= 32 && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    client
                        .transport_mut()
                        .rename_entry(&old_name[..old_len], &stage[..len])
                } else {
                    Err(VfsError::InvalidInput)
                };"""
assert s.count(old) == 1, s.count(old)
new = """                let old_name = name_from_words(&out[5..9]);
                let old_len = old_name
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(32);
                let len = out[9] as usize;
                // Optional REPLACE flag at message word6 (out[10]) —
                // gated on the received length like the OPEN flags
                // word: a 6-word request is the pre-extension rename
                // that refuses every existing destination.
                let replace =
                    out[2] >= 7 && out[10] & D3_VFS_RENAME_REPLACE != 0;
                let staged = unsafe { WRITE_STAGED };
                let result = if len > 0 && len <= D3_CHUNK_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    if replace {
                        client
                            .transport_mut()
                            .rename_entry_over(&old_name[..old_len], &stage[..len])
                    } else {
                        client
                            .transport_mut()
                            .rename_entry(&old_name[..old_len], &stage[..len])
                    }
                } else {
                    Err(VfsError::InvalidInput)
                };"""
s = s.replace(old, new)

# ── TRUNCATE arm after the RENAME arm ────────────────────────────────
old = """            _ => {
                send_one(target, D3_OP_ERR);
            }
        }
    }
}

/// Rebuild a NUL-terminated name from four received message words."""
assert s.count(old) == 1, s.count(old)
new = """            D3_VFS_TRUNCATE => {
                // words [op, name0..3, len]: the COMMIT of a rewrite
                // stream — the requester already staged the entry's
                // WHOLE new content through D3_VFS_WCHUNK exactly like
                // an append stream; the transport's rewrite_entry
                // backend resizes the candidate table's byte_len to
                // len (shrink releases tail sectors into the
                // free-map-less abandonment every mutation already
                // produces; grow passes the append intersection/
                // device-extent gates and zero-fills the newly
                // claimed sectors first), persists the superblock
                // through the provider BEFORE the mounted table
                // commits — the shrink-first ordering — then lands
                // the staged bytes at offset 0 through the WRITE
                // path's span writer. The tagged reply reports the
                // RESIZED entry on the STAT field shape; every reject
                // — name miss, read-only entry, coverage break, the
                // file-bound, an extent collision or device-extent
                // overrun on a grow, a device write failure — is a
                // clean ERR. len 0 is a real truncate-to-empty.
                // Words 5..9 are gated on the received length (the
                // CREATE/APPEND word convention).
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 6 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                let len = out[9] as usize;
                let staged = unsafe { WRITE_STAGED };
                let result = if len <= D3_VFS_STAGE_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    client
                        .transport_mut()
                        .rewrite_entry(&name[..name_len], &stage[..len])
                } else {
                    Err(VfsError::InvalidInput)
                };
                // The stage belongs to the stream that committed — a
                // refused rewrite never leaves coverage for a later
                // one.
                unsafe {
                    WRITE_STAGED = 0;
                }
                match result {
                    Ok(new_len) => {
                        print("[D3] vfs server: rewrite ok\\n");
                        let reply = [
                            D3_VFS_TRUNCATE,
                            1, // rewritten
                            new_len,
                            FileType::File.raw() as u64,
                            1, // writable — a refused rewrite never lands here
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] rewrite err=");
                        print_hex(e as i32 as u64);
                        print("\\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            _ => {
                send_one(target, D3_OP_ERR);
            }
        }
    }
}

/// Rebuild a NUL-terminated name from four received message words."""
s = s.replace(old, new)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('vfs_server ok')
