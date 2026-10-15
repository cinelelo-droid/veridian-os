//! Lane-08: host tests for the SYS_VIRTIO_SETUP_QUEUE / SYS_VIRTIO_NOTIFY
//! fail-closed gate (`kernel/src/virtio/queue_gate.rs`) and the per-queue
//! armed bookkeeping in `virtio::handoff`.
//!
//! Coverage contract from the task:
//!   - bad index (truncated / past num_queues / past tracked capacity)
//!   - oversize ring (above device max, non-power-of-two, zero, truncated)
//!   - rings outside the DMA-authorized window (or wrong permissions)
//!   - double-setup of an already-armed queue
//!   - notify doorbell: unarmed / undecodable index
//!   - alignment + grant-bound MMIO checks
//!   - handoff mark/disarm per-queue bookkeeping
#[cfg(test)]
mod tests {
    use crate::pci::device::Bdf;
    use crate::platform::broker::authority::IntegrationError;
    use crate::virtio::handoff::{
        disarm_queue, mark_queue_armed, register_device, HandoffError, VIRTIO_DEVICES,
    };
    use crate::virtio::queue_gate::{
        index_selectable, mmio_within_grant, notify_target, ring_extents, validate_queue_setup,
        ArmedQueue, QueueGateError, QueueSetupArgs, RingRegion, COMMON_CFG_EXTENT, MAX_TRACKED_QUEUES,
        NOTIFY_REG_WIDTH,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    fn mock_bdf() -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device: 4,
            function: 0,
        }
    }

    /// Window A (RW): [0x1000_0000, 0x1001_0000) — matches create_mock_authority.
    const WIN: u64 = 0x1000_0000;

    fn args(index: u64, size: u64, desc: u64, avail: u64, used: u64) -> QueueSetupArgs {
        QueueSetupArgs {
            queue_index: index,
            queue_size: size,
            desc_iova: desc,
            avail_iova: avail,
            used_iova: used,
        }
    }

    /// A fully valid request inside the RW window: size 8, desc 16-aligned,
    /// avail/used on their required alignments.
    fn good_args() -> QueueSetupArgs {
        args(0, 8, WIN, WIN + 0x100, WIN + 0x180)
    }

    fn unarmed() -> [Option<ArmedQueue>; MAX_TRACKED_QUEUES] {
        [None; MAX_TRACKED_QUEUES]
    }

    // ─── index bounds ───────────────────────────────────────────────────

    #[test]
    fn setup_rejects_truncated_index() {
        let auth = create_mock_authority();
        let res = validate_queue_setup(&auth, 4, 256, &unarmed(), &args(0x1_0000, 8, WIN, WIN + 0x100, WIN + 0x180));
        assert_eq!(res, Err(QueueGateError::IndexTruncated));
    }

    #[test]
    fn setup_rejects_index_at_or_past_num_queues() {
        let auth = create_mock_authority();
        // num_queues = 1 (typical virtio-blk): index 1 and 4 are out of range.
        for index in [1u64, 4] {
            let res =
                validate_queue_setup(&auth, 1, 256, &unarmed(), &args(index, 8, WIN, WIN + 0x100, WIN + 0x180));
            assert_eq!(
                res,
                Err(QueueGateError::IndexOutOfRange {
                    index: index as u16,
                    num_queues: 1
                })
            );
        }
        // num_queues = 0: even index 0 is out of range.
        let res = validate_queue_setup(&auth, 0, 256, &unarmed(), &good_args());
        assert_eq!(
            res,
            Err(QueueGateError::IndexOutOfRange {
                index: 0,
                num_queues: 0
            })
        );
    }

    #[test]
    fn setup_rejects_index_beyond_tracked_capacity() {
        let auth = create_mock_authority();
        // Device reports many queues but the kernel only tracks 16.
        let index = MAX_TRACKED_QUEUES as u64;
        let res = validate_queue_setup(
            &auth,
            64,
            256,
            &unarmed(),
            &args(index, 8, WIN, WIN + 0x100, WIN + 0x180),
        );
        assert_eq!(
            res,
            Err(QueueGateError::IndexNotTracked {
                index: index as u16
            })
        );
        // index_selectable steers the select read away from untracked indices.
        assert!(!index_selectable(index, 64));
        assert!(index_selectable(0, 1));
        assert!(!index_selectable(1, 1));
        assert!(!index_selectable(0x1_0000, 64));
    }

    #[test]
    fn setup_rejects_absent_queue() {
        let auth = create_mock_authority();
        // In-range index but the device reports max size 0 (queue absent).
        let res = validate_queue_setup(&auth, 4, 0, &unarmed(), &good_args());
        assert_eq!(res, Err(QueueGateError::QueueAbsent { index: 0 }));
    }

    // ─── ring size ──────────────────────────────────────────────────────

    #[test]
    fn setup_rejects_oversize_ring() {
        let auth = create_mock_authority();
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 512, WIN, WIN + 0x100, WIN + 0x180));
        assert_eq!(
            res,
            Err(QueueGateError::SizeInvalid {
                size: 512,
                device_max: 256
            })
        );
        // Boundary: size == device_max must pass the size check (later checks
        // may still reject; use a big enough window layout).
        let res = validate_queue_setup(
            &auth,
            1,
            256,
            &unarmed(),
            &args(0, 256, WIN, WIN + 0x2000, WIN + 0x4000),
        );
        assert!(res.is_ok());
    }

    #[test]
    fn setup_rejects_non_power_of_two_and_zero_size() {
        let auth = create_mock_authority();
        for size in [0u64, 3, 7, 24, 255] {
            let res = validate_queue_setup(
                &auth,
                1,
                256,
                &unarmed(),
                &args(0, size, WIN, WIN + 0x100, WIN + 0x180),
            );
            assert!(
                matches!(res, Err(QueueGateError::SizeInvalid { .. })),
                "size {size} must be rejected"
            );
        }
    }

    #[test]
    fn setup_rejects_truncated_size() {
        let auth = create_mock_authority();
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 0x1_0000, WIN, WIN + 0x100, WIN + 0x180));
        assert_eq!(res, Err(QueueGateError::SizeTruncated));
    }

    // ─── DMA-window containment ─────────────────────────────────────────

    #[test]
    fn setup_rejects_rings_outside_dma_window() {
        let auth = create_mock_authority();
        // desc table outside every authorized window.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, 0x3000_0000, WIN + 0x100, WIN + 0x180));
        assert_eq!(
            res,
            Err(QueueGateError::NotAuthorized {
                region: RingRegion::Desc,
                err: IntegrationError::RangeNotAuthorized
            })
        );
        // avail ring outside.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, 0x3000_0000, WIN + 0x180));
        assert!(matches!(
            res,
            Err(QueueGateError::NotAuthorized {
                region: RingRegion::Avail,
                ..
            })
        ));
        // used ring outside.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, WIN + 0x100, 0x3000_0000));
        assert!(matches!(
            res,
            Err(QueueGateError::NotAuthorized {
                region: RingRegion::Used,
                ..
            })
        ));
    }

    #[test]
    fn setup_rejects_ring_straddling_window_edge() {
        let auth = create_mock_authority();
        // Window ends at 0x1001_0000. A used ring at 0x1000_FFC0 has extent
        // 6 + 8*8 = 70 bytes → crosses the boundary.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, WIN + 0x100, 0x1000_FFC0));
        assert_eq!(
            res,
            Err(QueueGateError::NotAuthorized {
                region: RingRegion::Used,
                err: IntegrationError::RangeNotAuthorized
            })
        );
        // Just inside: used extent is 6 + 8*8 = 70 bytes; the last 4-aligned
        // start keeping the extent inside the window is 0x1000_FFB8
        // (end = 0x1000_FFFE ≤ 0x1001_0000).
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, 0x1000_F800, 0x1000_FFA0, 0x1000_FFB8));
        assert!(res.is_ok(), "edge-fitting layout must pass: {res:?}");
    }

    #[test]
    fn setup_rejects_used_ring_in_read_only_window() {
        let auth = create_mock_authority();
        // [0x2000_0000, 0x2000_1000) is DEVICE_READ only — the used ring is
        // device-written, so containment there must fail PermissionDenied.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, WIN + 0x100, 0x2000_0000));
        assert_eq!(
            res,
            Err(QueueGateError::NotAuthorized {
                region: RingRegion::Used,
                err: IntegrationError::PermissionDenied
            })
        );
        // desc and avail rings only need read: a read-only window DOES
        // authorize them — place all three in the RO window.
        let res = validate_queue_setup(
            &auth,
            1,
            256,
            &unarmed(),
            &args(0, 8, 0x2000_0000, 0x2000_0100, WIN + 0x180),
        );
        assert!(res.is_ok());
    }

    // ─── double setup ───────────────────────────────────────────────────

    #[test]
    fn setup_rejects_double_setup() {
        let auth = create_mock_authority();
        let mut queues = unarmed();
        queues[0] = Some(ArmedQueue {
            notify_offset: 0x1000,
            size: 8,
        });
        let res = validate_queue_setup(&auth, 1, 256, &queues, &good_args());
        assert_eq!(res, Err(QueueGateError::AlreadyConfigured { index: 0 }));
        // A DIFFERENT queue index on the same device is unaffected.
        let res = validate_queue_setup(&auth, 2, 256, &queues, &args(1, 8, WIN, WIN + 0x100, WIN + 0x180));
        assert!(res.is_ok());
    }

    // ─── alignment ──────────────────────────────────────────────────────

    #[test]
    fn setup_rejects_misaligned_rings() {
        let auth = create_mock_authority();
        // desc requires 16-byte alignment.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN + 8, WIN + 0x100, WIN + 0x180));
        assert_eq!(
            res,
            Err(QueueGateError::Misaligned {
                region: RingRegion::Desc,
                addr: WIN + 8,
                align: 16
            })
        );
        // avail requires 2-byte alignment.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, WIN + 0x101, WIN + 0x180));
        assert!(matches!(
            res,
            Err(QueueGateError::Misaligned {
                region: RingRegion::Avail,
                ..
            })
        ));
        // used requires 4-byte alignment.
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &args(0, 8, WIN, WIN + 0x100, WIN + 0x182));
        assert!(matches!(
            res,
            Err(QueueGateError::Misaligned {
                region: RingRegion::Used,
                ..
            })
        ));
    }

    // ─── positive + notify ──────────────────────────────────────────────

    #[test]
    fn setup_accepts_fully_valid_request() {
        let auth = create_mock_authority();
        let res = validate_queue_setup(&auth, 1, 256, &unarmed(), &good_args());
        assert!(res.is_ok());
        let v = res.unwrap();
        assert_eq!(v.index, 0);
        assert_eq!(v.size, 8);
        assert_eq!(v.desc_iova, WIN);
    }

    #[test]
    fn notify_rejects_unarmed_or_undecodable_index() {
        let mut queues = unarmed();
        queues[1] = Some(ArmedQueue {
            notify_offset: 0x1040,
            size: 8,
        });
        // Armed index resolves to its own doorbell offset.
        assert_eq!(notify_target(&queues, 1), Ok((1, 0x1040)));
        // Unarmed index → reject (would have silently hit queue 0 before).
        assert_eq!(
            notify_target(&queues, 0),
            Err(QueueGateError::NotifyRejected { index: 0 })
        );
        assert_eq!(
            notify_target(&queues, 7),
            Err(QueueGateError::NotifyRejected { index: 7 })
        );
        // Undecodable index → reject (formerly truncated `as u16` to 0).
        assert_eq!(
            notify_target(&queues, 0x1_0000),
            Err(QueueGateError::NotifyRejected { index: 0x1_0000 })
        );
        assert_eq!(
            notify_target(&queues, 0x1_0001),
            Err(QueueGateError::NotifyRejected { index: 0x1_0001 })
        );
    }

    #[test]
    fn mmio_grant_bounds_reject_wild_offsets() {
        let grant = 0x1_0000u64;
        // Notify doorbell + common-cfg extent at the grant edge.
        assert!(mmio_within_grant(grant - NOTIFY_REG_WIDTH, NOTIFY_REG_WIDTH, grant));
        assert!(!mmio_within_grant(grant - 1, NOTIFY_REG_WIDTH, grant));
        assert!(mmio_within_grant(0, COMMON_CFG_EXTENT, grant));
        assert!(!mmio_within_grant(grant - COMMON_CFG_EXTENT + 1, COMMON_CFG_EXTENT, grant));
        assert!(mmio_within_grant(grant - COMMON_CFG_EXTENT, COMMON_CFG_EXTENT, grant));
        assert!(!mmio_within_grant(u64::MAX - 4, 8, grant));
        // ring_extents sanity.
        assert_eq!(ring_extents(8), Ok((128, 22, 70)));
    }

    // ─── handoff per-queue bookkeeping ──────────────────────────────────

    #[test]
    fn handoff_marks_and_disarms_per_queue() {
        // VIRTIO_DEVICES is a process-global 4-slot registry shared with
        // virtio_tests::handoff and the r06/r19 suites — hold the
        // suite-wide gate for the whole test.
        let _suite = crate::test_sync::lock();
        // `reset_devices` is `#[cfg(test)]`-only in production — reference it
        // by full path so this file still compiles in a non-test build.
        crate::virtio::handoff::reset_devices();
        let auth = create_mock_authority();
        let dev = create_mock_device();
        let handle = register_device(dev, auth, create_broker_mmio_grant(), mock_bdf())
            .expect("registration ok");

        // Arm queue 1, then queue 0 — independent slots.
        mark_queue_armed(handle, 1, 8, 0x1040).expect("arm q1");
        mark_queue_armed(handle, 0, 8, 0x1000).expect("arm q0");
        {
            let table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_ref().unwrap();
            assert_eq!(entry.queues[0].unwrap().notify_offset, 0x1000);
            assert_eq!(entry.queues[1].unwrap().notify_offset, 0x1040);
            assert!(entry.queues[2].is_none());
        }

        // Re-arming an armed slot is a typed failure, not a silent overwrite.
        assert_eq!(
            mark_queue_armed(handle, 1, 8, 0x9999),
            Err(HandoffError::QueueAlreadyArmed { index: 1 })
        );
        {
            let table = VIRTIO_DEVICES.lock();
            assert_eq!(
                table[handle as usize].as_ref().unwrap().queues[1].unwrap().notify_offset,
                0x1040,
                "rejected re-arm must not clobber the recorded offset"
            );
        }

        // Out-of-table index is a typed failure.
        assert_eq!(
            mark_queue_armed(handle, MAX_TRACKED_QUEUES as u16, 8, 0x1000),
            Err(HandoffError::QueueIndexOutOfRange {
                index: MAX_TRACKED_QUEUES as u16
            })
        );

        // Disarm clears exactly that slot; disarming an unarmed slot is a no-op.
        disarm_queue(handle, 1).expect("disarm q1");
        {
            let table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_ref().unwrap();
            assert!(entry.queues[1].is_none());
            assert!(entry.queues[0].is_some());
        }
        disarm_queue(handle, 1).expect("disarm is idempotent");
        crate::virtio::handoff::reset_devices();
    }

    #[test]
    fn handoff_notify_gate_reads_entry_queues() {
        let _suite = crate::test_sync::lock();
        crate::virtio::handoff::reset_devices();
        let auth = create_mock_authority();
        let dev = create_mock_device();
        let handle = register_device(dev, auth, create_broker_mmio_grant(), mock_bdf())
            .expect("registration ok");
        // No queues armed: every notify index is rejected through the same
        // function the syscall arm calls on entry.queues.
        {
            let table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_ref().unwrap();
            assert!(notify_target(&entry.queues, 0).is_err());
        }
        mark_queue_armed(handle, 0, 8, 0x1000).expect("arm q0");
        {
            let table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_ref().unwrap();
            assert_eq!(notify_target(&entry.queues, 0), Ok((0, 0x1000)));
            assert!(notify_target(&entry.queues, 1).is_err());
        }
        crate::virtio::handoff::reset_devices();
    }
}
