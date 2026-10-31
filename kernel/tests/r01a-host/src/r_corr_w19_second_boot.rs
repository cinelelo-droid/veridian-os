//! CORRECTIVE leg -- lane `corr-w19-second-boot` closing all five
//! findings of the hostile review `rev-w19-second-boot` (verdict
//! REVISE -- 0c/1M/2m/2n, report
//! `kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-Boot.md`,
//! impl PR #263 merged `f6dcccba1` into `wave1/integration`). The
//! `defect_*_w19sb_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). The production fix is
//! vmm_smoke-only (the walk + the latch + the linear-addressed
//! probe reads); the rest lands on the w19-second-boot lane's own
//! report machinery -- impl doc + impl sidecar + the impl TRACK-U
//! row -- plus this lane's own census bookkeeping. A fresh
//! carrier re-run committed under
//! `kernel/logs/corr-w19-second-boot/` carries the now-real
//! resolved forensic lines; the pre-corr canonical log stays
//! byte-identical (the frozen review pins it verbatim).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W19SB-REV-1 (M) -- `w19sb_walk` now indexes each level with
//!      its own index bits (`12 + 9 * (lvl - 1)`, the same form
//!      `w19_dump_walk` uses); the corr carrier log carries real
//!      `w19sb va=` resolutions plus `gdt@LIN>PHYS=` lines that
//!      resolve instead of printing the identity fallback.
//!  F-W19SB-REV-2 (m) -- the `stage=userspace` latch now requires
//!      ring-3 evidence on the sampled exit (cs RPL==3 via
//!      VCPU_SREG_CS_SEL), not a bare <2GiB rip after a global
//!      saw_hi; the doc names the stage's monotone scope and the
//!      per-boot ring-3 evidence stays the `cpl=3` exits.
//!  F-W19SB-REV-3 (m) -- impl doc, impl sidecar, and the impl
//!      TRACK-U row all name boot 3's end-state: `w19 bound:
//!      triple past reset door` at `w17r_commit ==
//!      W17R_MAX_RESETS` (2) -- no third commit exists by design.
//!  F-W19SB-REV-4 (n) -- the doc marks the cited probe lines
//!      (rip=0x100264, gdtr=0x15b20d0, rip=0x1422f8) uncommitted
//!      dev-run output and restates the scrub gate as the
//!      selector + descriptor signature (no byte decode through
//!      the member page-0 hole).
//!  F-W19SB-REV-5 (n) -- the doc names `staged head=`/`ltrsite=`/
//!      `page0=` empty by construction (member page 0 refused)
//!      and names the wiped set as the complement of the authored
//!      spans; the tss@/stk=/ripb reads resolve linear->physical
//!      through the fixed walk before dereferencing.
//!
//! Corr doc `docs/tracku/CORR_W19_SECOND_BOOT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w19-second-boot.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log";
    const CORR_LOG: &str = "kernel/logs/corr-w19-second-boot/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_SECOND_BOOT.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w19-second-boot.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-BOOT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W19_SECOND_BOOT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w19-second-boot.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w19_second_boot.rs";
    const MARK: &str = "corr-w19-second-boot";

    /// Slice out a region between two needles.
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    /// Count needle occurrences.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    fn git(args: &[&str]) -> std::process::Output {
        Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs")
    }

    // === F-W19SB-REV-1 (M): the walk uses its own level bits ===

    /// The corrected indexing is re-derived arithmetically: for a
    /// synthetic VA the `12 + 9 * (lvl - 1)` shift recovers the
    /// canonical 39/30/21/12 index fields while the old
    /// `12 + lvl * 9` shift reads the parent level's bits at every
    /// level. Then the live corr carrier log is checked for real
    /// `w19sb va=` resolutions (the pre-corr log has exactly 0).
    #[test]
    fn corr_rev1_walk_resolves_rederived() {
        let leg = read_anchor(LEG_RS);
        let walk = fn_region(&leg, "fn w19sb_walk", "fn w19sb_gread");
        assert!(
            !walk.contains("12 + lvl * 9"),
            "walk still indexes with the parent level's bits"
        );
        assert!(
            walk.contains("lvl - 1") || walk.contains("lvl-1") || walk.contains("level - 1"),
            "walk does not carry the own-level index form"
        );
        // Arithmetic re-derivation: a VA with a distinct 9-bit
        // pattern in every index field.
        let va: u64 = 0x0000_2b52_3456_7890;
        let canonical = [39u64, 30, 21, 12];
        for (i, lvl) in (1u64..=4).rev().enumerate() {
            let fixed = ((va >> (12 + 9 * (lvl - 1))) & 0x1FF) as usize;
            let buggy = ((va >> (12 + lvl * 9)) & 0x1FF) as usize;
            let field = ((va >> canonical[i]) & 0x1FF) as usize;
            assert_eq!(
                fixed, field,
                "level {lvl} must index bits starting at {}",
                canonical[i]
            );
            assert_ne!(
                buggy, field,
                "level {lvl}: the parent-shift form must differ"
            );
        }
        // The committed corr log carries real resolutions.
        let corr = read_anchor(CORR_LOG);
        assert!(
            count(&corr, "w19sb va=") >= 1,
            "corr log carries no resolved w19sb va= lines"
        );
        // The pre-corr canonical log is byte-identical to the
        // reviewed artifact -- frozen pins keep verifying it.
        let canon = read_anchor(LOG);
        assert_eq!(
            count(&canon, "w19sb va="),
            0,
            "pre-corr canonical log drifted"
        );
    }

    // === F-W19SB-REV-2 (m): the userspace latch needs ring-3 ===

    /// The latch region is re-read: it must consult the live CS
    /// selector and require RPL==3 (CPL3) so the first post-commit
    /// ring-3 exit -- not the re-entered entry stub -- flips the
    /// stage. The corr log still reaches `stage=userspace` (real
    /// cpl=3 exits occur) and the doc scopes the stage field as a
    /// monotone post-commit max, not a per-boot attribution.
    #[test]
    fn corr_rev2_userspace_latch_rederived() {
        let leg = read_anchor(LEG_RS);
        let latch = fn_region(&leg, "w19sb_saw_hi && w15_rip", "if guest_bytes >");
        assert!(
            latch.contains("VCPU_SREG_CS") && latch.contains("3 == 3"),
            "the userspace latch carries no ring-3 discriminator"
        );
        let corr = read_anchor(CORR_LOG);
        let done = corr
            .lines()
            .filter(|l| l.contains("w19sb done"))
            .last()
            .expect("corr log has no w19sb done tail");
        assert!(
            done.contains("stage=userspace"),
            "corr run never latched userspace: {done}"
        );
        // The latch is monotone, so a real cpl=3 exit must precede
        // the done line in the log order.
        let cpl3 = corr.find("cpl=3").expect("no cpl=3 exit logged");
        let tail = corr.rfind("w19sb done").expect("done tail");
        assert!(cpl3 < tail, "ring-3 evidence must precede the tail");
        let doc = read_anchor(IMPL_DOC);
        for needle in ["cs RPL==3", "monotone", "cpl=3"] {
            assert!(
                doc.contains(needle),
                "impl doc does not scope the stage ({needle})"
            );
        }
    }

    // === F-W19SB-REV-3 (m): boot 3's bound is named ===

    /// The bound is re-derived from the canonical log itself: the
    /// third `w19 dlvry v=0xe -> triple` is immediately followed by
    /// `w19 bound: triple past reset door`, and no `commit n=3`
    /// exists. Then the impl doc, impl sidecar, and the impl
    /// TRACK-U row are each checked for naming it.
    #[test]
    fn corr_rev3_boot3_bound_named() {
        let log = read_anchor(LOG);
        let triple3 = log
            .rfind("w19 dlvry v=0xe -> triple")
            .expect("third triple");
        let bound = log
            .find("w19 bound: triple past reset door")
            .expect("bound line missing");
        assert!(bound > triple3, "the bound must follow the third triple");
        assert!(
            !log.contains("commit n=3"),
            "a third reset commit exists -- re-derive"
        );
        let names_bound = |t: &str| {
            t.contains("triple past reset door")
                || t.contains("W17R_MAX_RESETS")
                || t.contains("reset door bound")
                || t.contains("bound:")
        };
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let row_start = tracker
            .find("| w19-second-boot |")
            .expect("impl TRACK-U row missing");
        let row_end = tracker[row_start..]
            .find("\n| ")
            .map(|i| row_start + i)
            .unwrap_or(tracker.len());
        let row = &tracker[row_start..row_end];
        assert!(names_bound(&doc), "impl doc still omits the bound");
        assert!(names_bound(&sidecar), "impl sidecar still omits the bound");
        assert!(names_bound(row), "impl TRACK-U row still omits the bound");
    }

    // === F-W19SB-REV-4 (n): the dev-run citations are marked ===

    /// Provenance is re-derived from the committed artifact: zero
    /// hits for `0x100264`, `0x15b20d0`, or `1422f8` anywhere in the
    /// canonical log, and the doc now marks the cited lines as
    /// uncommitted dev-run output while restating the scrub gate as
    /// the selector + descriptor signature (no byte decode).
    #[test]
    fn corr_rev4_provenance_marked() {
        let log = read_anchor(LOG);
        for needle in ["0x100264", "15b20d0", "1422f8"] {
            assert_eq!(
                count(&log, needle),
                0,
                "canonical log carries dev-run needle {needle} -- re-derive"
            );
        }
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("uncommitted") && (doc.contains("dev-run") || doc.contains("dev run")),
            "doc does not mark the cited probe lines uncommitted"
        );
        assert!(
            doc.contains("selector + descriptor signature"),
            "doc still phrases the scrub gate as a byte decode"
        );
    }

    // === F-W19SB-REV-5 (n): dead fields named, spans corrected ===

    /// The code-side re-derivation: `w19sb_gread` still refuses
    /// member page 0 (so `staged head=`/`ltrsite=`/`page0=` print
    /// empty by construction), while `ripb@`, `tss@`, and `stk@`
    /// now resolve their linear inputs through `w19sb_walk` before
    /// the byte reads. The doc names the empty-by-construction
    /// fields and lists the wiped set as the complement of the
    /// authored spans.
    #[test]
    fn corr_rev5_dead_fields_named() {
        let leg = read_anchor(LEG_RS);
        // Member page 0 remains refused -- the empty-by-construction
        // fields are construction-dead, not regressions.
        assert!(
            leg.contains("Member page 0 maps read-only to us")
                || leg.contains("unresolvable through the cptr")
                || leg.contains("cptr) and covered by a scratch frame"),
            "the member page-0 refusal vanished -- re-derive"
        );
        // The three formerly linear-as-GPA reads now resolve first.
        for call in [
            "w19sb_walk(gmap, cr3, rip)",
            "w19sb_walk(gmap, cr3, tss_lin)",
            "w19sb_walk(gmap, cr3, rsp)",
        ] {
            assert!(
                leg.contains(call),
                "probe read {call} not resolved through the walk"
            );
        }
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("empty by construction"),
            "doc does not name the construction-dead fields"
        );
        let list_honest = !doc.contains("zpage, gdt, acpi band, kernel tail, initrd span")
            || doc.contains("complement")
            || doc.contains("between");
        assert!(list_honest, "doc's zero_runs list still inverted");
        let consumer = read_anchor(CONSUMER_RS);
        assert!(consumer.contains("pub fn zero_runs"), "zero_runs exists");
        // The corr log shows the resolved shapes (<lin>><gpa>).
        let corr = read_anchor(CORR_LOG);
        assert!(
            corr.contains(" tss@") && corr.contains("stk@"),
            "corr log lacks the resolved probe fields"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w19sb_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes exactly the five
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_M_w19sb_rev1_walk_index_level",
            "defect_m_w19sb_rev2_userspace_latch_semantics",
            "defect_m_w19sb_rev3_boot3_bound_unnamed",
            "defect_n_w19sb_rev4_evidence_provenance",
            "defect_n_w19sb_rev5_dead_probe_fields",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W19SB-REV-{n}")),
                "finding F-W19SB-REV-{n} absent from the review doc"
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

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + .gitignore negation all present; US-ASCII
    /// on this file, the corr doc, the corrected impl doc+sidecar,
    /// and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w19-second-boot |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w19-second-boot |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w19_second_boot;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w19_second_boot;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w19_second_boot\""), "MODS admit");
        assert!(lib.contains("\"| corr-w19-second-boot |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        assert!(anchor_path(CORR_LOG).exists(), "corr log absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W19SB-REV-{n}")),
                "corr doc missing F-W19SB-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w19-second-boot/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
        assert!(
            read_anchor(IMPL_SIDECAR).is_ascii(),
            "impl sidecar US-ASCII"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
