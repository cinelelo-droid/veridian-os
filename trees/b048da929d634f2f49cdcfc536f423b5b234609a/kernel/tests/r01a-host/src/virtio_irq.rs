//! Lane-08 IRQ stage-1: virtio-blk interrupt-path coverage.
//!
//! The stage landed as: MSI-X capability decode + table-entry program in
//! the kernel transport layer, an IRQ-token registry that marks the
//! delivery as message-signalled (so the IOAPIC is never touched for
//! it), a bounded `SYS_WAIT` timeout (r15) that turns a dead line into a
//! typed error instead of a wedge, and the ring-3 driver's
//! drain-then-ack wait ladder — shared verbatim with the driver through
//! `shared::virtio_irq_wait` and exercised here against scripted
//! closures.
//!
//! Coverage contract for this file:
//!   (a) MSI-X capability decode from raw config space — the parser
//!       records the cap but never trusts its BIR fields; a missing or
//!       truncated cap leaves `msix: None` and the device stays on
//!       polling semantics.
//!   (b) Table-entry encode + grant containment — the table must live
//!       inside a broker-granted BAR, and stage-2 grants whichever BAR
//!       the capability's BIR names (QEMU: BAR1) as a bounded second
//!       MMIO window alongside the register BAR (BAR4); anything else
//!       is a refused program, never a silently mis-targeted MMIO
//!       write. `table_grant_len` sizing coverage pins the second
//!       grant's extent to the table span page-rounded up, clamped by
//!       the probed BAR decode size.
//!   (c) The claimed-token registry — `claim_msix_token` reserves the
//!       bookkeeping token so `SYS_INTERRUPT_BIND` records an
//!       `IrqDelivery::Msix` binding; sweeps and dispatch skip the
//!       IOAPIC for claimed tokens.
//!   (d) The drain-then-ack ladder — wait outcomes, spurious wakes,
//!       bounded re-waits, and the timeout→fallback escape, with the
//!       call order recorded so "ack before drain" cannot compile into
//!       the driver's loop.
//!   (e) Notification latch semantics — a signal that lands BEFORE the
//!       wait is consumed immediately, which is what makes the
//!       check-then-sleep ordering race-free.

#[cfg(test)]
mod tests {
    use crate::arch::x86_64::ioapic as ioapic_model;
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, CAP_SPACE};
    use crate::cap::untyped::UntypedMemory;
    use crate::ipc::notification::Notification;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::syscall::abi::{
        claim_msix_token, irq_is_msix, msix_dispatch_count, note_msix_dispatch,
        reset_msix_dispatch, reset_msix_tokens, sweep_dead_irq_bindings,
        BoundInterrupt, IrqDelivery, BOUND_INTERRUPTS,
    };
    use crate::test_sync::SHARED_STATE as TEST_LOCK;
    use crate::virtio::msix::{
        encode_entry, enable_message_control, queue_msix_word, table_bytes_needed,
        table_entry_in_grant, table_grant_len, MsixCap, MsixError, PCI_CAP_ID_MSIX,
        VIRTIO_BLK_VECTOR, VIRTIO_NET_VECTOR,
    };
    use crate::virtio::transport::{
        VirtioPciDevice, PCI_CAP_ID_VNDR, VIRTIO_PCI_DEVICE_ID_BLOCK, VIRTIO_PCI_VENDOR_ID,
    };
    use crate::virtio_irq_wait::{wait_for_used_idx, WaitOutcome, WaitVerdict};

    // ─── shared fixtures ───────────────────────────────────────────────

    /// Minimal 256-byte PCI config space: cap-list bit set, caps pointer
    /// at 0x40 with a virtio common-cfg vendor cap then an MSI-X cap.
    fn config_with_msix(table_bir: u8, table_offset: u32) -> [u8; 256] {
        let mut cs = [0u8; 256];
        cs[0x00] = (VIRTIO_PCI_VENDOR_ID & 0xFF) as u8;
        cs[0x01] = (VIRTIO_PCI_VENDOR_ID >> 8) as u8;
        cs[0x02] = (VIRTIO_PCI_DEVICE_ID_BLOCK & 0xFF) as u8;
        cs[0x03] = (VIRTIO_PCI_DEVICE_ID_BLOCK >> 8) as u8;
        cs[0x06] = 0x10; // status: capabilities list bit
        cs[0x34] = 0x40; // capabilities pointer
        // 0x40: vendor cap — common cfg, bar 4, offset 0, len 0x38
        cs[0x40] = PCI_CAP_ID_VNDR;
        cs[0x41] = 0x50; // next
        cs[0x42] = 0x10; // len
        cs[0x43] = 1; // cfg_type = common
        cs[0x44] = 4; // bar
        // 0x50: MSI-X cap — 4 table entries, table/PBA in bar 4
        cs[0x50] = PCI_CAP_ID_MSIX;
        cs[0x51] = 0x00; // next = end
        cs[0x52] = 0x03; // message_control lo (table_size-1 = 3 → 4 entries)
        cs[0x53] = 0x00;
        let table = table_offset | (table_bir as u32 & 0x7);
        cs[0x54..0x58].copy_from_slice(&table.to_le_bytes());
        let pba = 0x6000 | (table_bir as u32 & 0x7);
        cs[0x58..0x5C].copy_from_slice(&pba.to_le_bytes());
        cs
    }

    fn virtio_model(config: &[u8]) -> VirtioPciDevice {
        let bdf = Bdf {
            segment: 0,
            bus: 0,
            device: 3,
            function: 0,
        };
        let mut dev =
            VirtioPciDevice::new(bdf, VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
        dev.parse_capabilities(config).expect("cap parse");
        dev
    }

    fn reset_irq_state() {
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        reset_msix_tokens();
        ioapic_model::reset_masked_lines();
        let mut space = CAP_SPACE.lock();
        *space = CapabilitySpace::new();
        CDT.lock().init(2048);
        PMM.lock().reset();
    }

    /// Register a REAL notification object via the production retype path
    /// and return its capability — the sweep's `cap_still_live` verdict
    /// needs a live edge, not a fabricated id.
    fn live_notification_cap() -> Capability {
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xB0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
        let mut space = CAP_SPACE.lock();
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self cap");
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        space
            .retype_into_slot(root, ut_handle.id, CapRights::ALL, 2, CapType::Notification, 6, 1)
            .expect("notification retype")
    }

    // ─── (a) capability decode ─────────────────────────────────────────

    #[test]
    fn msix_cap_decoded_from_config_space() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cs = config_with_msix(4, 0x4000);
        let dev = virtio_model(&cs);
        let cap = dev.msix.expect("msix cap parsed");
        assert_eq!(cap.cap_offset, 0x50);
        assert_eq!(cap.message_control, 0x0003);
        assert_eq!(cap.table_entries(), 4);
        assert_eq!(cap.table_bir, 4);
        assert_eq!(cap.table_offset, 0x4000);
        assert_eq!(cap.pba_bir, 4);
        assert_eq!(cap.pba_offset, 0x6000);
        // Vendor caps still parsed alongside — MSI-X is additive.
        assert!(dev.common_cfg.is_some());
    }

    #[test]
    fn msix_cap_absent_keeps_none() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Vendor cap only — the MSI-X cap pointer chain ends at 0.
        let mut cs = config_with_msix(4, 0x4000);
        cs[0x41] = 0x00; // vendor cap's next = end of list
        let dev = virtio_model(&cs);
        assert_eq!(dev.msix, None);
        assert!(dev.common_cfg.is_some());
    }

    #[test]
    fn msix_cap_truncated_at_edge_is_ignored() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut cs = config_with_msix(4, 0x4000);
        // Move the MSI-X cap to 0xF8 — only 8 bytes remain, below
        // MSIX_CAP_LEN; the parser must not read past the buffer.
        cs[0x41] = 0xF8;
        cs[0x50] = 0; // erase the in-range cap
        cs[0xF8] = PCI_CAP_ID_MSIX;
        let dev = virtio_model(&cs);
        assert_eq!(dev.msix, None);
    }

    // ─── (b) encode + placement ────────────────────────────────────────

    #[test]
    fn msix_entry_encode_targets_lapic() {
        // QEMU BSP apic id 0, vector 43: fixed-mode write to 0xFEE0_0000.
        assert_eq!(
            encode_entry(0, VIRTIO_BLK_VECTOR),
            [0xFEE0_0000, 0, 43, 0]
        );
        // Non-zero destination id lands in bits 19:12.
        assert_eq!(encode_entry(5, 33), [0xFEE0_5000, 0, 33, 0]);
    }

    #[test]
    fn msix_table_must_live_inside_grant() {
        let cap = MsixCap {
            cap_offset: 0x50,
            message_control: 0x0003,
            table_bir: 4,
            table_offset: 0x4000,
            pba_bir: 4,
            pba_offset: 0x6000,
        };
        // Entry 0 at grant offset 0x4000 inside a 64 KiB grant on bar 4.
        assert_eq!(table_entry_in_grant(&cap, 4, 0x1_0000, 0), Ok(0x4000));
        assert_eq!(table_entry_in_grant(&cap, 4, 0x1_0000, 3), Ok(0x4030));
        assert_eq!(
            table_entry_in_grant(&cap, 4, 0x1_0000, 4),
            Err(MsixError::EntryOutOfRange)
        );
        // The table names a BAR the grant never covered.
        assert_eq!(
            table_entry_in_grant(&cap, 1, 0x1_0000, 0),
            Err(MsixError::TableBarNotGranted)
        );
        // Grant too short to hold the entry.
        assert_eq!(
            table_entry_in_grant(&cap, 4, 0x400F, 0),
            Err(MsixError::TableOutsideGrant)
        );
    }

    /// Lane-08 stage-2: QEMU's real layout — registers in BAR4 but the
    /// table+PBA in BAR1 (table_bir=1, table_off=0, pba_off=0x800). The
    /// placement check now runs against a SECOND grant over BAR1, so the
    /// BIR names the table BAR rather than the register BAR.
    #[test]
    fn msix_table_reachable_through_second_bar_grant() {
        // QEMU shape: 4-entry table at BAR1+0x0, PBA at BAR1+0x800.
        let cap = MsixCap {
            cap_offset: 0x50,
            message_control: 0x0003,
            table_bir: 1,
            table_offset: 0x0,
            pba_bir: 1,
            pba_offset: 0x800,
        };
        // The granted window is BAR1 (4 KiB), NOT the register BAR.
        assert_eq!(table_entry_in_grant(&cap, 1, 0x1000, 0), Ok(0x0));
        assert_eq!(table_entry_in_grant(&cap, 1, 0x1000, 3), Ok(0x30));
        assert_eq!(
            table_entry_in_grant(&cap, 1, 0x1000, 4),
            Err(MsixError::EntryOutOfRange)
        );
        // Passing the register BAR (BAR4) is still TableBarNotGranted —
        // the check binds the write to the BAR the CAPABILITY declares,
        // not merely to "some granted BAR".
        assert_eq!(
            table_entry_in_grant(&cap, 4, 0x1000, 0),
            Err(MsixError::TableBarNotGranted)
        );
        // A too-short second grant still refuses the spilling entries:
        // table at 0xFF0, 4 entries*16B — entry 0 ends exactly at the
        // grant edge (Ok), entry 1's last byte is 0x1010 > 0x1000.
        let mut spill = cap;
        spill.table_offset = 0xFF0;
        assert_eq!(table_entry_in_grant(&spill, 1, 0x1000, 0), Ok(0xFF0));
        assert_eq!(
            table_entry_in_grant(&spill, 1, 0x1000, 1),
            Err(MsixError::TableOutsideGrant)
        );
    }

    /// Grant sizing for the second BAR: `table_bytes_needed` counts the
    /// table's own span (offset + entries*16); `table_grant_len` rounds
    /// it to pages and clamps at the probed BAR decode size, refusing a
    /// BAR the table cannot fit.
    #[test]
    fn msix_table_grant_len_sizes_to_probed_bar() {
        // QEMU shape: 4 entries at offset 0 → 64 bytes → one 4 KiB page
        // inside QEMU's 4 KiB BAR1.
        let cap = MsixCap {
            cap_offset: 0x50,
            message_control: 0x0003,
            table_bir: 1,
            table_offset: 0x0,
            pba_bir: 1,
            pba_offset: 0x800,
        };
        assert_eq!(table_bytes_needed(&cap), 64);
        assert_eq!(table_grant_len(&cap, 0x1000), Some(0x1000));
        // A larger BAR still yields only the table's page-rounded span —
        // the grant names reality, not the whole decode window.
        assert_eq!(table_grant_len(&cap, 0x4000), Some(0x1000));
        // Table straddling a page boundary rounds up to cover entry N's
        // last byte (0xFF0 + 0x40 = 0x1030 → 0x2000).
        let mut wide = cap;
        wide.table_offset = 0xFF0;
        assert_eq!(table_bytes_needed(&wide), 0x1030);
        assert_eq!(table_grant_len(&wide, 0x2000), Some(0x2000));
        // The table cannot fit the BAR: refused — the caller logs a SKIP
        // and the driver stays on polling.
        assert_eq!(table_grant_len(&wide, 0x1000), None);
        // An absent/unsized BAR can never be granted.
        assert_eq!(table_grant_len(&cap, 0), None);
        // A non-page-multiple probe is a malformed BAR — refused rather
        // than granted (deliver_mmio rejects non-page lengths anyway).
        assert_eq!(table_grant_len(&cap, 0x1800), None);
    }

    #[test]
    fn msix_queue_word_maps_option_to_hw_sentinel() {
        assert_eq!(queue_msix_word(Some(0)), 0);
        assert_eq!(queue_msix_word(Some(2)), 2);
        assert_eq!(queue_msix_word(None), 0xFFFF);
    }

    #[test]
    fn msix_enable_sets_enable_and_clears_mask() {
        // Preserve table-size bits, set enable (bit15), clear fnmask (14).
        assert_eq!(enable_message_control(0x0003), 0x8003);
        assert_eq!(enable_message_control(0x4003), 0x8003);
        assert_eq!(enable_message_control(0xC001), 0x8001);
    }

    #[test]
    fn msix_vector_is_dispatch_token() {
        // The contract: dispatch recovers irq = vector - 32, so the token
        // and the programmed vector must agree — pinned against the shared
        // constant, not a literal.
        assert_eq!(
            VIRTIO_BLK_VECTOR,
            32 + veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN as u8
        );
    }

    // ─── (c) claimed-token registry ────────────────────────────────────

    #[test]
    fn claim_msix_token_reserves_dispatch_token() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_irq_state();
        assert!(!irq_is_msix(11));
        assert!(claim_msix_token(11));
        assert!(irq_is_msix(11));
        assert!(!irq_is_msix(1));
        // Double claim refused; out-of-dispatch-arm tokens refused.
        assert!(!claim_msix_token(11));
        assert!(!claim_msix_token(0));
        assert!(!claim_msix_token(16));
        assert!(!claim_msix_token(255));
    }

    #[test]
    fn claim_refused_when_token_already_bound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_irq_state();
        // An IOAPIC-style binding at the token's irq exists — a late
        // MSI-X claim must not reinterpret a live line.
        let dead = Capability::new(CapType::Notification, CapRights::ALL, 0xDEAD);
        BOUND_INTERRUPTS.lock()[0] = Some(BoundInterrupt {
            irq: 11,
            notification: dead,
            badge: 0,
            delivery: IrqDelivery::IoApic,
        });
        assert!(!claim_msix_token(11));
    }

    #[test]
    fn sweep_prunes_dead_msix_binding_without_ioapic_touch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_irq_state();
        // Two dead bindings: irq 5 as a real line, irq 11 as MSI-X. The
        // sweep must mask ONLY the IOAPIC line — a mask write for the
        // token would poke a GSI the device never used.
        let dead = Capability::new(CapType::Notification, CapRights::ALL, 0xDEAD);
        {
            let mut reg = BOUND_INTERRUPTS.lock();
            reg[0] = Some(BoundInterrupt {
                irq: 5,
                notification: dead.clone(),
                badge: 0,
                delivery: IrqDelivery::IoApic,
            });
            reg[1] = Some(BoundInterrupt {
                irq: 11,
                notification: dead,
                badge: 0,
                delivery: IrqDelivery::Msix,
            });
        }
        assert_eq!(sweep_dead_irq_bindings(), 2);
        assert!(BOUND_INTERRUPTS.lock().iter().all(|s| s.is_none()));
        assert_eq!(*ioapic_model::MASKED_LINES.lock(), vec![5]);
    }

    #[test]
    fn live_msix_binding_survives_sweep() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_irq_state();
        let live = live_notification_cap();
        claim_msix_token(11);
        BOUND_INTERRUPTS.lock()[0] = Some(BoundInterrupt {
            irq: 11,
            notification: live,
            badge: 0xB1,
            delivery: IrqDelivery::Msix,
        });
        assert_eq!(sweep_dead_irq_bindings(), 0);
        assert!(BOUND_INTERRUPTS.lock()[0].is_some());
        assert!(ioapic_model::MASKED_LINES.lock().is_empty());
    }

    // ─── (c2) lane-08 stage-2: virtio-net token + dispatch counter ─────

    #[test]
    fn net_token_claims_alongside_blk_and_vector_matches() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_irq_state();
        // The production boot order: blk claims 11 during run_boot_test,
        // net claims 12 during run_net_boot_test — both stay claimed.
        assert!(claim_msix_token(
            veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN as u8
        ));
        assert!(claim_msix_token(
            veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8
        ));
        assert!(irq_is_msix(11) && irq_is_msix(12));
        // The vectors must be exactly IRQ_BASE + token — pinned against
        // the shared constants, not literals.
        assert_eq!(VIRTIO_BLK_VECTOR, 32 + 11);
        assert_eq!(
            VIRTIO_NET_VECTOR,
            32 + veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8
        );
        // Double claims still refuse.
        assert!(!claim_msix_token(12));
    }

    #[test]
    fn msix_dispatch_counter_records_and_bounds() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_msix_dispatch();
        assert_eq!(msix_dispatch_count(12), 0);
        note_msix_dispatch(12);
        note_msix_dispatch(12);
        note_msix_dispatch(11);
        assert_eq!(msix_dispatch_count(12), 2);
        assert_eq!(msix_dispatch_count(11), 1);
        // Out-of-arm indices are no-ops in both directions.
        note_msix_dispatch(0);
        note_msix_dispatch(16);
        note_msix_dispatch(255);
        assert_eq!(msix_dispatch_count(0), 0);
        assert_eq!(msix_dispatch_count(16), 0);
        assert_eq!(msix_dispatch_count(255), 0);
    }

    // ─── (d) drain-then-ack wait ladder ────────────────────────────────

    /// Scriptable ladder harness: `used_seq` yields successive used.idx
    /// reads, `wait_seq` the wait outcomes; the op log pins ordering.
    /// `ops` sits in a `RefCell` so the three closures can share the log
    /// without overlapping `&mut` borrows of the fixture.
    struct Ladder<'a> {
        used_seq: &'a [u16],
        wait_seq: &'a [WaitOutcome],
        ops: std::cell::RefCell<Vec<&'static str>>,
        used_i: usize,
        wait_i: usize,
    }

    impl<'a> Ladder<'a> {
        fn run(&mut self, expected: u16, max_waits: u32, timeout_us: u64) -> WaitVerdict {
            let used_seq = self.used_seq;
            let wait_seq = self.wait_seq;
            let ops = &self.ops;
            let used_i = &mut self.used_i;
            let wait_i = &mut self.wait_i;
            wait_for_used_idx(
                expected,
                max_waits,
                timeout_us,
                &mut || {
                    ops.borrow_mut().push("drain");
                    let v = used_seq[(*used_i).min(used_seq.len() - 1)];
                    *used_i += 1;
                    v
                },
                &mut |timeout| {
                    let _ = timeout;
                    ops.borrow_mut().push("wait");
                    let v = wait_seq[(*wait_i).min(wait_seq.len() - 1)];
                    *wait_i += 1;
                    v
                },
                &mut || ops.borrow_mut().push("ack"),
            )
        }
    }

    #[test]
    fn ladder_fast_path_never_touches_notification() {
        // Completion already committed before the wait loop: zero waits,
        // zero acks — the pre-drain alone decides.
        let mut l = Ladder {
            used_seq: &[7],
            wait_seq: &[],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(7, 8, 5_000_000), WaitVerdict::Delivered);
        assert_eq!(*l.ops.borrow(), vec!["drain"]);
    }

    #[test]
    fn ladder_drains_before_ack_on_every_wake() {
        // One wake, completion visible at the post-wake drain.
        let mut l = Ladder {
            used_seq: &[0, 1],
            wait_seq: &[WaitOutcome::Woke],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(1, 8, 5_000_000), WaitVerdict::Delivered);
        assert_eq!(*l.ops.borrow(), vec!["drain", "wait", "drain", "ack"]);
    }

    #[test]
    fn ladder_rewaits_through_spurious_wakes() {
        // Two spurious wakes (config-change coalescing shares entry 0),
        // then the real completion on the third.
        let mut l = Ladder {
            used_seq: &[0, 0, 0, 1],
            wait_seq: &[WaitOutcome::Woke, WaitOutcome::Woke, WaitOutcome::Woke],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(1, 8, 5_000_000), WaitVerdict::Delivered);
        assert_eq!(
            *l.ops.borrow(),
            vec![
                "drain", "wait", "drain", "ack", "wait", "drain", "ack", "wait", "drain",
                "ack"
            ]
        );
    }

    #[test]
    fn ladder_timeout_escapes_to_poll() {
        // A dead line: the first bounded wait expires — drain and ack
        // still run (the timeout wake is drained identically), then the
        // verdict is FallBackToPoll so the driver polls rather than
        // re-parking.
        let mut l = Ladder {
            used_seq: &[0, 0],
            wait_seq: &[WaitOutcome::TimedOut],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(1, 8, 5_000_000), WaitVerdict::FallBackToPoll);
        assert_eq!(*l.ops.borrow(), vec!["drain", "wait", "drain", "ack"]);
    }

    #[test]
    fn ladder_wait_failure_escapes_to_poll() {
        let mut l = Ladder {
            used_seq: &[0, 0],
            wait_seq: &[WaitOutcome::Failed],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(1, 8, 5_000_000), WaitVerdict::FallBackToPoll);
    }

    #[test]
    fn ladder_spurious_storm_is_bounded() {
        // All wakes spurious, none completing: the loop burns exactly
        // max_waits waits and exits — never an unbounded re-wait.
        let mut l = Ladder {
            used_seq: &[0; 16],
            wait_seq: &[WaitOutcome::Woke; 16],
            ops: std::cell::RefCell::new(Vec::new()),
            used_i: 0,
            wait_i: 0,
        };
        assert_eq!(l.run(1, 4, 5_000_000), WaitVerdict::FallBackToPoll);
        assert_eq!(l.wait_i, 4);
        // Every wait was drained and acked, drain strictly before ack.
        assert_eq!(l.ops.borrow().len(), 1 + 4 * 3);
    }

    // ─── (e) notification latch semantics ──────────────────────────────

    #[test]
    fn latched_signal_is_consumed_by_next_wait() {
        // THE race the design has to win: signal BEFORE wait must not
        // lose the wake. Production `Notification` mounted verbatim —
        // a signal with no waiter latches the word; the next `wait`
        // consumes it immediately instead of sleeping.
        let mut n = Notification::new();
        assert_eq!(n.signal(0xB1), None); // no waiter to pop
        assert_eq!(n.wait(3), Some(0xB1)); // latched word consumed — never slept
        // The word is drained, not sticky: a fresh signal with a
        // different badge returns ONLY the new bits — any residue of the
        // first wake would surface as 0xB1|0x20.
        assert_eq!(n.signal(0x20), None);
        assert_eq!(n.wait(4), Some(0x20));
    }
}
