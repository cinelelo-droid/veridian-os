//! Phase 32.3 (P32-R3..R7): the passthrough device model —
//! `vmm_smoke/src/pt/` mounted host-side, driven on a journaling door
//! mock. The model consumes the 32.1 doors (rows 74/75) and the 32.2
//! declared-window shape; every guest-visible action surfaces as a
//! `DoorEvent` sequence the pins assert on.
//!
//! REAL behavioral coverage (`crate::vmm_pt` = the production source
//! via `#[path]`):
//! - `cfgshadow`: 256 B shadow build from a captured e1000-class dump
//!   (64 `DEVICE_CFG` reads, cap-list walk incl. MSI-X); the P32-R4
//!   write whitelist — BAR probe/program verdicts, `PCI_COMMAND`
//!   masked forward, `PCI_STATUS` W1C ignore, MSI-X shadow-only — and
//!   the drop histogram over every hostile shape (bad size,
//!   misaligned, out-of-range, BAR partial, absent BAR, read-only
//!   incl. cap-list beyond-end).
//! - `barmirror`: BAR write → per-page `GMEM_MAP_IOMEM` in window
//!   order; rewrite unmaps first; hostile GPAs refuse typed
//!   (misaligned / outside aperture / bar-vs-bar overlap / door-side
//!   exclusivity) and a mid-map refusal unwinds the prefix in reverse.
//! - `ioapic`: RTE re-decoded from the RAM page on every inject/EOI —
//!   Injected/Masked/Coalesced/UnsupportedDelivery/LogicalDest/
//!   BogusVector/Unbound outcomes; level lines set model-owned remote
//!   IRR, pre-EOI notifies coalesce, EOI matches the *current* page
//!   vector and issues `IRQ_ACK`; unmatched EOI acks nothing.
//! - `bookkeep`: the `dma_map == gmem_map` attach gate (equal →
//!   `DMA_ATTACH_DEVICE`, unequal → typed refusal with first
//!   divergence) and the live order witness refusing an out-of-phase
//!   teardown event.
//! - `teardown`: `QUIESCE→DETACH→DMA_UNMAP→GMEM_UNMAP(IoMem→RAM)→
//!   Frame free→anchor revoke` on the journal oracle, incl.
//!   skip-on-absent legs and halt-on-refusal.

#[cfg(test)]
mod tests {
    use crate::vmm_pt::barmirror::{Aperture, BarMirror, MirrorError};
    use crate::vmm_pt::bookkeep::{BookError, PageSet, Phase, PtBook};
    use crate::vmm_pt::cfgshadow::{
        BarKind, CfgShadow, DropClass, ShadowError, WriteVerdict, BAR_COUNT, SLOT_COUNT,
    };
    use crate::vmm_pt::ioapic::{
        self, EoiOutcome, InjectError, IoApic, NotifyOutcome, PAGE_BYTES, PIN_COUNT,
    };
    use crate::vmm_pt::teardown::{self, GmemLeaf, Step, TearInput};
    use crate::vmm_pt::{ClaimedIrq, ClaimedWindow, DoorEvent, PtDoor, GMAP_RW};

    use crate::syscall::{SYS_ERR_DMA_INVALID, SYS_ERR_VM_DENIED, SYS_ERR_VM_INVALID};

    // ── builder surface (r31_2::host idiom) ────────────────────────

    /// Guest MMIO aperture the pins validate against.
    const APERTURE: Aperture = Aperture {
        lo: 0xC000_0000,
        hi: 0xFE00_0000,
    };
    /// The authored BAR0 physical base the fixture declares (the
    /// 32.2 leg's `BarWindow{phys:0xFE40_0000, pages:4}`).
    const BAR0_PHYS: u64 = 0xFE40_0000;
    /// Guest-chosen BAR0 GPA inside the aperture.
    const BAR0_GPA: u64 = 0xD000_0000;
    /// The claim's Interrupt line (the authored INTxA route for
    /// `00:02.0` on the 32.2 fixture corpus).
    const IRQ_LINE: u16 = 11;
    /// The claim window shape: mmio caps 32..36, irq 36, dma 37,
    /// handle 38 — the DDENV order §2.2 publishes.
    const SLOT_MMIO0: u64 = 32;
    const SLOT_IRQ: u64 = 36;
    const SLOT_DMA_AUTH: u64 = 37;
    const SLOT_HANDLE: u64 = 38;
    const SLOT_ANCHOR: u64 = 403;
    /// Mock's DMA-domain mint.
    const DOMAIN_CPTR: u64 = 900;
    /// Notification/badge the bind leg uses.
    const NOTIF: u64 = 9000;
    const BADGE: u64 = 0xBADC0DE;

    /// The captured e1000-class 256 B config dump: `8086:100e`
    /// network endpoint, BAR0 mem32 @ [`BAR0_PHYS`], BAR1 io @0xC000,
    /// PM@0xC8 → MSI@0xD0 → MSI-X@0xE0, INTA on guest-visible line 5.
    fn e1000_image() -> [u8; 256] {
        let mut img = [0u8; 256];
        fn dw(img: &mut [u8; 256], off: usize, v: u32) {
            img[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        dw(&mut img, 0x00, 0x100E_8086); // device 0x100E, vendor 0x8086
        dw(&mut img, 0x04, 0x0230_0007); // status=0x0230 (cap-list set), cmd=IO|MEM|BME
        dw(&mut img, 0x08, 0x0200_0003); // class 02:00.0 rev 3
        dw(&mut img, 0x10, BAR0_PHYS as u32); // BAR0 mem32, non-prefetchable
        dw(&mut img, 0x14, 0x0000_C001); // BAR1 io base 0xC000
        dw(&mut img, 0x3C, 0x0000_0105); // int_pin=1 (INTA), int_line=5
        img[0x34] = 0xC8; // cap ptr
        // PM cap @0xC8 → next 0xD0.
        img[0xC8] = 0x01;
        img[0xC9] = 0xD0;
        dw(&mut img, 0xCA, 0x0000_2022);
        // MSI cap @0xD0 → next 0xE0.
        img[0xD0] = 0x05;
        img[0xD1] = 0xE0;
        dw(&mut img, 0xD2, 0x0080_0080);
        // MSI-X cap @0xE0 → end. msg_ctrl=0, table BIR=2 @0, PBA BIR=2 @0x800.
        img[0xE0] = 0x11;
        img[0xE1] = 0x00;
        dw(&mut img, 0xE2, 0x0000_0000);
        dw(&mut img, 0xE4, 0x0000_0002);
        dw(&mut img, 0xE8, 0x0000_0802);
        img
    }

    /// An image whose cap list self-loops — the walk must terminate.
    fn looped_cap_image() -> [u8; 256] {
        let mut img = e1000_image();
        img[0xD1] = 0xD0; // MSI cap's next points at itself
        img
    }

    /// The corroborated DDENV window set for the e1000 claim —
    /// under DDENV v2 (38.2) ONE record spans BAR0's four authored
    /// pages: `chunk_count` 4 at `cap_slot` SLOT_MMIO0.
    fn e1000_windows() -> [ClaimedWindow; 4] {
        let mut w = [ClaimedWindow {
            phys_base: 0,
            len: 0,
            cap_slot: 0,
            chunk_count: 0,
        }; 4];
        w[0] = ClaimedWindow {
            phys_base: BAR0_PHYS,
            len: 0x4000,
            cap_slot: SLOT_MMIO0,
            chunk_count: 4,
        };
        w
    }

    /// Declared extents per the 32.2 authoring verdicts — BAR0
    /// advertises its four pages (DQ-32-6); BAR1 (I/O) and the empty
    /// BARs advertise nothing. Index 6 is the authored ROM row
    /// (38.2) — absent here.
    fn declared_len() -> [u32; SLOT_COUNT] {
        [0x4000, 0, 0, 0, 0, 0, 0]
    }

    /// A journaling door mock: every `PtDoor` call appends its
    /// [`DoorEvent`] and then either answers from the fixture or
    /// refuses per scripted knobs. The mock enforces the kernel's
    /// interval-exclusivity law itself (P32-R7) so pins see the door's
    /// own typed refusal, not model-side policy.
    struct MockDoor {
        log: Vec<DoorEvent>,
        cfg: [u8; 256],
        /// Committed gmem intervals `[gpa, gpa+len)` — the exclusivity
        /// tracker the door enforces.
        committed: Vec<(u64, u64)>,
        /// Committed DMA iovas.
        dma: Vec<(u64, u64)>,
        /// Fail the Nth `gmem_map_iomem` call (1-based) — mid-map
        /// unwind evidence.
        fail_map_call: u32,
        /// A `device_cfg_write_command` refusal code, when armed.
        refuse_command: Option<u64>,
        map_calls: u32,
        cfg_reads: usize,
        domain_issued: Option<u64>,
    }

    impl MockDoor {
        fn new(cfg: [u8; 256]) -> Self {
            Self {
                log: Vec::new(),
                cfg,
                committed: Vec::new(),
                dma: Vec::new(),
                fail_map_call: 0,
                refuse_command: None,
                map_calls: 0,
                cfg_reads: 0,
                domain_issued: None,
            }
        }

        /// The journal without the claim-time cfg reads — the part a
        /// scenario produced.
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
            if let Some(code) = self.refuse_command {
                return Err(code);
            }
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
            self.map_calls += 1;
            if self.map_calls == self.fail_map_call {
                return Err(SYS_ERR_VM_INVALID);
            }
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
                None => Err(SYS_ERR_VM_INVALID),
            }
        }
        fn dma_domain_create(&mut self, authority: u64) -> Result<u64, u64> {
            self.log.push(DoorEvent::DmaDomainCreate { authority });
            self.domain_issued = Some(DOMAIN_CPTR);
            Ok(DOMAIN_CPTR)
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
            if self.dma.iter().any(|&(lo, l)| lo == iova && l == len) {
                return Err(SYS_ERR_DMA_INVALID);
            }
            self.dma.push((iova, len));
            Ok(())
        }
        fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaUnmap { domain, iova, len });
            match self.dma.iter().position(|&(lo, l)| lo == iova && l == len) {
                Some(i) => {
                    self.dma.remove(i);
                    Ok(())
                }
                None => Err(SYS_ERR_DMA_INVALID),
            }
        }
        fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaAttach { domain, device });
            Ok(())
        }
        fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaDetach { domain, device });
            Ok(())
        }
        fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaQuiesce { domain });
            Ok(())
        }
        fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::InterruptBind {
                irq,
                notification,
                badge,
            });
            Ok(())
        }
        fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::IrqAck { irq });
            Ok(())
        }
        fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
            self.log.push(DoorEvent::VmInject { vector });
            Ok(())
        }
        fn frame_free(&mut self, frame: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::FrameFree { frame });
            Ok(())
        }
        fn anchor_revoke(&mut self, anchor: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::AnchorRevoke { anchor });
            Ok(())
        }
    }

    /// Build a shadow from the captured image via the door mock.
    fn build(door: &mut MockDoor) -> CfgShadow {
        CfgShadow::build(door, declared_len()).expect("shadow builds")
    }

    fn mirror(shadow: &CfgShadow) -> BarMirror {
        BarMirror::new(shadow, &e1000_windows())
    }

    /// RTE dword halves for a level-triggered, physical-dest line.
    fn rte_pair(vector: u8, opts: u32, dest: u8) -> (u32, u32) {
        (u32::from(vector) | opts, u32::from(dest) << 24)
    }
    const RTE_LEVEL: u32 = 1 << 15;
    const RTE_MASKED: u32 = 1 << 16;
    const RTE_LOGICAL: u32 = 1 << 11;
    const RTE_REMOTE_IRR: u32 = 1 << 14;

    // ── door-table pins ────────────────────────────────────────────

    /// The rows the model consumes are the rows that merged at 32.1 —
    /// a drift in the ABI table fails here.
    #[test]
    fn door_encodings_source_pin() {
        assert_eq!(crate::syscall::SYS_GMEM_MAP_IOMEM, 74);
        assert_eq!(crate::syscall::SYS_DEVICE_CFG, 75);
        assert_eq!(crate::syscall::PCI_COMMAND_CFG_OFFSET, 0x04);
        assert_eq!(crate::syscall::PCI_COMMAND_DOOR_MASK, 0x0407);
        assert_eq!(crate::syscall::SYS_GMEM_UNMAP, 55);
        assert_eq!(
            crate::syscall::GMAP_PERM_READ | crate::syscall::GMAP_PERM_WRITE,
            GMAP_RW
        );
    }

    // ── cfg shadow ─────────────────────────────────────────────────

    /// The shadow is built from 64 dword reads and decodes the
    /// e1000-class fixture exactly: vendor/device, BAR kinds, the
    /// walked cap list ending at MSI-X, INTx pins.
    #[test]
    fn shadow_build_from_captured_dump() {
        let mut door = MockDoor::new(e1000_image());
        let shadow = build(&mut door);

        assert_eq!(door.log.len(), 64, "one read per dword");
        for (i, ev) in door.log.iter().enumerate() {
            assert_eq!(
                *ev,
                DoorEvent::CfgRead {
                    offset: (i * 4) as u16
                }
            );
        }
        assert_eq!(shadow.command(), 0x0007);
        assert_eq!(shadow.bar_kind(0), BarKind::Mem32);
        assert_eq!(shadow.bar_kind(1), BarKind::Io);
        assert_eq!(shadow.bar_kind(2), BarKind::Absent);
        assert_eq!(shadow.bar_base(0), BAR0_PHYS);
        assert_eq!(shadow.interrupt_pin(), 1);
        assert_eq!(shadow.interrupt_line(), 5);
        // 36.4 (A-36-2): MSI + MSI-X are authored caps — every walked
        // cap stays in the guest chain; the authored list records the
        // write-policy surfaces.
        assert_eq!(shadow.capabilities(), &[0xC8, 0xD0, 0xE0]);
        assert_eq!(shadow.hidden_caps(), &[] as &[u8]);
        assert_eq!(
            shadow.authored_caps(),
            &[(0xD0, 0x05), (0xE0, 0x11)],
            "MSI + MSI-X authored"
        );
        assert_eq!(shadow.msix_cap(), Some(0xE0), "walked evidence kept");
        assert!(!shadow.cap_walk_truncated());
    }

    /// A self-looping cap list terminates the walk rather than
    /// chasing the cycle — the truncation flag is the evidence.
    #[test]
    fn cap_walk_self_loop_terminates() {
        let mut door = MockDoor::new(looped_cap_image());
        let shadow = build(&mut door);
        assert!(shadow.cap_walk_truncated());
        assert_eq!(shadow.capabilities(), &[0xC8, 0xD0]);
        assert_eq!(shadow.hidden_caps(), &[] as &[u8]);
        assert_eq!(shadow.authored_caps(), &[(0xD0, 0x05)]);
        assert_eq!(shadow.msix_cap(), None, "MSI-X cap unreachable past the loop");
    }

    /// Every whitelisted write lands its verdict; a read-only write is
    /// dropped and counted.
    #[test]
    fn whitelist_each_allowed_write_observed() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);

        // BAR program → BarProgram.
        assert_eq!(
            shadow.write(&mut door, 0x10, 4, BAR0_GPA as u32),
            Ok(WriteVerdict::BarProgram {
                bar: 0,
                base: BAR0_GPA
            })
        );
        assert_eq!(shadow.bar_base(0), BAR0_GPA);

        // Command write → forwarded masked; shadow updates.
        assert_eq!(
            shadow.write(&mut door, 0x04, 2, 0x0003),
            Ok(WriteVerdict::CommandForwarded { command: 0x0003 })
        );
        assert_eq!(shadow.command() & 0x0407, 0x0003);
        assert_eq!(
            door.action_log()[0],
            DoorEvent::CfgWriteCommand { command: 0x0003 }
        );

        // INTX_DISABLE byte write (offset 5) forwards through the
        // same door with the merged word.
        assert_eq!(
            shadow.write(&mut door, 0x05, 1, 0x04),
            Ok(WriteVerdict::CommandForwarded { command: 0x0403 })
        );

        // STATUS W1C → ignored.
        assert_eq!(
            shadow.write(&mut door, 0x06, 2, 0xF8FF),
            Ok(WriteVerdict::StatusIgnored)
        );

        // MSI-X cap msg-ctrl write (36.4): Enable + Function Mask
        // forward through the bounded door write; the image commits
        // the post-mask dword on door success.
        assert_eq!(
            shadow.write(&mut door, 0xE0, 4, 0xC000_0000),
            Ok(WriteVerdict::MsixMcForwarded {
                cap: 0xE0,
                mc: 0xC000_0000
            })
        );
        assert_eq!(shadow.read(0xE0, 4), Ok(0xC000_0011));
        assert!(
            door.action_log()
                .iter()
                .any(|e| matches!(e, DoorEvent::CfgWriteMsixMc { offset: 0xE0, mc: 0xC000_0000 }))
        );

        // Read-only offset → dropped + counted.
        assert_eq!(
            shadow.write(&mut door, 0x08, 4, 0xDEAD_BEEF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        assert_eq!(shadow.drops().count(DropClass::ReadOnly), 1);
        assert_eq!(shadow.read(0x08, 4), Ok(0x0200_0003), "image unchanged");
    }

    /// BAR size-probe: the write arms probe mode; the read answers
    /// ~(declared-1) fused with the flag nibble — the DECLARED extent
    /// (16 KiB authored), never the device's real BAR size (DQ-32-6).
    #[test]
    fn bar_probe_advertises_declared_extent() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);

        assert_eq!(
            shadow.write(&mut door, 0x10, 4, 0xFFFF_FFFF),
            Ok(WriteVerdict::BarProbe { bar: 0 })
        );
        assert_eq!(
            shadow.read(0x10, 4),
            Ok(0xFFFF_C000),
            "probe mask = ~(0x4000-1), no flag bits set on BAR0"
        );
        // A real program write clears the probe latch.
        assert_eq!(
            shadow.write(&mut door, 0x10, 4, BAR0_GPA as u32),
            Ok(WriteVerdict::BarProgram {
                bar: 0,
                base: BAR0_GPA
            })
        );
        assert_eq!(shadow.read(0x10, 4), Ok(BAR0_GPA as u32));
    }

    /// The hostile battery — every refused write lands in the
    /// histogram under its class, and malformed shapes return typed
    /// errors on top of being counted.
    #[test]
    fn hostile_writes_counted_by_class() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);

        // >4 B write → BadSize + Err.
        assert_eq!(
            shadow.write(&mut door, 0x10, 8, 0),
            Err(ShadowError::BadAccessSize { size: 8 })
        );
        // Unaligned (offset%size!=0) → Misaligned + Err.
        assert_eq!(
            shadow.write(&mut door, 0x05, 4, 0),
            Err(ShadowError::Misaligned {
                offset: 0x05,
                size: 4
            })
        );
        // Out-of-range tail → OutOfRange + Err.
        assert_eq!(
            shadow.write(&mut door, 0xFE, 4, 0),
            Err(ShadowError::OutOfRange {
                offset: 0xFE,
                size: 4
            })
        );
        // BAR-region partial → BarPartial, counted, dropped.
        assert_eq!(
            shadow.write(&mut door, 0x10, 2, 0x1234),
            Ok(WriteVerdict::Dropped {
                class: DropClass::BarPartial
            })
        );
        // Absent BAR slot → AbsentBar.
        assert_eq!(
            shadow.write(&mut door, 0x18, 4, 0xFFFF_FFFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::AbsentBar
            })
        );
        // MSI-X cap interior write (the PBA dword at cap+8) — an
        // authored cap's real-and-read-only surface (36.4: the door
        // reaches only the msg-ctrl dword's two bits).
        assert_eq!(
            shadow.write(&mut door, 0xE8, 4, 0x0000_0042),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        // Cap-list beyond-end: offset 0xF8 is past the last walked cap
        // (0xE0) and inside cap space — read-only drop.
        assert_eq!(
            shadow.write(&mut door, 0xF8, 4, 0xAAAA_AAAA),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );

        let drops = shadow.drops();
        assert_eq!(drops.count(DropClass::BadSize), 1);
        assert_eq!(drops.count(DropClass::Misaligned), 1);
        assert_eq!(drops.count(DropClass::OutOfRange), 1);
        assert_eq!(drops.count(DropClass::BarPartial), 1);
        assert_eq!(drops.count(DropClass::AbsentBar), 1);
        assert_eq!(drops.count(DropClass::ReadOnly), 2);
        assert_eq!(drops.count(DropClass::Excised), 0);
        assert_eq!(drops.count(DropClass::DoorRefused), 0);
        assert_eq!(drops.total(), 7);
    }

    /// A door-refused command write is counted (DoorRefused) and the
    /// shadow keeps the old command — refused writes are never visible.
    #[test]
    fn refused_command_write_leaves_shadow_untouched() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);
        door.refuse_command = Some(SYS_ERR_VM_DENIED);
        assert_eq!(
            shadow.write(&mut door, 0x04, 2, 0x0000),
            Err(ShadowError::DoorWrite {
                code: SYS_ERR_VM_DENIED
            })
        );
        assert_eq!(shadow.command(), 0x0007, "claim-time value intact");
        assert_eq!(shadow.drops().count(DropClass::DoorRefused), 1);
    }

    /// Shadow reads serve every byte of the 256 B image; hostile
    /// reads refuse typed.
    #[test]
    fn shadow_read_bounds() {
        let mut door = MockDoor::new(e1000_image());
        let shadow = build(&mut door);
        assert_eq!(shadow.read(0x00, 4), Ok(0x100E_8086));
        assert_eq!(shadow.read(0x00, 1), Ok(0x86));
        assert_eq!(shadow.read(0x3D, 1), Ok(0x01));
        assert_eq!(
            shadow.read(0xFE, 4),
            Err(ShadowError::OutOfRange {
                offset: 0xFE,
                size: 4
            })
        );
        assert_eq!(
            shadow.read(0x10, 3),
            Err(ShadowError::BadAccessSize { size: 3 })
        );
    }

    // ── BAR mirror ────────────────────────────────────────────────

    /// BAR write → BarProgram → `mirror.program` emits
    /// `GMEM_MAP_IOMEM` per declared page in window order, with the
    /// claimed IoMem caps in DDENV order.
    #[test]
    fn bar_write_maps_declared_pages_in_order() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);
        let mut m = mirror(&shadow);

        let verdict = shadow
            .write(&mut door, 0x10, 4, BAR0_GPA as u32)
            .expect("write ok");
        let WriteVerdict::BarProgram { bar, base } = verdict else {
            panic!("BAR write must program")
        };
        assert_eq!((bar, base), (0, BAR0_GPA));
        m.program(&mut door, usize::from(bar), base, APERTURE)
            .expect("mirror programs");

        assert_eq!(
            door.action_log()[..],
            [
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0,
                    gpa: BAR0_GPA,
                    perms: GMAP_RW
                },
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0 + 1,
                    gpa: BAR0_GPA + 0x1000,
                    perms: GMAP_RW
                },
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0 + 2,
                    gpa: BAR0_GPA + 0x2000,
                    perms: GMAP_RW
                },
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0 + 3,
                    gpa: BAR0_GPA + 0x3000,
                    perms: GMAP_RW
                },
            ],
            "per-page IoMem maps, window order, consecutive GPAs"
        );
        assert_eq!(m.installed_gpa(0), Some(BAR0_GPA));
    }

    /// Rewrite emits every `GMEM_UNMAP` for the old leaves before any
    /// new `GMEM_MAP_IOMEM` — the P32-R3 order, verbatim on the log.
    #[test]
    fn rewrite_unmaps_first() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);
        let mut m = mirror(&shadow);
        let gpa2 = 0xD100_0000u64;

        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        let _ = shadow.write(&mut door, 0x10, 4, gpa2 as u32);
        m.program(&mut door, 0, gpa2, APERTURE).unwrap();

        let log = door.action_log();
        assert_eq!(log.len(), 12);
        assert!(
            matches!(&log[4..8], [
                DoorEvent::GmemUnmap { gpa },
                DoorEvent::GmemUnmap { .. },
                DoorEvent::GmemUnmap { .. },
                DoorEvent::GmemUnmap { .. },
            ] if *gpa == BAR0_GPA)
        );
        assert_eq!(
            log[8],
            DoorEvent::GmemMapIoMem {
                iomem: SLOT_MMIO0,
                gpa: gpa2,
                perms: GMAP_RW
            },
            "first re-map follows all four unmaps"
        );
        assert_eq!(m.installed_gpa(0), Some(gpa2));
    }

    /// Unassign (`gpa = 0`) drops the leaves and maps nothing.
    #[test]
    fn bar_unassign_unmaps_only() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = build(&mut door);
        let mut m = mirror(&shadow);
        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        m.program(&mut door, 0, 0, APERTURE).unwrap();
        let tail = &door.action_log()[4..];
        assert!(
            tail.iter()
                .all(|e| matches!(e, DoorEvent::GmemUnmap { .. })),
            "unassign emits only unmaps"
        );
        assert_eq!(tail.len(), 4);
        assert_eq!(m.installed_gpa(0), None);
    }

    /// Hostile GPAs refuse typed before any door call — and the door's
    /// own exclusivity gate (P32-R7) surfaces verbatim when the model
    /// checks pass.
    #[test]
    fn hostile_gpas_refuse_typed() {
        let mut door = MockDoor::new(e1000_image());
        let shadow = build(&mut door);
        let mut m = mirror(&shadow);

        // Below the aperture.
        assert_eq!(
            m.program(&mut door, 0, 0x1000, APERTURE),
            Err(MirrorError::OutsideAperture {
                gpa: 0x1000,
                len: 0x4000,
                aperture: APERTURE
            })
        );
        // Past the aperture end (4 pages from hi-0x1000 would spill).
        assert_eq!(
            m.program(&mut door, 0, APERTURE.hi - 0x1000, APERTURE),
            Err(MirrorError::OutsideAperture {
                gpa: APERTURE.hi - 0x1000,
                len: 0x4000,
                aperture: APERTURE
            })
        );
        // Unaligned.
        assert_eq!(
            m.program(&mut door, 0, BAR0_GPA + 0x800, APERTURE),
            Err(MirrorError::Misaligned {
                gpa: BAR0_GPA + 0x800,
                bits: 12
            })
        );
        // I/O BAR — DQ-32-10, never mirrored.
        assert_eq!(
            m.program(&mut door, 1, 0xC000_1000, APERTURE),
            Err(MirrorError::IoBarUnmirrored { bar: 1 })
        );
        // Absent BAR.
        assert_eq!(
            m.program(&mut door, 2, 0xC000_1000, APERTURE),
            Err(MirrorError::BarAbsent { bar: 2 })
        );
        // Range wrap — aligned but `gpa + span` wraps u64.
        assert_eq!(
            m.program(&mut door, 0, u64::MAX - 0xFFF, APERTURE),
            Err(MirrorError::RangeOverflow {
                gpa: u64::MAX - 0xFFF
            })
        );
        assert!(door.action_log().is_empty(), "refusals precede door calls");

        // BAR-vs-BAR overlap is caught model-side.
        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        // (only BAR0 owns windows on this fixture — overlap is exercised
        // against the installed BAR0 leaves via a re-entrant program of
        // the same BAR's own range, which rewrite handles: so seed a
        // DOOR-side collision instead — a committed leaf that the model
        // could not know about, refused by the kernel-style tracker.)
        door.committed.push((0xD200_0000, 0x1000)); // foreign leaf
        assert_eq!(
            m.program(&mut door, 0, 0xD200_0000, APERTURE),
            Err(MirrorError::MapFailed {
                bar: 0,
                leaf: 0,
                code: SYS_ERR_VM_INVALID
            }),
            "the door's exclusivity refusal surfaces typed"
        );
        // The pre-existing BAR0 leaves were unmapped first (rewrite
        // order), and the failed program left no new state.
        assert_eq!(m.installed_gpa(0), None);
    }

    /// Overlap between two installed mirrors refuses model-side.
    /// The 4-window DDENV bound means the fixture splits the claim:
    /// BAR0 authors 2 pages, BAR2 authors 1.
    #[test]
    fn bar_overlap_between_installed_mirrors_refuses() {
        let mut img = e1000_image();
        img[0x18..0x1C].copy_from_slice(&0xFE50_0000u32.to_le_bytes());
        let mut door = MockDoor::new(img);
        let shadow = CfgShadow::build(&mut door, [0x2000, 0, 0x1000, 0, 0, 0, 0])
            .expect("builds");
        // Re-aim (ext-cfgspace): a power-of-two BAR, not a 3-page prefix.
        // 38.2: window RECORDS -- BAR0's 2-page span is one record,
        // BAR2's page another (each 4 KiB-chunked).
        let windows = [
            ClaimedWindow {
                phys_base: BAR0_PHYS,
                len: 0x2000,
                cap_slot: SLOT_MMIO0,
                chunk_count: 2,
            },
            ClaimedWindow {
                phys_base: 0xFE50_0000,
                len: 0x1000,
                cap_slot: SLOT_MMIO0 + 2,
                chunk_count: 1,
            },
            ClaimedWindow {
                phys_base: 0,
                len: 0,
                cap_slot: 0,
                chunk_count: 0,
            },
            ClaimedWindow {
                phys_base: 0,
                len: 0,
                cap_slot: 0,
                chunk_count: 0,
            },
        ];
        let mut m = BarMirror::new(&shadow, &windows);
        assert_eq!(m.leaf_count(0), 2);
        assert_eq!(m.leaf_count(2), 1);
        m.program(&mut door, 0, BAR0_GPA, APERTURE).unwrap();
        assert_eq!(
            m.program(&mut door, 2, BAR0_GPA + 0x1000, APERTURE),
            Err(MirrorError::Overlap {
                gpa: BAR0_GPA + 0x1000,
                other_bar: 0
            }),
            "BAR2's single page lands inside BAR0's installed run"
        );
        // Just past the run is legal.
        m.program(&mut door, 2, BAR0_GPA + 0x2000, APERTURE)
            .unwrap();
        assert_eq!(m.installed_gpa(2), Some(BAR0_GPA + 0x2000));
    }

    /// A mid-map door refusal unwinds the mapped prefix in reverse
    /// order and surfaces the verbatim door code.
    #[test]
    fn mid_map_refusal_unwinds_prefix() {
        let mut door = MockDoor::new(e1000_image());
        door.fail_map_call = 3; // third map refuses
        let shadow = build(&mut door);
        let mut m = mirror(&shadow);
        assert_eq!(
            m.program(&mut door, 0, BAR0_GPA, APERTURE),
            Err(MirrorError::MapFailed {
                bar: 0,
                leaf: 2,
                code: SYS_ERR_VM_INVALID
            })
        );
        let log = door.action_log();
        assert_eq!(
            log,
            &[
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0,
                    gpa: BAR0_GPA,
                    perms: GMAP_RW
                },
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0 + 1,
                    gpa: BAR0_GPA + 0x1000,
                    perms: GMAP_RW
                },
                DoorEvent::GmemMapIoMem {
                    iomem: SLOT_MMIO0 + 2,
                    gpa: BAR0_GPA + 0x2000,
                    perms: GMAP_RW
                },
                // unwind — reverse page order
                DoorEvent::GmemUnmap {
                    gpa: BAR0_GPA + 0x1000
                },
                DoorEvent::GmemUnmap { gpa: BAR0_GPA },
            ]
        );
        assert_eq!(m.installed_gpa(0), None);
    }

    // ── IOAPIC model ───────────────────────────────────────────────

    /// Full INTx chain: bind → notify injects the RTE vector → a
    /// second pre-EOI notify coalesces → guest EOI acks and re-arms.
    /// Every step re-decodes the page (P31-R3 technique).
    #[test]
    fn intx_chain_bind_inject_eoi_ack() {
        let mut door = MockDoor::new(e1000_image());
        let mut apic = IoApic::new();
        let mut page = [0u8; PAGE_BYTES];

        apic.bind(&mut door, SLOT_IRQ, IRQ_LINE, NOTIF, BADGE)
            .expect("bind ok");
        assert_eq!(
            door.action_log()[0],
            DoorEvent::InterruptBind {
                irq: SLOT_IRQ,
                notification: NOTIF,
                badge: BADGE
            }
        );

        let (lo, hi) = rte_pair(0x60, RTE_LEVEL, 0);
        ioapic::program_rte(&mut page, IRQ_LINE as u8, lo, hi).unwrap();

        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::Injected {
                pin: IRQ_LINE as u8,
                vector: 0x60
            })
        );
        assert_eq!(apic.in_flight() & (1 << IRQ_LINE), 1 << IRQ_LINE);
        assert_eq!(door.action_log()[1], DoorEvent::VmInject { vector: 0x60 });

        // Pre-EOI re-notify coalesces — no second inject.
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::Coalesced {
                pin: IRQ_LINE as u8
            })
        );
        assert_eq!(door.action_log().len(), 2, "no door call for the coalesced leg");

        // EOI of a foreign vector matches nothing, acks nothing.
        assert_eq!(
            apic.eoi(&mut door, &page, 0x61),
            Ok(EoiOutcome::NoMatch { vector: 0x61 })
        );
        // EOI of the delivered vector clears + IRQ_ACKs.
        assert_eq!(
            apic.eoi(&mut door, &page, 0x60),
            Ok(EoiOutcome::Acked {
                pins: 1 << IRQ_LINE
            })
        );
        assert_eq!(
            door.action_log()[2],
            DoorEvent::IrqAck { irq: SLOT_IRQ }
        );
        assert_eq!(apic.in_flight(), 0);

        // Post-ACK the line injects again.
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::Injected {
                pin: IRQ_LINE as u8,
                vector: 0x60
            })
        );
    }

    /// RTE reconstruction coverage — masked, remote-IRR (page bit is
    /// observed but never authoritative), logical dest mode, non-fixed
    /// delivery, exception-vector refusal, unbound, out-of-range pin.
    #[test]
    fn rte_reconstruction_variants() {
        let mut door = MockDoor::new(e1000_image());
        let mut apic = IoApic::new();
        let mut page = [0u8; PAGE_BYTES];

        // Unbound → typed outcome, no door call.
        assert_eq!(apic.notify(&mut door, &page), Ok(NotifyOutcome::Unbound));
        apic.bind(&mut door, SLOT_IRQ, IRQ_LINE, NOTIF, BADGE).unwrap();

        // Masked RTE → Masked.
        ioapic::program_rte(&mut page, IRQ_LINE as u8, 0x60 | RTE_LEVEL | RTE_MASKED, 0).unwrap();
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::Masked {
                pin: IRQ_LINE as u8
            })
        );
        // The page's remote_IRR bit is decoded but does not gate —
        // the model's own in-flight state is authoritative (R-LDD-6).
        ioapic::program_rte(&mut page, IRQ_LINE as u8, 0x60 | RTE_LEVEL | RTE_REMOTE_IRR, 0).unwrap();
        let rte = ioapic::rte(&page, IRQ_LINE as u8).unwrap();
        assert!(rte.remote_irr, "decode exposes the page bit");
        assert_eq!(apic.in_flight(), 0, "model state untouched by the page bit");
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::Injected {
                pin: IRQ_LINE as u8,
                vector: 0x60
            })
        );
        // Clear in-flight for the next leg.
        apic.eoi(&mut door, &page, 0x60).unwrap();

        // Logical dest → refused (physical dest only).
        ioapic::program_rte(&mut page, IRQ_LINE as u8, 0x60 | RTE_LEVEL | RTE_LOGICAL, 0xFF00_0000).unwrap();
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::LogicalDest {
                pin: IRQ_LINE as u8,
                dest: 0xFF
            })
        );
        // Non-fixed delivery (SMI=010) → unsupported.
        ioapic::program_rte(&mut page, IRQ_LINE as u8, 0x60 | RTE_LEVEL | (2 << 8), 0).unwrap();
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::UnsupportedDelivery {
                pin: IRQ_LINE as u8,
                mode: 2
            })
        );
        // Exception vector → refused.
        ioapic::program_rte(&mut page, IRQ_LINE as u8, 0x08 | RTE_LEVEL, 0).unwrap();
        assert_eq!(
            apic.notify(&mut door, &page),
            Ok(NotifyOutcome::BogusVector {
                pin: IRQ_LINE as u8,
                vector: 0x08
            })
        );

        // Decode coverage on the whole RTE field set.
        ioapic::program_rte(&mut page, 3, 0x5A | RTE_LEVEL | RTE_MASKED | RTE_LOGICAL | (1 << 13), 0x7F00_0000)
            .unwrap();
        let rte = ioapic::rte(&page, 3).unwrap();
        assert_eq!(rte.vector, 0x5A);
        assert!(rte.level && rte.masked && rte.logical_dest && rte.active_low);
        assert_eq!(rte.dest, 0x7F);

        // Bind beyond the 24-pin table refuses.
        assert_eq!(
            IoApic::new().bind(&mut door, SLOT_IRQ, PIN_COUNT as u16, NOTIF, BADGE),
            Err(InjectError::LineOutOfRange { pin: PIN_COUNT })
        );
    }

    /// EOI matches the CURRENT page vector — a live re-route between
    /// inject and EOI is DQ-32-1's accepted lag made visible: the EOI
    /// for the old vector acks nothing; the re-read sees the new one.
    #[test]
    fn eoi_decodes_current_rte() {
        let mut door = MockDoor::new(e1000_image());
        let mut apic = IoApic::new();
        let mut page = [0u8; PAGE_BYTES];
        apic.bind(&mut door, SLOT_IRQ, IRQ_LINE, NOTIF, BADGE).unwrap();
        ioapic::program_rte(&mut page, IRQ_LINE as u8, rte_pair(0x60, RTE_LEVEL, 0).0, 0).unwrap();
        apic.notify(&mut door, &page).unwrap();

        // Guest re-routes: the RTE now carries a new vector while the
        // delivered one is still in flight.
        ioapic::program_rte(&mut page, IRQ_LINE as u8, rte_pair(0x70, RTE_LEVEL, 0).0, 0).unwrap();
        assert_eq!(
            apic.eoi(&mut door, &page, 0x60),
            Ok(EoiOutcome::NoMatch { vector: 0x60 }),
            "the stale vector matches nothing — one stale injection's EOI"
        );
        assert_eq!(
            apic.eoi(&mut door, &page, 0x70),
            Ok(EoiOutcome::Acked {
                pins: 1 << IRQ_LINE
            }),
            "the re-read RTE is what EOI matches"
        );
    }

    // ── INV-PT-1 bookkeeping ───────────────────────────────────────

    /// `dma_map == gmem_map` at attach — equal sets issue the door;
    /// unequal refuse with the first divergence index.
    #[test]
    fn attach_gate_dma_eq_gmem() {
        let mut door = MockDoor::new(e1000_image());
        let mut book = PtBook::new();
        for (gpa, frame) in [(0x40_0000u64, 700u64), (0x40_1000, 701), (0x40_2000, 702)] {
            book.note_gmem_map(gpa).unwrap();
            book.dma_map(&mut door, DOMAIN_CPTR, gpa, frame, 0x1000, GMAP_RW)
                .unwrap();
        }
        book.attach(&mut door, DOMAIN_CPTR, SLOT_HANDLE).unwrap();
        assert!(book.attached());
        assert_eq!(
            door.action_log()[3],
            DoorEvent::DmaAttach {
                domain: DOMAIN_CPTR,
                device: SLOT_HANDLE
            }
        );
        // A second attach refuses.
        assert_eq!(
            book.attach(&mut door, DOMAIN_CPTR, SLOT_HANDLE),
            Err(BookError::AlreadyAttached)
        );

        // Unequal: a DMA page with no gmem peer.
        let mut door = MockDoor::new(e1000_image());
        let mut book = PtBook::new();
        book.note_gmem_map(0x40_0000).unwrap();
        book.dma_map(&mut door, DOMAIN_CPTR, 0x40_0000, 700, 0x1000, GMAP_RW)
            .unwrap();
        book.dma_map(&mut door, DOMAIN_CPTR, 0x50_0000, 703, 0x1000, GMAP_RW)
            .unwrap();
        assert_eq!(
            book.attach(&mut door, DOMAIN_CPTR, SLOT_HANDLE),
            Err(BookError::Unequal {
                dma_pages: 2,
                gmem_pages: 1,
                first_diff: Some(1)
            })
        );
        assert!(
            !door.action_log().iter().any(|e| matches!(e, DoorEvent::DmaAttach { .. })),
            "no attach call on a failed gate"
        );
    }

    /// The order witness is live: an event arriving behind the phase
    /// floor is refused on the spot (the deliberately-broken order).
    #[test]
    fn broken_unmap_order_fails_the_witness() {
        let mut book = PtBook::new();
        book.note(Phase::DmaUnmap, 0x40_0000).unwrap();
        book.note(Phase::GmemUnmapIoMem, 0xD000_0000).unwrap();
        assert_eq!(
            book.note(Phase::DmaUnmap, 0x40_1000),
            Err(BookError::OutOfOrder {
                phase: Phase::DmaUnmap,
                floor: Phase::GmemUnmapIoMem,
                index: 2
            }),
            "a DMA unmap after gmem phase violates R-LDD-5 order"
        );
        // RAM-after-IoMem within gmem, then free, then revoke — legal.
        book.note(Phase::GmemUnmapRam, 0x40_0000).unwrap();
        book.note(Phase::FrameFree, 700).unwrap();
        book.note(Phase::AnchorRevoke, SLOT_ANCHOR).unwrap();
        assert_eq!(book.order_log().len(), 5);
    }

    // ── teardown orderer ───────────────────────────────────────────

    /// The canonical sequence on the syscall-log oracle:
    /// quiesce → detach → dma_unmaps → iomem unmaps → ram unmaps →
    /// frame frees → anchor revoke. The witness sees the same order.
    #[test]
    fn teardown_order_on_syscall_log() {
        let mut door = MockDoor::new(e1000_image());
        let mut dma = PageSet::new();
        let mut iomem = PageSet::new();
        let mut ram = PageSet::new();
        for p in [0x400u64, 0x401, 0x402] {
            dma.insert(p).unwrap();
        }
        for p in [0xD0000u64, 0xD0001, 0xD0002, 0xD0003] {
            iomem.insert(p).unwrap();
        }
        for p in [0x400u64, 0x401, 0x402] {
            ram.insert(p).unwrap();
        }
        let frames = [700u64, 701, 702];

        let input = TearInput {
            domain: Some(DOMAIN_CPTR),
            attached: true,
            device: SLOT_HANDLE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &frames,
            anchor: Some(SLOT_ANCHOR),
        };
        // Seed the mock's trackers: the leaves being unmapped must be
        // committed or the door refuses them (no double-unmap mercy).
        for p in [0xD000_0000u64, 0xD000_1000, 0xD000_2000, 0xD000_3000, 0x400_000, 0x401_000, 0x402_000] {
            door.committed.push((p, 0x1000));
        }
        for p in [0x400_000u64, 0x401_000, 0x402_000] {
            door.dma.push((p, 0x1000));
        }

        let plan = teardown::plan(&input).expect("plan builds");
        let steps = plan.steps();
        assert_eq!(steps[0], Step::Quiesce { domain: DOMAIN_CPTR });
        assert_eq!(
            steps[1],
            Step::Detach {
                domain: DOMAIN_CPTR,
                device: SLOT_HANDLE
            }
        );
        assert!(matches!(steps[steps.len() - 1], Step::AnchorRevoke { .. }));

        let mut book = PtBook::new();
        teardown::run(&mut door, &plan, Some(&mut book)).expect("teardown runs");

        let expect = [
            DoorEvent::DmaQuiesce {
                domain: DOMAIN_CPTR,
            },
            DoorEvent::DmaDetach {
                domain: DOMAIN_CPTR,
                device: SLOT_HANDLE,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN_CPTR,
                iova: 0x400_000,
                len: 0x1000,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN_CPTR,
                iova: 0x401_000,
                len: 0x1000,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN_CPTR,
                iova: 0x402_000,
                len: 0x1000,
            },
            DoorEvent::GmemUnmap { gpa: 0xD000_0000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_1000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_2000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_3000 },
            DoorEvent::GmemUnmap { gpa: 0x400_000 },
            DoorEvent::GmemUnmap { gpa: 0x401_000 },
            DoorEvent::GmemUnmap { gpa: 0x402_000 },
            DoorEvent::FrameFree { frame: 700 },
            DoorEvent::FrameFree { frame: 701 },
            DoorEvent::FrameFree { frame: 702 },
            DoorEvent::AnchorRevoke {
                anchor: SLOT_ANCHOR,
            },
        ];
        assert_eq!(door.action_log(), &expect[..]);
        // The witness saw the same phase progression.
        let phases: Vec<u8> = book.order_log().iter().map(|e| e.0).collect();
        assert_eq!(
            phases,
            vec![
                Phase::DmaUnmap as u8,
                Phase::DmaUnmap as u8,
                Phase::DmaUnmap as u8,
                Phase::GmemUnmapIoMem as u8,
                Phase::GmemUnmapIoMem as u8,
                Phase::GmemUnmapIoMem as u8,
                Phase::GmemUnmapIoMem as u8,
                Phase::GmemUnmapRam as u8,
                Phase::GmemUnmapRam as u8,
                Phase::GmemUnmapRam as u8,
                Phase::FrameFree as u8,
                Phase::FrameFree as u8,
                Phase::FrameFree as u8,
                Phase::AnchorRevoke as u8,
            ]
        );
    }

    /// Skip-on-absent legs: no domain → no quiesce/detach/dma unmaps;
    /// no mirror leaves → no iomem unmaps; no anchor → no revoke.
    /// An empty input produces an empty log.
    #[test]
    fn teardown_skips_absent_legs() {
        let mut door = MockDoor::new(e1000_image());
        let dma = PageSet::new();
        let iomem = PageSet::new();
        let ram = PageSet::new();

        // Fully absent — nothing but empty lists.
        let input = TearInput {
            domain: None,
            attached: false,
            device: SLOT_HANDLE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[],
            anchor: None,
        };
        let plan = teardown::plan(&input).unwrap();
        assert!(plan.steps().is_empty());
        teardown::run(&mut door, &plan, None).unwrap();
        assert!(door.action_log().is_empty());

        // Domain present but never attached → quiesce + dma unmaps,
        // NO detach.
        let mut dma = PageSet::new();
        dma.insert(0x400).unwrap();
        let mut ram = PageSet::new();
        ram.insert(0x500).unwrap();
        let input = TearInput {
            domain: Some(DOMAIN_CPTR),
            attached: false,
            device: SLOT_HANDLE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[],
            anchor: None,
        };
        door.committed.push((0x500_000, 0x1000));
        door.dma.push((0x400_000, 0x1000));
        let plan = teardown::plan(&input).unwrap();
        teardown::run(&mut door, &plan, None).unwrap();
        assert_eq!(
            door.action_log(),
            &[
                DoorEvent::DmaQuiesce {
                    domain: DOMAIN_CPTR
                },
                DoorEvent::DmaUnmap {
                    domain: DOMAIN_CPTR,
                    iova: 0x400_000,
                    len: 0x1000
                },
                DoorEvent::GmemUnmap { gpa: 0x500_000 },
            ],
            "no Detach and no AnchorRevoke — absent legs leave no trace"
        );
    }

    /// A mid-teardown door refusal halts at the failing step — the
    /// unwind contract refuses to reorder dependent frees.
    #[test]
    fn teardown_halts_on_door_refusal() {
        let mut door = MockDoor::new(e1000_image());
        let mut iomem = PageSet::new();
        iomem.insert(0xD0000).unwrap();
        iomem.insert(0xD0001).unwrap();
        let dma = PageSet::new();
        let ram = PageSet::new();
        // Pre-commit only the FIRST iomem leaf — unmap of the second
        // must fail at the door (the tracker refuses absent leaves).
        door.committed.push((0xD000_0000, 0x1000));

        let input = TearInput {
            domain: None,
            attached: false,
            device: SLOT_HANDLE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[700],
            anchor: Some(SLOT_ANCHOR),
        };
        let plan = teardown::plan(&input).unwrap();
        let err = teardown::run(&mut door, &plan, None).unwrap_err();
        match err {
            teardown::TearError::Door { index, step, code } => {
                assert_eq!(index, 1);
                assert_eq!(
                    step,
                    Step::GmemUnmap {
                        gpa: 0xD000_1000,
                        leaf: GmemLeaf::IoMem
                    }
                );
                assert_eq!(code, SYS_ERR_VM_INVALID);
            }
            other => panic!("expected Door halt, got {other:?}"),
        }
        // The frame free + anchor revoke never ran.
        assert_eq!(door.action_log().len(), 2);
    }
}
