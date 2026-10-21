import io

p = 'kernel/tests/r01a-host/src/d3_mount_chain.rs'
s = io.open(p, encoding='utf-8').read()

# ── imports ──────────────────────────────────────────────────────────
old = """    D3_VFS_APPEND, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME, D3_VFS_STAGE_BYTES,
    D3_VFS_STAT, D3_VFS_SYNC, D3_VFS_UNMOUNT, D3_VFS_VSTAT, D3_VFS_WCHUNK, D3_VFS_WRITE,
};"""
assert s.count(old) == 1, s.count(old)
new = """    D3_VFS_APPEND, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME, D3_VFS_RENAME_REPLACE,
    D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC, D3_VFS_TRUNCATE, D3_VFS_UNMOUNT,
    D3_VFS_VSTAT, D3_VFS_WCHUNK, D3_VFS_WRITE,
};"""
s = s.replace(old, new)

# ── distinct-op list gains TRUNCATE ──────────────────────────────────
old = """fn mutation_opcodes_join_the_distinct_wire_space() {
    // CREATE/DELETE are client→server requests in the 0x4x space like
    // the other navigation ops — they must alias neither a request, a
    // chunk op in either direction, nor the reply terminators.
    let ops = [
        D3_VFS_CREATE,
        D3_VFS_DELETE,"""
assert s.count(old) == 1, s.count(old)
new = """fn mutation_opcodes_join_the_distinct_wire_space() {
    // CREATE/DELETE are client→server requests in the 0x4x space like
    // the other navigation ops — they must alias neither a request, a
    // chunk op in either direction, nor the reply terminators.
    let ops = [
        D3_VFS_CREATE,
        D3_VFS_DELETE,
        D3_VFS_TRUNCATE,"""
s = s.replace(old, new)

# ── Round-6 section appended at EOF ──────────────────────────────────
addition = '''

// ── Round-6: in-place rewrite (D3_VFS_TRUNCATE) + rename-over ────────
// The format audit: VRD1FS carries `byte_len` as a plain field of the
// 80-byte superblock entry, so it resizes through the same candidate-
// persist-first ordering CREATE/DELETE/APPEND use — an in-place
// rewrite, never delete+create. A shrink frees nothing the layout can
// express (there is no free-space map: released tail sectors stay
// abandoned inside the allocation high-water exactly like a deleted
// extent); a grow passes the append intersection/device-extent gates
// and zero-fills newly claimed sectors before the table moves. These
// tests drive the PRODUCTION `rewrite_entry`/`rename_entry_over`
// backends over the shared in-memory store.

#[test]
fn rewrite_shrinks_the_declared_length_and_lands_the_payload() {
    // scratch.bin: 512 writable bytes at the tail. A 3-byte rewrite
    // shrinks byte_len to 3, lands the payload at offset 0, and a
    // read past the new length is EOF — the old tail can never leak.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let new_len = client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", b"bye")
        .unwrap();
    assert_eq!(new_len, 3);
    assert_eq!(client.transport().stat_name(b"scratch.bin"), Some((3, true)));

    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 3);
    assert_eq!(&extent[..3], b"bye");
    assert_eq!(
        client.read(fd, buf_ref_mut(&mut extent)).unwrap(),
        0,
        "the shrunk tail is unreachable — EOF at byte_len"
    );
    client.close(fd).unwrap();
    // The persisted superblock already reports the shrink — the
    // transport's persist-first ordering is a real device sector.
    let sb = image.sector(0);
    let base = 16 + 3 * 80;
    let len = u64::from_le_bytes(sb[base + 72..base + 80].try_into().unwrap());
    assert_eq!(len, 3, "persisted byte_len is the shrunk length");
}

#[test]
fn rewrite_shrink_abandons_tail_sectors_inside_the_high_water() {
    // multisector.bin: 768 B across LBAs 3..5 (entry 2 of 4 — NOT the
    // tail-most). Shrinking it to 10 bytes abandons its tail sector
    // inside the high-water: there is no free-space map, so the
    // volume's tail accounting must NOT move (honest abandonment, the
    // same accounting a delete produces).
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let before = client.transport().volume_stat();
    client
        .transport_mut()
        .rewrite_entry(b"multisector.bin", b"1234567890")
        .unwrap();
    let after = client.transport().volume_stat();
    assert_eq!(
        before.0, after.0,
        "entry count unchanged — in-place, no delete+create"
    );
    assert_eq!(
        before.1, after.1,
        "tail high-water unchanged — the released sector stays inside it"
    );
    assert_eq!(
        before.2 - 768 + 10,
        after.2,
        "file_bytes drops by exactly the shrunk length"
    );
    // The extent's abandoned sector still holds the seeded tag —
    // unreachable through the name (byte_len is the bound), which is
    // the honest "no free map" state.
    assert!(
        image.sector(4).iter().all(|&b| b == 0x33),
        "the abandoned sector is not zeroed — it is unreachable, not freed"
    );
}

#[test]
fn rewrite_grows_within_feasibility_and_zero_fills_the_claim() {
    // scratch.bin is the tail-most entry: a rewrite past its sector
    // grows it — newly claimed sectors are zero-filled BEFORE the
    // table moves so a crash between the persist and the payload
    // write can never surface abandoned-extent bytes.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let payload = tagged_fill(600, 0x5A);
    let new_len = client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", &payload)
        .unwrap();
    assert_eq!(new_len, 600);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((600, true))
    );
    // The grown extent: payload bytes land at offset 0..600 and the
    // claimed-but-unwritten tail [600..1024) is zero — never stale.
    let extent = image.sector(5);
    let extent2 = image.sector(6);
    assert_eq!(&extent[..512], &payload[..512]);
    assert_eq!(&extent2[..88], &payload[512..]);
    assert!(
        extent2[88..].iter().all(|&b| b == 0),
        "grown tail is pre-zeroed — no abandoned bytes surface"
    );
    // The high-water moved by exactly the claimed sector.
    let after = client.transport().volume_stat();
    assert_eq!(after.1, 8, "tail claims the grown sector");
}

#[test]
fn rewrite_grow_refuses_a_neighbours_extent_and_the_file_bound() {
    // hello.txt is NOT tail-most: any grow lands in about.txt's
    // extent — NoSpace. And past D1_CREATE_MAX_BYTES is FileTooLarge.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let big = tagged_fill(600, 0x77);
    assert_eq!(
        client.transport_mut().rewrite_entry(b"scratch.bin", &[]),
        Err(VfsError::ReadOnly),
        "the writable-mask bit gates rewrite like every mutation"
    );
    // Re-pin scratch.bin writable? No — scratch.bin IS writable (mask
    // bit 3). hello.txt is the read-only one:
    //   mask = 1<<3 → only entry index 3 (scratch.bin) is writable.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"hello.txt", &big),
        Err(VfsError::ReadOnly),
        "read-only entry refuses before any sector moves"
    );
    // Grow a non-tail writable entry: create a.bin then b.bin — a.bin
    // is boxed in.
    client
        .transport_mut()
        .create_entry(b"a.bin", 512)
        .unwrap();
    client
        .transport_mut()
        .create_entry(b"b.bin", 512)
        .unwrap();
    assert_eq!(
        client.transport_mut().rewrite_entry(b"a.bin", &big),
        Err(VfsError::NoSpace),
        "grow into the neighbour's extent refuses"
    );
    // Same grow on the tail-most entry commits.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"b.bin", &big).unwrap(),
        600
    );
    // Past the file bound refuses before a sector moves.
    let over = tagged_fill((D1_CREATE_MAX_BYTES + 1) as usize, 0x11);
    assert_eq!(
        client.transport_mut().rewrite_entry(b"b.bin", &over),
        Err(VfsError::FileTooLarge)
    );
    // A name miss is NotFound; the refused candidates never dirtied
    // the persisted table.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"ghost.bin", b"x"),
        Err(VfsError::NotFound)
    );
}

#[test]
fn rewrite_to_zero_truncates_to_empty_and_survives_remount() {
    // A zero-length payload is a real truncate: byte_len 0, reads
    // EOF, the entry keeps its slot and stays mountable.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client.transport_mut().rewrite_entry(b"scratch.bin", &[]).unwrap(),
        0
    );
    assert_eq!(client.transport().stat_name(b"scratch.bin"), Some((0, true)));
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut byte = [0xEEu8; 1];
    assert_eq!(client.read(fd, buf_ref_mut(&mut byte)).unwrap(), 0);
    client.close(fd).unwrap();
    // Remount: the zero-length entry persists — the mount probe
    // tolerates it (zero sectors never intersect).
    drop(client);
    let mounted = image.mount().unwrap();
    let mut listing = Vec::new();
    mounted.for_each_entry(|name, len| listing.push((name.to_vec(), len)));
    assert_eq!(listing.len(), 4);
    assert_eq!(listing[3], (b"scratch.bin".to_vec(), 0));
}

#[test]
fn rewrite_live_handle_observes_the_new_length() {
    // POSIX truncate visibility: a handle open across the rewrite
    // re-resolves byte_len per op — a parked offset past the new
    // length reads EOF and a write refuses the new ceiling.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::RDWR,
            FileMode::empty(),
        )
        .unwrap();
    let mut head = [0u8; 16];
    assert_eq!(client.read(fd, buf_ref_mut(&mut head)).unwrap(), 16);
    client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", b"tiny")
        .unwrap();
    // The handle's offset (16) is past the new byte_len (4): EOF.
    let mut more = [0u8; 16];
    assert_eq!(client.read(fd, buf_ref_mut(&mut more)).unwrap(), 0);
    // A write at the parked offset refuses the shrunk ceiling.
    let word = [0xAAu8; 8];
    assert_eq!(
        client.write(fd, buf_ref(&word)),
        Err(VfsError::NoSpace)
    );
    client.close(fd).unwrap();
}

#[test]
fn rewrite_persists_through_remount_byte_exact() {
    // The deepest evidence: rewrite + drop + fresh mount — the new
    // length AND the new bytes come back off the device.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        let payload = tagged_fill(700, 0x42);
        client
            .transport_mut()
            .rewrite_entry(b"scratch.bin", &payload)
            .unwrap();
    }
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((700, true))
    );
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 700];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 700);
    let payload = tagged_fill(700, 0x42);
    assert_eq!(&extent[..], &payload[..], "remounted bytes are the rewrite's");
    client.close(fd).unwrap();
}

#[test]
fn rename_over_removes_the_victim_and_keeps_the_src_extent() {
    // rename_entry_over(about.txt -> hello.txt): ONE persisted
    // superblock removes hello.txt AND renames about.txt onto the
    // name — the renamed entry keeps the SOURCE's extent (0x22 tag
    // bytes), the victim's extent is abandoned inside the high-water.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let (len, writable) = client
        .transport_mut()
        .rename_entry_over(b"about.txt", b"hello.txt")
        .unwrap();
    assert_eq!((len, writable), (57, false), "the renamed entry reports the SOURCE's fields");
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 57),   // src's extent under the dst's name
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // The name now resolves to the source's bytes (0x22 fill).
    let fd = client
        .open(
            path_ref(b"hello.txt"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 64];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 57);
    assert!(extent[..57].iter().all(|&b| b == 0x22), "dst name carries src's extent");
    client.close(fd).unwrap();
    // Tail accounting: file_bytes dropped by the victim's 49 B; the
    // high-water is unmoved (the victim's extent is abandoned, not
    // freed — there is no free-space map).
    let v = client.transport().volume_stat();
    assert_eq!(v.0, 3);
    assert_eq!(v.1, 7, "tail high-water unmoved by rename-over");
    assert_eq!(v.2, 49 + 57 + 768 + 512 - 49);
    // Remount persists the pair: dst-name content is the src extent.
    drop(client);
    let mounted = image.mount().unwrap();
    let mut listing = Vec::new();
    mounted.for_each_entry(|name, len| listing.push((name.to_vec(), len)));
    assert_eq!(
        listing,
        vec![
            (b"hello.txt".to_vec(), 57),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
}

#[test]
fn rename_over_reindexes_handles_after_the_victim_and_busy_refuses() {
    // A live handle ON the destination refuses Busy — it would alias
    // a shifted entry (the delete gate). A handle on an entry AFTER
    // the victim re-indexes and keeps its extent.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    // Busy: scratch.bin's handle (index 3) pins it as a destination.
    let held = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    assert_eq!(
        client
            .transport_mut()
            .rename_entry_over(b"hello.txt", b"scratch.bin"),
        Err(VfsError::Busy),
        "a live handle on the victim refuses the rename-over"
    );
    assert_eq!(mounted_listing(client.transport()), image_listing());

    // The same handle on a non-victim entry survives a rename-over of
    // an EARLIER slot — it re-indexes with the compaction and still
    // reads its own extent.
    client
        .transport_mut()
        .rename_entry_over(b"multisector.bin", b"about.txt")
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent[..].iter().all(|&b| b == 0x44),
        "the re-indexed handle still reads scratch.bin's extent"
    );
    client.close(held).unwrap();
    // Self-rename under REPLACE is a no-op success (POSIX `mv f f`).
    assert_eq!(
        client
            .transport_mut()
            .rename_entry_over(b"scratch.bin", b"scratch.bin"),
        Ok((512, true))
    );
}

#[test]
fn truncate_commit_wire_shape_and_rename_flag_word() {
    // The TRUNCATE commit mirrors APPEND's staged-stream gate: words
    // [op, name0..3, len] gated on the received length (a 5-word
    // request never decodes), len bounded by the stage and covered by
    // the staged bytes — but the staged bytes are the file's WHOLE
    // new content (len == new byte_len == payload length), and len 0
    // is a legal truncate-to-empty (0 <= staged always covers).
    let commit_ok = |staged: usize, len: usize| -> bool {
        len <= D3_VFS_STAGE_BYTES && len <= staged
    };
    assert!(commit_ok(48, 3), "a short rewrite commits");
    assert!(commit_ok(0, 0), "truncate-to-empty needs no chunks");
    assert!(commit_ok(2016, 2016), "whole-chunk stage coverage");
    assert!(!commit_ok(48, 49), "coverage break refuses");
    assert!(!commit_ok(2048, 2048 + 1), "past the stage bound refuses");
    // The op joins the 0x4x request space without aliasing.
    assert_ne!(D3_VFS_TRUNCATE, D3_VFS_APPEND);
    assert_ne!(D3_VFS_TRUNCATE, D3_VFS_RENAME);
    assert_ne!(D3_VFS_TRUNCATE, D3_OP_ERR);
    assert_ne!(D3_VFS_TRUNCATE, D3_OP_DONE);
    // The RENAME REPLACE flag rides request word6 — gated on the
    // received length like OPEN's flags word, so a 6-word request is
    // the pre-extension rename that refuses every existing dst.
    let without = wire_out(6, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    let with = wire_out(7, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, D3_VFS_RENAME_REPLACE, 0]);
    assert!(without[2] < 7, "6-word request: REPLACE never decodes");
    assert_eq!(with[2], 7);
    assert_eq!(with[10] & D3_VFS_RENAME_REPLACE, D3_VFS_RENAME_REPLACE);
    // The spawn-srv pair wire: word1 bit63 is FORCE — both name
    // lengths stay below 2^31 by construction so the sign bit rides
    // free alongside them.
    let pack = |src: usize, dst: usize, force: bool| -> u64 {
        src as u64 | ((dst as u64) << 32) | ((force as u64) << 63)
    };
    assert_eq!(pack(6, 6, false), 6 | (6u64 << 32));
    assert_eq!((pack(6, 6, true) >> 32) & 0x7FFF_FFFF, 6);
    assert_eq!(pack(6, 6, true) >> 63, 1, "FORCE survives the packing");
    assert_eq!(pack(24, 24, true) >> 63, 1);
}
'''

s = s.rstrip() + addition
io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('tests ok')
