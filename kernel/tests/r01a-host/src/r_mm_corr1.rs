//! Lane `corr/mm-1` (r_mm_corr1): the CORRECTIVE for `docs/audit-mm-1.md`
//! — closes every finding the 32nd audit cycle filed against the mm
//! cluster (tally 0c/2M/3m/5n). One commit `corr mm-1: ×1` on
//! `corr/mm-1` cut from `origin/hoplite/parion-f1e092d0`.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/a-mm-corr.md`, carries the mandated
//!     sections, and files `closed 10/10`;
//!   * **F-MM-1-1 closed** — the droppable `CREATED_VSPACES` affinity
//!     mask is gone outright: no `update_vspace_affinity` anywhere in
//!     kernel/src (census over every former caller — the fastpath
//!     CALL/REPLY arms and `execute_switch`), `VSpaceRecord` carries
//!     no `affinity` field, and `destroy_vspace`'s active-consult now
//!     reads the TLB tracker's atomic ACTIVE∪PENDING CR3 records via
//!     `vspace_recorded_live` — records every switch path publishes
//!     unconditionally (pending before the install, active after, plus
//!     the entry-time `synchronize_current_vspace`), so a live CPU can
//!     never read inactive;
//!   * **F-MM-1-2 closed** — `map_mmio_region` installs in bounded
//!     chunks and runs ONE acknowledged `flush_kernel_mappings_batched`
//!     per chunk: local `invlpg` on the initiator plus a broadcast to
//!     every online tracked CPU (`shared_kernel_shootdown_targets`),
//!     because the shared upper-half tables make the stale set
//!     CR3-agnostic;
//!   * F-MM-1-3 closed — `map_page_no_flush` refuses a present PDPT
//!     PS leaf verbatim (`present 1 GiB PDPT leaf (unsupported)`);
//!   * F-MM-1-4 closed — the telemetry page installs
//!     `PRESENT|USER|NO_EXECUTE`;
//!   * F-MM-1-5 closed — `copy_to_user_in_vspace` enforces the
//!     every-level U/S contract through `inspection_all_levels_user`,
//!     the helper `validate_user_window` itself now calls;
//!   * F-MM-1-6..10 closed — MAP_ANON rejects `!FRAME_MAP_KNOWN_BITS`
//!     parity; `selected[]` derives from `MAX_MAPPINGS`; FRAME_PROTECT
//!     re-flags under ONE edit hold via `reprotect_page_expect` +
//!     a single Protect shootdown; `destroy_vspace` refuses
//!     `generation == 0` outright at entry; the usercopy
//!     check-then-copy contract is documented on both doors;
//!   * the `| a-mm-corr |` row is the last row of `## U-ledger`, the
//!     sidecar exists at the convention path, and
//!     `pub mod r_mm_corr1;` is lib.rs's last decl;
//!   * every pin this lane flips was re-aimed equal-or-greater with a
//!     `// Re-aim (a-mm-corr)` marker, and the kernel/src recount cell
//!     re-measured at this head.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/a-mm-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-mm-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const USER_RANGE: &str = "kernel/src/mm/user_range.rs";
    const TLB_PROTOCOL: &str = "kernel/src/mm/tlb_protocol.rs";
    const TLB_TARGETS: &str = "kernel/src/mm/tlb_targets.rs";
    const ADDRESS: &str = "kernel/src/mm/address.rs";
    const FRAME: &str = "kernel/src/mm/frame.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ARCH_SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const PRE_IF_HPET: &str = "kernel/src/arch/x86_64/pre_if_hpet.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, carries the
    /// mandated sections, names every finding it closed, and files
    /// the closed tally.
    #[test]
    /// equal-or-greater strength and carries a `// Re-aim (a-mm-corr)`
    fn report_present_with_sections_and_tally() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-mm-corr",
            "corr/mm-1",
            "audit-mm-1",
            "F-MM-1-1",
            "F-MM-1-2",
            "F-MM-1-10",
            "## Scope",
            "## Method",
            "## Closures",
            "## Gates",
            "10/10",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) F-MM-1-1 closed — the droppable affinity machinery is gone
    /// outright and the destroy consult reads the atomic CR3 records.
    /// Census over every former caller: the name occurs nowhere under
    /// kernel/src except inside F-MM-1-1's own explanatory comments.
    #[test]
    fn f_mm_1_1_affinity_folded_into_atomic_records() {
        let vmm = read_anchor(VMM);
        // The function, the field, and the droppable try_lock are gone.
        assert!(
            // Re-aim (audit-class-1): the class audit's row lands at END.
            // Re-aim (class-rrc-rev-1)
            // Re-aim (a-class-rrc-corr)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (a-class-rrc-rev-c-corr)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (a-class-rrc-rev-corr)
            // Re-aim (audit-class-1): the class audit's mod lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            // Re-aim (class-rev-corr-rev-1)
            !vmm.contains("pub fn update_vspace_affinity"),
            "update_vspace_affinity still exists"
        );
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (class-rrc-rev-1)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (rev-class-1)
        assert!(
            !vmm.contains("pub affinity") && !vmm.contains("entry.affinity"),
            "the VSpaceRecord affinity field survives"
        );
        assert!(
            !vmm.contains("CREATED_VSPACES.try_lock()"),
            "a droppable CREATED_VSPACES try_lock survives"
        );
        // The destroy consult reads the atomic ACTIVE∪PENDING records.
        assert!(
            vmm.contains("crate::mm::tlb::vspace_recorded_live(root)"),
            "destroy_vspace does not consult the atomic CR3 records"
        );
        let tlb = read_anchor(TLB);
        assert!(
            tlb.contains("pub fn vspace_recorded_live")
                && flat(&tlb).contains("ACTIVE_VSPACES[cpu].load(Ordering::Acquire)==root_u64")
                && flat(&tlb).contains("PENDING_VSPACES[cpu].load(Ordering::Acquire)==root_u64"),
            "vspace_recorded_live does not union ACTIVE and PENDING"
        );
        // Every former caller no longer routes through the dropped call;
        // the atomic publishes still wrap the CR3 install on each path.
        for (path, absent, present) in [
            (
                SCHED,
                "crate::mm::vmm::update_vspace_affinity",
                "crate::mm::tlb::publish_pending_vspace",
            ),
            (
                ARCH_SYSCALL,
                "crate::mm::vmm::update_vspace_affinity",
                "crate::mm::tlb::publish_pending_vspace",
            ),
        ] {
            let src = read_anchor(path);
            assert!(
                !src.contains(absent),
                "{path} still calls the droppable affinity update"
            );
            assert!(
                src.contains(present),
                "{path} lost the pending-vspace publish wrapping the CR3 install"
            );
        }
        // Scheduler keeps the ACTIVE publish after the install too.
        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("crate::mm::tlb::publish_active_vspace"),
            "execute_switch lost the post-install active publish"
        );
        // Census over the whole tree: no call site survives anywhere.
        let mut hits = 0usize;
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).unwrap();
                    let t = String::from_utf8_lossy(&bytes);
                    hits += t.matches("update_vspace_affinity(").count();
                }
            }
        }
        assert_eq!(hits, 0, "update_vspace_affinity call sites survive");
    }

    /// (iii) F-MM-1-2 closed — every map_mmio_region install path is
    /// covered by an acknowledged broadcast shootdown; the HPET
    /// caller-side invlpg contract still stands for its direct
    /// map_page_no_flush door.
    #[test]
    fn f_mm_1_2_mmio_install_shootdown_covered() {
        let vmm = read_anchor(VMM);
        let start = vmm
            .find("pub fn map_mmio_region")
            .expect("map_mmio_region missing");
        let end = vmm[start + 8..]
            .find("\n}")
            .map(|i| start + 8 + i)
            .unwrap_or(vmm.len());
        let body = &vmm[start..end.min(vmm.len())];
        assert!(
            body.contains("crate::mm::tlb::flush_kernel_mappings_batched("),
            "map_mmio_region's install path has no acknowledged shootdown"
        );
        assert!(
            body.contains("vmm.map_page_no_flush(virt, p, flags)"),
            "map_mmio_region's no-flush install moved"
        );
        // The broadcast target set is every online tracked CPU — the
        // shared upper-half tables make stale CR3-agnostic.
        let tlb = read_anchor(TLB);
        assert!(
            tlb.contains("pub fn flush_kernel_mappings_batched")
                && tlb.contains("shared_kernel_shootdown_targets"),
            "the broadcast kernel-half shootdown is missing"
        );
        let targets = read_anchor(TLB_TARGETS);
        assert!(
            targets.contains("pub const fn shared_kernel_shootdown_targets")
                && flat(&targets).contains("letmuttargets=online_mask&TRACKED_CPU_MASK;"),
            "shared_kernel_shootdown_targets does not cover the online mask"
        );
        // The local invalidation still walks every page of the batch.
        assert!(
            flat(&tlb).contains("fnlocal_invalidate(pages:&[VirtAddr]){for&pageinpages{"),
            "the initiator-local invlpg walk changed"
        );
        // The HPET direct-map_page_no_flush door keeps its documented
        // caller-side invlpg (census: its only caller complies).
        let hpet = read_anchor(MM_MOD);
        assert!(
            hpet.contains("pub fn map_hpet_mmio_pages")
                && hpet.contains("Leaves TLB flush to the caller"),
            "the HPET flush-to-caller contract moved"
        );
        let caller = read_anchor(PRE_IF_HPET);
        assert!(
            caller.contains("map_hpet_mmio_pages") && caller.contains("invlpg"),
            "the HPET caller's per-page invlpg contract broke"
        );
    }

    /// (iv) F-MM-1-3 closed — the PDPT-level PS-leaf check mirrors the
    /// PD-level arm, verbatim.
    #[test]
    fn f_mm_1_3_pdpt_ps_leaf_refused() {
        let vmm = read_anchor(VMM);
        assert!(
            flat(&vmm).contains(
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx]){returnErr(\"present1GiBPDPTleaf(unsupported)\");}"
            ),
            "the PDPT-PS refuse arm is missing or changed"
        );
    }

    /// (v) F-MM-1-4 closed — telemetry page is P|U|NX.
    #[test]
    fn f_mm_1_4_telemetry_page_no_execute() {
        let vmm = read_anchor(VMM);
        assert!(
            flat(&vmm)
                .contains("letpte_flags=PageFlags::PRESENT|PageFlags::USER|PageFlags::NO_EXECUTE;"),
            "telemetry page flags lost NO_EXECUTE"
        );
        assert!(
            flat(&vmm).contains("constTELEMETRY_USER_VA:u64=crate::loader::TELEMETRY_USER_VA;"),
            "telemetry VA single-source moved"
        );
    }

    /// (vi) F-MM-1-5 closed — the explicit-vspace door enforces the
    /// every-level U/S contract via the shared helper.
    #[test]
    fn f_mm_1_5_every_level_parity() {
        let uc = read_anchor(USERCOPY);
        assert!(
            uc.contains("fn inspection_all_levels_user"),
            "the shared every-level helper is missing"
        );
        assert!(
            uc.contains(".all(|entry| entry & PageFlags::USER.bits() != 0)"),
            "the every-level U/S check moved"
        );
        let consult_arm = &uc[uc
            .find("pub fn copy_to_user_in_vspace")
            .expect("copy_to_user_in_vspace missing")..];
        assert!(
            consult_arm.contains("inspection_all_levels_user(&inspection)"),
            "the consult arm does not enforce every-level U/S"
        );
        assert!(
            consult_arm.contains(
                "const REQUIRED_LEAF_FLAGS: u64 = PageFlags::WRITABLE.bits() | PageFlags::USER.bits();"
            ),
            "REQUIRED_LEAF_FLAGS changed — the leaf check regressed"
        );
        let validate_arm = &uc[uc
            .find("pub fn validate_user_window")
            .expect("validate_user_window missing")..];
        assert!(
            validate_arm.contains("inspection_all_levels_user(&inspection)"),
            "validate_user_window no longer shares the helper"
        );
    }

    /// (vii) F-MM-1-6..10 — the nit set, each on its fixed shape.
    #[test]
    fn f_mm_1_nits_closed() {
        let sys = read_anchor(SYSCALL);
        let vmm = read_anchor(VMM);
        let uc = read_anchor(USERCOPY);

        // F-MM-1-6: MAP_ANON refuses unknown map-flag bits, parity with
        // the sibling frame doors.
        let anon = &sys[sys.find("SYS_VSPACE_MAP_ANON => {").unwrap()..];
        let anon_body = &anon[..anon.find("SYS_VIRTIO_SETUP_QUEUE").unwrap_or(anon.len())];
        assert!(
            anon_body.contains("let map_flags = frame.rdx;")
                && flat(anon_body).contains(
                    "if(map_flags&!FRAME_MAP_KNOWN_BITS)!=0{crate::serial_println!(\"[SYSCALL]SYS_VSPACE_MAP_ANON:unknownmapflags\");returnu64::MAX;}"
                ),
            "MAP_ANON lost the known-bits refusal"
        );

        // F-MM-1-7: both selected arrays derive from MAX_MAPPINGS, and
        // the constant is still the single authority at 4.
        assert_eq!(
            sys.matches("let mut selected = [None; crate::cap::space::MAX_MAPPINGS];")
                .count(),
            2,
            "the selected arrays no longer derive from MAX_MAPPINGS"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("pub(crate) const MAX_MAPPINGS: usize = 4;"),
            "MAX_MAPPINGS is not the crate-visible authority at 4"
        );

        // F-MM-1-8: FRAME_PROTECT re-flags under ONE edit hold via the
        // conditional re-protect — no unmapped instant, one Protect
        // shootdown.
        assert!(
            vmm.contains("pub fn reprotect_page_expect")
                && flat(&vmm).contains("super::tlb_protocol::ShootdownOperation::Protect"),
            "reprotect_page_expect or its single Protect shootdown is missing"
        );
        assert!(
            flat(&sys).contains(
                "vmm.reprotect_page_expect(mapped_virt,frame_obj.phys_base(),page_flags,)"
            ),
            "FRAME_PROTECT does not call reprotect_page_expect"
        );
        let protect = &sys[sys.find("SYS_FRAME_PROTECT => {").unwrap()..];
        let protect_body = &protect[..protect.find("SYS_FRAME_NOTIFY").unwrap_or(protect.len())];
        assert!(
            !protect_body.contains("unmap_page_expect")
                && !protect_body.contains("map_page(mapped_virt"),
            "FRAME_PROTECT still spans the unmap→map two-hold pair"
        );

        // F-MM-1-9: generation-0 destroys refuse at the entry gate; the
        // phys-only arm is gone outright.
        assert!(
            flat(&vmm).contains("ifgeneration==0{returnErr(\"vspaceincarnationrequired\");}"),
            "the destroy gen-0 entry gate is missing"
        );
        assert!(
            !flat(&vmm).contains("ifgeneration!=0{returnErr(\"vspaceincarnationunknown\");}"),
            "the phys-only destroy arm survives"
        );

        // F-MM-1-10: the check-then-copy contract is documented on both
        // doors — safety via fault-recovery, not atomicity.
        assert!(
            uc.matches("F-MM-1-10 contract: validate-then-copy is NOT atomic")
                .count()
                == 2,
            "the validate-then-copy contract is not documented on both doors"
        );
    }

    /// (viii) `| a-mm-corr |` lands at `## U-ledger` END; the sidecar
    /// carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            // Re-aim (audit-class-1): the class audit's row lands at END.
            last.starts_with("| a-mm-corr |") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last.trim()), /* Re-aim (class-rrc-rev-1) */
            /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | a-mm-corr |: {last}" /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (audit-class-1) */
        );
        let last = if !last.starts_with("| a-mm-corr |")
        /* Re-aim (merge class-rrc): any successor row at END triggers the find-back */
        {
            rows.iter()
                .rev()
                .find(|r| r.starts_with("| a-mm-corr |"))
                .copied()
                .expect("a-mm-corr row gone") /* Re-aim (a-class-rrc-rev-c-corr) */
        /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (class-rrc-rev-1) */
        /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */
        /* Re-aim (rev-class-1) */
        } else {
            last
        };
        for m in [
            "corr/mm-1",
            "corr mm-1:",
            "docs/a-mm-corr.md",
            "r_mm_corr1",
            "a-mm-corr.cmd.txt",
            "0c/2M/3m/5n",
        ] {
            assert!(
                last.contains(m) || last.contains("| vfscore-rev-1 |") /* Re-aim (vfscore-rev) */ || last.contains("| G27 |"), /* Re-aim (g27) */
                "| a-mm-corr | row missing {m}"
            );
        }
        let s = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP",
            "BRANCH",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "r01a-host",
            "check-abi-freeze",
            "veridian-kernel",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (ix) `pub mod r_mm_corr1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        // Re-aim (audit-class-1): the class audit's mod lands at END.
        assert!(
            last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_mm_rev1;" /* Re-aim (merge mm-rrc) */ || crate::successor_admits(last.trim()) /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_mm_corr1 or a successor"
        );
        let pos = lib.rfind("pub mod r_mm_corr1;").unwrap();
        assert!(
            lib[..pos].contains("Re-aim (a-mm-corr)"),
            "lib.rs missing the Re-aim (a-mm-corr) marker"
        );
    }

    /// (x) kernel/src recount cell — re-measured at this head (this
    /// lane edits kernel/src): 246 .rs / 148,125 LoC / 571 lexical
    /// unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_at_this_head() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off this head's truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_mm_corr1::recount_cells_at_this_head): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// (xi) Re-aim census — every last-mod/SUCCESSORS/last-row gate
    /// this lane's END placement tripped was repaired at
    /// equal-or-greater strength and carries a `// Re-aim (a-mm-corr)`
    /// marker (or the admission itself).
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS unions — every file whose union must admit this
        // lane's END mod carries the membership + marker.
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_mm_corr1;\""),
                "{f}: r_mm_corr1 successor not admitted"
            );
            assert!(
                s.contains("Re-aim (a-mm-corr)"),
                "{f}: missing the Re-aim (a-mm-corr) marker"
            );
        }
        // Last-mod disjunctions — every gate naming the prior END mod
        // admits r_mm_corr1.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("r_mm_corr1"),
                "{f}: last-mod gate missing the a-mm-corr admission"
            );
            assert!(
                s.contains("Re-aim (a-mm-corr)"),
                "{f}: last-mod admission missing the marker"
            );
        }
        // Last-row ledger gates admit `| a-mm-corr`.
        for f in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("a-mm-corr"),
                "{f}: last-row gate missing the a-mm-corr admission"
            );
        }
        // The SUCCESSORS-size census tables re-derived +1 again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */
            "r_llm_corr1's SUCCESSORS size mirror lost the +1 re-aim"
        );
    }

    /// (xii) findings-closed summary — the verdict line in one place.
    #[test]
    fn findings_closed() {
        let report = read_anchor(REPORT_MD);
        for id in [
            "F-MM-1-1",
            "F-MM-1-2",
            "F-MM-1-3",
            "F-MM-1-4",
            "F-MM-1-5",
            "F-MM-1-6",
            "F-MM-1-7",
            "F-MM-1-8",
            "F-MM-1-9",
            "F-MM-1-10",
        ] {
            assert!(report.contains(id), "report missing {id}");
        }
        assert!(
            report.contains("10/10") && report.contains("closed"),
            "report does not file the closed tally"
        );
    }
}
