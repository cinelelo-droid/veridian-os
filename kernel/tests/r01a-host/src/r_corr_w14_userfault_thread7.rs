//! CORRECTIVE leg -- lane `corr-w14-userfault-thread7` closing all
//! four findings of the hostile review `rev-w14-userfault-thread7`
//! (verdict REVISE -- 0c/0M/1m/3n,
//! `docs/reviews/REVIEW_W14_USERFAULT_THREAD7.md`, review PR #175 of
//! impl lane PR #173 @`132c2f1c6`, reviewed at the rev head
//! `1537fe7cd`). Branched off the review head; the rev head already
//! carried the `wave1/integration` tip `13364103c` so the fusion was
//! ancestor-clean.
//!
//!   * F-W14UT-REV-1 (m): `w9_halt_census` gains the review's named
//!     shape -- a measured-depth constant bound asserted in the
//!     census arm: `DOMAIN_STACK_TOP`/`DOMAIN_STACK_BUDGET` mirror
//!     init's loader literals (`stack_top` = 0x7FFF_FFFF_0000;
//!     `domain_stack_pages(vmm_smoke.elf)` = 8 pages = 32 KiB) and a
//!     `black_box`'d stack-local probe asserts the live census-entry
//!     depth stays inside the provision -- the next census-chain
//!     growth trips `[vmm_smoke] PANIC` + `process_exit` instead of
//!     silently re-underrunning into the same USERFAULT park.
//!   * F-W14UT-REV-2 (n): every "~19.5 KiB" surface carries the
//!     re-derived figure 19,448 B / 0x4BF8 ~= 19.0 KiB (ADR x3, lane
//!     doc, lane sidecar, the `domain_stack_pages` doc comment, the
//!     TRACK-U lane row; headroom re-computed ~1.6x -> ~1.7x).
//!   * F-W14UT-REV-3 (n): the sidecar's "first clean carrier
//!     completion" is re-scoped to this frontier track and names the
//!     earlier w3/w7/w10 completions.
//!   * F-W14UT-REV-4 (n): the ADR names the em-dash normalization
//!     beside the quoted tail and carries the DDENV VA census on the
//!     door-write exclusion.
//!
//! `defect_*_w14ut_rev*` pins flip green via the artifact fixes --
//! zero edits to the review pin file or the review doc's findings
//! (a corrective addendum marks each CLOSED). Lane doc
//! `docs/tracku/W14_USERFAULT_THREAD7_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w14-userfault-thread7.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W14_USERFAULT_THREAD7.md";
    const LANE_DOC: &str = "docs/tracku/W14_USERFAULT_THREAD7.md";
    const CORR_DOC: &str = "docs/tracku/W14_USERFAULT_THREAD7_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_USERFAULT_THREAD7.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w14-userfault-thread7.cmd.txt";
    const PRIOR_LOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w14_userfault_thread7.rs";

    // === F-1 (m): the depth bound is mechanical ===

    /// The defect pin's own predicate shape re-derived: inside the
    /// +-2000-byte window anchored at `fn w9_halt_census` the leg now
    /// carries the mechanical bound -- the named consts, the
    /// black_box'd depth probe, and the assert -- so the defect
    /// pin's `guarded` leg flips green on the artifact, not on a
    /// doc edit.
    #[test]
    fn corr_rev1_depth_bound_mechanical() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("fn w9_halt_census").expect("census fn");
        let lo = i.saturating_sub(2_000);
        let hi = (i + 2_000).min(leg.len());
        let w = &leg[lo..hi];
        for needle in [
            "assert",
            "DOMAIN_STACK_TOP",
            "DOMAIN_STACK_BUDGET",
            "black_box",
            "addr_of",
            "depth bound",
        ] {
            assert!(w.contains(needle), "census window missing {needle}");
        }
        // The consts mirror the loader's literals verbatim.
        assert!(w.contains("DOMAIN_STACK_TOP: u64 = 0x7FFF_FFFF_0000"));
        assert!(w.contains("DOMAIN_STACK_BUDGET: u64 = 8 * 4096"));
        assert!(w.contains("live_depth < DOMAIN_STACK_BUDGET"));
        // The provision side still says 8 pages for the vmm spec.
        let loader = read_anchor(LOADER_RS);
        let j = loader.find("fn domain_stack_pages").expect("pages fn");
        assert!(
            loader[j..j + 400].contains("\"vmm_smoke.elf\""),
            "vmm arm still spec-scoped"
        );
    }

    /// The bound discriminates: applied to the committed fault
    /// frame it passes at the 8-page provision (0x4BF8 = 19,448 B
    /// below the 0x7FFF_FFFF_0000 top < 32,768 B budget) and would
    /// have failed at the old 4-page provision (19,448 > 16,384) --
    /// the same live-depth math the guard runs at census entry.
    #[test]
    fn corr_rev1_depth_bound_arithmetic() {
        const STACK_TOP: u64 = 0x7FFF_FFFF_0000;
        let rsp: u64 = 0x7ffffffeb408; // committed fault frame
        let live_depth = STACK_TOP - rsp;
        assert_eq!(live_depth, 0x4BF8);
        assert_eq!(live_depth, 19_448);
        assert!(live_depth < 8 * 4096, "inside the 8-page budget");
        assert!(live_depth > 4 * 4096, "the old 4-page provision underran");
    }

    // === F-2 (n): the re-derived figure heals every surface ===

    /// 0x4BF8 re-derives to 19,448 B ~= 19.0 KiB (19,448 / 1024 =
    /// 18.98...) and every depth surface now carries it -- the ADR,
    /// the lane doc, the lane sidecar, the `domain_stack_pages` doc
    /// comment, and the TRACK-U lane row -- with no "~19.5" left.
    #[test]
    fn corr_rev2_measured_figure_healed() {
        // The arithmetic itself.
        assert_eq!(0x4BF8u64, 19_448);
        let kib_x100 = 19_448 * 100 / 1024;
        assert_eq!(kib_x100, 1_899, "18.99 KiB ~= 19.0 KiB");
        let adr = read_anchor(ADR);
        assert!(adr.contains("19,448"), "ADR missing the re-derived B");
        assert!(adr.contains("0x4BF8"), "ADR missing the hex");
        assert!(adr.contains("19.0 KiB"), "ADR missing the KiB figure");
        for surface in [
            read_anchor(ADR),
            read_anchor(LANE_DOC),
            read_anchor(SIDECAR_LANE),
            read_anchor(LOADER_RS),
        ] {
            assert!(
                !surface.contains("~19.5 KiB"),
                "a surface still carries the old figure"
            );
        }
        // TRACK-U keeps "~19.5" only inside the rev lane's finding
        // quote and this lane's own closure text; the healed impl
        // lane row carries the re-derived figure.
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker
            .lines()
            .find(|l| l.starts_with("| w14-userfault-thread7 |"))
            .expect("the impl lane row");
        assert!(!impl_row.contains("~19.5"));
        assert!(impl_row.contains("19,448 B"));
        assert!(read_anchor(LANE_DOC).contains("19,448 B"));
        assert!(read_anchor(SIDECAR_LANE).contains("19,448 B"));
        assert!(read_anchor(LOADER_RS).contains("19,448 B"));
    }

    // === F-3 (n): the completion claim is scoped ===

    /// The contradiction re-derived live: the w3/w7/w10 carrier logs
    /// all reach `exiting; teardown via SYS_PROCESS_EXIT`, so "first
    /// clean carrier completion on this track" is false as written.
    /// The healed surface scopes the claim to the frontier track and
    /// names the earlier completions -- matching the defect pin's
    /// accepted forms.
    #[test]
    fn corr_rev3_completion_claim_scoped() {
        for f in [
            "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.log",
            "kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log",
            "kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log",
        ] {
            assert!(
                read_anchor(f).contains("exiting; teardown via SYS_PROCESS_EXIT"),
                "{f} binds the contradiction"
            );
        }
        let scoped = |src: &str| {
            src.contains("first clean carrier completion on this frontier track")
                || src.contains("first clean carrier completion since")
                || (src.contains("first clean carrier completion")
                    && (src.contains("since w10")
                        || src.contains("post-w10")
                        || src.contains("w10-guest-tick")))
        };
        let sidecar = read_anchor(SIDECAR_LANE);
        let doc = read_anchor(LANE_DOC);
        assert!(
            scoped(&sidecar) || scoped(&doc),
            "the healed claim must carry the frontier scope"
        );
        // The scope names the earlier completions, not just a hedge.
        assert!(sidecar.contains("w10-guest-tick"));
        assert!(sidecar.contains("w3/w7/w10"));
    }

    // === F-4 (n): evidence precision ===

    /// (a) Re-derived live: the committed w13 log's USERFAULT line
    /// carries the real em-dash (U+2014) between `no fault_handler`
    /// and `parking`, so the ADR's `--` quote is a normalization --
    /// now named beside the block. (b) The door-write exclusion now
    /// carries the DDENV VA census: 0x7FFF_FD00_0000 sits 0x2FE_B430
    /// ~= 47.9 MiB below cr2.
    #[test]
    fn corr_rev4_evidence_precision_healed() {
        let prior = read_anchor(PRIOR_LOG);
        let uf = prior
            .lines()
            .find(|l| l.contains("[USERFAULT]"))
            .expect("the committed USERFAULT line");
        assert!(
            uf.contains("\u{2014} parking thread 7"),
            "the log's em-dash re-derives"
        );
        let adr = read_anchor(ADR);
        assert!(
            adr.contains("em-dash") || adr.contains("normalized"),
            "the ADR names the normalization"
        );
        assert!(
            adr.contains("DDENV_MAP_VADDR") && adr.contains("0x7FFF_FD00_0000"),
            "the door census is carried"
        );
        // The census arithmetic itself.
        let cr2: u64 = 0x7ffffffeb430;
        let door: u64 = 0x0000_7FFF_FD00_0000;
        assert_eq!(cr2 - door, 0x2FE_B430);
        let mib_x10 = 0x2FE_B430u64 * 10 / (1024 * 1024);
        assert_eq!(mib_x10, 479, "~= 47.9 MiB");
    }

    // === defect pins verbatim ===

    /// The review file's four defect pins assert the correct state
    /// and flip green only through this lane's fixes -- the pin
    /// names exist verbatim, zero edits; the review doc's findings
    /// stay byte-stable under the append-only corrective addendum
    /// marking each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w14ut_rev1_stack_depth_unguarded",
            "defect_n_w14ut_rev2_measured_depth_figure",
            "defect_n_w14ut_rev3_first_completion_overclaim",
            "defect_n_w14ut_rev4_evidence_verbatim_precision",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W14UT-REV-1",
            "F-W14UT-REV-2",
            "F-W14UT-REV-3",
            "F-W14UT-REV-4",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U `| corr-w14-userfault-thread7 |` END row + lib.rs END
    /// decl + sorted MODS/ROWS admits + corr doc + sidecar all
    /// present; authored corr files stay US-ASCII.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w14-userfault-thread7 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w14-userfault-thread7 |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w14_userfault_thread7;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w14_userfault_thread7;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w14_userfault_thread7\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w14-userfault-thread7 |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W14UT-REV-1",
            "F-W14UT-REV-2",
            "F-W14UT-REV-3",
            "F-W14UT-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for authored in [SELF_RS, CORR_DOC] {
            assert!(
                read_anchor(authored).is_ascii(),
                "{authored} must be US-ASCII"
            );
        }
    }
}
