//! Phase 36.8 (p36/8-corrective): the 36-rev REVISE dispositions —
//! M-36-1 ruling (a) installs the EOI-only stub gate `isr_253` at IDT
//! vector 253 (the parked sid-indexed attach IRTE's delivery vector,
//! `IRTE_ATTACH_VECTOR = 0xFD`), m-36-1 closes the `interrupt_msi_bind`
//! dedupe check-then-act with a recheck inside the insert hold,
//! m-36-2 lands as the named carries row (MSI authored pair = dead
//! letter), and n-36-3's stale pin labels are corrected in the ledger.
//!
//! Pins below, in contract order:
//!
//!   * **The vector-253 gate** — `isr_no_error!(isr_253, 253)` stub
//!     seated between the IPI cluster's 252/254 stubs, `set(253, ..)`
//!     inside `init()` between the two neighbours (the structural
//!     "gate installed after IDT init" pin — the same mechanism the
//!     152..167 MSI band pin uses), and the `253 =>` dispatch arm:
//!     one-shot `PARKED_IRTE_DELIVERY_LOGGED` → `parked-irte delivery
//!     observed` journal → LAPIC EOI → return. Never `panic`, never
//!     `halt_loop`, never `unhandled`.
//!   * **The delivered vector** — `intel_ir.rs` `IRTE_ATTACH_VECTOR`
//!     is `0xFD` (253) and `intel_vtd.rs`'s parked-entry program
//!     writes it — the gate's arm covers exactly what the parked
//!     IRTE delivers (DQ-25-8's design stays: delivery inert-by-design,
//!     not absent).
//!   * **m-36-1 dedupe recheck** — inside `interrupt_msi_bind`'s
//!     second `BOUND_INTERRUPTS.lock()` hold (post-`msi_bind_route`,
//!     pre-insert): the same `(claim, table_index)` predicate, then
//!     the late-refusal unwind (`release_msi_route` + vector free +
//!     `Invalid`) before any slot write.
//!   * **Behavioral** — a second bind on the same (claim, index)
//!     stays deduped end-to-end: `Invalid`, no second vector minted,
//!     registry still carries exactly one binding.
//!   * **m-36-2 + ledger** — the named carry row in `PLAN-PHASE36.md`,
//!     the corrected n-36-3 pin labels, and the `| 36.8 |` ledger row
//!     appended at END (after `| 36-rev |`, before `## Sign-off`).
//!   * **TCG leg** — `msi_vblk_parked_probe` composes `index = own
//!     sid` (sid = `device_id >> 8`), writes it through the claim's
//!     IoMem window, binds `queue_msix_vector=1` via the virtio
//!     common-cfg window, and doorbells; the runner pins `parked
//!     probe` in the VMM chain and greps `parked-irte delivery
//!     observed` verbatim + counted (QEMU TCG delivery posture is
//!     the emulated truth, never a pin).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, MsiBindError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::syscall::{BOUND_INTERRUPTS, MSI_VECTOR_BASE, MSI_VECTOR_TOP};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (r36_3's claim convention — the dedupe pin needs a
    //    live bind to re-bind against) ────────────────────────────

    /// The MSI-capable claimed endpoint.
    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);

    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    /// Bare records mint plan = [DeviceHandle] at base+0.
    const HANDLE_BARE: u64 = 0;

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    /// plat-wire: the record's MSI-X declaration must carry covering
    /// cap-header evidence — the door's kind check consumes it (a
    /// declaration without evidence mints nothing).
    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: None,
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    /// A covering Intel unit — IR armed, IR table installed, a
    /// non-empty door-visible band tail.
    fn install_covering_unit() {
        crate::iommu::test_reset_iommu_manager();
        let mut unit =
            IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40]).expect("ir state");
        unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
            base: PhysAddr::new(0xDEAD_0000),
            size_sel: 7,
        });
        unit.irte_band = crate::iommu::intel_ir::IrteBand::new(0xFC, 0x100);
        crate::iommu::test_install_iommu_unit(unit);
    }

    // Re-aim (orch4-triage): 4d0bd03ab (w25-fix-pci-config F-PCI) made the MSI bind
    // door validate the table index against the function's declared vector count,
    // read through the ECAM door; seed that config space like r36_3.rs.
    const ECAM_BASE: u64 = 0xE000_0000;

    fn seed_msi_caps(bdf: (u8, u8, u8)) {
        let mut shadow = crate::pci::ecam::ECAM_TEST_SHADOW.lock();
        let phys = ECAM_BASE + ((bdf.1 as u64) << 15) + ((bdf.2 as u64) << 12) + 0xB0;
        // MSI-X table size 3 -> 4 vectors.
        shadow.push((phys, 3u32 << 16)).expect("shadow slot");
    }

    fn install_door_mcfg() {
        let mut entries = heapless::Vec::new();
        entries
            .push(crate::acpi::mcfg::McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("one mcfg entry");
        crate::pci::ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// The shared-state surface the pin mutates — reset on entry/exit.
    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            install_door_mcfg();
            crate::pci::ecam::ECAM_TEST_SHADOW.lock().clear();
            seed_msi_caps(MSI_BDF);
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            crate::pci::ecam::ECAM_TEST_SHADOW.lock().clear();
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Caller (SystemManager) root + the claim's target (Minimal) root;
    /// the door runs AS the target root — `owner_of` packs it.
    fn claim_space() -> (Box<CapabilitySpace>, u64, Capability, u64, ObjectHandle) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, root, caller_cap, target, target_handle)
    }

    /// Drive the real `device_claim` on `bdf` — the handle lands in
    /// the target root (bare record → plan = [DeviceHandle]).
    fn claim(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        bdf: (u8, u8, u8),
        base_slot: u64,
        anchor_slot: u64,
    ) -> u32 {
        let claim_gen = space
            .device_claim(
                caller_cap,
                claim_target(bdf),
                TARGET_CPTR,
                base_slot,
                0,
                anchor_slot,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&dev(bdf)),
            Some(ClaimRecordState::Live),
            "claim must publish a live record"
        );
        claim_gen
    }

    fn install_notification(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_create_notification(root, slot)
            .expect("notification install");
    }

    fn bind(
        space: &mut CapabilitySpace,
        target_handle: ObjectHandle,
        handle_slot: u64,
        notif_slot: u64,
        out_slot: u64,
        table_index: u64,
    ) -> Result<crate::cap::space::MsiBindOutcome, MsiBindError> {
        space.interrupt_msi_bind(
            target_handle,
            handle_slot,
            table_index,
            notif_slot,
            0xABCD,
            out_slot,
        )
    }

    // ── M-36-1: the vector-253 gate ──────────────────────────────

    /// The structural pin the ruling names: vector 253 has a gate
    /// installed after IDT init — the stub exists, `set(253, ..)`
    /// runs inside `init()` seated between the IPI cluster's
    /// neighbours, and the dispatch arm exists between theirs.
    /// (The IDT table contents are host-inspectable through the
    /// source the same way the 152..167 MSI band is pinned.)
    #[test]
    fn r36_8_parked_irte_gate_installed() {
        let idt = read_anchor("kernel/src/arch/x86_64/idt.rs");
        for needle in [
            "static PARKED_IRTE_DELIVERY_LOGGED: AtomicBool = AtomicBool::new(false)",
            "isr_no_error!(isr_253, 253);",
            "set(253, isr_253, 0);",
            "253 => {",
        ] {
            assert!(idt.contains(needle), "idt.rs missing `{needle}`");
        }
        // Stub order — 253 seated between the IPI cluster's pair.
        let s252 = idt.find("isr_no_error!(isr_252, 252);").expect("isr_252 stub");
        let s253 = idt.find("isr_no_error!(isr_253, 253);").expect("isr_253 stub");
        let s254 = idt.find("isr_no_error!(isr_254, 254);").expect("isr_254 stub");
        assert!(s252 < s253 && s253 < s254, "253 stub must sit between 252/254");
        // Install order — the gate lands inside `init()`.
        let g252 = idt.find("set(252, isr_252, 0);").expect("set(252)");
        let g253 = idt.find("set(253, isr_253, 0);").expect("set(253)");
        let g254 = idt.find("set(254, isr_254, 0);").expect("set(254)");
        assert!(g252 < g253 && g253 < g254, "set(253) must sit between set(252)/set(254)");
        // Dispatch order — the arm between its neighbours, before the
        // `unhandled` fallthrough.
        let d252 = idt.find("252 => {").expect("252 arm");
        let d253 = idt.find("253 => {").expect("253 arm");
        let d254 = idt.find("254 => {").expect("254 arm");
        assert!(d252 < d253 && d253 < d254, "253 arm must sit between 252/254");
        assert!(
            idt[d254..].contains("_ => unhandled_interrupt(frame)"),
            "the unhandled fallthrough must trail the IPI cluster"
        );
    }

    /// The arm itself: a one-shot journal + LAPIC EOI + return —
    /// never a panic, never a halt-loop, never the unhandled path.
    /// (`interrupts.rs`'s ungated-vector delivery was the defect —
    /// this arm is the inert-by-design answer.)
    #[test]
    fn r36_8_parked_delivery_arm_inert_by_design() {
        let idt = read_anchor("kernel/src/arch/x86_64/idt.rs");
        let d253 = idt.find("253 => {").expect("253 arm");
        let d254 = idt.find("254 => {").expect("254 arm");
        let arm = &idt[d253..d254];
        for needle in [
            "PARKED_IRTE_DELIVERY_LOGGED",
            "compare_exchange(false, true",
            "parked-irte delivery observed",
            "lapic.add(0xB0 / 4).write_volatile(0)",
        ] {
            assert!(arm.contains(needle), "253 arm missing `{needle}`");
        }
        // Call-form bans (the arm's own comment uses `halt` as a
        // word — the ban is on the call sites, not the vocabulary).
        for banned in [
            "panic!(",
            "halt_loop",
            "unhandled_interrupt(",
            "breakpoint",
            "int3",
        ] {
            assert!(
                !arm.contains(banned),
                "253 arm must be EOI-only — found `{banned}`"
            );
        }
    }

    /// The delivered vector: the parked sid-indexed attach IRTE's
    /// payload names 253 — the gate's arm covers exactly the vector
    /// the parked entry delivers.
    #[test]
    fn r36_8_parked_irte_delivers_the_gated_vector() {
        let ir = read_anchor("kernel/src/iommu/intel_ir.rs");
        assert!(
            ir.contains("pub const IRTE_ATTACH_VECTOR: u8 = 0xFD;"),
            "intel_ir.rs must pin IRTE_ATTACH_VECTOR = 0xFD (253)"
        );
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "encode_irte_fixed(sid, IRTE_ATTACH_VECTOR, IRTE_ATTACH_DEST)",
            "IRTE_ATTACH_VECTOR",
            "IRTE_ATTACH_DEST",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing `{needle}`");
        }
    }

    // ── m-36-1: dedupe check-then-act ────────────────────────────

    /// The structural pin: the (claim, table_index) predicate is
    /// re-evaluated inside the same lock hold that inserts — the
    /// pre-route check is not atomic with the insert, so the recheck
    /// must sit strictly after the post-route lock take and before
    /// the first-slot-write loop, unwinding through `release_msi_route`
    /// + `msi_vector_free` on a late hit.
    #[test]
    fn r36_8_msi_bind_recheck_inside_insert_hold() {
        let src = read_anchor("kernel/src/cap/space.rs");
        let fstart = src
            .find("pub(crate) fn interrupt_msi_bind")
            .expect("interrupt_msi_bind missing");
        let fend = src[fstart..]
            .find("Mint: singleton encoding")
            .map(|p| fstart + p)
            .expect("function body truncated");
        let f = &src[fstart..fend];
        let first_check = f
            .find("// Dedupe on (claim, table_index):")
            .expect("pre-route dedupe missing");
        let route = f
            .find("let route = match crate::iommu::msi_bind_route(")
            .expect("msi_bind_route missing");
        let relock = f[route..]
            .find("let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();")
            .map(|p| route + p)
            .expect("insert-hold lock missing");
        let recheck = f[relock..]
            .find("let duplicate = registry.iter().flatten().any(|bound| {")
            .map(|p| relock + p)
            .expect("insert-hold recheck missing");
        let unwind = f[recheck..]
            .find("crate::iommu::release_msi_route(&route);")
            .map(|p| recheck + p)
            .expect("late-refusal unwind missing");
        let insert = f[unwind..]
            .find("let mut placed = false;")
            .map(|p| unwind + p)
            .expect("insert loop missing");
        assert!(
            first_check < route && route < relock && relock < recheck && recheck < unwind && unwind < insert,
            "m-36-1 ordering: dedupe → route → relock → recheck → unwind → insert"
        );
        // The refusal shape is the same `Invalid` the pre-route check
        // reports — the race must not invent a new verdict.
        assert_eq!(
            f.matches("MSI table index is already bound under this claim").count(),
            2,
            "both dedupe sites must refuse with the same verdict"
        );
    }

    /// Behavioral: a second bind on the same (claim, table_index)
    /// stays deduped end-to-end — `Invalid`, no second vector minted,
    /// the registry still carries exactly one binding.
    #[test]
    fn r36_8_second_bind_same_index_deduped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        install_covering_unit();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        let handle_slot = BASE_SLOT + HANDLE_BARE;

        let first = bind(&mut space, target_handle, handle_slot, NOTIF_SLOT, OUT_SLOT, 2)
            .expect("first bind mints");
        assert_eq!(first.vector, MSI_VECTOR_BASE);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);
        assert_eq!(
            BOUND_INTERRUPTS.lock().iter().flatten().count(),
            1,
            "exactly one binding after the first mint"
        );

        // The racing second bind — same claim, same index, fresh
        // out_slot. Deduped: Invalid, vector set unchanged, registry
        // unchanged.
        let err = bind(
            &mut space,
            target_handle,
            handle_slot,
            NOTIF_SLOT,
            OUT_SLOT + 1,
            2,
        )
        .expect_err("duplicate table index refuses");
        assert!(matches!(err, MsiBindError::Invalid(_)));
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);
        let registry = BOUND_INTERRUPTS.lock();
        let entries: Vec<_> = registry.iter().flatten().collect();
        assert_eq!(entries.len(), 1, "the dup must not alias a second slot");
        assert_eq!(entries[0].irq, MSI_VECTOR_BASE);
        assert_eq!(entries[0].msi.map(|r| r.table_index), Some(2));
    }

    // ── m-36-2 + notes + ledger ──────────────────────────────────

    /// m-36-2's record: the named carry row sits in the plan's
    /// carries table between `## Carries` and `## Design questions`.
    #[test]
    fn r36_8_msi_authored_pair_carry_row() {
        let plan = read_anchor("PLAN-PHASE36.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE36.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");
        for needle in [
            "MSI(0x05) delivery path — dead letter until a device requires it; MSI-X path is the armed one",
            "36-rev (m-36-2)",
            "**Carried — 36.8**",
        ] {
            assert!(carries.contains(needle), "carries table missing `{needle}`");
        }
    }

    /// n-36-3 landed: the ledger's stale pin labels corrected —
    /// `r36_4` carries 8 `#[test]`s (was ×7), `r36_7` carries 7
    /// (was ×6).
    #[test]
    fn r36_8_notes_pin_labels_current() {
        let plan = read_anchor("PLAN-PHASE36.md");
        for needle in ["Host pins `r36_4` ×8", "Host pins `r36_7` ×7"] {
            assert!(plan.contains(needle), "ledger missing `{needle}`");
        }
        for stale in ["Host pins `r36_4` ×7", "Host pins `r36_7` ×6"] {
            assert!(
                !plan.contains(stale),
                "stale pin label still present: `{stale}`"
            );
        }
    }

    /// The `| 36.8 |` row lands at END of `## Ledger` — after the
    /// `| 36-rev |` row, before `## Sign-off`.
    #[test]
    fn r36_8_ledger_row_appended_at_end() {
        let plan = read_anchor("PLAN-PHASE36.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE36.md missing the ledger section");
        let irev = ledger.find("| 36-rev |").expect("missing the 36-rev row");
        let i8 = ledger.find("| 36.8 |").expect("missing the 36.8 row");
        let sign = ledger.find("## Sign-off").expect("ledger missing Sign-off tail");
        assert!(irev < i8, "36.8 must land after 36-rev — append at END");
        assert!(i8 < sign, "36.8 row must precede Sign-off");
        for needle in ["isr_253", "m-36-1", "`phase36 36.8:`", "r36-8-corrective.cmd.txt", "r36_8"] {
            assert!(ledger.contains(needle), "36.8 ledger row missing `{needle}`");
        }
    }

    // ── M-36-1 TCG leg ───────────────────────────────────────────

    /// The scriptable trigger the ruling conditioned on: the vmm's
    /// MSI-X table-write path writes `index = own sid` — the parked
    /// probe composes the remappable address itself (`0xFEE` head +
    /// format bit + `index = device_id >> 8`), binds queue 0 to
    /// entry 1 through the virtio common-cfg window (the write the
    /// authored arc never made), overwrites the entry, and doorbells.
    #[test]
    fn r36_8_tcg_leg_scripts_the_parked_trigger() {
        let leg = read_anchor("vmm_smoke/src/pt_leg.rs");
        for needle in [
            "fn msi_vblk_parked_probe(",
            "let sid = ((v.device_id >> 8) & 0xFFFF) as u16;",
            "0xFEE0_0000u32 | (((sid as u32) & 0x7FFF) << 5) | (1 << 4)",
            "PT_MSIX_CFG_VADDR",
            "((cfg + 0x1A) as *mut u16).write_volatile(1)",
            "pt msi vblk parked probe sid=",
            "pt msi vblk parked table[1] wrote",
            "pt msi vblk parked doorbell",
            "virtio_notify(handle, 0)",
        ] {
            assert!(leg.contains(needle), "pt_leg.rs missing `{needle}`");
        }
        // The probe runs only inside the intremap=1 bind-Ok arm,
        // after the authored doorbell — it never disturbs the
        // authored leg's markers.
        let doorbell = leg
            .find("[vmm_smoke] pt msi vblk doorbell")
            .expect("authored doorbell print missing");
        let probe = leg
            .find("msi_vblk_parked_probe(&v, handle, msix_cap);")
            .expect("probe call site missing");
        assert!(doorbell < probe, "probe must run after the authored doorbell");

        let runner = read_anchor("tools/run-r36-4-vmmmsi.sh");
        for needle in [
            "\"[vmm_smoke] pt msi vblk parked probe\"",
            "parked-irte delivery observed",
            "parked_irte_delivery_count",
            "parked_irte_multi_journal",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }
}
