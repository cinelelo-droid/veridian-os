//! CORRECTIVE leg -- lane `corr-w14-console-echo` closing all
//! five findings of the hostile review `rev-w14-console-echo`
//! (verdict REVISE -- 0c/1M/0m/4n,
//! `docs/reviews/REVIEW_W14_CONSOLE_ECHO.md`, review PR #190 of
//! impl lane PR #187). Branched off the review head `a4a4335bc`
//! (which already carries the `wave1/integration` tip `220ecf982`
//! via the review-start fuse `b8563d097` -- the corr-start fusion
//! is a no-op fast-forward).
//!
//!   * F-W14CE-REV-1 (M): the docs now name the payload the
//!     carrier actually boots -- `target/linux-guest/initramfs.cpio`
//!     (the LDD buildroot initramfs `tools/run-w3-linux-guest-r2.sh`
//!     stages into the boot tar) -- and its real init shape: the
//!     `/init` shell script `tools/linux-guest/rootfs-overlay/init`
//!     banners `veridian-ldd guest: /init reached` then `exec
//!     /bin/sh` on `/dev/console` (ttyS0 under the last-console=
//!     cmdline). The park is re-framed as temporal (the halt in
//!     `kernel_init` precedes init exec), not structural.
//!   * F-W14CE-REV-2 (n): `init_seen` re-needled to the marker
//!     the staged payload emits -- `veridian-ldd guest: /init
//!     reached` -- on both scan sites (line flush + tail flush);
//!     the impl pin's needle list re-aimed (tagged) to match.
//!   * F-W14CE-REV-3 (n): `rx_lines` now counts [guest] lines
//!     carrying either staged script's token -- `w13-rx` plus
//!     `W14_SCRIPT`'s `w14-probe`/`w14dd`/`w14-done`.
//!   * F-W14CE-REV-4 (n): `.gitignore` gained the sibling-style
//!     `!kernel/logs/w14-console-echo/**/*.log` negation.
//!   * F-W14CE-REV-5 (n): `w14_tx_echo` discloses its bound on
//!     every surface -- post-drain TX, a gate that opens on the
//!     first deliver+drain and never closes (post-input printk
//!     counts), not echo-verified.
//!
//! `defect_*_w14ce_rev*` pins flip green via the artifact fixes --
//! zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/CORR_W14_CONSOLE_ECHO.md`; sidecar
//! `kernel/logs/solo-integration/corr-w14-console-echo.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::uart16550::Uart16550;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W14_CONSOLE_ECHO.md";
    const LANE_DOC: &str = "docs/tracku/W14_CONSOLE_ECHO.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W14_CONSOLE_ECHO.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_OVERLAY: &str = "tools/linux-guest/rootfs-overlay/init";
    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const KLOG: &str = "kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w14_console_echo.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_CONSOLE_ECHO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w14-console-echo.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w14_console_echo.rs";

    // === F-1 (M): the docs name the staged payload + real init ===

    /// F-W14CE-REV-1: the conflation is unwound against committed
    /// artifacts -- the runner stages the LDD buildroot cpio (it
    /// dies without `target/linux-guest/initramfs.cpio`), that
    /// payload's `/init` banners `veridian-ldd guest: /init reached`
    /// then `exec /bin/sh` on `/dev/console`, and BOTH docs name
    /// the staged path + the exec while re-framing the park as
    /// temporal, not structural.
    #[test]
    fn corr_rev1_staged_payload_and_init_named() {
        let runner = read_anchor(RUNNER);
        assert!(
            runner.contains("guest_dir=\"$project_root/target/linux-guest\"")
                && runner.contains("cp \"$guest_dir/initramfs.cpio\""),
            "the runner stages the LDD buildroot cpio"
        );
        let init = read_anchor(INIT_OVERLAY);
        assert!(
            init.contains("veridian-ldd guest: /init reached"),
            "the staged init's real banner"
        );
        assert!(
            init.contains("exec /bin/sh < /dev/console > /dev/console 2>&1"),
            "the staged init execs a shell on /dev/console"
        );
        for p in [ADR, LANE_DOC] {
            let doc = read_anchor(p);
            assert!(
                doc.contains("target/linux-guest/initramfs.cpio"),
                "{p} must name the staged payload"
            );
            assert!(
                doc.contains("exec /bin/sh"),
                "{p} must name the real init shape"
            );
            assert!(
                doc.contains("temporal"),
                "{p} must re-frame the park as temporal, not structural"
            );
        }
    }

    // === F-2 (n): init_seen re-needled to the staged marker ===

    /// F-W14CE-REV-2: `init_seen` hunts the marker the staged
    /// payload emits. Re-derived: the leg scans
    /// `veridian-ldd guest: /init reached` on BOTH sites (the
    /// per-line flush and the tail flush), the unbooted payload's
    /// needle is gone from the leg, the census keeps the pinned
    /// field name, and the marker is what the committed `/init`
    /// script actually prints.
    #[test]
    fn corr_rev2_init_marker_reneedled() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("veridian-ldd guest: /init reached").count(),
            2,
            "both scan sites carry the staged init's marker"
        );
        assert!(
            !leg.contains("VeridianOS Linux guest init reached"),
            "the unbooted payload's marker no longer scans"
        );
        let def = leg.find("fn w14_echo_census(").expect("census fn");
        assert!(
            leg[def..(def + 2400).min(leg.len())].contains("init_seen="),
            "the pinned field name survives"
        );
        let init = read_anchor(INIT_OVERLAY);
        assert!(
            init.contains("veridian-ldd guest: /init reached"),
            "the needle is the staged init's verbatim banner"
        );
    }

    // === F-3 (n): both staged scripts' tokens are scanned ===

    /// F-W14CE-REV-3: the round-trip scan covers every staged
    /// script's token. Re-derived from the script constants
    /// themselves: `W13_SCRIPT` carries `w13-rx`, `W14_SCRIPT`
    /// carries `w14-probe`/`w14dd`/`w14-done`, and each token is a
    /// scanned needle on BOTH flush sites (per-line + tail).
    #[test]
    fn corr_rev3_token_scan_covers_both_scripts() {
        let leg = read_anchor(LEG_RS);
        let w13line = leg
            .lines()
            .find(|l| l.contains("const W13_SCRIPT"))
            .expect("the first staged script");
        assert!(w13line.contains("w13-rx"), "W13_SCRIPT's token");
        let w14line = leg
            .lines()
            .find(|l| l.contains("const W14_SCRIPT"))
            .expect("the second staged script");
        for token in ["w14-probe", "w14dd", "w14-done"] {
            assert!(w14line.contains(token), "W14_SCRIPT carries {token}");
        }
        for token in ["w13-rx", "w14-probe", "w14dd", "w14-done"] {
            assert_eq!(
                leg.matches(&format!("contains(\"{token}\")")).count(),
                2,
                "{token} scanned on both flush sites"
            );
        }
    }

    // === F-4 (n): the .gitignore lane negation landed ===

    /// F-W14CE-REV-4: the sibling-convention negation is in place
    /// and its semantics re-derived by hand -- the blanket `*.log`
    /// still exists, the lane negation sits AFTER it (gitignore
    /// last-match-wins), and the committed carrier log it covers
    /// is tracked on disk.
    #[test]
    fn corr_rev4_gitignore_negation_landed() {
        let gi = read_anchor(GITIGNORE);
        let blanket = gi.find("*.log").expect("the blanket ignore rule");
        let neg = gi
            .find("!kernel/logs/w14-console-echo/**/*.log")
            .expect("the lane negation");
        assert!(
            neg > blanket,
            "the negation must follow the blanket rule (last match wins)"
        );
        assert!(
            anchor_path(KLOG).exists(),
            "the committed carrier log the negation covers"
        );
    }

    // === F-5 (n): the post-drain bound is disclosed ===

    /// F-W14CE-REV-5: `w14_tx_echo` measures post-drain TX and the
    /// bound is disclosed on every surface. Re-derived live on the
    /// model: the gate opens on the first deliver+drain and does
    /// NOT close -- a THR byte with zero input is RX-less (never
    /// counts); once open, a later non-echo byte still satisfies
    /// the gate (that is the bound, now named verbatim). The field
    /// keeps its pinned name and print shape.
    #[test]
    fn corr_rev5_echo_gate_bound_disclosed() {
        let mut u = Uart16550::new();
        // Pre-input: RX-less output never counts.
        assert!(!(u.rx_delivered() > 0 && u.rbr_reads() > 0));
        // Open the gate: deliver + drain one byte.
        u.queue_input(b"x");
        u.advance();
        u.reg_read(0);
        assert!(u.rx_delivered() > 0 && u.rbr_reads() > 0);
        // The gate stays open for a later non-echo byte -- the
        // post-drain bound the docs now disclose.
        assert_eq!(u.reg_write(0, b'K'), Some(b'K'));
        for p in [LEG_RS, ADR, LANE_DOC] {
            let s = read_anchor(p);
            assert!(
                s.contains("post-drain"),
                "{p} must disclose the post-drain bound"
            );
        }
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("w14_tx_echo") && leg.contains(" tx_echo="),
            "the pinned field name + print shape survive"
        );
    }

    // === defect pins verbatim ===

    /// The review file's five defect pins assert the correct state
    /// and flip green only through this lane's fixes -- the pin
    /// names exist verbatim, zero edits; the review doc's findings
    /// stay byte-stable and the corrective addendum marks each
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w14ce_rev1_initramfs_payload_conflation",
            "defect_n_w14ce_rev2_init_marker_dead",
            "defect_n_w14ce_rev3_token_scan_partial",
            "defect_n_w14ce_rev4_gitignore_negation_absent",
            "defect_n_w14ce_rev5_echo_gate_semantics",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W14CE-REV-1",
            "F-W14CE-REV-2",
            "F-W14CE-REV-3",
            "F-W14CE-REV-4",
            "F-W14CE-REV-5",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file and the
    /// corr doc.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w14-console-echo |") || successor_admits(last_row),
            "the END row admits this lane: {last_row}"
        );
        assert!(ledger.contains("| corr-w14-console-echo |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w14_console_echo;" || successor_admits(last_mod),
            "the END decl block carries this pin: {last_mod}"
        );
        assert!(
            lib.contains("pub mod r_corr_w14_console_echo;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w14_console_echo\""), "MODS admit");
        assert!(lib.contains("\"| corr-w14-console-echo |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W14CE-REV-1",
            "F-W14CE-REV-2",
            "F-W14CE-REV-3",
            "F-W14CE-REV-4",
            "F-W14CE-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
    }
}
