//! CORRECTIVE leg -- lane `corr-w21-efer-door` closing all
//! five findings of the hostile review `rev-w21-efer-door`
//! (verdict REVISE -- 0c/0M/2m/3n, report
//! `kernel/logs/rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md`).
//! The `defect_*_w21ed_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w21_efer_door.rs assert the
//! corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). Closures
//! land on the efer-door lane's own report machinery -- the
//! impl doc `docs/tracku/W21_EFER_DOOR.md`, the impl sidecar
//! `kernel/logs/solo-integration/w21-efer-door.cmd.txt`, the
//! TRACK-U impl row, and the lib.rs decl blocks -- plus the
//! ONE review-sanctioned production token
//! `.unwrap_or(false)` -> `.unwrap_or(true)` at the fold's
//! `efer_wrmsr_illegal` call (F-W21ED-REV-4: a legality gate
//! fails closed on vmread error; the verified SDM predicate,
//! fold placement, RIP hold, and exit remap are untouched).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W21ED-REV-1 (m) -- the committed carrier log re-derives
//!      ONE boot with two machine_restart traversals (w17r
//!      gen=0, a single clean 0.000000 banner, two clean
//!      restart notices, one terminal recursive-fault
//!      verdict, and the ||||X||| block bounded inside the
//!      w9 logbuf replay window); the doc, impl sidecar, and
//!      TRACK-U row carry the corrected framing and none of
//!      the refuted phrases.
//!  F-W21ED-REV-2 (m) -- the impl sidecar's EXPECTED-RED
//!      names the observed +9 (the kernel/src recount family
//!      x6 + unsafe-docs + audit-merge22 + w4bz), every named
//!      pin re-derived as a real test in its file, and the
//!      eight phantom r_rev_w18/w19 names are gone.
//!  F-W21ED-REV-3 (n) -- `emulate_cr0_write` is re-parsed out
//!      of vmx.rs (forces EFER.LMA=1 on any PG=1 CR0 write
//!      with no LME term in the arm -- LMA=1/LME=0 composes);
//!      the doc names the residual and bounds the
//!      impossible-state claim to the named wedge.
//!  F-W21ED-REV-4 (n) -- the fold gate's unwrap_or at the
//!      `efer_wrmsr_illegal` call is re-derived as
//!      fail-closed (`true`) with the SDM machinery verbatim.
//!  F-W21ED-REV-5 (n) -- `pub mod r_w21_efer_door;` carries
//!      the sibling END-decl comment block (and the truncated
//!      `r_rev_w21_efer_door` decl head is completed).
//!
//! Corr doc `docs/tracku/CORR_W21_EFER_DOOR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w21-efer-door.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CARRIER_LOG: &str = "kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_EFER_DOOR.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-efer-door.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w21_efer_door.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W21_EFER_DOOR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w21-efer-door.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w21_efer_door.rs";
    const MARK: &str = "corr (w21-efer-door";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// First line number (1-based) containing a needle.
    fn line_of(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing line {needle}"))
            + 1
    }

    // === F-W21ED-REV-1 (m): ONE boot, two traversals ===

    /// The committed log re-derives the corrected claim: `w17r
    /// gen=0` (no machine generation commits), exactly one
    /// clean 0.000000 banner, two clean `[guest]` restart
    /// notices and one `[guest]` recursive-fault verdict, and
    /// the replayed copies of those lines sit strictly inside
    /// the `w9 logbuf hit`..`w9 logbuf end` window (a dump
    /// artifact of the same boot's ring, not a further boot).
    /// Doc, impl sidecar, and TRACK-U row carry the corrected
    /// framing and none of the refuted phrases.
    #[test]
    fn corr_rev1_one_boot_two_traversals() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0"),
            "w17r gen=0 census drifted"
        );
        assert_eq!(
            count_lines(&log, "[    0.000000] Linux version"),
            1,
            "a completed second boot would re-print the banner"
        );
        // The replay windows are bounded: every extra
        // "Rebooting in 1 seconds" and "Fixing recursive fault"
        // copy sits between a `w9 logbuf hit` and its `w9
        // logbuf end` -- dump artifacts, not live guest output.
        let hits: Vec<usize> = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w9 logbuf hit"))
            .map(|(i, _)| i + 1)
            .collect();
        let ends: Vec<usize> = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w9 logbuf end"))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(hits.len(), ends.len(), "logbuf replay windows unbalanced");
        assert!(!hits.is_empty(), "logbuf replay absent");
        for (lineno, l) in log.lines().enumerate() {
            if l.contains("Rebooting in 1 seconds") || l.contains("Fixing recursive fault") {
                let live = l.starts_with("[guest]");
                let in_replay = hits
                    .iter()
                    .zip(ends.iter())
                    .any(|(h, e)| lineno + 1 > *h && lineno + 1 < *e);
                assert!(
                    live ^ in_replay,
                    "line {} is neither clean guest output nor \
                     a bounded replay copy",
                    lineno + 1
                );
            }
        }
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("Rebooting in 1 seconds") && l.starts_with("[guest]"))
                .count(),
            2,
            "expected two live restart traversals"
        );
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("Fixing recursive fault") && l.starts_with("[guest]"))
                .count(),
            1,
            "expected the single terminal recursive-fault verdict"
        );
        // Guest stamps stay monotonic across both traversals --
        // a real reboot re-arms the clock and re-prints the
        // 0.000000 banner (of which exactly one exists).
        let stamps: Vec<u64> = log
            .lines()
            .filter(|l| {
                l.starts_with("[guest]")
                    && (l.contains("Rebooting in 1 seconds")
                        || l.contains("Fixing recursive fault"))
            })
            .map(|l| {
                // [guest] [  72.572917] ... -- the stamp is the
                // SECOND bracketed field.
                let close = l.find(']').expect("prefix close");
                let b = l[close..].find('[').expect("stamp open") + close;
                let e = l[b + 1..].find(']').expect("stamp close");
                l[b + 1..b + 1 + e]
                    .trim()
                    .replace('.', "")
                    .parse::<u64>()
                    .expect("guest stamp parses")
            })
            .collect();
        assert_eq!(stamps.len(), 3, "traversal stamp census drifted");
        assert!(
            stamps.windows(2).all(|w| w[1] > w[0]),
            "guest clock re-armed -- a reboot completed"
        );
        // Corrected surfaces: the refuted phrases are gone and
        // the one-boot framing is named.
        let doc = read_anchor(LANE_DOC);
        for phrase in ["second boot", "both boots", "BOTH boots", "still reboots"] {
            assert!(!doc.contains(phrase), "REV-1: doc still carries `{phrase}`");
        }
        for needle in ["ONE boot", "machine_restart", "gen=0"] {
            assert!(
                doc.contains(needle),
                "REV-1: doc lost the one-boot framing {needle}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("one per boot") && !sidecar.contains("second boot"),
            "REV-1: impl sidecar still frames two boots"
        );
        assert!(
            sidecar.contains("machine_restart traversal") && sidecar.contains("gen=0"),
            "REV-1: sidecar lost the one-boot evidence"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w21-efer-door |"))
            .expect("impl ledger row");
        assert!(
            !row.contains("SECOND boot") && !row.contains("still reboots"),
            "REV-1: ledger row still frames a completed reboot"
        );
        assert!(row.contains("machine_restart"), "row lost the traversal");
    }

    // === F-W21ED-REV-2 (m): sidecar names the observed +9 ===

    /// Every named pin is re-derived as a real test in its own
    /// file (the recount family diffs kernel/src bytes, the
    /// unsafe-docs pin diffs the reviewed-lane doc, the
    /// audit pin recounts TRACK-U rows, w4bz needles the fold
    /// advance), the eight phantom r_rev_w18/w19
    /// review_bookkeeping names are gone from the sidecar,
    /// and the +9 count is kept.
    #[test]
    fn corr_rev2_sidecar_names_observed_reds() {
        let sc = read_anchor(LANE_SIDECAR);
        let observed: [(&str, &str); 9] = [
            ("r_rev_w15_blk_mount", "zero_production_bytes"),
            (
                "r_rev_w15_exception_delivery",
                "zero_production_bytes_rederived",
            ),
            ("r_rev_w15_init_runs", "zero_production_bytes_rederived"),
            ("r_rev_w15_net_bind", "zero_production_bytes_rederived"),
            ("r_rev_w16_nohz_broadcast", "zero_production_bytes"),
            ("r_rev_w20_pdptr_shadow", "zero_unowned_production_bytes"),
            ("r_rev_w16_unsafe_docs", "bookkeeping"),
            ("r_audit_merge22", "merge_unions_verified"),
            ("r_rev_w4_bzimage_consumer", "exit_evidence_honesty"),
        ];
        for (file_mod, test_name) in observed {
            assert!(
                sc.contains(file_mod),
                "REV-2: sidecar lost observed red {file_mod}"
            );
            // Behavioral: the named pin is a real test in its
            // own file.
            let pin = read_anchor(&format!("kernel/tests/r01a-host/src/{file_mod}.rs"));
            assert!(
                pin.contains(&format!("fn {test_name}")),
                "REV-2: {file_mod}::{test_name} is not a real test"
            );
        }
        // The eight phantoms assert their own lanes' artifacts
        // and never fired at either tip; none may be named.
        for phantom in [
            "r_rev_w18_starve_bound",
            "r_rev_w18_syscall_census",
            "r_rev_w19_net_traffic",
            "r_rev_w19_probe_wedge",
            "r_rev_w19_reset_trampoline",
            "r_rev_w19_rng_bind",
            "r_rev_w19_second_boot",
            "r_rev_w19_vm_reset_op",
        ] {
            assert!(
                !sc.contains(phantom),
                "REV-2: sidecar still names phantom {phantom}"
            );
        }
        assert!(sc.contains("9 new reds"), "REV-2: +9 count lost");
    }

    // === F-W21ED-REV-3 (n): the LMA=1/LME=0 residual named ===

    /// `emulate_cr0_write` is re-parsed from vmx.rs: its PG=1
    /// arm is `efer |= EFER_LMA`, now gated on the LME conjunct
    /// (silicon reads LMA = LME && PG) -- the residual this test
    /// was bound to is closed by w25-vmx-ept (F-VMX-02). The doc
    /// still names the historical residual and the impossible-state
    /// claim stays bounded to the named wedge.
    #[test]
    fn corr_rev3_cr0_lma_residual_named() {
        let vmx = read_anchor(VMX);
        let start = vmx
            .find("pub(crate) fn emulate_cr0_write")
            .expect("emulate_cr0_write gone");
        let tail = &vmx[start..];
        let end = tail
            .find("sync_ia32e_entry_bit(efer)")
            .expect("emulate_cr0_write tail gone");
        let body = &tail[..end];
        // Re-aim (w25-vmx-ept): the tripwire fired -- LME gates the
        // LMA force, so the bound now asserts the fixed conjunct.
        assert!(
            body.contains("if value & CR0_PG != 0 && efer & EFER_LME != 0")
                && body.contains("efer |= EFER_LMA;"),
            "emulate_cr0_write lost the LME && PG conjunction"
        );
        // Re-aim (w25-vmx-ept): was `!body.contains("EFER_LME")` --
        // the residual is fixed, so the conjunct's presence is now
        // the asserted shape.
        assert!(body.contains("EFER_LME"), "the LME conjunct regressed");
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("LMA=1") && doc.contains("emulate_cr0_write"),
            "REV-3: doc does not name the emulate_cr0_write \
             LMA=1/LME=0 residual"
        );
        assert!(
            doc.contains("cannot compose through the guest's\nWRMSR path"),
            "REV-3: the impossible-state claim is unbounded"
        );
    }

    // === F-W21ED-REV-4 (n): the legality gate fails closed ===

    /// The fold call site is re-derived fail-closed:
    /// `.unwrap_or(true)` -- a vmread error cannot prove the
    /// write legal, so the gate refuses (delivers #GP) rather
    /// than passes. The verified machinery is verbatim: the
    /// `w21_efer_gp` gate shape, the RIP-hold advance gate,
    /// and the Exception{0xd, Some(0)} remap.
    #[test]
    fn corr_rev4_legality_fails_closed() {
        let run = read_anchor(VMXRUN);
        let call = "vmx::efer_wrmsr_illegal((frame.rdx << 32) | (frame.rax & 0xffff_ffff))";
        assert!(
            run.contains(&format!("{call}.unwrap_or(true)")),
            "REV-4: the gate is not fail-closed"
        );
        assert!(
            !run.contains(&format!("{call}.unwrap_or(false)")),
            "REV-4: fail-open polarity still present"
        );
        for needle in [
            "let w21_efer_gp = !entry_failed",
            "frame.rcx as u32 == vmx::IA32_EFER",
            "!w21_efer_gp && exit_advances_rip(ctx.basic_reason)",
            "vector: 0x0d,",
            "error_code: Some(0),",
        ] {
            assert!(
                run.contains(needle),
                "REV-4: verified machinery drifted: {needle}"
            );
        }
    }

    // === F-W21ED-REV-5 (n): the END-decl comment block ===

    /// `pub mod r_w21_efer_door;` carries the sibling comment
    /// block convention (description + file refs + the
    /// successor_admits hatch closer), and the truncated
    /// `r_rev_w21_efer_door` decl head is completed in the
    /// same pass.
    #[test]
    fn corr_rev5_decl_comment_blocks() {
        let lib = read_anchor(LIB);
        let decl = "pub mod r_w21_efer_door;";
        let pos = decl_pos(&lib, decl);
        // The immediately preceding lines are the lane's
        // comment block closing with the hatch.
        let head = lib[..pos].lines().rev().take(16).collect::<Vec<_>>();
        let block = head.iter().rev().copied().collect::<String>();
        assert!(
            block.contains("`r_w21_efer_door` -- lane w21-efer-door"),
            "REV-5: impl decl head missing"
        );
        assert!(
            block.contains("Decl at END") && block.contains("successor_admits hatch"),
            "REV-5: impl decl block lacks the hatch closer"
        );
        // The rev decl's head is completed too.
        let rev_pos = decl_pos(&lib, "pub mod r_rev_w21_efer_door;");
        let rev_head = lib[..rev_pos].lines().rev().take(24).collect::<Vec<_>>();
        let rev_block = rev_head.iter().rev().copied().collect::<String>();
        assert!(
            rev_block.contains("`r_rev_w21_efer_door` -- lane rev-w21-efer-door"),
            "rev decl head still truncated"
        );
    }

    /// Byte offset of the first occurrence of a decl.
    fn decl_pos(src: &str, decl: &str) -> usize {
        src.find(decl).unwrap_or_else(|| panic!("missing {decl}"))
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w21ed_rev*` pin is present verbatim in
    /// the frozen review file, every finding id is named in
    /// the review doc, and the corrective addendum closes
    /// exactly the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w21ed_rev1_one_boot_two_traversals",
            "defect_m_w21ed_rev2_sidecar_names_observed_reds",
            "defect_n_w21ed_rev3_residual_names_cr0_lma",
            "defect_n_w21ed_rev4_legality_fails_closed",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W21ED-REV-{n}")),
                "finding F-W21ED-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar + .gitignore negation all present;
    /// US-ASCII on this file, the corr doc, the corrected impl
    /// doc/sidecar, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w21-efer-door |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w21-efer-door |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w21_efer_door;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w21_efer_door;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w21_efer_door\""), "MODS admit");
        assert!(lib.contains("\"| corr-w21-efer-door |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W21ED-REV-{n}")),
                "corr doc missing F-W21ED-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w21-efer-door/**/*.log"),
            "gitignore negation missing"
        );
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, LANE_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
