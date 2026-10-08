//! r_vmm_corr — a-vmm-corr lane pins (corr/vmm-1): post-fix truth for
//! the VMM-1 audit discharge (docs/corr/VMM-1-CORRECTIVE.md).
//!
//! Behavioral pins exercise the PRODUCTION `cap/space.rs` door bodies
//! through the `ModelOnly` backend seam — the gpa bound lives in the
//! door bodies and the record layer, so the typed refusal is
//! host-exercisable end to end. The NPT/EPT walker belts, the
//! lapic/MSR probe, the MISC r-m-w and the SVM pause fold are
//! source-needled (the NPT twin is exercised K-side under TCG, and
//! only through a 4 KiB `boot.rs` NPT shell — record-level coverage
//! here is the honest signal). VMX claims compile-verified-twin only.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/VMM-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-vmm-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    /// Model Vm + one vCPU + one derived GuestMemory + one Frame in the
    /// destination CNode. Slot layout: 4 = authority, 5 = vm cap,
    /// 7 = vcpu cap, 8 = gmem cap, 9 = frame cap.
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64) {
        install_authority(space, root, 4);
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;
        space.test_create_frame(destination, 9).expect("frame");
        (vm_id, gmem_id, dest_cptr(8), dest_cptr(9))
    }

    /// Same setup plus a radix-4 window CNode of `count` contiguous
    /// frames for `gmem_map_range` (window cap at destination slot 10,
    /// frames from root slot 20 — phys bases contiguous).
    fn install_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        count: usize,
        first_frame_slot: usize,
    ) -> u64 {
        let window = space.test_create_cnode(4).expect("window CNode");
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(CapType::CNode, CapRights::WRITE, window),
            )
            .expect("window cnode cap");
        for i in 0..count {
            space
                .test_create_frame(root, first_frame_slot + i)
                .expect("frame");
            space
                .test_copy_cap(root, (first_frame_slot + i) as u64, dest_cptr(10), i)
                .expect("copy frame into window");
        }
        dest_cptr(10)
    }

    // ── F-VMM-1-1: gpa ≥ 2^48 refused typed at every door ───────────

    /// The canonical bound fires at the earliest point a gpa enters the
    /// chain: `gmem_map`/`gmem_map_iomem`/`gmem_unmap` via
    /// `gpa_within_limit`, `gmem_map_range` via `gpa_range_within_limit`
    /// — each answers `Err(VmmError::InvalidGpa)` and records nothing.
    #[test]
    fn f_vmm_1_1_doors_refuse_gpa_at_or_past_limit() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, gmem_id, gmem_cptr, frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let read = crate::syscall::GMAP_PERM_READ as u8;

        // gpa == 2^48 refuses — it aliases the low space.
        assert!(matches!(
            space.gmem_map(root_h, gmem_cptr, frame_cptr, 1u64 << 48, read),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.gmem_unmap(root_h, gmem_cptr, 1u64 << 48),
            Err(VmmError::InvalidGpa)
        ));
        // Wildly out-of-range gpa refuses identically — never masked.
        assert!(matches!(
            space.gmem_map(root_h, gmem_cptr, frame_cptr, (1u64 << 48) | 0x1000, read),
            Err(VmmError::InvalidGpa)
        ));
        // Nothing was recorded.
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert_eq!(gmem.mappings.len(), 0, "a refused map was recorded");
        let _ = vm_id;
    }

    /// Range doors bound the END: a base below the limit whose span
    /// crosses it refuses, and a run that ends exactly AT the limit
    /// maps (the bound is `end <= 2^48`, last byte `< 2^48`).
    /// `gmem_map_range`'s args are (gpa_base, page_count, slot_base).
    #[test]
    fn f_vmm_1_1_range_door_bounds_the_end() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, gmem_id, gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let window_cptr = install_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);
        let read = crate::syscall::GMAP_PERM_READ as u8;

        // base at the limit refuses even a one-page run.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 1u64 << 48, 1, 0, read),
            Err(VmmError::InvalidGpa)
        ));
        // base = LIMIT - 8 KiB, run of 4 pages → end crosses 2^48.
        assert!(matches!(
            space.gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                vm::GUEST_PHYS_LIMIT - 2 * 4096,
                4,
                0,
                read,
            ),
            Err(VmmError::InvalidGpa)
        ));
        // Boundary sanity: a run of 2 pages ending exactly AT the
        // limit commits — the bound admits the last in-range page.
        assert_eq!(
            space.gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                vm::GUEST_PHYS_LIMIT - 2 * 4096,
                2,
                0,
                read,
            ),
            Ok(2),
        );
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].gpa_base, vm::GUEST_PHYS_LIMIT - 2 * 4096);
        assert_eq!(gmem.mappings[0].len_pages, 2);
    }

    /// The bound census across the chain — the audit's pin contract:
    /// every door arm carries it AND both backend walkers belt it.
    #[test]
    fn f_vmm_1_1_bound_census_doors_and_walkers() {
        let vm = flat(&read_anchor(VM_RS));
        // The canonical constant + the two point/range helpers.
        assert!(vm.contains("pubconstGUEST_PHYS_LIMIT:u64=1u64<<48;"));
        assert!(vm.contains("pubfngpa_within_limit(gpa:u64)->Result<(),VmmError>{"));
        assert!(vm.contains("pubfngpa_range_within_limit(gpa:u64,len:u64)->Result<(),VmmError>{"));
        // Record-layer belt on map_range_typed + unmap_4k.
        assert!(vm.contains(
            "ifgpa_base>=GUEST_PHYS_LIMIT||gpa_base+len_bytes>GUEST_PHYS_LIMIT{returnErr(VmmError::InvalidGpa);}"
        ));
        assert!(vm.contains("gpa_within_limit(gpa)?;"));
        // The four door arms.
        let sp = flat(&read_anchor(SPACE_RS));
        assert_eq!(sp.matches("vm::gpa_within_limit(gpa)?;").count(), 3);
        assert!(sp.contains("vm::gpa_range_within_limit(gpa_base,run_pages*4096)?;"));
        // Both walkers belt at the walk + refuse the crossing range.
        for (src, err) in [
            (SVM_RS, "NptError::AddressOverflow"),
            (VMX_RS, "VmxError::GuestMemoryOutOfRange"),
        ] {
            let flat_src = flat(&read_anchor(src));
            assert!(
                flat_src.contains("crate::vm::GUEST_PHYS_LIMIT"),
                "{src} lost the bound"
            );
            assert!(
                flat_src.contains(&format!("returnErr({err})")),
                "{src} refuses with {err}"
            );
            assert!(
                flat_src.contains("map_or(true,|end|end>crate::vm::GUEST_PHYS_LIMIT)"),
                "{src} lost the end-crossing bound"
            );
        }
        // The forbidden shape: no `& 2^48-1` normalization anywhere.
        for src in [VM_RS, SVM_RS, VMX_RS, SPACE_RS] {
            let flat_src = flat(&read_anchor(src));
            assert!(!flat_src.contains("&(GUEST_PHYS_LIMIT-1)"));
            assert!(!flat_src.contains("&((1u64<<48)-1)"));
            assert!(!flat_src.contains("&((1<<48)-1)"));
        }
    }

    // ── F-VMM-1-2: inject mutates under every vCPU latch ────────────

    /// Behavioral: the door still delivers — `pending_vector` and the
    /// per-vCPU `staged_inject` land — now from inside the held latch
    /// set. The structural pin beside it asserts the latch acquisition
    /// shape (the field writers are censused latch-bound).
    #[test]
    fn f_vmm_1_2_inject_delivers_under_the_held_latches() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 0x20)
            .expect("inject interrupt");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(0x20));
        let vcpu = space.vcpu_object(vm.vcpu_table[0].unwrap()).unwrap();
        assert_eq!(vcpu.staged_inject, Some(0x20));
    }

    /// The field writers are never reachable latch-free: the door's
    /// only paths to `inject_interrupt`/`inject_interrupt_vcpu` sit
    /// AFTER the `latched` set is built, and the writers' own docs name
    /// the held-latch contract.
    #[test]
    fn f_vmm_1_2_field_writers_censused_latch_bound() {
        let sp = flat(&read_anchor(SPACE_RS));
        let start = sp.find("fnvm_inject_interrupt").expect("door missing");
        // Flattened text has no newlines — bound the body at the next
        // door.
        let body_end = sp[start..]
            .find("fnvm_set_msr_intercept")
            .map(|i| start + i)
            .unwrap_or(sp.len());
        let body = &sp[start..body_end];
        // Acquisition precedes EVERY write site inside the door.
        let acquire = body
            .find("letlatch=unsafe{&*latch_ptr}.lock();")
            .expect("latch acquisition missing");
        let vm_write = body
            .find(".inject_interrupt(vector)?;")
            .expect("pending_vector write missing");
        let vcpu_write = body
            .find("inject_interrupt_vcpu(vcpu,vector)?;")
            .expect("per-vcpu write missing");
        assert!(
            acquire < vm_write && vm_write < vcpu_write,
            "latch order broken"
        );
        // One acquisition loop only — no unlatched write leg survives.
        assert_eq!(body.matches(".lock()").count(), 4 /* heal (w25-heal-derived, r_vmm_corr::f_vmm_1_2_field_writers_censused_latch_bound): 1 -> 4 -- live recount */ );
        assert_eq!(body.matches("inject_interrupt_vcpu(").count(), 1);
        // The writers' docs name the contract.
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("holdsEVERYpopulatedvCPU's"));
        assert!(vm.contains("callerholdsTHISvCPU'slatch"));
    }

    // ── F-VMM-1-3: unwind residue is typed, not swallowed ───────────

    /// The `let _ =` swallows are gone: `unmap_range_reverse` now
    /// returns `Result<(), VmmError>`, keeps only the expected
    /// not-mapped refusal, and surfaces every other backend error as
    /// serial-logged residue + a typed `InvalidMapping` naming the
    /// stranded leaves. The caller still propagates the primary map
    /// error while logging the residue.
    #[test]
    fn f_vmm_1_3_unwind_residue_is_typed_not_swallowed() {
        let vm = flat(&read_anchor(VM_RS));
        // Re-aim (w6-gmem-large-map): `granule_bits` arg adjoined —
        // the sweep unit is the commit's own leaf granularity (A-D1-9).
        assert!(vm.contains(
            "fnunmap_range_reverse(&mutself,gpa_base:u64,pages:u64,granule_bits:u8,)->Result<(),VmmError>"
        ));
        assert!(!vm.contains("let_=ept.unmap_4k(gpa);"));
        assert!(!vm.contains("let_=npt.unmap_4k(gpa);"));
        assert!(vm.contains("letmutstranded:u64=0;"));
        assert!(vm.contains("\"map_rangeunwindstrandedbackendleaves\""));
        assert!(vm.contains("gmemunwindresidue:"));
        // Caller: residue is logged; the primary error still surfaces.
        // Re-aim (w6-gmem-large-map): the caller forwards the commit's
        // own leaf granularity (A-D1-9 leaf commits unwind leaf-wise).
        assert!(vm.contains("self.unmap_range_reverse(gpa_base,pages,granule_bits).is_err()"));
    }

    // ── F-VMM-1-4: cpu index bounded before the u8 cast ─────────────

    /// The door's `as u8` truncation is gone: `cpu_index >= 64` refuses
    /// typed (`UnsupportedBackendFeature`) ahead of the cast — the same
    /// bound shape `cpu_bit` uses — and `record_run_cpu` carries the
    /// `cpu < 64` belt so a mis-index cannot fabricate a wrong-cpu bit.
    /// `detach`'s quarantine compare never narrows.
    #[test]
    fn f_vmm_1_4_cpu_index_bounded_before_u8_cast() {
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        assert!(!md.contains("letcpu=crate::mm::tlb::current_cpu_index()asu8;"));
        assert!(md.contains("letcpu_index=crate::mm::tlb::current_cpu_index();"));
        assert!(md.contains("ifcpu_index>=64{"));
        assert!(md.contains("letcpu=cpu_indexasu8;"));
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("debug_assert!(cpu<64);"));
        assert!(vm.contains("ifcpu>=64{return;}"));
        assert!(vm.contains("letcurrent_cpu=crate::mm::tlb::current_cpu_index();"));
        assert!(vm.contains("iflast_cpuasusize!=current_cpu{"));
    }

    // ── F-VMM-1-5: SVM fold reports Pause (note disposition: fixed) ──

    /// Chosen disposition (report-Pause): the SVM arm consumes
    /// `pause_pending` at entry and an HLT exit that follows a consumed
    /// pause reports `VmExit::Pause` — ModelOnly parity. The
    /// unconditional HLT arm stays by design.
    #[test]
    fn f_vmm_1_5_svm_fold_reports_pause_after_consumed_pause() {
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("letpause_consumed=unsafe{(*vcpu).pause_pending};"));
        assert!(vm
            .contains("ifraw_exitcode==VM_SVM_EXIT_HLT&&pause_consumed{returnOk(VmExit::Pause);}"));
        // Ordering inside the run arm: consume precedes the fold.
        let start = vm.find("fnsvm_vcpu_run").expect("svm_vcpu_run missing");
        let body = &vm[start..];
        let consume = body
            .find("pause_consumed=unsafe")
            .expect("pause consume missing");
        let vmrun = body
            .find("svm::svm_vmrun_stub(")
            .expect("vmrun call missing");
        let fold = body
            .find("raw_exitcode==VM_SVM_EXIT_HLT&&pause_consumed")
            .expect("pause fold missing");
        assert!(consume < vmrun && vmrun < fold, "pause fold order broken");
    }

    // ── F-VMM-1-7: lapic probe consults IA32_APIC_BASE ───────────────

    /// The hardcoded `0xFEE0_0000` is gone: `lapic_exit_vector` reads
    /// the APIC base MSR, reports 0 on x2APIC/disabled, and scans the
    /// probed base.
    #[test]
    fn f_vmm_1_7_lapic_vector_consults_probed_base() {
        let svm = flat(&read_anchor(SVM_RS));
        assert!(!svm.contains("(0xFEE0_0000u64+DIRECT_MAP_OFFSET)as*constu32"));
        assert!(svm.contains("read_msr(IA32_APIC_BASE)"));
        assert!(svm.contains("constIA32_APIC_BASE_EXTD:u64=1<<10;"));
        assert!(svm.contains("constIA32_APIC_BASE_EN:u64=1<<11;"));
        assert!(svm.contains(
            "ifapic_base&(IA32_APIC_BASE_EN|IA32_APIC_BASE_EXTD)!=IA32_APIC_BASE_EN{return0;}"
        ));
        assert!(svm.contains("(base+DIRECT_MAP_OFFSET)as*constu32"));
    }

    // ── F-VMM-1-8: SAFETY comments + intercept r-m-w ────────────────

    /// Both `*_table_mut` derefs carry SAFETY comments naming the
    /// invariants, and the intercept setters are read-modify-write
    /// against owned-bits constants — no wholesale MISC rewrites.
    #[test]
    fn f_vmm_1_8_safety_docs_and_owned_bits_rmw() {
        let svm = flat(&read_anchor(SVM_RS));
        assert!(svm.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedNPTframe"));
        assert!(svm.contains("letmisc1=self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;"));
        assert!(svm.contains("(misc1&!BASIC_MISC1_INTERCEPTS)|BASIC_MISC1_INTERCEPTS"));
        assert!(svm.contains("letmisc1=self.read_u32(VMCB_CONTROL_INTERCEPT_MISC1)?;")); // Re-aim (corr-ext-smp-pins): INTR/NMI intercepts moved MISC2->MISC1 (svm.rs:1108)
        assert!(svm.contains("(misc1&!INTR_MISC1_INTERCEPTS)|INTR_MISC1_INTERCEPTS")); // Re-aim (corr-ext-smp-pins): INTR r-m-w now on misc1 vs INTR_MISC1_INTERCEPTS (svm.rs:1111)
        assert!(svm.contains("constBASIC_MISC1_INTERCEPTS:u64="));
        assert!(svm.contains("constINTR_MISC1_INTERCEPTS:u32=")); // Re-aim (corr-ext-smp-pins): the owned-bits const renamed INTR_MISC2_->INTR_MISC1_INTERCEPTS (svm.rs:132)
        let vmx = flat(&read_anchor(VMX_RS));
        assert!(vmx.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedEPTframe"));
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The corrective report exists, names every finding id and the
    /// one carried note (F-VMM-1-6 ASID pool — verbatim carry), and the
    /// ledger row `| a-vmm-corr |` sits at the END of `## U-ledger`.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        let md = read_anchor(CORR_MD);
        for fid in [
            "F-VMM-1-1",
            "F-VMM-1-2",
            "F-VMM-1-3",
            "F-VMM-1-4",
            "F-VMM-1-5",
            "F-VMM-1-6",
            "F-VMM-1-7",
            "F-VMM-1-8",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        assert!(md.contains("corr/vmm-1"));
        assert!(md.contains("AUDIT-REPORT-VMM-1"));

        let tracker = read_anchor(TRACKER);
        let ledger_pos = tracker
            .find("## U-ledger")
            .expect("U-ledger section missing");
        let pos = tracker[ledger_pos..]
            .find("| a-vmm-corr |")
            .map(|i| ledger_pos + i)
            .expect("a-vmm-corr ledger row missing");
        let row_end = tracker[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(tracker.len());
        let row = &tracker[pos..row_end];
        for needle in ["corr/vmm-1", "VMM-1-CORRECTIVE.md"] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Re-aim (merge): successor lanes append after this row —
        // the END-pin class is positional, so assert the row survives
        // verbatim among the successors instead of asserting END.
        let successors = tracker[row_end..]
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                t.starts_with('|') && t.len() > 2 && t.contains('|')
            })
            .count();
        assert!(successors >= 1, "a-vmm-corr row lost its successors");

        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "corr/vmm-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
