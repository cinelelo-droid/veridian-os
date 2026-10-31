//! Phase 32.6 — teardown/kill-switch pinning (roadmap 32.6).
//!
//! The 32.3 teardown orderer (`vmm_smoke/src/pt/teardown.rs`) asserted
//! on a *mocked syscall log*: `ScriptedDoor` journals every `PtDoor`
//! call as a `DoorEvent` — the pins assert the observed stream, never
//! the model's word for it.
//!
//! Pinned contract (A-32-1's §9 tail — "IoMem guest-unmaps precede
//! claim-anchor revoke" — bound with P32-R5's `DMA_UNMAP → GMEM_UNMAP`
//! ordering):
//!
//! - `QUIESCE → DETACH → DMA_UNMAP(all) → GMEM_UNMAP(IoMem leaves) →
//!   GMEM_UNMAP(RAM leaves) → Frame free → anchor revoke`, verbatim —
//!   on the plan itself (pre-execution, inspectable) and on the door
//!   journal and on the book's order witness.
//! - IoMem-before-RAM is *phase* order, not address order — the
//!   fixture's IoMem pages sort above its RAM pages and the witness
//!   still records every I before any R.
//! - Skip-on-absent legs: no domain → no control/DMA legs; unattached
//!   → no DETACH; empty sets → no unmaps; no anchor → no revoke.
//! - Halt-on-refusal: a refused leg stops the chain at its index —
//!   every position in the sequence is exercised; the refused call is
//!   the last line on the log.
//! - Partial states the T leg can produce: mapped-but-not-attached
//!   (the P32-R9 refusal shape — quiesce + unmaps, no detach), and
//!   attached-but-quiesce-refused (halt at index 0).
//! - The witness is live and runs *before* the door: a floor-violating
//!   event surfaces `TearError::Witness` and the door never sees it.
//! - `plan()` is pure — it touches no door.
//! - `MAX_STEPS` is an exact bound: a full-state input at the cap fits
//!   to the step; one leg past it is `PlanOverflow`.
//!
//! Orderer coverage of the plan's named legs is total — every leg the
//! row names (`QUIESCE`, `DETACH`, `DMA_UNMAP`, `GMEM_UNMAP` ×2 phases,
//! frame free, anchor revoke) is expressible; no delta to record.

#[cfg(test)]
mod tests {
    use crate::vmm_pt::bookkeep::{BookError, PageSet, Phase, PtBook, PAGE_SET_CAP};
    use crate::vmm_pt::teardown::{self, GmemLeaf, Step, TearError, TearInput, MAX_STEPS, PAGE};
    use crate::vmm_pt::{DoorEvent, PtDoor};

    use crate::syscall::{SYS_ERR_DMA_INVALID, SYS_ERR_VM_DENIED};

    // ── fixture surface ─────────────────────────────────────────────

    /// DMA-domain cptr the mock mints (matches the T leg's slot).
    const DOMAIN: u64 = 51;
    /// Tagged-inert device handle cptr (the T leg's claim handle).
    const DEVICE: u64 = 46;
    /// Claim anchor cptr (init-owned on the T run — the orderer still
    /// takes one when the caller owns it).
    const ANCHOR: u64 = 403;
    /// Frame cptrs the T leg frees (its leg slots).
    const FRAME0: u64 = 52;
    const FRAME1: u64 = 53;
    const FRAME2: u64 = 54;

    /// Guest-RAM GPAs — the T leg's `PT_RAM_GPA0/1` band.
    const RAM_GPA0: u64 = 0x0800_0000;
    const RAM_GPA1: u64 = 0x0800_1000;
    /// IoMem mirror GPAs — the T leg's `PT_MIRROR_GPA` + 4 leaves.
    const MIR_GPA0: u64 = 0x0800_4000;

    /// A journaling door — the mocked syscall log. Every verb appends
    /// its [`DoorEvent`] then answers `Ok`, unless the call index was
    /// armed to refuse: `fail_at` makes *any* leg fail with a verbatim
    /// code, which the natural-refusal mocks can't reach (quiesce,
    /// detach, free, revoke have no absent-state refusal shape).
    struct ScriptedDoor {
        log: Vec<DoorEvent>,
        calls: usize,
        fail_at: Option<usize>,
        fail_code: u64,
    }

    impl ScriptedDoor {
        fn new() -> Self {
            Self {
                log: Vec::new(),
                calls: 0,
                fail_at: None,
                fail_code: 0,
            }
        }

        fn armed(fail_index: usize, code: u64) -> Self {
            Self {
                log: Vec::new(),
                calls: 0,
                fail_at: Some(fail_index),
                fail_code: code,
            }
        }

        fn answer<T>(&mut self, ev: DoorEvent, ok: T) -> Result<T, u64> {
            self.log.push(ev);
            let index = self.calls;
            self.calls += 1;
            if self.fail_at == Some(index) {
                Err(self.fail_code)
            } else {
                Ok(ok)
            }
        }
    }

    impl PtDoor for ScriptedDoor {
        fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64> {
            self.answer(DoorEvent::CfgRead { offset }, 0)
        }
        fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64> {
            self.answer(DoorEvent::CfgWriteCommand { command }, ())
        }
        fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64> {
            self.answer(DoorEvent::CfgWriteMsixMc { offset, mc }, ())
        }
        fn interrupt_msi_bind(
            &mut self,
            table_index: u64,
            notification: u64,
            badge: u64,
            out_slot: u64,
        ) -> Result<(u32, u32), u64> {
            self.answer(
                DoorEvent::InterruptMsiBind {
                    table_index,
                    notification,
                    badge,
                    out_slot,
                },
                (0xFEE0_0000, 0),
            )
        }
        fn gmem_map_iomem(&mut self, iomem: u64, gpa: u64, perms: u64) -> Result<(), u64> {
            self.answer(DoorEvent::GmemMapIoMem { iomem, gpa, perms }, ())
        }
        fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64> {
            self.answer(DoorEvent::GmemUnmap { gpa }, ())
        }
        fn dma_domain_create(&mut self, authority: u64) -> Result<u64, u64> {
            self.answer(DoorEvent::DmaDomainCreate { authority }, DOMAIN)
        }
        fn dma_map(
            &mut self,
            domain: u64,
            iova: u64,
            frame: u64,
            len: u64,
            _perms: u64,
        ) -> Result<(), u64> {
            self.answer(
                DoorEvent::DmaMap {
                    domain,
                    iova,
                    frame,
                    len,
                },
                (),
            )
        }
        fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
            self.answer(DoorEvent::DmaUnmap { domain, iova, len }, ())
        }
        fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.answer(DoorEvent::DmaAttach { domain, device }, ())
        }
        fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.answer(DoorEvent::DmaDetach { domain, device }, ())
        }
        fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
            self.answer(DoorEvent::DmaQuiesce { domain }, ())
        }
        fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
            self.answer(
                DoorEvent::InterruptBind {
                    irq,
                    notification,
                    badge,
                },
                (),
            )
        }
        fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
            self.answer(DoorEvent::IrqAck { irq }, ())
        }
        fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
            self.answer(DoorEvent::VmInject { vector }, ())
        }
        fn frame_free(&mut self, frame: u64) -> Result<(), u64> {
            self.answer(DoorEvent::FrameFree { frame }, ())
        }
        fn anchor_revoke(&mut self, anchor: u64) -> Result<(), u64> {
            self.answer(DoorEvent::AnchorRevoke { anchor }, ())
        }
    }

    fn set_of(pages: &[u64]) -> PageSet {
        let mut s = PageSet::new();
        for &p in pages {
            s.insert(p).unwrap();
        }
        s
    }

    /// The full-state input: attached, every set populated, anchor
    /// present. IoMem pages deliberately sort *above* the RAM pages —
    /// phase order must dominate address order.
    struct Full {
        dma: PageSet,
        iomem: PageSet,
        ram: PageSet,
        frames: [u64; 3],
    }

    impl Full {
        fn new() -> Self {
            Self {
                dma: set_of(&[0x400, 0x401, 0x402]),
                iomem: set_of(&[0xD0000, 0xD0001, 0xD0002, 0xD0003]),
                ram: set_of(&[0x400, 0x401, 0x402]),
                frames: [FRAME0, FRAME1, FRAME2],
            }
        }
        fn input(&self) -> TearInput<'_> {
            TearInput {
                domain: Some(DOMAIN),
                attached: true,
                device: DEVICE,
                dma: &self.dma,
                iomem: &self.iomem,
                ram: &self.ram,
                frames: &self.frames,
                anchor: Some(ANCHOR),
            }
        }
    }

    /// The pinned verbatim sequence for [`Full::new`]'s input.
    const FULL_STEPS: [Step; 16] = [
        Step::Quiesce { domain: DOMAIN },
        Step::Detach {
            domain: DOMAIN,
            device: DEVICE,
        },
        Step::DmaUnmap {
            domain: DOMAIN,
            iova: 0x400_000,
        },
        Step::DmaUnmap {
            domain: DOMAIN,
            iova: 0x401_000,
        },
        Step::DmaUnmap {
            domain: DOMAIN,
            iova: 0x402_000,
        },
        Step::GmemUnmap {
            gpa: 0xD000_0000,
            leaf: GmemLeaf::IoMem,
        },
        Step::GmemUnmap {
            gpa: 0xD000_1000,
            leaf: GmemLeaf::IoMem,
        },
        Step::GmemUnmap {
            gpa: 0xD000_2000,
            leaf: GmemLeaf::IoMem,
        },
        Step::GmemUnmap {
            gpa: 0xD000_3000,
            leaf: GmemLeaf::IoMem,
        },
        Step::GmemUnmap {
            gpa: 0x400_000,
            leaf: GmemLeaf::Ram,
        },
        Step::GmemUnmap {
            gpa: 0x401_000,
            leaf: GmemLeaf::Ram,
        },
        Step::GmemUnmap {
            gpa: 0x402_000,
            leaf: GmemLeaf::Ram,
        },
        Step::FrameFree { frame: FRAME0 },
        Step::FrameFree { frame: FRAME1 },
        Step::FrameFree { frame: FRAME2 },
        Step::AnchorRevoke { anchor: ANCHOR },
    ];

    // ── the verbatim sequence ────────────────────────────────────────

    /// `plan()` is a pure value — the door sees nothing until `run`.
    #[test]
    fn plan_is_pure() {
        let full = Full::new();
        let door = ScriptedDoor::new();
        // `plan` takes no door parameter — purity is by signature; the
        // ScriptedDoor stands beside it to show no call could log.
        let _ = teardown::plan(&full.input()).expect("plan builds");
        assert!(door.log.is_empty());
    }

    /// The verbatim order — asserted on the plan (pre-execution), on
    /// the syscall journal (observed), and on the order witness.
    #[test]
    fn teardown_verbatim_sequence() {
        let full = Full::new();
        let plan = teardown::plan(&full.input()).expect("plan builds");
        assert_eq!(
            plan.steps(),
            &FULL_STEPS[..],
            "QUIESCE → DETACH → DMA_UNMAP×3 → GMEM_UNMAP IoMem×4 → \
             GMEM_UNMAP RAM×3 → Frame free×3 → anchor revoke"
        );

        let mut door = ScriptedDoor::new();
        let mut book = PtBook::new();
        teardown::run(&mut door, &plan, Some(&mut book)).expect("teardown runs");

        // The syscall log, verbatim — the same order the plan named.
        let expect_doors = [
            DoorEvent::DmaQuiesce { domain: DOMAIN },
            DoorEvent::DmaDetach {
                domain: DOMAIN,
                device: DEVICE,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN,
                iova: 0x400_000,
                len: PAGE,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN,
                iova: 0x401_000,
                len: PAGE,
            },
            DoorEvent::DmaUnmap {
                domain: DOMAIN,
                iova: 0x402_000,
                len: PAGE,
            },
            DoorEvent::GmemUnmap { gpa: 0xD000_0000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_1000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_2000 },
            DoorEvent::GmemUnmap { gpa: 0xD000_3000 },
            DoorEvent::GmemUnmap { gpa: 0x400_000 },
            DoorEvent::GmemUnmap { gpa: 0x401_000 },
            DoorEvent::GmemUnmap { gpa: 0x402_000 },
            DoorEvent::FrameFree { frame: FRAME0 },
            DoorEvent::FrameFree { frame: FRAME1 },
            DoorEvent::FrameFree { frame: FRAME2 },
            DoorEvent::AnchorRevoke { anchor: ANCHOR },
        ];
        assert_eq!(&door.log[..], &expect_doors[..]);

        // The witness saw the same order — and proves IoMem-before-RAM
        // is phase order, not address order: the I addrs sort above
        // the R addrs yet every I precedes every R.
        let expect_witness: [(u8, u64); 14] = [
            (Phase::DmaUnmap as u8, 0x400_000),
            (Phase::DmaUnmap as u8, 0x401_000),
            (Phase::DmaUnmap as u8, 0x402_000),
            (Phase::GmemUnmapIoMem as u8, 0xD000_0000),
            (Phase::GmemUnmapIoMem as u8, 0xD000_1000),
            (Phase::GmemUnmapIoMem as u8, 0xD000_2000),
            (Phase::GmemUnmapIoMem as u8, 0xD000_3000),
            (Phase::GmemUnmapRam as u8, 0x400_000),
            (Phase::GmemUnmapRam as u8, 0x401_000),
            (Phase::GmemUnmapRam as u8, 0x402_000),
            (Phase::FrameFree as u8, FRAME0),
            (Phase::FrameFree as u8, FRAME1),
            (Phase::FrameFree as u8, FRAME2),
            (Phase::AnchorRevoke as u8, ANCHOR),
        ];
        assert_eq!(book.order_log(), &expect_witness[..]);

        // The §9 tail as positions: last IoMem < first RAM < first
        // free < revoke.
        let pos_of = |pred: fn(&Step) -> bool| -> usize {
            plan.steps().iter().position(pred).unwrap()
        };
        let last_iomem = plan
            .steps()
            .iter()
            .rposition(|s| matches!(s, Step::GmemUnmap { leaf: GmemLeaf::IoMem, .. }))
            .unwrap();
        assert!(last_iomem < pos_of(|s| matches!(s, Step::GmemUnmap { leaf: GmemLeaf::Ram, .. })));
        assert!(
            pos_of(|s| matches!(s, Step::GmemUnmap { leaf: GmemLeaf::Ram, .. }))
                < pos_of(|s| matches!(s, Step::FrameFree { .. }))
        );
        let last_frame = plan
            .steps()
            .iter()
            .rposition(|s| matches!(s, Step::FrameFree { .. }))
            .unwrap();
        assert!(last_frame < pos_of(|s| matches!(s, Step::AnchorRevoke { .. })));
    }

    /// The live T-run shape — the orderer fed the state the committed
    /// r32-4 stream implies (attach refused at P32-R9 → `attached`
    /// false; anchor init-owned → `None`) — must produce exactly the
    /// `steps=12` the serial marker pins, and the order the 32.6
    /// witness line records.
    #[test]
    fn live_run_shape_is_steps_12() {
        let dma = set_of(&[RAM_GPA0 >> 12, RAM_GPA1 >> 12]);
        let iomem = set_of(&[
            MIR_GPA0 >> 12,
            (MIR_GPA0 + 0x1000) >> 12,
            (MIR_GPA0 + 0x2000) >> 12,
            (MIR_GPA0 + 0x3000) >> 12,
        ]);
        let ram = set_of(&[RAM_GPA0 >> 12, RAM_GPA1 >> 12]);
        let frames = [FRAME0, FRAME1, FRAME2];
        let input = TearInput {
            domain: Some(DOMAIN),
            attached: false, // DMA_ATTACH_DEVICE refused (P32-R9)
            device: DEVICE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &frames,
            anchor: None, // init-owned — the choreo owns the revoke
        };
        let plan = teardown::plan(&input).expect("plan builds");
        assert_eq!(plan.steps().len(), 12, "the T marker `steps=12`");
        assert!(!plan
            .steps()
            .iter()
            .any(|s| matches!(s, Step::Detach { .. } | Step::AnchorRevoke { .. })));

        let mut door = ScriptedDoor::new();
        let mut book = PtBook::new();
        teardown::run(&mut door, &plan, Some(&mut book)).expect("teardown runs");
        assert_eq!(
            &door.log[..],
            &[
                DoorEvent::DmaQuiesce { domain: DOMAIN },
                DoorEvent::DmaUnmap { domain: DOMAIN, iova: RAM_GPA0, len: PAGE },
                DoorEvent::DmaUnmap { domain: DOMAIN, iova: RAM_GPA1, len: PAGE },
                DoorEvent::GmemUnmap { gpa: MIR_GPA0 },
                DoorEvent::GmemUnmap { gpa: MIR_GPA0 + 0x1000 },
                DoorEvent::GmemUnmap { gpa: MIR_GPA0 + 0x2000 },
                DoorEvent::GmemUnmap { gpa: MIR_GPA0 + 0x3000 },
                DoorEvent::GmemUnmap { gpa: RAM_GPA0 },
                DoorEvent::GmemUnmap { gpa: RAM_GPA1 },
                DoorEvent::FrameFree { frame: FRAME0 },
                DoorEvent::FrameFree { frame: FRAME1 },
                DoorEvent::FrameFree { frame: FRAME2 },
            ][..]
        );
        // The witness stream the 32.6 serial line echoes.
        let expect_witness: [(u8, u64); 11] = [
            (Phase::DmaUnmap as u8, RAM_GPA0),
            (Phase::DmaUnmap as u8, RAM_GPA1),
            (Phase::GmemUnmapIoMem as u8, MIR_GPA0),
            (Phase::GmemUnmapIoMem as u8, MIR_GPA0 + 0x1000),
            (Phase::GmemUnmapIoMem as u8, MIR_GPA0 + 0x2000),
            (Phase::GmemUnmapIoMem as u8, MIR_GPA0 + 0x3000),
            (Phase::GmemUnmapRam as u8, RAM_GPA0),
            (Phase::GmemUnmapRam as u8, RAM_GPA1),
            (Phase::FrameFree as u8, FRAME0),
            (Phase::FrameFree as u8, FRAME1),
            (Phase::FrameFree as u8, FRAME2),
        ];
        assert_eq!(book.order_log(), &expect_witness[..]);
    }

    /// Step → witness-phase mapping: the control legs (quiesce/detach)
    /// precede the unmap order entirely — they carry no phase.
    #[test]
    fn step_phase_mapping() {
        assert_eq!(Step::Quiesce { domain: 0 }.phase(), None);
        assert_eq!(
            Step::Detach {
                domain: 0,
                device: 0
            }
            .phase(),
            None
        );
        assert_eq!(
            Step::DmaUnmap {
                domain: 0,
                iova: 0
            }
            .phase(),
            Some(Phase::DmaUnmap)
        );
        assert_eq!(
            Step::GmemUnmap {
                gpa: 0,
                leaf: GmemLeaf::IoMem
            }
            .phase(),
            Some(Phase::GmemUnmapIoMem)
        );
        assert_eq!(
            Step::GmemUnmap {
                gpa: 0,
                leaf: GmemLeaf::Ram
            }
            .phase(),
            Some(Phase::GmemUnmapRam)
        );
        assert_eq!(
            Step::FrameFree { frame: 0 }.phase(),
            Some(Phase::FrameFree)
        );
        assert_eq!(
            Step::AnchorRevoke { anchor: 0 }.phase(),
            Some(Phase::AnchorRevoke)
        );
    }

    /// The witness floor is ordinal: the phase ranks are strictly the
    /// P32-R5 bound order.
    #[test]
    fn phase_rank_ascending() {
        assert!(Phase::DmaUnmap < Phase::GmemUnmapIoMem);
        assert!(Phase::GmemUnmapIoMem < Phase::GmemUnmapRam);
        assert!(Phase::GmemUnmapRam < Phase::FrameFree);
        assert!(Phase::FrameFree < Phase::AnchorRevoke);
    }

    // ── skip-on-absent ───────────────────────────────────────────────

    /// Fully-empty input plans to nothing and touches nothing.
    #[test]
    fn skip_all_absent() {
        let dma = PageSet::new();
        let iomem = PageSet::new();
        let ram = PageSet::new();
        let input = TearInput {
            domain: None,
            attached: false,
            device: DEVICE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[],
            anchor: None,
        };
        let plan = teardown::plan(&input).unwrap();
        assert!(plan.steps().is_empty());
        let mut door = ScriptedDoor::new();
        teardown::run(&mut door, &plan, None).unwrap();
        assert!(door.log.is_empty());
    }

    /// `attached` without a domain is dead state — the control legs
    /// nest inside the domain arm, so no QUIESCE and no DETACH are
    /// emitted; the unmap order still starts clean.
    #[test]
    fn attached_without_domain_emits_no_control_legs() {
        let dma = PageSet::new();
        let iomem = set_of(&[0xD0000]);
        let ram = set_of(&[0x500]);
        let frames = [FRAME0];
        let input = TearInput {
            domain: None,
            attached: true, // dead — no domain to detach from
            device: DEVICE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &frames,
            anchor: Some(ANCHOR),
        };
        let plan = teardown::plan(&input).unwrap();
        assert_eq!(
            plan.steps(),
            &[
                Step::GmemUnmap {
                    gpa: 0xD000_0000,
                    leaf: GmemLeaf::IoMem
                },
                Step::GmemUnmap {
                    gpa: 0x500_000,
                    leaf: GmemLeaf::Ram
                },
                Step::FrameFree { frame: FRAME0 },
                Step::AnchorRevoke { anchor: ANCHOR },
            ][..]
        );
    }

    /// An absent phase leaves no gap — the next phase simply starts.
    /// No IoMem: RAM unmaps follow DMA unmaps directly. No frames:
    /// revoke follows the last unmap. No anchor: the last free is the
    /// end.
    #[test]
    fn absent_phases_leave_no_gap() {
        // No iomem.
        let dma = set_of(&[0x400]);
        let iomem = PageSet::new();
        let ram = set_of(&[0x500]);
        let input = TearInput {
            domain: Some(DOMAIN),
            attached: false,
            device: DEVICE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[FRAME0],
            anchor: Some(ANCHOR),
        };
        let plan = teardown::plan(&input).unwrap();
        assert_eq!(
            plan.steps(),
            &[
                Step::Quiesce { domain: DOMAIN },
                Step::DmaUnmap {
                    domain: DOMAIN,
                    iova: 0x400_000
                },
                Step::GmemUnmap {
                    gpa: 0x500_000,
                    leaf: GmemLeaf::Ram
                },
                Step::FrameFree { frame: FRAME0 },
                Step::AnchorRevoke { anchor: ANCHOR },
            ][..],
            "no IoMem — RAM follows DMA directly"
        );

        // No frames and no anchor — the plan ends at the last unmap.
        let empty = PageSet::new();
        let input = TearInput {
            domain: None,
            attached: false,
            device: DEVICE,
            dma: &empty,
            iomem: &iomem,
            ram: &ram,
            frames: &[],
            anchor: None,
        };
        let plan = teardown::plan(&input).unwrap();
        assert_eq!(
            plan.steps(),
            &[Step::GmemUnmap {
                gpa: 0x500_000,
                leaf: GmemLeaf::Ram
            }][..]
        );
    }

    // ── partial states ───────────────────────────────────────────────

    /// Mapped but not attached — the P32-R9 refusal shape: DETACH is
    /// the only omitted leg; unmaps, frees, and the revoke still run.
    #[test]
    fn mapped_but_not_attached() {
        let dma = set_of(&[0x400, 0x401]);
        let iomem = set_of(&[0xD0000]);
        let ram = set_of(&[0x400, 0x401]);
        let input = TearInput {
            domain: Some(DOMAIN),
            attached: false,
            device: DEVICE,
            dma: &dma,
            iomem: &iomem,
            ram: &ram,
            frames: &[FRAME0],
            anchor: Some(ANCHOR),
        };
        let plan = teardown::plan(&input).unwrap();
        let steps = plan.steps();
        assert_eq!(steps[0], Step::Quiesce { domain: DOMAIN });
        assert_eq!(steps[1], Step::DmaUnmap { domain: DOMAIN, iova: 0x400_000 });
        assert!(!steps.iter().any(|s| matches!(s, Step::Detach { .. })));
        assert_eq!(
            steps[steps.len() - 1],
            Step::AnchorRevoke { anchor: ANCHOR }
        );
    }

    /// Attached but the quiesce refuses — the chain halts at index 0;
    /// DETACH never issues even though the state named it.
    #[test]
    fn attached_but_quiesce_refused() {
        let full = Full::new();
        let plan = teardown::plan(&full.input()).unwrap();
        let mut door = ScriptedDoor::armed(0, SYS_ERR_DMA_INVALID);
        let err = teardown::run(&mut door, &plan, None).unwrap_err();
        assert_eq!(
            err,
            TearError::Door {
                index: 0,
                step: Step::Quiesce { domain: DOMAIN },
                code: SYS_ERR_DMA_INVALID,
            }
        );
        assert_eq!(
            &door.log[..],
            &[DoorEvent::DmaQuiesce { domain: DOMAIN }][..],
            "the refused call is the last line — nothing proceeds"
        );
    }

    // ── halt-on-refusal ──────────────────────────────────────────────

    /// A refused step at *every* position stops the chain: the journal
    /// ends at the refused call and the error carries index + step +
    /// the verbatim door code.
    #[test]
    fn halt_on_refusal_every_leg() {
        let full = Full::new();
        let plan = teardown::plan(&full.input()).unwrap();
        let steps = plan.steps();
        for (index, &step) in steps.iter().enumerate() {
            let mut door = ScriptedDoor::armed(index, SYS_ERR_VM_DENIED);
            let err = teardown::run(&mut door, &plan, None).unwrap_err();
            assert_eq!(
                err,
                TearError::Door {
                    index,
                    step,
                    code: SYS_ERR_VM_DENIED,
                },
                "leg {index} must halt with verbatim step+code"
            );
            assert_eq!(
                door.log.len(),
                index + 1,
                "legs 0..{index} ran; the refused leg is the last line"
            );
        }
    }

    /// The witness runs before the door: a floor violation surfaces
    /// `TearError::Witness` and the violating call never reaches the
    /// log. (The control legs are unwitnessed — they do reach it.)
    #[test]
    fn witness_refusal_precedes_the_door() {
        let full = Full::new();
        let plan = teardown::plan(&full.input()).unwrap();
        let mut book = PtBook::new();
        book.note(Phase::AnchorRevoke, ANCHOR).unwrap(); // floor at top
        let mut door = ScriptedDoor::new();
        let err = teardown::run(&mut door, &plan, Some(&mut book)).unwrap_err();
        assert_eq!(
            err,
            TearError::Witness {
                index: 2, // first witnessed leg — after Quiesce+Detach
                step: Step::DmaUnmap {
                    domain: DOMAIN,
                    iova: 0x400_000
                },
                book: BookError::OutOfOrder {
                    phase: Phase::DmaUnmap,
                    floor: Phase::AnchorRevoke,
                    index: 1,
                },
            }
        );
        assert_eq!(
            &door.log[..],
            &[
                DoorEvent::DmaQuiesce { domain: DOMAIN },
                DoorEvent::DmaDetach {
                    domain: DOMAIN,
                    device: DEVICE
                },
            ][..],
            "the out-of-order unmap never reached the door"
        );
    }

    // ── capacity bound ───────────────────────────────────────────────

    /// `MAX_STEPS` is exact: quiesce+detach + 3 full page sets +
    /// 64 frames + revoke fills it to the step; one more frame leg
    /// overflows the plan (before any door runs).
    #[test]
    fn plan_capacity_is_exact() {
        let maxset = {
            let mut s = PageSet::new();
            for p in 0..PAGE_SET_CAP as u64 {
                s.insert(p).unwrap();
            }
            s
        };
        // Exact fit: 2 + 64*3 + 63 + 1 == MAX_STEPS.
        let frames_fit = [0u64; MAX_STEPS - 2 - PAGE_SET_CAP * 3 - 1];
        let input = TearInput {
            domain: Some(DOMAIN),
            attached: true,
            device: DEVICE,
            dma: &maxset,
            iomem: &maxset,
            ram: &maxset,
            frames: &frames_fit,
            anchor: Some(ANCHOR),
        };
        let plan = teardown::plan(&input).expect("exact-capacity plan fits");
        assert_eq!(plan.steps().len(), MAX_STEPS);

        // One leg past capacity → PlanOverflow, no door touched.
        let frames_over = [0u64; MAX_STEPS - 2 - PAGE_SET_CAP * 3];
        let input = TearInput {
            frames: &frames_over,
            ..input
        };
        assert_eq!(
            teardown::plan(&input).unwrap_err(),
            TearError::PlanOverflow
        );
    }
}
