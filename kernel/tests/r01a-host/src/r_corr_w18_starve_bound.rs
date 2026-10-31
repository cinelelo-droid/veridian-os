//! CORRECTIVE leg -- lane `corr-w18-starve-bound` closing all
//! four findings of the hostile review `rev-w18-starve-bound`
//! (verdict REVISE -- 0c/0M/4m/0n,
//! `kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md`).
//! The `defect_m_w18sb_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w18_starve_bound.rs assert
//! the correct state and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). Zero
//! `kernel/src`/`shared/`/`vmm_smoke`/`tools` bytes -- every
//! finding was boundary text, not mechanism.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W18SB-REV-1 (m) -- the census-void span reads the
//!      artifact's own 39,719 lines (not the sibling
//!      w17-inject-starvation log's 84,141), and the pre-fix
//!      `w4 run done` reads exits=5090 (:39696) -- corrected in
//!      the doc, the TRACK-U row cell, the lib.rs END comment,
//!      and the lane sidecar.
//!  F-W18SB-REV-2 (m) -- the residual refuse boundary
//!      enumerates every class the occupied pre-pass rejects:
//!      vector<32 over staged<32, >=32 over staged<32,
//!      >=32 over staged>=32, the non-demotable pending-latch
//!      shapes, and SVM V_IRQ.
//!  F-W18SB-REV-3 (m) -- the residual boundary names F-DA-1:
//!      an admitted >=32 commit can starve indefinitely inside
//!      `staged_inject_tail` (the door never inspects T;
//!      promotion fires only on `head=None`) --
//!      `defect_da1_older_tail_cannot_starve_behind_new_commits`
//!      stays expected-red on this tree.
//!  F-W18SB-REV-4 (m) -- `w17 demote vec=0xec exc=0xe` reads
//!      correctly: `exc=` is the committing vector (print args
//!      `(staged, vector)`), the tail element carries the
//!      demoted head's `staged_inject_code` (None for 0xec),
//!      and the commit's code rides the new staged head.
//!
//! Corr doc `docs/tracku/W18_STARVE_BOUND_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w18-starve-bound.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const W17CR_LOG: &str = "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const IMPL_DOC: &str = "docs/tracku/W18_STARVE_BOUND.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w18-starve-bound.cmd.txt";
    const AUDIT_DOC: &str = "kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w18_starve_bound.rs";
    const CORR_DOC: &str = "docs/tracku/W18_STARVE_BOUND_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w18-starve-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w18_starve_bound.rs";
    const MARK: &str = "corr (w18-starve-bound)";

    /// Line number (1-based) of `needle` in `src`.
    fn line_of(src: &str, needle: &str) -> usize {
        src.match_indices(needle)
            .next()
            .map(|(i, _)| src[..i].lines().count())
            .unwrap_or(0)
    }

    /// The TRACK-U cell of a `| lane |` row (row start through the
    /// defect pin's own 8000-byte window).
    fn row_window<'a>(tracker: &'a str, row: &str) -> &'a str {
        let pos = tracker.find(row).unwrap_or_else(|| panic!("missing {row}"));
        &tracker[pos..(pos + 8000).min(tracker.len())]
    }

    // === F-W18SB-REV-1 (m): census literals match the artifacts ===

    /// Both corrected figures re-derived from the committed log
    /// itself: the artifact is 39,719 lines and its `w4 run done`
    /// at :39696 reads exits=5090. Every propagation surface --
    /// doc, TRACK-U row cell, lib.rs END comment, sidecar -- now
    /// carries the corrected value, marked with the corr tag.
    #[test]
    fn corr_rev1_census_literals_rederived() {
        let log = read_anchor(W17CR_LOG);
        assert_eq!(
            log.lines().count(),
            39719,
            "w17-clean-reboot canonical line count re-derived"
        );
        let done_pos = line_of(&log, "w4 run done: exits=");
        assert_eq!(done_pos, 39696, "w4 run done line re-derived");
        let done = log.lines().nth(done_pos - 1).expect("run-done line");
        let exits = done
            .split("exits=")
            .nth(1)
            .and_then(|t| t.split_whitespace().next())
            .unwrap_or("");
        assert_eq!(exits, "5090", "pre-fix exits figure re-derived");

        let doc = read_anchor(IMPL_DOC);
        assert!(doc.contains("39,719"), "doc lost the real line count");
        assert!(!doc.contains("84k+"), "doc kept the transposed count");
        assert!(
            doc.contains("exits=5090"),
            "doc lost the committed exits figure"
        );
        let lib = read_anchor(LIB);
        assert!(
            !lib.contains("84k+ lines"),
            "lib.rs END comment kept the stale count"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            sidecar.contains("exits=5090"),
            "sidecar lost the committed exits figure"
        );
        for (name, text) in [
            ("doc", &doc),
            ("sidecar", &sidecar),
            ("tracker", &read_anchor(TRACKER)),
        ] {
            let stale = if name == "tracker" {
                row_window(text, "| w18-starve-bound |").contains("exits=5095")
            } else {
                text.contains("exits=5095")
            };
            assert!(!stale, "{name} still cites the stale exits figure");
        }
        // Corrections are marked, not falsified.
        assert!(doc.contains(MARK), "doc corrections unmarked");
        assert!(sidecar.contains(MARK), "sidecar corrections unmarked");
        assert!(
            row_window(&read_anchor(TRACKER), "| w18-starve-bound |").contains(MARK),
            "row correction unmarked"
        );
    }

    // === F-W18SB-REV-2 (m): the refuse enumeration is complete ===

    /// The enumeration re-derived from the door's own formula:
    /// `occupied` is true for every occupied shape except the two
    /// demotable admits (vector<32 over staged>=32, vector<32 over
    /// pv>=32), so the residual refuse classes are <32-over-<32,
    /// >=32-over-<32, >=32-over->=32, the pending-latch shapes,
    /// and SVM's armed V_IRQ -- and the corrected surfaces name
    /// every class.
    #[test]
    fn corr_rev2_refuse_enumeration_rederived() {
        let space = read_anchor(SPACE_RS);
        // The door's pre-pass, verbatim: pending latch demotable
        // rule + per-vCPU inject_demotable on the staged head.
        for needle in [
            "irq_injection.pending_vector.is_some()",
            "&& !pending_demotable",
            "inject_occupied(&**vcpu_ptr)",
            "&& !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)",
            "return Err(VmmError::InjectOccupied);",
        ] {
            assert!(space.contains(needle), "door pre-pass lost {needle}");
        }
        let vm = read_anchor(VM_RS);
        // The two demotable admits, verbatim -- the only occupied
        // shapes the door lets through.
        assert!(vm.contains("if vector >= 32 {\n            return false;"));
        assert_eq!(
            vm.matches("matches!(vcpu.staged_inject, Some(v) if v >= 32)")
                .count(),
            2,
            "demotable on ModelOnly + Vmx only (SVM refuses)"
        );
        assert!(vm.contains(
            "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)"
        ));
        // vm.rs's own comment names the residual classes.
        for needle in [
            "async commit, an exception behind an exception or NMI",
            "V_IRQ already armed -- still refuses visibly",
        ] {
            assert!(
                vm.contains(needle),
                "inject_demotable comment lost {needle}"
            );
        }

        let doc = read_anchor(IMPL_DOC);
        for needle in [
            "vector<32 over staged<32",
            ">=32 over <32",
            ">=32 over >=32",
            "pv<32",
            "V_IRQ",
        ] {
            assert!(doc.contains(needle), "doc enumeration lost {needle}");
        }
        assert!(
            !doc.contains("only refuse class"),
            "doc kept the single-class residual claim"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("only refuse class"),
            "sidecar kept the single-class residual claim"
        );
        assert!(
            sidecar.contains("pending-latch"),
            "sidecar enumeration lost the pending-latch shapes"
        );
    }

    // === F-W18SB-REV-3 (m): F-DA-1 disclosed on the boundary ===

    /// The deep-audit's counterexample is still live on this tree
    /// (audit doc + expected-red defect pin present), the tail
    /// mechanism it starves in is still there, and the corrected
    /// doc names F-DA-1, `staged_inject_tail`, and the unbounded
    /// shape explicitly.
    #[test]
    fn corr_rev3_fda1_residual_bounded() {
        let audit = read_anchor(AUDIT_DOC);
        let pins = read_anchor(AUDIT_PINS);
        assert!(audit.contains("F-DA-1"), "audit doc lost F-DA-1");
        assert!(
            audit.contains("starve forever") || audit.contains("indefinitely"),
            "audit doc lost the unbounded claim"
        );
        assert!(
            pins.contains("defect_da1_older_tail_cannot_starve_behind_new_commits"),
            "F-DA-1 defect pin absent"
        );
        // The mechanism F-DA-1 exploits is verbatim: the door's
        // occupancy read never inspects the tail.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("the door's occupancy read never") && vm.contains("inspects the tail"),
            "door-reads-tail honesty comment lost"
        );
        let doc = read_anchor(IMPL_DOC);
        for needle in [
            "F-DA-1",
            "staged_inject_tail",
            "defect_da1_older_tail_cannot_starve_behind_new_commits",
            "head=None",
        ] {
            assert!(doc.contains(needle), "doc residual lost {needle}");
        }
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(sidecar.contains("F-DA-1"), "sidecar never cites F-DA-1");
    }

    // === F-W18SB-REV-4 (m): the demote print reads correctly ===

    /// Re-derived from vm.rs: both commit arms print
    /// `vec={staged} exc={vector}` -- `exc=` is the COMMITTING
    /// vector -- while the tail element carries the demoted
    /// head's `staged_inject_code` (taken, so None for 0xec) and
    /// the committing vector's code lands on the new staged head.
    /// The corrected doc says exactly that.
    #[test]
    fn corr_rev4_demote_exc_field_rederived() {
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("[HYP] w17 demote vec={:#x} exc={:#x}").count(),
            2,
            "demote print on both arms"
        );
        assert_eq!(
            vm.matches("(staged, vcpu.staged_inject_code.take());")
                .count(),
            2,
            "tail element carries the demoted head's code slot"
        );
        // On both arms the print's exc arg is `vector`, and the
        // committing vector's code writes the NEW staged head's
        // code slot after the demote.
        for arm in vm.match_indices("vec={:#x} exc={:#x}") {
            let window = &vm[arm.0..(arm.0 + 400).min(vm.len())];
            let staged_arg = window.find("staged").expect("staged arg");
            let vector_arg = window.find("vector").expect("vector arg");
            assert!(
                staged_arg < vector_arg,
                "demote print args must be (staged, vector)"
            );
        }
        assert_eq!(
            vm.matches("vcpu.staged_inject = Some(vector);").count(),
            2,
            "new staged head takes the committing vector"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject_code = code;").count(),
            2,
            "new staged head takes the committing code"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("carrying the exception code into the tail"),
            "doc kept the misread"
        );
        assert!(
            doc.contains("new staged head") || doc.contains("newly staged head"),
            "doc lost the corrected destination"
        );
        assert!(
            doc.contains("COMMITTING vector"),
            "doc lost the corrected exc= reading"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_m_w18sb_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes exactly the
    /// four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w18sb_rev1_stale_verbatim_figures",
            "defect_m_w18sb_rev2_refuse_enumeration_incomplete",
            "defect_m_w18sb_rev3_tail_starve_residual_unscoped",
            "defect_m_w18sb_rev4_demote_exc_field_misread",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W18SB-REV-{n}")),
                "finding F-W18SB-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, the corrected impl surfaces, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w18-starve-bound |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w18-starve-bound |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w18_starve_bound;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w18_starve_bound;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w18_starve_bound\""), "MODS admit");
        assert!(lib.contains("\"| corr-w18-starve-bound |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W18SB-REV-{n}")),
                "corr doc missing F-W18SB-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
    }
}
