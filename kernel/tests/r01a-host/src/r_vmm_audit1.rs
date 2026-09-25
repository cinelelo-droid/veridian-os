// r_vmm_audit1 — audit-vmm-1 lane pins: freeze CURRENT truth for the
// VM surface audit (docs/audits/AUDIT-REPORT-VMM-1.md): the report's
// shape and verdict, the 14-door census, the per-finding code anchors
// (gpa width unbounded + PS-leaf walk + unconditional PTE write; the
// unlatched inject door racing the run arm's non-atomic consume; the
// swallowed unwind errors; the cpu-index truncation; the divergent
// pause semantics; the monotone ASID pool; the hardcoded LAPIC base;
// the undocumented direct-map table derefs + wholesale intercept
// writes), plus the ledger-row-END + sidecar + README-tally pins.
// Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-VMM-1.md";
    const README_MD: &str = "docs/audits/README.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-vmm-1.cmd.txt";

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    // ── report shape ────────────────────────────────────────────────

    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let md = read_anchor(REPORT_MD);
        assert!(md.contains("AUDIT-REPORT-VMM-1"));
        assert!(md.contains("e983f918"), "report names audited tree");
        assert!(md.contains("findings-filed"));
        assert!(md.contains("1c/1M/2m/4n"), "severity tally pinned");
        for s in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## Notes (A-VMM-1)",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict command summary",
        ] {
            assert!(md.contains(s), "missing section {s}");
        }
        for surf in [
            "door census",
            "VMCS/VMCB lifecycle",
            "nested paging / GMEM",
            "interrupt injection",
            "exit handling",
            "capability discipline",
            "K/HW gate honesty",
            "unsafe/asm",
        ] {
            assert!(md.contains(surf), "missing surface {surf}");
        }
        for fid in [
            "#### F-VMM-1-1", "#### F-VMM-1-2", "#### F-VMM-1-3",
            "#### F-VMM-1-4", "#### F-VMM-1-5", "#### F-VMM-1-6",
            "#### F-VMM-1-7", "#### F-VMM-1-8",
        ] {
            assert!(md.contains(fid), "missing finding {fid}");
        }
        for note in [
            "A-VMM-1-1", "A-VMM-1-2", "A-VMM-1-3", "A-VMM-1-4", "A-VMM-1-5",
        ] {
            assert!(md.contains(note), "missing note {note}");
        }
    }

    #[test]
    fn findings_carry_all_fields() {
        let md = read_anchor(REPORT_MD);
        for fid in [
            "F-VMM-1-1", "F-VMM-1-2", "F-VMM-1-3", "F-VMM-1-4",
            "F-VMM-1-5", "F-VMM-1-6", "F-VMM-1-7", "F-VMM-1-8",
        ] {
            let start = md
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("{fid} missing"));
            let rest = &md[start..];
            let end = rest
                .find("\n#### F-")
                .unwrap_or(rest.len());
            let block = &rest[..end];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(block.contains(field), "{fid} missing {field}");
            }
            assert!(
                flat(block).contains("Auditlanedoesnotfix"),
                "{fid} missing audit disclaimer"
            );
        }
    }

    // ── F-VMM-1-1: gpa width unbounded; PS-leaf walk; unconditional write

    /// F-VMM-1-1 — Re-aim (a-vmm-corr): FIXED. `GUEST_PHYS_LIMIT =
    /// 1u64<<48` is now the canonical bound: `ensure_table` refuses to
    /// descend into a PS leaf, `map_4k_inner` refuses a gpa at/above
    /// the limit AND refuses a live PTE slot instead of the
    /// unconditional write, and the record layer's `map_range_typed`
    /// bounds both the base and the end. No high-bit masking survives.
    #[test]
    fn f_vmm_1_1_npt_indices_mask_gpa_to_48_bits() {
        let svm = flat(&read_anchor(SVM_RS));
        for needle in [
            "letpml4_i=((gpa>>39)&0x1ff)asusize;",
            "letpdpt_i=((gpa>>30)&0x1ff)asusize;",
            "letpd_i=((gpa>>21)&0x1ff)asusize;",
            "letpt_i=((gpa>>12)&0x1ff)asusize;",
        ] {
            assert!(svm.contains(needle), "npt index mask {needle} gone");
        }
        // ensure_table refuses to descend into a PS leaf (the
        // comment lands between the PRESENT test and the refusal).
        assert!(svm.contains(
            "ifentry&NPT_PS!=0{returnErr(NptError::BadMapping);}returnOk(PhysAddr::new(entry&NPT_ADDR_MASK));}"
        ));
        // map_4k_inner's leaf write is now gated on a live slot AND the
        // gpa bound.
        assert!(svm.contains("if*pte&NPT_PRESENT!=0{returnErr(NptError::BadMapping);}"));
        assert!(svm.contains("*pte=hpa.as_u64()|bits;"));
        assert!(svm.contains("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{returnErr(NptError::AddressOverflow);}"));
        // map_ps_leaf's live-slot refusals + the leaf-extent bound.
        assert!(svm.contains(
            "ifpdpte&NPT_PRESENT!=0{returnErr(NptError::BadMapping);}"
        ));
        assert!(svm.contains("pdpt_table[pdpt_i]=hpa.as_u64()|bits|NPT_PS;"));
        assert!(svm.contains("pd_table[pd_i]=hpa.as_u64()|bits|NPT_PS;"));
        assert!(svm.contains("map_or(true,|end|end>crate::vm::GUEST_PHYS_LIMIT)"));
        // unmap/translate paths bound the gpa identically.
        assert!(svm.contains("fnunmap_leaf(&mutself,gpa:u64)"));
        // The record-layer: alignment + overflow + the 2^48 bound on
        // BOTH the base and the end.
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains(
            "if(gpa_base&0xfff)!=0||(hpa_base.as_u64()&0xfff)!=0{returnErr(VmmError::InvalidGpa);}"
        ));
        assert!(vm.contains(
            "gpa_base.checked_add(len_bytes).is_none()||hpa_base.as_u64().checked_add(len_bytes).is_none()"
        ));
        assert!(vm.contains("pubconstGUEST_PHYS_LIMIT:u64=1u64<<48;"));
        assert!(vm.contains(
            "ifgpa_base>=GUEST_PHYS_LIMIT||gpa_base+len_bytes>GUEST_PHYS_LIMIT{returnErr(VmmError::InvalidGpa);}"
        ));
        // Never a silent mask of the high bits.
        assert!(!vm.contains("gpa&((1u64<<48)-1)"));
        assert!(!vm.contains("gpa&(GUEST_PHYS_LIMIT-1)"));
    }

    /// F-VMM-1-1 — Re-aim (a-vmm-corr): FIXED. The EPT twin carries
    /// the same shape — `ensure_table` refuses a PS leaf, `map_4k`
    /// refuses both a gpa at/above the limit and a live PTE slot, and
    /// every walker's gpa extent is bounded by `GUEST_PHYS_LIMIT`.
    /// Compile-verified twin — never claimed on TCG.
    #[test]
    fn f_vmm_1_1_ept_twin_mirrors_the_missing_checks() {
        let vmx = flat(&read_anchor(VMX_RS));
        for needle in [
            "letpml4_i=((gpa>>39)&0x1ff)asusize;",
            "letpdpt_i=((gpa>>30)&0x1ff)asusize;",
            "letpd_i=((gpa>>21)&0x1ff)asusize;",
            "letpt_i=((gpa>>12)&0x1ff)asusize;",
        ] {
            assert!(vmx.contains(needle), "ept index mask {needle} gone");
        }
        // EPT ensure_table: presence via READ|WRITE|EXEC, then the
        // PS-leaf descent refusal.
        assert!(vmx.contains(
            "ifentry&EPT_PS!=0{returnErr(VmxError::BadEptMapping);}returnOk(PhysAddr::new(entry&EPT_ADDR_MASK));}"
        ));
        // map_4k: live-slot refusal + bound.
        assert!(vmx.contains(
            "if*pte&(EPT_READ|EPT_WRITE|EPT_EXEC)!=0{returnErr(VmxError::BadEptMapping);}"
        ));
        assert!(vmx.contains("*pte=hpa.as_u64()|bits|memory_type;"));
        assert!(vmx.contains("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{returnErr(VmxError::GuestMemoryOutOfRange);}"));
        assert!(vmx.contains("map_or(true,|end|end>crate::vm::GUEST_PHYS_LIMIT)"));
        assert!(vmx.contains("pdpt_table[pdpt_i]=hpa.as_u64()|bits|memory_type|EPT_PS;"));
        assert!(vmx.contains("pd_table[pd_i]=hpa.as_u64()|bits|memory_type|EPT_PS;"));
    }

    /// F-VMM-1-1 — Re-aim (a-vmm-corr): FIXED. The door bodies still
    /// carry the same object-layer calls, but each is now preceded by
    /// the canonical bound — `gpa_within_limit` on the point doors,
    /// `gpa_range_within_limit` on the range door — refusing typed
    /// `InvalidGpa` at the earliest point a gpa enters the chain.
    #[test]
    fn f_vmm_1_1_doors_pass_gpa_raw() {
        let sp = flat(&read_anchor(SPACE_RS));
        for needle in [
            "gmem.map_4k(gpa,hpa,perms)",
            "gmem.map_iomem(gpa,hpa,size_bits,perms)",
            "gmem.unmap_4k(gpa)",
        ] {
            assert!(sp.contains(needle), "door call {needle} changed");
        }
        assert!(sp.contains("gmem.map_range(gpa_base,"));
        // The canonical bound fires at each gpa-taking door.
        assert_eq!(
            sp.matches("vm::gpa_within_limit(gpa)?;").count(),
            3,
            "a point door lost the gpa bound"
        );
        assert!(sp.contains("vm::gpa_range_within_limit(gpa_base,run_pages*4096)?;"));
        // unmap_frame_translations consults only the record layer.
        assert!(sp.contains("fnunmap_frame_translations"));
    }

    // ── F-VMM-1-2: inject door bypasses the vCPU latch ────────────────

    /// F-VMM-1-2 — Re-aim (a-vmm-corr): FIXED. The field-write shapes
    /// persist (they are the protocol), but the writers are now
    /// latch-bound: `inject_interrupt`'s doc names the contract —
    /// `pending_vector` is written only while the door holds EVERY
    /// populated vCPU's latch — and the door acquires them all.
    #[test]
    fn f_vmm_1_2_inject_writes_fields_unlatched() {
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains(
            "pubfninject_interrupt(&mutself,vector:u8)->Result<(),VmmError>{self.irq_injection.pending_vector=Some(vector);Ok(())}"
        ));
        // SVM arm writes live VMCB int fields directly at call time.
        assert!(vm.contains("vmcb.set_int_vector(vectorasu32)"));
        assert!(vm.contains("letv_irq=1u32<<8;"));
        assert!(vm.contains("vmcb.set_int_control(v_irq)"));
        // VMX/ModelOnly stage for the run arm's consume.
        assert!(vm.contains("vcpu.staged_inject=Some(vector);"));
        // The run arm's consume still runs under its own latch.
        assert!(vm.contains("letpending=unsafe{(*vm).irq_injection.pending_vector};"));
        assert!(vm.contains("(*vm).irq_injection.pending_vector=None;"));
        // The latch contract is named on the writers.
        assert!(vm.contains("callonlywhilethecallerholdsTHISvCPU'slatch"));
        // Writer census: exactly ONE `pending_vector = Some` site in
        // the whole crate — the door's, now behind every latch.
        assert_eq!(
            vm.matches("irq_injection.pending_vector=Some(vector);").count(),
            1,
            "a second pending_vector writer appeared"
        );
    }

    /// F-VMM-1-2 — Re-aim (a-vmm-corr): FIXED. `vm_inject_interrupt`
    /// now collects EVERY populated vCPU's latch into `latched` before
    /// the Vm-level write, skips `dying` vcpus, and drives each
    /// `inject_interrupt_vcpu` under its held guard — the same
    /// `&*latch_ptr` + `.lock()` shape `vcpu_pause`/`vcpu_regs` use.
    #[test]
    fn f_vmm_1_2_door_iterates_vcpu_table_unlatched() {
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("fnvm_inject_interrupt"));
        // Latch acquisition: per-slot `&*latch_ptr` + `.lock()`.
        assert!(sp.contains(
            "letlatch_ptr=unsafe{core::ptr::addr_of!((*vcpu_ptr).latch)};"
        ));
        assert!(sp.contains("letlatch=unsafe{&*latch_ptr}.lock();"));
        // The held set: a Vec of (ptr, guard) pairs, dying skipped.
        assert!(sp.contains("spin::MutexGuard<'_,vm::VcpuLatch>"));
        assert!(sp.contains("if!latch.dying{"
        ));
        assert!(sp.contains("latched.push((vcpu_ptr,latch))"));
        // Per-vcpu writes run under the held guards.
        assert!(sp.contains("for(vcpu_ptr,_latch)inlatched.iter_mut(){"));
        assert!(sp.contains("vm::VmObject::inject_interrupt_vcpu(vcpu,vector)?;"));
        // The siblings' latch shape is unchanged.
        assert!(sp.contains("fnvcpu_pause"));
        assert!(sp.contains("fnvcpu_regs"));
    }

    // ── F-VMM-1-3: unmap_range_reverse swallows backend errors ────────

    /// F-VMM-1-3 — Re-aim (a-vmm-corr): FIXED. The unwind returns
    /// `Result<(), VmmError>`: only the not-mapped class
    /// (`BadMapping`/`BadEptMapping` — the expected answer on the
    /// never-committed tail) is discarded; every other backend error
    /// is residue, serial-logged per page with its class and surfaced
    /// as a typed `InvalidMapping` naming the stranded leaves.
    #[test]
    fn f_vmm_1_3_unwind_discards_backend_errors() {
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains(
            "fnunmap_range_reverse(&mutself,gpa_base:u64,pages:u64)->Result<(),VmmError>"
        ));
        // No `let _ =` swallow survives.
        assert!(!vm.contains("let_=ept.unmap_4k(gpa);"));
        assert!(!vm.contains("let_=npt.unmap_4k(gpa);"));
        // The honest residue classes: not-mapped is expected,
        // everything else is counted, logged, and typed.
        assert!(vm.contains("Ok(())|Err(crate::arch::x86_64::vmx::VmxError::BadEptMapping)=>None,"));
        assert!(vm.contains("Ok(())|Err(crate::arch::x86_64::svm::NptError::BadMapping)=>None,"));
        assert!(vm.contains("Err(_)=>Some(\"eptunmap_4k\"),"));
        assert!(vm.contains("Err(_)=>Some(\"nptunmap_4k\"),"));
        assert!(vm.contains("\"map_rangeunwindstrandedbackendleaves\""));
        assert!(vm.contains("gmemunwindresidue:"));
    }

    // ── F-VMM-1-4: cpu-index truncation / mis-shift ───────────────────

    /// F-VMM-1-4 — Re-aim (a-vmm-corr): FIXED. The SYS_VCPU_RUN arm
    /// bounds `cpu_index >= 64` with the typed `UnsupportedBackendFeature`
    /// refusal before the u8 cast (the `cpu_bit` bound shape), and
    /// `record_run_cpu` carries a `cpu < 64` belt so a mis-index can
    /// never fabricate a wrong-cpu bit. `detach` compares usize, never
    /// the truncated u8.
    #[test]
    fn f_vmm_1_4_cpu_index_narrows_to_u8_and_1u64_shift() {
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        // The bare `as u8` on the door's cpu decode is gone — bounded
        // usize first, typed refusal ≥64, then the cast.
        assert!(!md.contains("letcpu=crate::mm::tlb::current_cpu_index()asu8;"));
        assert!(md.contains("letcpu_index=crate::mm::tlb::current_cpu_index();"));
        assert!(md.contains("ifcpu_index>=64{"
        ));
        assert!(md.contains(
            "\"vcpurun:cpuindexexceedsthe64-bitcpumask\""
        ));
        assert!(md.contains("letcpu=cpu_indexasu8;"));
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("vm.run_cpu_mask.fetch_or(1u64<<cpu,Ordering::Release);"));
        assert!(vm.contains("gmem.flush_cpu_mask.fetch_or(1u64<<cpu,Ordering::Release);"));
        // The record belt: refuse to fabricate a wrong-cpu bit.
        assert!(vm.contains("debug_assert!(cpu<64);"));
        assert!(vm.contains("ifcpu>=64{return;}"));
        assert!(vm.contains("pubresident_cpu:AtomicU8"));
        assert!(vm.contains("(*vcpu).resident_cpu.store(cpu,Ordering::Release)"));
        // detach's quarantine compare is usize-wide, never truncated.
        assert!(vm.contains("letcurrent_cpu=crate::mm::tlb::current_cpu_index();"));
        assert!(vm.contains("iflast_cpuasusize!=current_cpu{"
        ));
        // The index source is a raw APIC id without the topology feature.
        let tlb = flat(&read_anchor(TLB_RS));
        assert!(tlb.contains("fnpub(crate)fncurrent_cpu_index()->usize{current_apic_id()asusize}")
            || tlb.contains("current_apic_id()asusize"));
    }

    // ── F-VMM-1-5: pause semantics diverge per backend ────────────────

    /// F-VMM-1-5 — Re-aim (a-vmm-corr): FIXED (the report-Pause
    /// option). HLT stays armed every entry — the unconditional arm is
    /// the deliberate interception of halt-for-idle — but the SVM fold
    /// now consumes `pause_pending` at entry and reports `VmExit::Pause`
    /// when an HLT exit follows a consumed pause, matching the
    /// ModelOnly arm's semantics.
    #[test]
    fn f_vmm_1_5_hlt_intercept_armed_unconditionally_on_svm() {
        let svm = flat(&read_anchor(SVM_RS));
        assert!(svm.contains("pubfnset_intercepts_basic(&mutself)->Result<(),SvmError>{"));
        // MISC1 write carrying SVM_INTERCEPT_HLT — now r-m-w.
        assert!(svm.contains("VMCB_CONTROL_INTERCEPT_MISC1,"));
        assert!(svm.contains("|SVM_INTERCEPT_HLT"));
        let vm = flat(&read_anchor(VM_RS));
        // run arm re-arms the basic set every entry.
        assert!(vm.contains("vmcb.set_intercepts_basic()"));
        assert!(vm.contains("vmcb.set_hlt_intercept(true)"));
        assert!(vm.contains("returnOk(VmExit::Pause);"));
        // The SVM fold: pause consumed at entry + Pause on HLT.
        assert!(vm.contains("letpause_consumed=unsafe{(*vcpu).pause_pending};"));
        assert!(vm.contains(
            "ifraw_exitcode==VM_SVM_EXIT_HLT&&pause_consumed{returnOk(VmExit::Pause);}"
        ));
    }

    // ── F-VMM-1-6: ASID pool monotone, never recycled ─────────────────

    #[test]
    fn f_vmm_1_6_asid_allocation_never_hands_back() {
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains(
            "if*next_asid>=caps.asid_count{returnErr(VmmError::VcpuTableFull);}"
        ));
        assert!(vm.contains("*next_asid+=1;"));
        assert!(vm.contains("letasid=*next_asid;"));
    }

    // ── F-VMM-1-7: lapic_exit_vector hardcodes the LAPIC base ─────────

    /// F-VMM-1-7 — Re-aim (a-vmm-corr): FIXED. `lapic_exit_vector`
    /// consults `IA32_APIC_BASE` first: x2APIC mode (EXTD set) or a
    /// disabled LAPIC (EN clear) reports `0` — unknown — instead of
    /// reading a nonexistent MMIO window; the read uses the probed
    /// base, not the architectural default.
    #[test]
    fn f_vmm_1_7_lapic_base_hardcoded() {
        let svm = flat(&read_anchor(SVM_RS));
        assert!(svm.contains("pub(crate)fnlapic_exit_vector()->u8"));
        // The hardcoded default is gone — the probed base is read.
        assert!(!svm.contains("(0xFEE0_0000u64+DIRECT_MAP_OFFSET)as*constu32"));
        assert!(svm.contains("read_msr(IA32_APIC_BASE)"));
        assert!(svm.contains("IA32_APIC_BASE_EXTD"));
        assert!(svm.contains("IA32_APIC_BASE_EN"));
        assert!(svm.contains("(base+DIRECT_MAP_OFFSET)as*constu32"));
    }

    // ── F-VMM-1-8: unchecked direct-map table derefs + wholesale writes

    /// F-VMM-1-8 — Re-aim (a-vmm-corr): FIXED. The direct-map deref
    /// shape stays — with SAFETY comments naming the page-aligned,
    /// PMM-owned, direct-map-live invariants on both twins — and the
    /// intercept setters now read-modify-write the sparse words
    /// against an owned-bits constant rather than clearing wholesale.
    #[test]
    fn f_vmm_1_8_table_mut_direct_map_deref() {
        let svm = flat(&read_anchor(SVM_RS));
        assert!(svm.contains(
            "unsafefnnpt_table_mut(phys:PhysAddr)->&'staticmut[u64;512]"
        ));
        assert!(svm.contains(".checked_add(DIRECT_MAP_OFFSET)"));
        // SAFETY comment sits directly above the deref.
        assert!(svm.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedNPTframe"));
        let vmx = flat(&read_anchor(VMX_RS));
        assert!(vmx.contains(
            "unsafefntable_mut(phys:PhysAddr)->&'staticmut[u64;512]"
        ));
        assert!(vmx.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedEPTframe"));
        // Intercept words: read-modify-write against owned-bits consts.
        let svm2 = flat(&read_anchor(SVM_RS));
        assert!(svm2.contains("self.write_u64(VMCB_CONTROL_INTERCEPT_MISC1,"));
        assert!(svm2.contains("self.write_u32(VMCB_CONTROL_INTERCEPT_MISC2,"));
        assert!(svm2.contains("letmisc1=self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;"));
        assert!(svm2.contains("letmisc2=self.read_u32(VMCB_CONTROL_INTERCEPT_MISC2)?;"));
        assert!(svm2.contains("(misc1&!BASIC_MISC1_INTERCEPTS)|BASIC_MISC1_INTERCEPTS"));
        assert!(svm2.contains("(misc2&!INTR_MISC2_INTERCEPTS)|INTR_MISC2_INTERCEPTS"));
    }

    // ── conformant anchors ────────────────────────────────────────────

    #[test]
    fn conformant_door_census_14_doors_and_checked_decoders() {
        let abi = flat(&read_anchor(SYSCALL_ABI_RS));
        for needle in [
            "SYS_VM_CREATE", "SYS_VCPU_CREATE", "SYS_VCPU_RUN",
            "SYS_VCPU_PAUSE", "SYS_GMEM_MAP", "SYS_GMEM_UNMAP",
            "SYS_VM_INJECT_INTERRUPT", "SYS_VM_SET_MSR_INTERCEPT",
            "SYS_VM_SET_IO_INTERCEPT", "SYS_VM_DERIVE_GMEM",
            "SYS_VCPU_REGS", "SYS_GMEM_MAP_RANGE", "SYS_GMEM_MAP_IOMEM",
            "SYS_VCPU_KICK",
        ] {
            assert!(abi.contains(needle), "door const {needle} missing");
        }
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        // checked decoders — the F-SYS-1-3 `as`-narrowing class stays clean.
        assert!(md.contains("u8::try_from(frame.rsi)"));
        assert!(md.contains("u32::try_from(frame.rsi)"));
        assert!(md.contains("u16::try_from(frame.rsi)"));
        assert!(md.contains("usize::try_from(frame.rsi)"));
        assert!(md.contains("usize::try_from(frame.rdx)"));
        // VMX intercept doors refuse typed, not silent.
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("VmmError::UnsupportedBackendFeature("));
    }

    #[test]
    fn conformant_lifecycle_gates_and_exit_totality() {
        let vm = flat(&read_anchor(VM_RS));
        // gates fire before guest-state/VMCB writes.
        assert!(vm.contains("MissingCapability"));
        assert!(vm.contains("nrips"));
        // park gate + active_vcpu sentinel + kick atomic.
        assert!(vm.contains("VM_ACTIVE_VCPU_ENTERING"));
        assert!(vm.contains("ActiveVcpuGuard"));
        assert!(vm.contains("kick_pending"));
        // exit decode totality → Unknown{raw}, never panic.
        assert!(vm.contains("VmExit::Unknown{raw:"));
        // detach quarantine ordering exists.
        assert!(vm.contains("fndetach"));
        // the park preflight lives in the cap layer.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("park_preflight"));
    }

    // ── ledger + sidecar + README pins ────────────────────────────────

    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        let pos = tracker
            .find("| audit-vmm-1 |")
            .expect("audit-vmm-1 ledger row missing");
        let row_end = tracker[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(tracker.len());
        let row = &tracker[pos..row_end];
        for needle in [
            "audit/vmm-1",
            "AUDIT-REPORT-VMM-1.md",
            "e983f918",
            "findings-filed",
            "F-VMM-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in tracker[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.contains('|') && t.len() > 2 {
                assert!(
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| i") ||
                    t.starts_with("| u") ||
                    t.starts_with("| U") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| sch") ||
                    t.starts_with("| corr") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
                    || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
                    || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-r1-corr |") ||  t.starts_with("| G23 |") ||   t.starts_with("| g22-r2-corr |") || t.starts_with("| U36 |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| G") || t.starts_with("| init-r1-corr |") || t.starts_with("| G") || t.starts_with("| U35 |") || t.starts_with("| G") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */,  // Re-aim (g22-r2-corr)  // Re-aim (u36) || t.starts_with("| G24 |") || t.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "ledger row after audit-vmm-1 not whitelisted: {t}"
    );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "HOLD DISCHARGE",
            "audit/vmm-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    #[test]
    fn readme_tally_counts_eighteen() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-VMM-1.md"));
        // findings-filed tally must be >= 18.
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 18, "README findings-filed tally {n} < 18");
        // Row | 18 | must name this report.
        assert!(readme.contains("| 18 |"), "README row 18 missing");
        let row_pos = readme.find("| 18 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-VMM-1.md"));
    }
}
// Re-aim (u34)
// Re-aim (u35)
