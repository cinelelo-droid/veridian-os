
// ── Reclaim: D3_VFS_COMPACT ────────────────────────────────────────────
// The free-map-less layout's answer to leaked sectors: delete's vacated
// extent, rename-over's victim, a rewrite-shrink's released tail sectors
// all stay abandoned inside the allocation high-water until COMPACT
// repacks every live extent contiguously from LBA 1 through the free
// tail's bounce space. These pin the wire shape, the mount gate, the
// reclaim verdicts, live-file integrity, and the failure disciplines.

#[test]
fn compact_request_wire_shape_is_the_bare_op_and_reply_is_tagged() {
    // Words [op] — no operand decode, like SYNC/VSTAT: a one-word
    // request is the whole message and the tagged reply echoes the op
    // so its payload can never alias ERR/DONE.
    let out = wire_out(1, &[D3_VFS_COMPACT, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(out[4], D3_VFS_COMPACT);
    for op in [
        D3_OP_ERR,
        D3_OP_DONE,
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
        D3_VFS_LIST,
        D3_VFS_STAT,
        D3_VFS_CREATE,
        D3_VFS_DELETE,
        D3_VFS_APPEND,
        D3_VFS_VSTAT,
        D3_VFS_RENAME,
        D3_VFS_TRUNCATE,
        D3_VFS_OPEN,
        D3_VFS_READ,
        D3_VFS_CLOSE,
        D3_VFS_WRITE,
        D3_VFS_WCHUNK,
        D3_VFS_HELLO,
    ] {
        assert_ne!(D3_VFS_COMPACT, op);
    }
    // The tagged reply: [COMPACT, 1, new_tail, reclaimed, entry_count,
    // 0,0,0] — word0 echoes the request op, word1 is the success tag.
    let reply = wire_out(8, &[D3_VFS_COMPACT, 1, 5, 1, 3, 0, 0, 0]);
    assert_eq!(reply[4], D3_VFS_COMPACT);
    assert_ne!(reply[4], D3_OP_ERR);
    assert_ne!(reply[4], D3_OP_DONE);
    assert_eq!(reply[5], 1, "compacted tag");
    assert_eq!(reply[6], 5, "new_tail_lba field");
    assert_eq!(reply[7], 1, "reclaimed_sectors field");
    assert_eq!(reply[8], 3, "entry_count field");
}

#[test]
fn compact_fails_closed_while_unmounted() {
    // The serve arm's `let Some(client)` gate: unmounted answers the
    // clean ERR — a typed refusal, never a hang and never a
    // fabricated reclaim.
    let mut gate = MountGate::new();
    assert_eq!(gate.on_compact(true), D3_VFS_COMPACT);
    assert_eq!(gate.on_unmount(), D3_OP_DONE);
    assert_eq!(gate.on_compact(true), D3_OP_ERR);
    assert_eq!(gate.on_remount(true), D3_OP_DONE);
    assert_eq!(gate.on_compact(false), D3_OP_ERR, "a refused pass is ERR");
    assert_eq!(gate.on_compact(true), D3_VFS_COMPACT);
}

#[test]
fn compact_reclaims_the_delete_abandoned_gap() {
    // about.txt@2 deleted: its sector stays abandoned under the
    // high-water (tail still 6). COMPACT repacks hello/multi/scratch
    // contiguously, drops the tail to 5, persists the packed table —
    // and the reclaimed span answers the next mint.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(
        client.transport().volume_stat().1,
        6,
        "the hole stays under the high-water"
    );
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    // Table order and byte-exact contents survive the move.
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 5);
    // The persisted superblock carries the packed lbas.
    let sb = image.sector(0);
    let lba_of = |slot: usize| -> u64 {
        u64::from_le_bytes(
            sb[16 + slot * 80 + 64..16 + slot * 80 + 72]
                .try_into()
                .unwrap(),
        )
    };
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 3);
    assert_eq!(lba_of(0), 1, "hello.txt repacks at LBA 1");
    assert_eq!(lba_of(1), 2, "multisector.bin packs behind it");
    assert_eq!(lba_of(2), 4, "scratch.bin at the packed tail");
    // Byte-exact reads through the moved extents.
    let fd = client
        .open(
            path_ref(b"multisector.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 768];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 768);
    assert!(extent[..512].iter().all(|&b| b == 0x33));
    client.close(fd).unwrap();
    // The reclaimed span rejoins the pool: the next mint lands at
    // LBA 5 — inside the old high-water.
    client
        .transport_mut()
        .create_entry(b"new.bin", 512)
        .unwrap();
    let sb = image.sector(0);
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 3 * 80 + 64..16 + 3 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        5
    );
}

#[test]
fn compact_reclaims_a_rename_over_victims_extent() {
    // rename-over hello.txt → about.txt: the victim's sector at LBA 2
    // is abandoned; COMPACT repacks the three survivors to 1..5.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .rename_entry_over(b"hello.txt", b"about.txt")
        .unwrap();
    assert_eq!(client.transport().volume_stat().1, 6);
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"about.txt".to_vec(), 49), // renamed hello keeps its bytes
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // The renamed file still serves hello's tagged extent — at LBA 1
    // already; multi/scratch are the movers this pass.
    let fd = client
        .open(
            path_ref(b"about.txt"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 49];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 49);
    assert!(extent.iter().all(|&b| b == 0x11));
    client.close(fd).unwrap();
    let sb = image.sector(0);
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 3);
    assert_eq!(
        u64::from_le_bytes(sb[16 + 80 + 64..16 + 80 + 72].try_into().unwrap()),
        2,
        "multisector.bin repacked at LBA 2"
    );
}

#[test]
fn compact_reclaims_a_rewrite_shrinks_released_sectors() {
    // a.bin minted 2048 (sectors 6..10) behind b.bin (sector 10):
    // shrinking a to 512 abandons sectors 7..10 inside the high-water
    // — interior, so the tail stays 11. COMPACT releases all three.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"a.bin", D3_VFS_STAGE_BYTES as u64)
        .unwrap();
    client.transport_mut().create_entry(b"b.bin", 512).unwrap();
    assert_eq!(client.transport().volume_stat().1, 11);
    let shrunk = tagged_fill(512, 0x5A);
    client
        .transport_mut()
        .rewrite_entry(b"a.bin", &shrunk)
        .unwrap();
    assert_eq!(
        client.transport().volume_stat().1,
        11,
        "shrink abandons inside the water"
    );
    assert_eq!(client.transport_mut().compact_layout(), Ok((8, 3)));
    assert_eq!(client.transport().volume_stat().1, 8);
    // b.bin's extent moved to LBA 7, a.bin keeps LBA 6 — byte-exact.
    let sb = image.sector(0);
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 4 * 80 + 64..16 + 4 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        6
    );
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 5 * 80 + 64..16 + 5 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        7
    );
    let fd = client
        .open(path_ref(b"a.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..], &shrunk[..]);
    client.close(fd).unwrap();
}

#[test]
fn compact_reports_the_no_op_when_the_layout_is_packed() {
    // The seeded image packs contiguously by construction — the pass
    // must report (tail, 0) honestly rather than fabricate a reclaim.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(client.transport_mut().compact_layout(), Ok((6, 0)));
    assert_eq!(client.transport().volume_stat().1, 6);
    assert_eq!(mounted_listing(client.transport()), image_listing());
}

#[test]
fn compact_refuses_when_the_bounce_cannot_fit_the_recorded_extent() {
    // Record a 7-sector device: deleting about leaves live=4 sectors
    // under a tail of 6 — the bounce span [6, 10) does not fit, so
    // the refusal lands before a sector moves.
    let image = HostImage::seeded();
    reseed_total_sectors(&image, 7);
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(
        client.transport_mut().compact_layout(),
        Err(VfsError::NoSpace)
    );
    // The mounted table and the device both hold the holed layout.
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 6);
}

#[test]
fn compact_keeps_a_live_handle_on_the_moved_extent() {
    // Handles pin table slots, never lbas: an open handle survives the
    // delete's re-index AND the repack's extent rebase — reads still
    // land on its file's bytes.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let held = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent.iter().all(|&b| b == 0x44),
        "the open handle still reads scratch.bin's moved extent"
    );
    client.close(held).unwrap();
}

#[test]
fn compact_then_remount_serves_the_packed_layout_byte_exact() {
    // The persisted final table is the contract: unmount, remount off
    // the device, and the packed layout + byte contents answer.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        client
            .transport_mut()
            .delete_entry(b"about.txt")
            .unwrap();
        assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
        // Dropping the transport is UNMOUNT.
    }
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 5);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(extent.iter().all(|&b| b == 0x44));
    client.close(fd).unwrap();
}

#[test]
fn compact_pack_failure_leaves_a_mountable_consistent_volume() {
    // A device failure inside the pack phase — after the bounce
    // candidate persisted — leaves device and mounted table agreed on
    // the bounce layout: a complete filesystem that remounts and
    // reads byte-exact, and the op is re-runnable.
    let image = HostImage::seeded();
    let armed = Rc::new(RefCell::new(true));
    let read_store = Rc::clone(&image.sectors);
    let write_store = Rc::clone(&image.sectors);
    let armed_writer = Rc::clone(&armed);
    let mut transport = BlockVfsTransport::new(
        move |lba: u64, _count: u64, out: &mut [u8]| -> VfsResult<()> {
            let store = read_store.borrow();
            for (i, dst) in out.chunks_exact_mut(512).enumerate() {
                let sector = store.get(lba as usize + i).ok_or(VfsError::IoError)?;
                dst.copy_from_slice(sector);
            }
            Ok(())
        },
        move |lba: u64, data: &[u8]| -> VfsResult<()> {
            // One-shot fault on the FIRST pack write (lba 1): the
            // bounce candidate already persisted, so the ERR leaves
            // both sides on the valid bounce layout.
            if lba == 1 {
                let mut armed = armed_writer.borrow_mut();
                if *armed {
                    *armed = false;
                    return Err(VfsError::IoError);
                }
            }
            let mut store = write_store.borrow_mut();
            for (i, src) in data.chunks_exact(512).enumerate() {
                let sector = store.get_mut(lba as usize + i).ok_or(VfsError::IoError)?;
                sector.copy_from_slice(src);
            }
            Ok(())
        },
    )
    .unwrap();
    transport.delete_entry(b"about.txt").unwrap();
    assert_eq!(transport.compact_layout(), Err(VfsError::IoError));
    // The persisted table is the bounce layout — remounting off the
    // device sees a complete, mountable filesystem.
    let remounted = image.mount().unwrap();
    assert_eq!(
        mounted_listing(&remounted),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // And the surviving mounted transport still serves the bounce
    // extents byte-exact — live data was never torn.
    let mut client = VfsClient::new(ProcessId::new(7), transport);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent.iter().all(|&b| b == 0x44),
        "scratch.bin reads its bounce extent byte-exact"
    );
    client.close(fd).unwrap();
}
