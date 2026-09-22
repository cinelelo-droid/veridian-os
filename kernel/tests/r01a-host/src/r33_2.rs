//! Phase 33.2 (p33/2-minors): the 32-rev corrective — m-32-1 / m-32-2
//! fixes plus the n-32-3 hygiene absorbs (REVIEW-INTERNAL-PHASE32).
//!
//! m-32-1 — `author_bar_pages` computed `phys + page*0x1000` unguarded:
//! for a BAR base near the top of the u64 space the sum can wrap
//! before `MmioWindow::new` sees it (release: a window authored at a
//! low wrapped phys; debug: a panic). The slice address is now
//! `checked_add`-chained into window construction and the terminal is
//! the new typed `EndpointMmioVerdict::BarRangeOverflow` — the
//! constructible prefix still journals `BarWindow`.
//!
//! m-32-2 — `BarMirror::unmap_bar` abandoned the walk on the first
//! door refusal while `installed[bar]` still claimed the whole run:
//! a retry re-walked freed leaves and wedged at page 0 forever. The
//! door refuses unmap only on absent leaves, so the refused leaf is
//! already gone; `Installed` now carries the surviving-suffix length,
//! `installed_leaves` keeps reporting the residual to the teardown
//! orderer, and a retry converges.
//!
//! n-32-3 — the cap-list walk gains its `>= 0x40` lower bound (a chain
//! pointing into header space truncates instead of misclassifying
//! header dwords as caps) and `read` gains the write path's
//! `Misaligned` gate.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::platform::device_tree::{DeviceId, DeviceTree, MmioWindow};
    use crate::platform::interrupt::PciBdf;
    use crate::platform::iommu_wiring::{
        EndpointBarProbe, EndpointIrqProbe, EndpointIrqVerdict, EndpointMmioVerdict,
        MAX_IRQ_PROBES, MAX_MMIO_VERDICTS, PCI_BAR_SLOTS,
    };
    use crate::platform::wiring::apply_dmar_inventory_with_probes;

    use crate::vmm_pt::barmirror::{Aperture, BarMirror, MirrorError};
    use crate::vmm_pt::cfgshadow::{CfgShadow, ShadowError, BAR_COUNT};
    use crate::vmm_pt::{ClaimedWindow, DoorEvent, PtDoor};

    use crate::syscall::SYS_ERR_VM_INVALID;

    // ── small builders (r32_2 idiom) ───────────────────────────────

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn single_hop_path(device: u8, function: u8) -> heapless::Vec<DeviceScopePath, 8> {
        let mut path = heapless::Vec::new();
        path.push(DeviceScopePath { device, function })
            .expect("one-hop path fits");
        path
    }

    fn raw_endpoint(bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_ENDPOINT,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    fn dmar_table() -> DmarTable {
        DmarTable {
            host_address_width: 48,
            flags: 0,
            structures: heapless::Vec::new(),
            drhds: heapless::Vec::new(),
            rmrrs: heapless::Vec::new(),
        }
    }

    fn push_drhd(table: &mut DmarTable, scopes: &[DmarDeviceScope]) {
        let mut drhd = Drhd {
            flags: 0,
            segment: 0,
            register_base: 0xFED9_0000,
            include_all: false,
            scopes: heapless::Vec::new(),
        };
        for scope in scopes {
            drhd.scopes.push(scope.clone()).expect("scope bound");
        }
        table.drhds.push(drhd).expect("drhd bound");
    }

    fn bar_probe(bdf: PciBdf, bars: [u32; PCI_BAR_SLOTS]) -> EndpointBarProbe {
        EndpointBarProbe {
            bdf,
            bars,
            masks: [0; PCI_BAR_SLOTS],
            rom_bar: 0,
            rom_mask: 0,
        }
    }

    /// 33.3: probes carry the real size-probe read-backs; the overflow
    /// pins use a 16 KiB extent (the arithmetic they exercise is
    /// `phys + len`, not the per-page walk that ran out of space).
    fn bar_probe_sized(
        bdf: PciBdf,
        bars: [u32; PCI_BAR_SLOTS],
        masks: [u32; PCI_BAR_SLOTS],
    ) -> EndpointBarProbe {
        EndpointBarProbe {
            bdf,
            bars,
            masks,
            rom_bar: 0,
            rom_mask: 0,
        }
    }

    /// The production join path with both probe kinds — the exact
    /// helper `install_from_madt` calls (r32_2 idiom).
    fn join_with_probes(
        scopes: &[DmarDeviceScope],
        probes: &[EndpointIrqProbe],
        bar_probes: &[EndpointBarProbe],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
        heapless::Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
    ) {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            probes,
            bar_probes,
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        (tree, verdicts, mmio_verdicts)
    }

    fn mmio_windows(tree: &DeviceTree<512>, bdf: PciBdf) -> Vec<(u64, u64)> {
        tree.device(&DeviceId::Pci(bdf))
            .expect("record exists")
            .resources()
            .mmio_windows()
            .map(|w| (w.phys(), w.len()))
            .collect()
    }

    /// 64-bit memory BAR dword pair for a base above 4 GiB.
    fn mem64_pair(phys: u64) -> (u32, u32) {
        (
            (phys as u32 & 0xFFFF_FFF0) | 0b100,
            (phys >> 32) as u32,
        )
    }

    // ── m-32-1: top-of-space BAR bases refuse typed, never wrap ────

    /// A BAR base whose whole-extent check overflows u64
    /// (`phys + len` wraps): under 33.3's atomic authoring the verdict
    /// is `BarRangeOverflow` naming the BAR's base, and NOTHING is
    /// authored — no constructible prefix, no wrapped window.
    /// (`0xFFFF_FFFF_FFFF_D000` is the review's threshold input.)
    #[test]
    fn bar_walk_at_u64_top_journals_range_overflow() {
        let e = bdf(0, 2, 0);
        let (lo, hi) = mem64_pair(0xFFFF_FFFF_FFFF_D000);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [lo, hi, 0, 0, 0, 0],
                // 16 KiB extent mask (lo dword carries the type bits).
                [0xFFFF_C004, 0xFFFF_FFFF, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (
                    e,
                    EndpointMmioVerdict::BarRangeOverflow {
                        bar: 0,
                        phys: 0xFFFF_FFFF_FFFF_D000
                    }
                ),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert!(
            mmio_windows(&tree, e).is_empty(),
            "the overflowing window authors nothing at all"
        );
    }

    /// The review's literal pin input `phys = u64::MAX - 0xFFF`: the
    /// base is page-aligned but the window's end cannot exist —
    /// `BarRangeOverflow` (33.3: the whole `phys + len` arithmetic),
    /// nothing authored, a typed verdict instead of a wrap/panic.
    #[test]
    fn bar_base_past_last_page_journals_range_overflow() {
        let e = bdf(0, 2, 0);
        let (lo, hi) = mem64_pair(u64::MAX - 0xFFF);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [lo, hi, 0, 0, 0, 0],
                [0xFFFF_F004, 0xFFFF_FFFF, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (
                e,
                EndpointMmioVerdict::BarRangeOverflow {
                    bar: 0,
                    phys: u64::MAX - 0xFFF
                }
            ),
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// The neighboring aligned base whose extent end overflows too —
    /// `BarRangeOverflow`; the `MmioWindow` contract itself is
    /// unchanged (its own fail-closed reject stays pinned at r32_2).
    #[test]
    fn bar_walk_overflow_after_first_page() {
        let e = bdf(0, 2, 0);
        let (lo, hi) = mem64_pair(0xFFFF_FFFF_FFFF_E000);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [lo, hi, 0, 0, 0, 0],
                [0xFFFF_C004, 0xFFFF_FFFF, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (
                e,
                EndpointMmioVerdict::BarRangeOverflow {
                    bar: 0,
                    phys: 0xFFFF_FFFF_FFFF_E000
                }
            ),
        );
        assert!(mmio_windows(&tree, e).is_empty());
        // The page-1 window (`0xFFFF_FFFF_FFFF_F000 + 0x1000`) cannot
        // exist — the extent check's terminal is the verdict, not a
        // wrap.
        assert!(MmioWindow::new(0xFFFF_FFFF_FFFF_F000, 0x1000).is_err());
    }

    // ── pt-model fixture (r32_3 idiom, trimmed) ────────────────────

    /// Guest MMIO aperture the pins validate against.
    const APERTURE: Aperture = Aperture {
        lo: 0xC000_0000,
        hi: 0xFE00_0000,
    };
    /// The authored BAR0 physical base the fixture declares.
    const BAR0_PHYS: u64 = 0xFE40_0000;
    /// Guest-chosen BAR0 GPA inside the aperture.
    const BAR0_GPA: u64 = 0xD000_0000;
    /// The claim window's first IoMem cap slot (DDENV order).
    const SLOT_MMIO0: u64 = 32;

    /// The captured e1000-class 256 B config dump (r32_3 fixture):
    /// BAR0 mem32 @ [`BAR0_PHYS`], BAR1 io @0xC000, PM@0xC8 → MSI@0xD0
    /// → MSI-X@0xE0, INTA on line 5.
    fn e1000_image() -> [u8; 256] {
        let mut img = [0u8; 256];
        fn dw(img: &mut [u8; 256], off: usize, v: u32) {
            img[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        dw(&mut img, 0x00, 0x100E_8086);
        dw(&mut img, 0x04, 0x0230_0007);
        dw(&mut img, 0x08, 0x0200_0003);
        dw(&mut img, 0x10, BAR0_PHYS as u32);
        dw(&mut img, 0x14, 0x0000_C001);
        dw(&mut img, 0x3C, 0x0000_0105);
        img[0x34] = 0xC8;
        img[0xC8] = 0x01;
        img[0xC9] = 0xD0;
        dw(&mut img, 0xCA, 0x0000_2022);
        img[0xD0] = 0x05;
        img[0xD1] = 0xE0;
        dw(&mut img, 0xD2, 0x0080_0080);
        img[0xE0] = 0x11;
        img[0xE1] = 0x00;
        dw(&mut img, 0xE2, 0x0000_0000);
        dw(&mut img, 0xE4, 0x0000_0002);
        dw(&mut img, 0xE8, 0x0000_0802);
        img
    }

    /// BAR0's four authored pages at consecutive cap slots.
    fn e1000_windows() -> [ClaimedWindow; 4] {
        [
            ClaimedWindow {
                phys_base: BAR0_PHYS,
                cap_slot: SLOT_MMIO0,
            },
            ClaimedWindow {
                phys_base: BAR0_PHYS + 0x1000,
                cap_slot: SLOT_MMIO0 + 1,
            },
            ClaimedWindow {
                phys_base: BAR0_PHYS + 0x2000,
                cap_slot: SLOT_MMIO0 + 2,
            },
            ClaimedWindow {
                phys_base: BAR0_PHYS + 0x3000,
                cap_slot: SLOT_MMIO0 + 3,
            },
        ]
    }

    /// Declared extents per the 32.2 authoring verdicts.
    fn declared_len() -> [u32; BAR_COUNT] {
        [0x4000, 0, 0, 0, 0, 0]
    }

    /// A journaling door mock (r32_3 idiom, trimmed to the legs this
    /// file drives): records every call and enforces the kernel's
    /// committed-interval exclusivity/absent-leaf semantics itself.
    struct MockDoor {
        log: Vec<DoorEvent>,
        cfg: [u8; 256],
        /// Committed gmem intervals `[gpa, gpa+len)`.
        committed: Vec<(u64, u64)>,
        cfg_reads: usize,
    }

    impl MockDoor {
        fn new(cfg: [u8; 256]) -> Self {
            Self {
                log: Vec::new(),
                cfg,
                committed: Vec::new(),
                cfg_reads: 0,
            }
        }

        /// The journal without the claim-time cfg reads.
        fn action_log(&self) -> &[DoorEvent] {
            &self.log[self.cfg_reads.min(self.log.len())..]
        }

        fn overlaps(&self, gpa: u64, len: u64) -> bool {
            self.committed
                .iter()
                .any(|&(lo, l)| gpa < lo + l && gpa + len > lo)
        }
    }

    impl PtDoor for MockDoor {
        fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64> {
            self.log.push(DoorEvent::CfgRead { offset });
            self.cfg_reads += 1;
            let o = usize::from(offset);
            Ok(u32::from_le_bytes(self.cfg[o..o + 4].try_into().unwrap()))
        }
        fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64> {
            self.log.push(DoorEvent::CfgWriteCommand { command });
            Ok(())
        }
        fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64> {
            self.log.push(DoorEvent::CfgWriteMsixMc { offset, mc });
            Ok(())
        }
        fn interrupt_msi_bind(
            &mut self,
            table_index: u64,
            notification: u64,
            badge: u64,
            out_slot: u64,
        ) -> Result<(u32, u32), u64> {
            self.log.push(DoorEvent::InterruptMsiBind {
                table_index,
                notification,
                badge,
                out_slot,
            });
            Ok((0xFEE0_0000, 0))
        }
        fn gmem_map_iomem(&mut self, iomem: u64, gpa: u64, perms: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemMapIoMem {
                iomem,
                gpa,
                perms,
            });
            if self.overlaps(gpa, 0x1000) {
                return Err(SYS_ERR_VM_INVALID);
            }
            self.committed.push((gpa, 0x1000));
            Ok(())
        }
        fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemUnmap { gpa });
            match self.committed.iter().position(|&(lo, l)| lo == gpa && l == 0x1000) {
                Some(i) => {
                    self.committed.remove(i);
                    Ok(())
                }
                // Absent leaf — the door's only unmap refusal.
                None => Err(SYS_ERR_VM_INVALID),
            }
        }
        fn dma_domain_create(&mut self, authority: u64) -> Result<u64, u64> {
            self.log.push(DoorEvent::DmaDomainCreate { authority });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_map(
            &mut self,
            domain: u64,
            iova: u64,
            frame: u64,
            len: u64,
            _perms: u64,
        ) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaMap {
                domain,
                iova,
                frame,
                len,
            });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaUnmap { domain, iova, len });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaAttach { domain, device });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaDetach { domain, device });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaQuiesce { domain });
            Err(SYS_ERR_VM_INVALID)
        }
        fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::InterruptBind {
                irq,
                notification,
                badge,
            });
            Err(SYS_ERR_VM_INVALID)
        }
        fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::IrqAck { irq });
            Err(SYS_ERR_VM_INVALID)
        }
        fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
            self.log.push(DoorEvent::VmInject { vector });
            Err(SYS_ERR_VM_INVALID)
        }
        fn frame_free(&mut self, frame: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::FrameFree { frame });
            Err(SYS_ERR_VM_INVALID)
        }
        fn anchor_revoke(&mut self, anchor: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::AnchorRevoke { anchor });
            Err(SYS_ERR_VM_INVALID)
        }
    }

    /// Build a shadow from the captured image via the door mock.
    fn build(door: &mut MockDoor) -> CfgShadow {
        CfgShadow::build(door, declared_len()).expect("shadow builds")
    }

    fn mirror(shadow: &CfgShadow) -> BarMirror {
        BarMirror::new(shadow, &e1000_windows())
    }

    // ── m-32-2: partial unmap failure keeps the residual; retry
    //           converges ───────────────────────────────────────────

    /// A mid-unmap door refusal (leaf absent door-side — the only
    /// refusal shape the door has) leaves the surviving SUFFIX
    /// installed: the residual is still reported to the teardown
    /// orderer, the `UnmapFailed` journal names the dropped page, and
    /// a retry resumes past the dead leaf instead of wedging on the
    /// freed page 0.
    #[test]
    fn unmap_partial_failure_retry_converges() {
        let mut door = MockDoor::new(e1000_image());
        let shadow = build(&mut door);
        let mut m = mirror(&shadow);
        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        // Door-side divergence behind the mirror's back: leaf 1 is
        // gone before the unmap walk reaches it.
        door.committed.retain(|&(lo, _)| lo != BAR0_GPA + 0x1000);

        assert_eq!(
            m.program(&mut door, 0, 0, APERTURE),
            Err(MirrorError::UnmapFailed {
                bar: 0,
                page: 1,
                code: SYS_ERR_VM_INVALID
            }),
            "the refusal names the span-absolute page"
        );
        // The residual is journaled, not lost: pages 2..4 still carry
        // leaves and still report as installed.
        assert_eq!(m.installed_gpa(0), Some(BAR0_GPA));
        let mut leaves = [0u64; 8];
        let n = m.installed_leaves(&mut leaves);
        assert_eq!(&leaves[..n], &[BAR0_GPA + 0x2000, BAR0_GPA + 0x3000]);

        // Retry converges — resumes at the suffix, never re-walks the
        // freed prefix or the dead leaf.
        m.program(&mut door, 0, 0, APERTURE)
            .expect("unassign retry converges");
        assert_eq!(m.installed_gpa(0), None);
        assert_eq!(m.installed_leaves(&mut leaves), 0);
        assert!(door.committed.is_empty(), "nothing leaks door-side");

        // The door journal: page 0 unmapped, page 1 refused, then the
        // retry's residual walk (pages 2 and 3).
        assert_eq!(
            &door.action_log()[4..],
            &[
                DoorEvent::GmemUnmap { gpa: BAR0_GPA },
                DoorEvent::GmemUnmap {
                    gpa: BAR0_GPA + 0x1000
                },
                DoorEvent::GmemUnmap {
                    gpa: BAR0_GPA + 0x2000
                },
                DoorEvent::GmemUnmap {
                    gpa: BAR0_GPA + 0x3000
                },
            ],
        );

        // And a REPROGRAM converges too — the pre-fix wedge blocked
        // both directions: the rewrite's embedded unmap shrinks the
        // residual once, then the retry authors the new run.
        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        door.committed.retain(|&(lo, _)| lo != BAR0_GPA + 0x1000);
        let gpa2 = 0xD100_0000u64;
        assert_eq!(
            m.program(&mut door, 0, gpa2, APERTURE),
            Err(MirrorError::UnmapFailed {
                bar: 0,
                page: 1,
                code: SYS_ERR_VM_INVALID
            }),
            "the rewrite's unmap leg surfaces the refusal"
        );
        m.program(&mut door, 0, gpa2, APERTURE)
            .expect("rewrite retry converges after residual");
        assert_eq!(m.installed_gpa(0), Some(gpa2));
    }

    // ── n-32-3 absorbs ─────────────────────────────────────────────

    /// A cap chain that points INTO the type-0 header (`< 0x40`) is
    /// malformed — the walk truncates rather than misclassifying a
    /// header dword as a cap (a `0x11` byte there would otherwise
    /// stretch the MSI-X shadow over header bytes).
    #[test]
    fn cap_walk_into_header_truncates() {
        // Initial cap_ptr straight into header space.
        let mut img = e1000_image();
        img[0x34] = 0x20;
        let mut door = MockDoor::new(img);
        let shadow = build(&mut door);
        assert!(shadow.capabilities().is_empty());
        assert!(shadow.cap_walk_truncated());
        assert_eq!(shadow.msix_cap(), None);

        // Mid-chain: a valid cap whose `next` drops into the header —
        // the walked prefix is kept, the break is flagged.
        let mut img = e1000_image();
        img[0xC9] = 0x20; // PM cap's next → header space
        let mut door = MockDoor::new(img);
        let shadow = build(&mut door);
        assert_eq!(shadow.capabilities(), &[0xC8]);
        assert!(shadow.cap_walk_truncated());
        assert_eq!(shadow.msix_cap(), None, "MSI-X unreachable past the break");

        // Boundary: `0x40` itself is a legal cap offset (first byte
        // past the header) — no truncation there.
        let mut img = e1000_image();
        img[0xC9] = 0x40; // PM cap's next → 0x40
        img[0x40] = 0x02; // a cap id at the boundary offset, next = 0
        let mut door = MockDoor::new(img);
        let shadow = build(&mut door);
        assert_eq!(shadow.capabilities(), &[0xC8, 0x40]);
        assert!(!shadow.cap_walk_truncated());
    }

    /// `read` now enforces the write path's natural-alignment gate —
    /// a size-4 read at a non-dword offset refuses typed instead of
    /// being served. Aligned reads are unaffected.
    #[test]
    fn read_misaligned_refuses_aligned_reads_served() {
        let mut door = MockDoor::new(e1000_image());
        let shadow = build(&mut door);
        assert_eq!(
            shadow.read(0x13, 4),
            Err(ShadowError::Misaligned {
                offset: 0x13,
                size: 4
            })
        );
        assert_eq!(
            shadow.read(0x12, 4),
            Err(ShadowError::Misaligned {
                offset: 0x12,
                size: 4
            })
        );
        assert_eq!(
            shadow.read(0x3D, 2),
            Err(ShadowError::Misaligned {
                offset: 0x3D,
                size: 2
            })
        );
        // Aligned reads of every legal size still serve image bytes.
        assert_eq!(shadow.read(0x10, 4), Ok(BAR0_PHYS as u32));
        assert_eq!(shadow.read(0x12, 2), Ok(0xFE40));
        assert_eq!(shadow.read(0x13, 1), Ok(0xFE));
    }
}
