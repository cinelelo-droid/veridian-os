    print("[spawn-srv] vfs df served\n");
    SPAWN_REPLY_DATA | (w.pos as u64)
}

/// The write-path's printable-name rule lifted to a helper so the
/// two-name ops (`cp`/`mv`) share it verbatim: 1..=VFS_NAME_MAX
/// bytes of [A-Za-z0-9_.-] with no leading '.' — the charset the
/// mounted format accepts through the ServiceName wire shape.
fn vfs_pair_name_legal(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() <= VFS_NAME_MAX
        && name[0] != b'.'
        && name
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// `cp`/`mv` request decode: word1 packs `src_len | dst_len<<32` and
/// words[2..8) carry the flat `src ++ dst` byte region — the same
/// 48-byte name+payload shape SPAWN_OP_VFS_WRITE uses, so the bound
/// (src+dst <= 48) and the malformed-packing checks mirror it
/// exactly. Returns the two spans' lengths (0 on a reject).
fn spawn_unpack_vfs_pair(out: &RecvOutput, flat: &mut [u8; 48]) -> (usize, usize) {
    let src_len = (out.words[1] & 0xFFFF_FFFF) as usize;
    let dst_len = (out.words[1] >> 32) as usize;
    if src_len == 0 || dst_len == 0 || src_len + dst_len > 48 {
        print("[spawn-srv] vfs pair: malformed name packing\n");
        return (0, 0);
    }
    for w in 0..6usize {
        flat[w * 8..w * 8 + 8].copy_from_slice(&out.words[2 + w].to_le_bytes());
    }
    if !vfs_pair_name_legal(&flat[..src_len])
        || !vfs_pair_name_legal(&flat[src_len..src_len + dst_len])
    {
        print("[spawn-srv] vfs pair: illegal name bytes\n");
        return (0, 0);
    }
    (src_len, dst_len)
}

/// `cp SRC DST`: a CLIENT-side composition over the stock wire ops —
/// STAT the source (miss -> NOT_FOUND, over the stage bound ->
/// TOO_BIG), refuse an existing destination outright (VFS_EXISTS —
/// the flat layout has no truncate, so an in-place overwrite could
/// keep stale tail bytes; refusing is the byte-honest answer), then
/// OPEN/READ the source end-to-end into VFS_IO_BUF, CREATE the
/// destination at the source's declared length, and WRITE the staged
/// bytes back. The dst extent is real tail allocation — a copy
/// legitimately consumes space (unlike rename, which consumes none).
/// A mid-flight failure can leave a minted-but-zero-filled dst
/// entry: declared length committed, payload refused — `ls`/`stat`
/// report it honestly, `rm` removes it.
fn spawn_op_vfs_copy(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len) = spawn_unpack_vfs_pair(out, &mut flat);
    if src_len == 0 {
        return SPAWN_REPLY_BAD_NAME;
    }
    if flat[..src_len] == flat[src_len..src_len + dst_len] {
        print("[spawn-srv] vfs copy: src == dst\n");
        return SPAWN_REPLY_BAD_NAME;
    }
    let ep = vfs_connect();
    if ep == u64::MAX {
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let src_nw = vfs_name_words(&flat[..src_len]);
    let dst_nw = vfs_name_words(&flat[src_len..src_len + dst_len]);
    let (tag, declared, _) = vfs_stat(ep, &src_nw);
    if tag == d3::D3_OP_ERR {
        return SPAWN_REPLY_NOT_FOUND;
    }
    if tag != d3::D3_VFS_STAT {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    if declared > d3::D3_VFS_STAGE_BYTES as u64 {
        print("[spawn-srv] vfs copy: source exceeds staging bound\n");
        return SPAWN_REPLY_TOO_BIG;
    }
    let (dtag, _, _) = vfs_stat(ep, &dst_nw);
    if dtag == d3::D3_VFS_STAT {
        print("[spawn-srv] vfs copy: destination exists\n");
        return SPAWN_REPLY_VFS_EXISTS;
    }
    if dtag != d3::D3_OP_ERR {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    // Source -> VFS_IO_BUF: OPEN(READ) + one chunk stream + CLOSE.
    let omsg = [d3::D3_VFS_OPEN, src_nw[0], src_nw[1], src_nw[2], src_nw[3], VFS_OPEN_READ];
    if vfs_svc_send(ep, &omsg) != 0 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let mut rx = RecvOutput::new();
    let handle = vfs_svc_recv(&mut rx);
    if handle == d3::D3_OP_ERR {
        print("[spawn-srv] vfs copy: open(READ) refused\n");
        return SPAWN_REPLY_VFS_ERR;
    }
    if handle >= u64::MAX - 2 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let want = declared as usize;
    let rmsg = [d3::D3_VFS_READ, handle, want as u64];
    if vfs_svc_send(ep, &rmsg) != 0 {
        vfs_close_quiet(ep, handle);
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let buf = unsafe { &mut *(&raw mut VFS_IO_BUF) };
    let received = vfs_recv_chunk_stream(&mut buf[..want]);
    vfs_close_quiet(ep, handle);
    if received == u64::MAX {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let have = core::cmp::min(received as usize, want);
    // Destination: CREATE declared to the source length, then WRITE
    // the staged source bytes at offset 0 — a minted entry carries a
    // zero-filled extent, so a partial-failure dst is honest zeroes,
    // never stale bytes.
    let cmsg = [
        d3::D3_VFS_CREATE,
        dst_nw[0],
        dst_nw[1],
        dst_nw[2],
        dst_nw[3],
        declared,
    ];
    if vfs_svc_send(ep, &cmsg) != 0 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let mut rx = RecvOutput::new();
    let w0 = vfs_svc_recv(&mut rx);
    if w0 != d3::D3_VFS_CREATE {
        if w0 == d3::D3_OP_ERR {
            return vfs_disambiguate_err(ep, &dst_nw, SPAWN_REPLY_VFS_EXISTS, SPAWN_REPLY_VFS_ERR);
        }
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let omsg = [
        d3::D3_VFS_OPEN,
        dst_nw[0],
        dst_nw[1],
        dst_nw[2],
        dst_nw[3],
        VFS_OPEN_WRITE,
    ];
    if vfs_svc_send(ep, &omsg) != 0 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let mut rx = RecvOutput::new();
    let dhandle = vfs_svc_recv(&mut rx);
    if dhandle == d3::D3_OP_ERR {
        print("[spawn-srv] vfs copy: open(WRITE) refused\n");
        return SPAWN_REPLY_VFS_ERR;
    }
    if dhandle >= u64::MAX - 2 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    if !vfs_stream_stage(ep, &buf[..have]) {
        vfs_close_quiet(ep, dhandle);
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let wmsg = [d3::D3_VFS_WRITE, dhandle, have as u64];
    if vfs_svc_send(ep, &wmsg) != 0 {
        vfs_close_quiet(ep, dhandle);
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let mut rx = RecvOutput::new();
    let w0 = vfs_svc_recv(&mut rx);
    vfs_close_quiet(ep, dhandle);
    if w0 == d3::D3_OP_DONE {
        print("[spawn-srv] vfs copy committed\n");
        return SPAWN_REPLY_OK;
    }
    if w0 == d3::D3_OP_ERR {
        print("[spawn-srv] vfs copy: write commit refused\n");
        return SPAWN_REPLY_VFS_ERR;
    }
    vfs_drop();
    SPAWN_REPLY_VFS_UNAVAILABLE
}

/// `mv SRC DST`: the D3_VFS_RENAME commit — a pure metadata op on the
/// mounted layout (the entry's inline name field is rewritten in the
/// candidate superblock, persisted through the provider BEFORE the
/// live table commits). The destination name rides the WCHUNK stage —
/// the APPEND commit's operand shape — because two names can never
/// fit one 8-word message. No extent moves: `df`'s tail high-water
/// and the image's allocated bytes are identical before and after,
/// and a live handle keeps its stable slot index. Refusals map
/// post-facto exactly like delete's: STAT the source (miss ->
/// NOT_FOUND) then the destination (hit -> VFS_EXISTS) — every
/// other ERR is the honest VFS_ERR catch-all.
fn spawn_op_vfs_rename(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len) = spawn_unpack_vfs_pair(out, &mut flat);
    if src_len == 0 {
        return SPAWN_REPLY_BAD_NAME;
    }
    if flat[..src_len] == flat[src_len..src_len + dst_len] {
        print("[spawn-srv] vfs rename: src == dst\n");
        return SPAWN_REPLY_BAD_NAME;
    }
    let ep = vfs_connect();
    if ep == u64::MAX {
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let src_nw = vfs_name_words(&flat[..src_len]);
    let dst_nw = vfs_name_words(&flat[src_len..src_len + dst_len]);
    // Stage the destination name — one WCHUNK carries the <=32-byte
    // wire bound whole; a dropped chunk only fails the commit's
    // coverage check (fail-closed).
    let mut dst_name = [0u8; VFS_NAME_MAX];
    dst_name[..dst_len].copy_from_slice(&flat[src_len..src_len + dst_len]);
    if !vfs_stream_stage(ep, &dst_name[..dst_len]) {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let cmsg = [
        d3::D3_VFS_RENAME,
        src_nw[0],
        src_nw[1],
        src_nw[2],
        src_nw[3],
        dst_len as u64,
    ];
    if vfs_svc_send(ep, &cmsg) != 0 {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let mut rx = RecvOutput::new();
    let w0 = vfs_svc_recv(&mut rx);
    if w0 == d3::D3_VFS_RENAME {
        print("[spawn-srv] vfs rename ok\n");
        return SPAWN_REPLY_OK;
    }
    if w0 == d3::D3_OP_ERR {
        // Post-facto attribution: a source miss answers NOT_FOUND,
        // an existing destination answers VFS_EXISTS — both probed
        // AFTER the refusal so the verdict reports committed state.
        let (stag, _, _) = vfs_stat(ep, &src_nw);
        if stag == d3::D3_OP_ERR {
            return SPAWN_REPLY_NOT_FOUND;
        }
        if stag != d3::D3_VFS_STAT {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let (dtag, _, _) = vfs_stat(ep, &dst_nw);
        if dtag == d3::D3_VFS_STAT {
            return SPAWN_REPLY_VFS_EXISTS;
        }
        if dtag == d3::D3_OP_ERR {
            return SPAWN_REPLY_VFS_ERR;
        }
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    vfs_drop();
    SPAWN_REPLY_VFS_UNAVAILABLE
}

/// Bounded-wait variant of `libveridian::syscalls::ipc_reply_recv` for
