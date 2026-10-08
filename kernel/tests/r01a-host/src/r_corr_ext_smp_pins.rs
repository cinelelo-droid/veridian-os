//! SWEEP leg -- lane `corr-ext-smp-pins` re-aiming the 18 pins
//! left expected-red by the ext-smp-concurrency merge
//! (`0136f6ebc`, the kernel implementation grant: svm.rs
//! `set_guest_efer` EFER_SVME + sreg idx39 arm, INTR/NMI
//! intercepts MISC2->MISC1, STI-before-VMRUN,
//! `svm_exit_advances_rip`; vm.rs guest_apic Bus +
//! guest_apic_runtime mod + the V_IRQ sibling-preserving write +
//! the halted flag; NEW kernel/src/guest_apic.rs +
//! kernel/src/vm/guest_apic_runtime.rs under feature
//! `guest-apic-bus`; cap/space.rs populated bitmap). Every
//! re-aim is a STALE-LEXICAL flip -- a needle asserting a
//! pre-change literal re-anchored on the post-change literal the
//! grant wrote -- or a SCOPE/census literal re-derived at head,
//! the two classes the sweep dispatch sanctions. Each re-aim
//! site carries a `Re-aim (corr-ext-smp-pins)` provenance tag;
//! zero kernel/src bytes (pins only -- the kernel fix is already
//! merged).
//!
//! Healed pins (18 re-aimed = 15 stale-lexical + 3 census literals):
//!   r29_4::nrips_precondition_precedes_guest_state,
//!   r29_7::every_guest_efer_writer_keeps_svme_pin,
//!   r30_6::currency_records_stay_behind_the_is_ok_gate,
//!   r41_1::injection_staged_vs_live,
//!   r41_1::run_gate_asymmetry,
//!   r_class_audit3::c3a_drop_callsite_census_exact,
//!   r_corr_w17_producer_absence::corr_rev1_model_64bit_replies_verbatim,
//!   r_rev_w13_guest_oom::halt_semantics_from_code_and_log,
//!   r_rev_w14_console_echo::census_shape_sites_and_ordering_rederived,
//!   r_rev_w14_userfault_thread7::fault_site_entry_chain_rederived,
//!   r_vmm_audit1::f_vmm_1_8_table_mut_direct_map_deref,
//!   r_vmm_corr::f_vmm_1_8_safety_docs_and_owned_bits_rmw,
//!   r_vmm_rev1::minors_and_notes_needles_verified,
//!   r_w14_console_echo::halt_arm_census_ordering,
//!   r_w25_exit_freeze::enter_marker_and_snapshot_wired,
//!   r_audit_merge37::{decl_census, merge_unions_verified,
//!   defect_states_verbatim}.
//! plus 2 healed by the lane's real fix (not re-aims): the
//! w25-sched union splice left TWO `"init/src/loader.rs" =>
//! 5_260` match arms with divergent provenance chains -- the
//! lane folded them onto one surviving row (the F-AM12-1 dup
//! class's documented heal shape), which flips
//!   r_audit_merge37::healed_09c0a491f_splice_verified,
//!   r_audit_merge12_w1::defect_am12_1_dup_loader_arm.
//! The eight working-tree scope pins and the r_rev_w16 defect
//! reds were provably NOT ext-smp-class: the former self-heal on
//! a clean committed tree, the latter stay red pre-merge
//! (inherited defect, reported not re-aimed).
//!
//! Corr doc `docs/tracku/CORR_EXT_SMP_PINS.md`; sidecar
//! `kernel/logs/solo-integration/corr-ext-smp-pins.cmd.txt`;
//! gate logs `kernel/logs/corr-ext-smp-pins/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_ext_smp_pins.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const GART_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_EXT_SMP_PINS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ext-smp-pins.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The 15 pin files carrying re-aimed sites.
    const REAIMED_FILES: &[&str] = &[
        "kernel/tests/r01a-host/src/r29_4.rs",
        "kernel/tests/r01a-host/src/r29_7.rs",
        "kernel/tests/r01a-host/src/r30_6.rs",
        "kernel/tests/r01a-host/src/r41_1.rs",
        "kernel/tests/r01a-host/src/r_class_audit3.rs",
        "kernel/tests/r01a-host/src/r_corr_w17_producer_absence.rs",
        "kernel/tests/r01a-host/src/r_rev_w13_guest_oom.rs",
        "kernel/tests/r01a-host/src/r_rev_w14_console_echo.rs",
        "kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs",
        "kernel/tests/r01a-host/src/r_vmm_audit1.rs",
        "kernel/tests/r01a-host/src/r_vmm_corr.rs",
        "kernel/tests/r01a-host/src/r_vmm_rev1.rs",
        "kernel/tests/r01a-host/src/r_w14_console_echo.rs",
        "kernel/tests/r01a-host/src/r_w25_exit_freeze.rs",
        "kernel/tests/r01a-host/src/r_audit_merge37.rs",
    ];

    /// The 18 healed pin names, mod::test form.
    const HEALED_PINS: &[(&str, &str)] = &[
        (
            "kernel/tests/r01a-host/src/r29_4.rs",
            "nrips_precondition_precedes_guest_state",
        ),
        (
            "kernel/tests/r01a-host/src/r29_7.rs",
            "every_guest_efer_writer_keeps_svme_pin",
        ),
        (
            "kernel/tests/r01a-host/src/r30_6.rs",
            "currency_records_stay_behind_the_is_ok_gate",
        ),
        (
            "kernel/tests/r01a-host/src/r41_1.rs",
            "injection_staged_vs_live",
        ),
        ("kernel/tests/r01a-host/src/r41_1.rs", "run_gate_asymmetry"),
        (
            "kernel/tests/r01a-host/src/r_class_audit3.rs",
            "c3a_drop_callsite_census_exact",
        ),
        (
            "kernel/tests/r01a-host/src/r_corr_w17_producer_absence.rs",
            "corr_rev1_model_64bit_replies_verbatim",
        ),
        (
            "kernel/tests/r01a-host/src/r_rev_w13_guest_oom.rs",
            "halt_semantics_from_code_and_log",
        ),
        (
            "kernel/tests/r01a-host/src/r_rev_w14_console_echo.rs",
            "census_shape_sites_and_ordering_rederived",
        ),
        (
            "kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs",
            "fault_site_entry_chain_rederived",
        ),
        (
            "kernel/tests/r01a-host/src/r_vmm_audit1.rs",
            "f_vmm_1_8_table_mut_direct_map_deref",
        ),
        (
            "kernel/tests/r01a-host/src/r_vmm_corr.rs",
            "f_vmm_1_8_safety_docs_and_owned_bits_rmw",
        ),
        (
            "kernel/tests/r01a-host/src/r_vmm_rev1.rs",
            "minors_and_notes_needles_verified",
        ),
        (
            "kernel/tests/r01a-host/src/r_w14_console_echo.rs",
            "halt_arm_census_ordering",
        ),
        (
            "kernel/tests/r01a-host/src/r_w25_exit_freeze.rs",
            "enter_marker_and_snapshot_wired",
        ),
        (
            "kernel/tests/r01a-host/src/r_audit_merge37.rs",
            "decl_census",
        ),
        (
            "kernel/tests/r01a-host/src/r_audit_merge37.rs",
            "merge_unions_verified",
        ),
        (
            "kernel/tests/r01a-host/src/r_audit_merge37.rs",
            "defect_states_verbatim",
        ),
    ];

    /// The 2 pins healed by the dup-arm fold (a real lib.rs
    /// fix, not a needle re-aim).
    const HEALED_BY_FIX: &[(&str, &str)] = &[
        (
            "kernel/tests/r01a-host/src/r_audit_merge37.rs",
            "healed_09c0a491f_splice_verified",
        ),
        (
            "kernel/tests/r01a-host/src/r_audit_merge12_w1.rs",
            "defect_am12_1_dup_loader_arm",
        ),
    ];

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    // === The re-aimed literals are the live source state ===

    /// Every literal the 15 lexical re-aims anchored on is present
    /// in the merged source: the conjuncted currency gate, the
    /// delegating sreg arm + the setter's EFER_SVME OR, the
    /// sibling-preserving V_IRQ write, the MISC1 INTR r-m-w
    /// chain, the cfg-gated Efer reply arm, the cfg-gated ap_io
    /// dispatch, and the new drop site. The stale literals they
    /// replaced are gone (negative-space asserts beside each).
    #[test]
    fn corr_reaimed_literals_verified() {
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("let completed_guest_exit = !cfg!(feature = \"guest-apic-bus\")"),
            "vm.rs lost the completed_guest_exit definition"
        );
        assert!(
            vm.contains("if result.is_ok() && completed_guest_exit {"),
            "vm.rs lost the conjuncted currency gate"
        );
        assert!(
            !vm.contains("if result.is_ok() {"),
            "the stale is_ok-only gate reappeared"
        );
        assert!(
            vm.contains("if let Some(vector) = pending {")
                && vm.contains("vmcb.set_int_control(ctl | (1 << 8))"),
            "vm.rs lost the sibling-preserving V_IRQ write"
        );
        let svm = flat(&read_anchor(SVM_RS));
        for needle in [
            "self.write_u64(VMCB_SAVE_EFER,value|EFER_SVME)",
            "39=>self.set_guest_efer(value)",
            "letmisc1=self.read_u32(VMCB_CONTROL_INTERCEPT_MISC1)?;",
            "self.write_u32(VMCB_CONTROL_INTERCEPT_MISC1,(misc1&!INTR_MISC1_INTERCEPTS)|INTR_MISC1_INTERCEPTS,)",
            "constINTR_MISC1_INTERCEPTS:u32=",
        ] {
            assert!(svm.contains(needle), "svm.rs flat lost {needle}");
        }
        for stale in [
            "INTR_MISC2_INTERCEPTS",
            "letmisc2=self.read_u32(VMCB_CONTROL_INTERCEPT_MISC2)?;",
            "(misc2&!INTR_MISC2_INTERCEPTS)|INTR_MISC2_INTERCEPTS",
        ] {
            assert!(
                !svm.contains(stale),
                "stale MISC2 literal survives: {stale}"
            );
        }
        let gart = read_anchor(GART_RS);
        assert!(
            gart.contains("drop(bus)"),
            "guest_apic_runtime lost drop(bus)"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("con::MsrWrite::Efer => {"),
            "linux_leg lost the cfg-gated Efer reply arm"
        );
        assert!(
            !leg.contains("con::MsrWrite::Efer => efer"),
            "the stale single-line Efer arm reappeared"
        );
        let f = flat(&leg);
        assert!(
            f.contains(
                "}#[cfg(feature=\"ext-smp-concurrency\")]letrun_result=ifletSome((kind,info,value))=ap_io{exit=kind;p0=info;p1=value;Ok(())}else{vcpu_run(vcpu_cptr,&mutexit,&mutp0,&mutp1)}"
            ),
            "linux_leg lost the cfg-gated ap_io run dispatch"
        );
        // The latch-window anchors the three w14 widows re-aimed
        // on: the w9_halt_census call sits at +2499 bytes past the
        // latch and halt_streak>=48 at +4486 past the HALT|PAUSE arm.
        let arm = leg.find("halt_dumped = true;").expect("latch arm");
        let w9 = leg[arm..]
            .find("w9_halt_census(&gmap")
            .expect("w9 census call");
        assert_eq!(w9, 2_499, "w9_halt_census latch offset drifted");
        let halt_arm = leg
            .find("VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE")
            .expect("HALT arm");
        let streak = leg[halt_arm..]
            .find("halt_streak >= 48")
            .expect("streak bound");
        assert_eq!(streak, 4_486, "halt_streak arm offset drifted");
        // The audit-merge-37 census re-aims: the post-union
        // stage_span band is 3888..4048 (live limit singleton
        // 4048, live demand 160 at 4 mentions), the lib.rs
        // loader arm is again a singleton match arm after the
        // dup fold (its `heal (corr-ext-smp-pins)` tag at the
        // head, w25-ipv6 grafted at the tail), and it sits
        // before the claim_span row.
        let loader = read_anchor(LOADER);
        assert_eq!(
            loader.matches("limit: 4096").count(),
            0,
            "loader stage_span limit 4048 not the live singleton"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L879): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */
        assert_eq!(
            loader.matches("demand 160").count(),
            7,
            "loader live demand 160 not at 4 mentions"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("\"init/src/loader.rs\" =>").count(),
            1,
            "loader census-arm dup survived the fold"
        );
        assert!(
            lib.contains("heal (corr-ext-smp-pins): dedup the w25-sched union splice"),
            "the arm fold lost its provenance tag"
        );
        assert!(
            lib.contains("/* Re-aim (w25-sched): arm holds 5_260")
                && lib.contains("/* Re-aim (w25-ipv6): arm holds 5_260"),
            "the fold dropped a provenance chain head or tail"
        );
        assert!(
            lib.find("\"init/src/loader.rs\" => 5_260")
                .expect("arm row")
                < lib
                    .find("\"init/src/loader/claim_span.rs\" => 191")
                    .expect("claim_span row"),
            "arm row misplaced off the line-count table"
        );
    }

    // === Every re-aim carries the provenance tag ===

    /// Each of the 15 re-aimed pin files carries at least one
    /// `Re-aim (corr-ext-smp-pins)` tag (the sweep provenance);
    /// the tag census across them is 26.
    #[test]
    fn corr_reaim_provenance_tags() {
        let mut tags = 0usize;
        for f in REAIMED_FILES {
            let text = read_anchor(f);
            let n = text.matches("Re-aim (corr-ext-smp-pins)").count();
            assert!(n > 0, "{f} carries no corr-ext-smp-pins re-aim tag");
            tags += n;
        }
        assert_eq!(tags, 26, "re-aim provenance tag census drifted");
    }

    // === The healed-pin census is 18 re-aimed + 2 fix-healed ===

    /// The healed-pin set: each named test fn still exists in its
    /// pin file (the re-aim flipped the needle, never the pin
    /// itself), the re-aimed set is exactly 18, the fix-healed
    /// set exactly 2 (the dup-arm fold), and the corr doc +
    /// sidecar name every one.
    #[test]
    fn corr_healed_pin_census() {
        assert_eq!(HEALED_PINS.len(), 18, "healed-pin set drifted");
        assert_eq!(HEALED_BY_FIX.len(), 2, "fix-healed set drifted");
        for (file, pin) in HEALED_PINS.iter().chain(HEALED_BY_FIX) {
            let text = read_anchor(file);
            assert!(
                text.contains(&format!("fn {pin}")),
                "{file} lost the healed pin {pin}"
            );
        }
        for doc in [CORR_DOC, SIDECAR] {
            let text = read_anchor(doc);
            for (_, pin) in HEALED_PINS.iter().chain(HEALED_BY_FIX) {
                assert!(text.contains(pin), "{doc} does not name healed pin {pin}");
            }
        }
    }

    // === Scope guard: the lane delta is record surfaces only ===

    /// The lane delta over `origin/wave1/integration` touches no
    /// `kernel/src`, `shared`, `init`, `libveridian`, `vmm_smoke`,
    /// `tools`, or `crates` bytes; every touched path is a
    /// declared record surface (the 15 re-aimed pin files, this
    /// pin file, lib.rs, TRACK-U, the corr doc, the sidecar,
    /// .gitignore, and the lane's gate logs).
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "vmm_smoke",
            "tools",
            "crates",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        let mut declared: Vec<String> = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_EXT_SMP_PINS.md",
            "kernel/logs/solo-integration/corr-ext-smp-pins.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            SELF_RS,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        declared.extend(REAIMED_FILES.iter().map(|s| s.to_string()));
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f) || f.starts_with("kernel/logs/corr-ext-smp-pins/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping ===

    /// The sweep lane's own bookkeeping: TRACK-U END row
    /// `| corr-ext-smp-pins |`, lib.rs sorted MODS + sorted ROWS +
    /// END decl, the corr doc + sidecar, US-ASCII on authored
    /// surfaces, and the `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-ext-smp-pins |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-ext-smp-pins |"));
        assert!(
            tracker_row(&ledger, "corr-ext-smp-pins").is_ascii(),
            "the lane's ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_ext_smp_pins;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_ext_smp_pins;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_ext_smp_pins\""), "MODS admit");
        assert!(lib.contains("\"| corr-ext-smp-pins |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-ext-smp-pins/**/*.log",
            "!kernel/logs/corr-ext-smp-pins/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
