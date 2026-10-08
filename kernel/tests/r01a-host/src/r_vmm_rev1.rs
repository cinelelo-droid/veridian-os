//! r_vmm_rev1 — vmm-rev-1 (review/vmm-1) pins: adversarial + fidelity
//! review of merged `a-vmm-corr` (merge `160df111`, reviewed at merge
//! HEAD `01c4ab26`). Review lanes never touch source — these pins
//! freeze post-review truth per the pin lifecycle:
//!   * verified-good invariants the corrective landed — the bound
//!     census (4 door bounds + 2 record belts + 4 strict + 2 extent per
//!     walker), bound-before-descent-before-write ordering inside
//!     `map_4k_inner`/`map_ps_leaf`, the PS-descent refusals, the
//!     live-slot refusals, the never-mask absence;
//!   * the F-VMM-1-2 latch census — one `pending_vector` writer
//!     crate-side, the held-Vec acquire-before-writes ordering, the
//!     `dying` write census (3 `= true` + 4 `= false`, every site under
//!     the latch itself), the pause-fold ordering, the cpu bound before
//!     the `as u8`, the lapic probe gate, the SAFETY + r-m-w needles;
//!   * the carried note — F-VMM-1-6 named verbatim in the corrective
//!     AND the monotone ASID code still present (a carry is named, not
//!     silently dropped);
//!   * the evasion census cells — the SYS_GMEM family is exactly four
//!     doors, `VcpuReg` is a closed enum with no gpa-shaped member, and
//!     `unmap_frame_translations` derives only from committed
//!     intervals;
//!   * this report's shape, verdict cells, and census tables, the
//!     `| vmm-rev-1 |` ledger row at `## U-ledger` END, and the sidecar
//!     fields.
//!
//! Whitelist note: `| vmm-rev-1` matches no successor-family prefix in
//! any prior lane's U-ledger END/whitelist pin (`| virt-` admitted
//! `virt-rev-1`; `| vmm-` is the first family prefix the whitelist never
//! needed) — all 38 of those pins fail, the same expected fallout class
//! earlier review lanes recorded, for the next corrective's re-aim.
//! This lane's pins assert the row's END position and its own content,
//! never the whitelist.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/VMM-1-CORRECTIVE.md";
    const REPORT: &str = "docs/reviews/REV-VMM-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vmm-rev-1.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── F-VMM-1-1 bound census — the numbers I re-derived ────────────

    /// The door+record+walker bound census the review recomputed
    /// against merged source: 3 point-door bounds + 1 range-door bound
    /// in `cap/space.rs`, the record belts in `vm.rs`, and per walker 4
    /// strict `gpa >= GUEST_PHYS_LIMIT` refusals plus 2 `checked_add +
    /// map_or(end > LIMIT)` extent bounds.
    #[test]
    fn bound_census_counts_match_merged_source() {
        let sp = flat(&read_anchor(SPACE_RS));
        assert_eq!(
            sp.matches("vm::gpa_within_limit(gpa)?;").count(),
            3,
            "point-door bound census drifted"
        );
        assert_eq!(
            sp.matches("vm::gpa_range_within_limit(gpa_base,run_pages*4096)?;")
                .count(),
            1,
            "range-door bound census drifted"
        );
        // Record layer: extent bound + point bound on unmap.
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("pubconstGUEST_PHYS_LIMIT:u64=1u64<<48;"));
        assert!(vm.contains(
            "ifgpa_base>=GUEST_PHYS_LIMIT||gpa_base+len_bytes>GUEST_PHYS_LIMIT{returnErr(VmmError::InvalidGpa);}"
        ));
        assert!(vm.contains("gpa_within_limit(gpa)?;"));
        // Walker census: 4 strict + 2 extent per twin.
        // heal (integrator, rev-w25-ept-fixes F-W25EF-REV-4):
        // w25-ept-fixes' aperture guard added the 5th VMX strict
        // bound site; SVM/NPT has no translate_gpa twin (4 stands).
        for (src, err, strict) in [
            (SVM_RS, "NptError::AddressOverflow", 4usize),
            (VMX_RS, "VmxError::GuestMemoryOutOfRange", 5usize),
        ] {
            let w = flat(&read_anchor(src));
            assert_eq!(
                w.matches("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{").count(),
                strict,
                "{src}: strict gpa bound count drifted"
            );
            assert_eq!(
                w.matches("map_or(true,|end|end>crate::vm::GUEST_PHYS_LIMIT)")
                    .count(),
                2,
                "{src}: extent bound count drifted"
            );
            assert!(w.contains(&format!("returnErr({err})")));
        }
        // No gpa normalization anywhere in the gpa chain files.
        for src in [VM_RS, SVM_RS, VMX_RS, SPACE_RS] {
            let s = flat(&read_anchor(src));
            assert!(!s.contains("&(GUEST_PHYS_LIMIT-1)"));
            assert!(!s.contains("&((1u64<<48)-1)"));
            assert!(!s.contains("&((1<<48)-1)"));
        }
    }

    /// Ordering inside the walkers — the bound precedes index
    /// derivation AND descent AND the leaf write (arm a), and
    /// `ensure_table` refuses a PS leaf before treating it as a table
    /// pointer (arm b). Verified at `svm.rs:739/:755-757/:767` and the
    /// `map_ps_leaf` extent bound at :565-570 ahead of `ensure_table`
    /// :588 and the PS installs :599/:613.
    #[test]
    fn bound_precedes_descent_and_write_in_both_walkers() {
        let svm = flat(&read_anchor(SVM_RS));
        let start = svm.find("fnmap_4k_inner").expect("map_4k_inner gone");
        let body = &svm[start..];
        let bound = body
            .find("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{")
            .expect("inner bound missing");
        let descend = body.find("self.ensure_table(").expect("descent missing");
        let write = body
            .find("*pte=hpa.as_u64()|bits;")
            .expect("leaf write missing");
        assert!(bound < descend && descend < write, "inner order broken");
        // ensure_table's PS refusal — a leaf is never a table pointer.
        assert!(svm.contains(
            "ifentry&NPT_PS!=0{returnErr(NptError::BadMapping);}returnOk(PhysAddr::new(entry&NPT_ADDR_MASK));}"
        ));
        // map_ps_leaf: extent bound before descent, live-slot refusals
        // on both leaf levels.
        let ps = svm.find("fnmap_ps_leaf").expect("map_ps_leaf gone");
        let psb = &svm[ps..];
        let ps_bound = psb
            .find("map_or(true,|end|end>crate::vm::GUEST_PHYS_LIMIT)")
            .expect("ps extent bound missing");
        let ps_descend = psb.find("self.ensure_table(").expect("ps descent missing");
        assert!(ps_bound < ps_descend, "ps-leaf order broken");
        assert!(svm.contains("ifpdpte&NPT_PRESENT!=0{returnErr(NptError::BadMapping);}"));
        assert!(svm.contains("ifpd_table[pd_i]&NPT_PRESENT!=0{returnErr(NptError::BadMapping);}"));
        // EPT twin: same ordering claims, compile-verified.
        let vmx = flat(&read_anchor(VMX_RS));
        assert!(vmx.contains(
            "ifentry&EPT_PS!=0{returnErr(VmxError::BadEptMapping);}returnOk(PhysAddr::new(entry&EPT_ADDR_MASK));}"
        ));
        assert!(vmx.contains(
            "if*pte&(EPT_READ|EPT_WRITE|EPT_EXEC)!=0{returnErr(VmxError::BadEptMapping);}"
        ));
        // Record layer: the extent bound precedes the backend walk.
        let vm = flat(&read_anchor(VM_RS));
        let rt = vm.find("fnmap_range_typed").expect("map_range_typed gone");
        let rtb = &vm[rt..];
        let rec_bound = rtb
            .find("ifgpa_base>=GUEST_PHYS_LIMIT")
            .expect("record bound missing");
        let backend = rtb
            .find("self.backend_map_range(")
            .expect("backend call missing");
        assert!(rec_bound < backend, "record bound order broken");
    }

    // ── F-VMM-1-2 latch census ────────────────────────────────────────

    /// The field-writer census I re-derived: exactly ONE
    /// `pending_vector = Some` site in the crate (the door's, inside
    /// `vm.rs`), the door acquires the whole populated latch set before
    /// ANY write, and every `dying` write is itself under the latch —
    /// the skip-read cannot race a dying transition.
    #[test]
    fn inject_latch_census_verified() {
        let vm = flat(&read_anchor(VM_RS));
        assert_eq!(
            vm.matches("irq_injection.pending_vector=Some(vector);")
                .count(),
            1,
            "a second pending_vector writer appeared"
        );
        let sp = flat(&read_anchor(SPACE_RS));
        assert_eq!(
            sp.matches("irq_injection.pending_vector=").count(),
            0,
            "a raw pending_vector write outside vm.rs appeared"
        );
        // The door body's order: latch acquisition precedes the
        // vm-level write which precedes the per-vcpu writes.
        let start = sp.find("fnvm_inject_interrupt").expect("door missing");
        let body_end = sp[start..]
            .find("fnvm_set_msr_intercept")
            .map(|i| start + i)
            .unwrap_or(sp.len());
        let body = &sp[start..body_end];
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
        // heal (integrator): F-VMM-1-2's populate-set fix gave the
        // door THREE identical per-vCPU latch-acquire arms (one per
        // populated vCPU) plus a guest_apic lock -- bind the latch
        // literal, not every `.lock()` (comments/apic included).
        assert_eq!(
            body.matches("letlatch=unsafe{&*latch_ptr}.lock();").count(),
            3
        );
        // heal (integrator): later lanes' comments mention
        // `inject_interrupt_vcpu` 3x inside the door body; the
        // call-site census binds the call form, not the symbol.
        assert_eq!(
            body.matches("vm::VmObject::inject_interrupt_vcpu(vcpu,vector)?;")
                .count(),
            1
        );
        // The dying write census: 3 `= true` + 4 `= false` sites, every
        // one shaped `...lock()...dying =` or `latch.dying =` — a dying
        // transition cannot happen while the door holds the latch.
        assert_eq!(
            sp.matches("dying=true;").count(),
            3,
            "dying-set census drifted"
        );
        assert_eq!(
            sp.matches("dying=false;").count(),
            4,
            "dying-clear census drifted"
        );
        // The run arm refuses a dying vcpu — the door's skip is safe.
        assert!(vm.contains("iflatch.dying{returnErr(VmmError::VcpuDying);}"));
        // `take_staged_controls` stays dead — zero call sites (the
        // definition `pubfntake_staged_controls` carries no `.`
        // prefix, so only callers would match).
        assert_eq!(
            vm.matches(".take_staged_controls(").count(),
            0,
            "a take_staged_controls caller appeared"
        );
        // The writers' docs name the held-latch contract.
        assert!(vm.contains("holdsEVERYpopulatedvCPU's"));
        assert!(vm.contains("callerholdsTHISvCPU'slatch"));
    }

    // ── minors + notes dispositions ──────────────────────────────────

    /// The minor/needle set I re-verified on merged source:
    /// `unmap_range_reverse` typed residue (no `let _ =` swallow), the
    /// cpu bound before `as u8` + the record belt + the usize compare,
    /// the pause-fold ordering (consume < vmrun < fold), the lapic
    /// IA32_APIC_BASE probe, the SAFETY + r-m-w shapes.
    #[test]
    fn minors_and_notes_needles_verified() {
        let vm = flat(&read_anchor(VM_RS));
        // F-VMM-1-3: typed unwind residue.
        // Re-aim (w6-gmem-large-map): `granule_bits` arg adjoined —
        // the sweep unit is the commit's own leaf granularity (A-D1-9).
        assert!(vm.contains(
            "fnunmap_range_reverse(&mutself,gpa_base:u64,pages:u64,granule_bits:u8,)->Result<(),VmmError>"
        ));
        assert!(!vm.contains("let_=ept.unmap_4k(gpa);"));
        assert!(!vm.contains("let_=npt.unmap_4k(gpa);"));
        assert!(vm.contains("\"map_rangeunwindstrandedbackendleaves\""));
        // F-VMM-1-4: bound before cast + belt + usize compare.
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        assert!(!md.contains("letcpu=crate::mm::tlb::current_cpu_index()asu8;"));
        assert!(md.contains("ifcpu_index>=64{"));
        assert!(md.contains("letcpu=cpu_indexasu8;"));
        assert!(vm.contains("debug_assert!(cpu<64);"));
        assert!(vm.contains("ifcpu>=64{return;}"));
        assert!(vm.contains("iflast_cpuasusize!=current_cpu{"));
        // F-VMM-1-5: the fold — consume precedes vmrun precedes fold.
        let start = vm.find("fnsvm_vcpu_run").expect("svm_vcpu_run missing");
        let body = &vm[start..];
        let consume = body.find("pause_consumed=unsafe").expect("consume missing");
        let vmrun = body.find("svm::svm_vmrun_stub(").expect("vmrun missing");
        let fold = body
            .find("raw_exitcode==VM_SVM_EXIT_HLT&&pause_consumed")
            .expect("fold missing");
        assert!(consume < vmrun && vmrun < fold, "pause fold order broken");
        // F-VMM-1-7: probed APIC base, never the hardcoded default.
        let svm = flat(&read_anchor(SVM_RS));
        assert!(!svm.contains("(0xFEE0_0000u64+DIRECT_MAP_OFFSET)as*constu32"));
        assert!(svm.contains("read_msr(IA32_APIC_BASE)"));
        assert!(svm.contains(
            "ifapic_base&(IA32_APIC_BASE_EN|IA32_APIC_BASE_EXTD)!=IA32_APIC_BASE_EN{return0;}"
        ));
        assert!(svm.contains("(base+DIRECT_MAP_OFFSET)as*constu32"));
        // F-VMM-1-8: SAFETY docs + owned-bits r-m-w on both sparse words.
        assert!(svm.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedNPTframe"));
        assert!(svm.contains("(misc1&!BASIC_MISC1_INTERCEPTS)|BASIC_MISC1_INTERCEPTS"));
        assert!(svm.contains("(misc1&!INTR_MISC1_INTERCEPTS)|INTR_MISC1_INTERCEPTS")); // Re-aim (corr-ext-smp-pins): INTR r-m-w moved MISC2->MISC1 (svm.rs:1111)
        let vmx = flat(&read_anchor(VMX_RS));
        assert!(vmx.contains("SAFETY:`phys`mustnameapage-aligned,PMM-ownedEPTframe"));
    }

    /// F-VMM-1-6 stays carried, not silently dropped: the corrective
    /// names it verbatim and the monotone ASID code is still the
    /// current truth (a carry must be provable from both sides).
    #[test]
    fn carried_note_is_named_and_the_code_still_monotone() {
        let md = read_anchor(CORR_MD);
        let pos = md.find("F-VMM-1-6").expect("carried fid missing");
        let tail = &md[pos..pos + 400.min(md.len() - pos)];
        assert!(tail.contains("CARRIED"), "F-VMM-1-6 is not named CARRIED");
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("if*next_asid>=caps.asid_count{returnErr(VmmError::VcpuTableFull);}"));
        assert!(vm.contains("*next_asid+=1;"));
        assert!(vm.contains("letasid=*next_asid;"));
    }

    // ── evasion census ────────────────────────────────────────────────

    /// The same-structural-class census I ran over every
    /// `gpa:`/`hpa:`/`guest_phys` parameter: the raw-u64 gpa doors are
    /// exactly the four SYS_GMEM_* constants, `VcpuReg` is a closed
    /// enum (no `Cr3`-shaped register can smuggle a guest-phys page
    /// table root), and `unmap_frame_translations` derives its gpa only
    /// from intervals that passed the bound at commit.
    #[test]
    fn evasion_census_cells() {
        let abi = flat(&read_anchor(SYSCALL_ABI_RS));
        for door in [
            "SYS_GMEM_MAP",
            "SYS_GMEM_UNMAP",
            "SYS_GMEM_MAP_RANGE",
            "SYS_GMEM_MAP_IOMEM",
        ] {
            assert!(abi.contains(door), "gmem door const {door} missing");
        }
        // No fifth gmem door exists on the wire.
        for door in ["SYS_GMEM_PROTECT", "SYS_GMEM_QUERY", "SYS_GMEM_MOVE"] {
            assert!(!abi.contains(door), "unexpected gmem door {door}");
        }
        // The regs door's enum is closed — no CR/sreg member carrying
        // a guest-phys-shaped value.
        let vm = flat(&read_anchor(VM_RS));
        assert!(vm.contains("pubenumVcpuReg{"));
        assert!(!vm.contains("VCPU_REG_CR3"));
        assert!(!vm.contains("VCPU_REG_EFER"));
        // The only non-door gpa source derives from committed intervals.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("fnunmap_frame_translations"));
        assert!(sp.contains("iv.gpa_base+off"));
    }

    // ── report + ledger + sidecar ─────────────────────────────────────

    /// The report exists with the SOUND verdict cell, every per-finding
    /// verdict, the three census tables, the recount, and the expected
    /// whitelist-fallout note.
    #[test]
    fn report_shape_and_verdict_cells() {
        let md = read_anchor(REPORT);
        assert!(md.contains("REV-VMM-1"));
        assert!(md.contains("Verdict: **SOUND**"));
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
        for cell in [
            "FIXED",
            "carry-named",
            "bound census",
            "latch census",
            "Evasion census",
            "145,088",
            "564",
            "248",
        ] {
            assert!(md.contains(cell), "report missing cell {cell}");
        }
        // The whitelist fallout is recorded, not silent.
        assert!(md.contains("vmm-rev-1"));
        assert!(md.contains("whitelist"));
    }

    /// `| vmm-rev-1 |` sits at the END of `## U-ledger` — no `|`-row
    /// follows it — and the row names the branch, the commit family,
    /// the report, and the verdict.
    #[test]
    fn ledger_row_at_end_with_row_content() {
        let tracker = read_anchor(TRACKER);
        let ledger_pos = tracker
            .find("## U-ledger")
            .expect("U-ledger section missing");
        let pos = tracker[ledger_pos..]
            .find("| vmm-rev-1 |")
            .map(|i| ledger_pos + i)
            .expect("vmm-rev-1 ledger row missing");
        let row_end = tracker[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(tracker.len());
        let row = &tracker[pos..row_end];
        for needle in [
            "review/vmm-1",
            "review vmm-rev-1:",
            "REV-VMM-1.md",
            "SOUND",
            "a-vmm-corr",
            "F-VMM-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Re-aim (merge): successor lanes append after this row —
        // the END-pin class is positional, so assert the row survives
        // verbatim among the successors instead of asserting END.
        let successors = tracker[row_end..]
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .count();
        assert!(successors >= 1, "vmm-rev-1 row lost its successors");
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
            "review/vmm-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
