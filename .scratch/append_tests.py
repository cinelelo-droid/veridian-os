import io

path = 'kernel/tests/r01a-host/src/d3_mount_chain.rs'
body = '''
// -- Rename: the inline-name metadata op (storage-d2-shell r5) ------
// `mv` rides D3_VFS_RENAME - a pure metadata op on the mounted layout:
// the candidate table rewrites the victim's inline 64-byte name field,
// the superblock persists through the sector writer, THEN the live
// table commits. No extent moves: tail_lba and the summed file bytes
// are identical before and after, a live handle keeps its stable slot
// index, and a REMOUNT re-probe sees the new name off the device. The
// destination name rides the WCHUNK stage - two names can never fit
// one 8-word message.

#[test]
fn rename_rewrites_the_inline_name_and_persists_across_a_remount() {
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        assert_eq!(
            client
                .transport_mut()
                .rename_entry(b"hello.txt", b"greeting.txt"),
            Ok((49, true))
        );
        // Slot order unchanged - the rename is a rewrite in place.
        let mut want = image_listing();
        want[0] = (b"greeting.txt".to_vec(), 49);
        assert_eq!(mounted_listing(client.transport()), want);
        // The new name resolves; the old is gone from the live table.
        assert_eq!(
            client.transport().stat_name(b"greeting.txt"),
            Some((49, true))
        );
        assert_eq!(client.transport().stat_name(b"hello.txt"), None);
        // The extent never moved: the same tag bytes answer under the
        // new name, byte-exact.
        let fd = client
            .open(
                path_ref(b"greeting.txt"),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .unwrap();
        let mut extent = [0xEEu8; 512];
        assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 49);
        assert!(extent[..49].iter().all(|&b| b == 0x11));
        client.close(fd).unwrap();
        // The persisted superblock carries the new inline name at the
        // same slot - the old name is gone from sector 0 entirely.
        let sb = image.sector(0);
        assert_eq!(&sb[16..16 + 12], b"greeting.txt");
        assert_eq!(&sb[16 + 12..16 + 64], &[0u8; 52][..]);
    }
    // REMOUNT: the renamed record comes off the device - the new name,
    // the same slot order, the same declared length and writable bit.
    let mounted = image.mount().unwrap();
    let mut want = image_listing();
    want[0] = (b"greeting.txt".to_vec(), 49);
    assert_eq!(mounted_listing(&mounted), want);
    assert_eq!(mounted.stat_name(b"greeting.txt"), Some((49, true)));
    assert_eq!(mounted.stat_name(b"hello.txt"), None);
}

#[test]
fn rename_moves_no_extent_and_no_tail_water() {
    // `df`'s high-water and the byte sums are identical around a
    // rename - the metadata op claims nothing, and even a multi-sector
    // victim keeps its LBA start.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let before = client.transport().volume_stat();
    client
        .transport_mut()
        .rename_entry(b"multisector.bin", b"multi.bin")
        .unwrap();
    let after = client.transport().volume_stat();
    assert_eq!(
        before, after,
        "entries/tail/file_bytes/total/handles identical around a rename"
    );
    // The persisted LBA start at the renamed slot is untouched - only
    // the 64-byte name field changed.
    let sb = image.sector(0);
    let base = 16 + 2 * 80;
    let lba = u64::from_le_bytes(sb[base + 64..base + 72].try_into().unwrap());
    assert_eq!(lba, 3, "multisector.bin still claims LBAs 3..5");
    let len = u64::from_le_bytes(sb[base + 72..base + 80].try_into().unwrap());
    assert_eq!(len, 768);
}

#[test]
fn rename_to_an_existing_name_is_refused_and_the_table_is_untouched() {
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"about.txt"),
        Err(VfsError::AlreadyExists)
    );
    // Self-rename is malformed on this op - the destination would
    // collide with the victim itself.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"hello.txt"),
        Err(VfsError::InvalidInput)
    );
    // A missing source is NotFound.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"ghost.bin", b"new.bin"),
        Err(VfsError::NotFound)
    );
    // A name the format refuses (embedded '/') is InvalidInput.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"a/b"),
        Err(VfsError::InvalidInput)
    );
    // Candidates rejected before the persist never dirty the device:
    // the live listing is the seed's and a remount agrees.
    assert_eq!(mounted_listing(client.transport()), image_listing());
    drop(client);
    let mounted = image.mount().unwrap();
    assert_eq!(mounted_listing(&mounted), image_listing());
}

#[test]
fn rename_preserves_an_open_handles_stable_slot() {
    // The entry keeps its table index - a live READ handle opened on
    // the old name still streams the same extent after the rename (no
    // busy-refusal needed: handles are slot-indexed, not name-indexed),
    // and the open-handle count follows the entry to its new name.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let held = client
        .open(path_ref(b"about.txt"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    client
        .transport_mut()
        .rename_entry(b"about.txt", b"renamed.txt")
        .unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"renamed.txt"),
        Some((57, true, 1)),
        "the handle count follows the entry to its new name"
    );
    assert_eq!(client.transport().stat_name(b"about.txt"), None);
    // The held handle still reads its own file - the slot kept it.
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 57);
    assert!(extent[..57].iter().all(|&b| b == 0x22));
    client.close(held).unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"renamed.txt"),
        Some((57, true, 0))
    );
}

#[test]
fn rename_commit_wire_shape_mirrors_the_stage_gate() {
    // The wire arm's commit gate - identical coverage discipline to
    // APPEND's staged payload, but the stage carries the destination
    // NAME: the staged bytes must cover the commit's declared len, and
    // len must fit the 32-byte ServiceName decode bound (never the
    // 2048-byte stage ceiling - the operand is a name, not a file).
    let commit_ok = |staged: usize, len: usize| -> bool {
        len <= D3_VFS_LIST_NAME_LEN && len <= staged
    };
    assert!(commit_ok(9, 9));
    assert!(commit_ok(48, 32), "a full chunk covers the name bound");
    assert!(!commit_ok(8, 9), "a dropped byte dooms the commit");
    assert!(!commit_ok(48, 33), "a >32 name can never decode");
    // The request shares CREATE's layout - source-name words 1..5,
    // dst-name length at word 5; a short request (out[2] < 6) is
    // refused before decode.
    let short = wire_out(5, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    let full = wire_out(6, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    assert!(short[2] < 6, "short request never decodes the len word");
    assert_eq!(full[9], 9, "word5 carries the staged dst-name length");
    // The word0 echo answers the verdict the way APPEND does: the tag
    // is the op, and neither verdict constant aliases it.
    assert_ne!(D3_VFS_RENAME, D3_OP_ERR);
    assert_ne!(D3_VFS_RENAME, D3_OP_DONE);
}

#[test]
fn rename_packing_on_the_spawn_wire_is_src_then_dst_flat() {
    // The spawn-srv pair op's request shape: word1 packs
    // `src_len | dst_len<<32`, words[2..8) carry `src ++ dst` in one
    // 48-byte flat region - the same name+payload shape
    // SPAWN_OP_VFS_WRITE uses, so two 24-byte names fit exactly and the
    // malformed/overage checks mirror it. This mirror pins the packing
    // the shell front-end and the svc decode agree on.
    let pack_lens = |src: usize, dst: usize| -> u64 { src as u64 | ((dst as u64) << 32) };
    assert_eq!(pack_lens(9, 12) & 0xFFFF_FFFF, 9);
    assert_eq!(pack_lens(9, 12) >> 32, 12);
    // Acceptance rule mirrored from spawn_unpack_vfs_pair: both names
    // non-empty and the flat span inside 48 bytes.
    let accept =
        |src: usize, dst: usize| -> bool { src > 0 && dst > 0 && src + dst <= 48 };
    assert!(accept(9, 12));
    assert!(accept(24, 24), "two maximal names fit exactly");
    assert!(!accept(0, 9), "an empty source is malformed");
    assert!(!accept(9, 0), "an empty destination is malformed");
    assert!(!accept(25, 24), "one byte over the flat region refuses");
}
'''

with io.open(path, 'a', encoding='utf-8', newline='\n') as f:
    f.write(body)

# sanity
s = io.open(path, encoding='utf-8').read()
print('lines:', s.count('\n'))
print('rename tests:', s.count('fn rename_'))
