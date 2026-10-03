//! CORRECTIVE leg -- lane `corr-w23-tcp-handshake` closing all
//! three findings of the hostile review `rev-w23-tcp-handshake`
//! (verdict REVISE -- 0c/0M/2m/1n, report
//! `docs/reviews/REVIEW-W23-TCP-HANDSHAKE.md`). The
//! `defect_*_w23tcp_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). All three
//! closures are doc/record-side on the impl lane's own surfaces
//! (impl doc, impl pin comments, impl sidecar, impl TRACK-U
//! row) plus one integrator-owned census-admit restore in
//! `kernel/tests/r01a-host/src/lib.rs` (F-2). Zero
//! kernel/src/shared/init/vmm_smoke/tools bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W23TCP-REV-1 (m) -- the session's final ACK is the guest
//!      TCP stack's automatic ACK of the peer's FIN on FIN|ACK
//!      receipt (the TIME_WAIT transition; the guest's own
//!      `/proc/net/tcp` dump shows the `06` row), NOT a segment
//!      `close()` emits. The committed log lands `[vmm_smoke]
//!      w23 tcp closed` (:262892) BEFORE every post-shutdown
//!      guest mark (`w23 shutw rc=0` :263910, `w23 eof rc=0`
//!      :264912, `w23 close rc=0` :265771) -- the guest marks
//!      drain byte-wise through COM1 VM-exits, ~1000 mark-lines
//!      behind the wire's. All four surfaces corrected: lane
//!      doc, impl TRACK-U row, impl sidecar EVIDENCE chain,
//!      impl pin header comment.
//!  F-W23TCP-REV-2 (m) -- `"r_audit_merge24"` and
//!      `"| audit-merge-24 |"` census strings are restored in
//!      their sorted positions (MODS between `r_audit_merge23`
//!      and `r_audit_pmint`; ROWS between `| audit-merge-23 |`
//!      and `| audit-mm-1 |`), verbatim the canonical
//!      `c5101edab` lines -- the heal `305b65309` rebuild loss
//!      the review surfaced. `r_audit_merge24::lane_bookkeeping`
//!      is green again (decl + admits + the 3-marker census).
//!  F-W23TCP-REV-3 (n) -- the lane doc now names both
//!      endpoint-blind arms: ANY served-port SYN while
//!      `tcp_st <= 1` re-learns the tracked endpoint
//!      (`tcp_lport`/`tcp_gip` overwrite unconditionally -- a
//!      foreign SYN in syn_rcvd hijacks the session), and the
//!      RST arm fires before the endpoint match, so a
//!      served-port RST from any endpoint resets the session.
//!
//! Corr doc `docs/tracku/CORR_W23_TCP_HANDSHAKE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w23-tcp-handshake.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CARRIER_LOG: &str = "kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log";
    const IMPL_DOC: &str = "docs/tracku/W23_TCP_HANDSHAKE.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w23_tcp_handshake.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-TCP-HANDSHAKE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W23_TCP_HANDSHAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w23-tcp-handshake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w23_tcp_handshake.rs";
    const MARK: &str = "corr-w23-tcp-handshake";

    /// The impl lane's TRACK-U row (exact-match prefix so the
    /// frozen `-rev` row and this lane's own row never collide).
    fn impl_row(tracker: &str) -> &str {
        tracker
            .lines()
            .find(|l| l.starts_with("| w23-tcp-handshake |"))
            .expect("no | w23-tcp-handshake | row")
    }

    /// Byte offset of a needle's first hit.
    fn at(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle}"))
    }

    // === F-W23TCP-REV-1 (m): the final ACK is the guest TCP
    // === stack's emission on FIN|ACK receipt ===

    /// The committed carrier is re-read live: `[vmm_smoke] w23
    /// tcp closed` lands BEFORE every post-shutdown guest mark
    /// (shutw/eof/close) and the guest's own `/proc/net/tcp`
    /// dump shows the TIME_WAIT row (`06`) -- the final ACK was
    /// emitted by the guest's TCP stack on FIN|ACK receipt, not
    /// by `close()`. Then all four surfaces are proven free of
    /// the misattribution and naming the stack-level emission.
    #[test]
    fn corr_rev1_final_ack_is_stack_emission() {
        let log = read_anchor(CARRIER_LOG);
        // Log-order re-derivation: fin -> finack staged -> closed
        // -> shutw -> eof -> close -> tcpdump (TIME_WAIT row) ->
        // done. Guest marks drain byte-wise through COM1 VM-exits
        // -- line order is real drain order.
        let fin = at(&log, "w23 tcp fin seq=0x3841ec4c");
        let finack = at(&log, "w23 tcp finack staged");
        let closed = at(&log, "w23 tcp closed");
        let shutw = at(&log, "w23 shutw rc=0");
        let eof = at(&log, "w23 eof rc=0");
        let close = at(&log, "w23 close rc=0");
        assert!(
            fin < finack && finack < closed && closed < shutw && shutw < eof && eof < close,
            "the logged order no longer falsifies the close() \
             attribution: fin@{fin} finack@{finack} closed@{closed} \
             shutw@{shutw} eof@{eof} close@{close}"
        );
        // The gap is ~1000 mark-lines: `closed` precedes the
        // drained post-shutdown marks.
        assert!(
            shutw - closed > 500,
            "closed->shutw gap too small to be drain lag"
        );
        // The guest's own tcpdump shows TIME_WAIT (state `06`)
        // for the session -- the stack's automatic ACK on
        // FIN|ACK receipt is what the wire's `closed` saw.
        let twait = at(&log, "0F02000A:E05A 0202000A:0007 06");
        let dump = at(&log, "w23 tcpdump begin");
        assert!(dump < twait, "TIME_WAIT row outside the tcpdump");

        // Surface 1 -- the lane doc: no close() attribution, and
        // it names the stack-level emission.
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("close() emits the final ACK")
                && !doc.contains("close()` emits the final ACK"),
            "lane doc still attributes the final ACK to close()"
        );
        assert!(
            doc.contains("TIME_WAIT") && doc.contains("TCP stack"),
            "lane doc does not name the stack-level emission"
        );
        // Surface 2 -- the impl TRACK-U row.
        let tracker = read_anchor(TRACKER);
        let row = impl_row(&tracker);
        assert!(
            !row.contains("`close()` final ACK") && !row.contains("close() final ACK"),
            "impl TRACK-U row still chains the final ACK to close()"
        );
        assert!(
            row.contains("TIME_WAIT"),
            "impl TRACK-U row does not name TIME_WAIT"
        );
        // Surface 3 -- the impl sidecar EVIDENCE chain: the true
        // log order (closed before the drained marks).
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            !sc.contains("w23 close rc=0` -> `[vmm_smoke] w23 tcp closed`"),
            "sidecar still chains close() -> closed against the \
             logged order"
        );
        let sc_closed = sc
            .find("[vmm_smoke] w23 tcp closed")
            .expect("sidecar closed mark");
        let sc_close = sc.find("w23 close rc=0").expect("sidecar close mark");
        assert!(
            sc_closed < sc_close,
            "sidecar chain still lands close() before closed"
        );
        // Surface 4 -- the impl pin header comment.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("close() emits the final ACK"),
            "impl pin header still attributes the final ACK to close()"
        );
        assert!(
            pin.contains("TIME_WAIT"),
            "impl pin header does not name the TIME_WAIT emission"
        );
    }

    // === F-W23TCP-REV-2 (m): the audit-merge-24 census admits
    // === are restored ===

    /// The canonical `c5101edab` lines are re-read and proven to
    /// be what lib.rs now carries: `"r_audit_merge24"` sorted
    /// between `r_audit_merge23` and `r_audit_pmint` in MODS,
    /// `"| audit-merge-24 |"` sorted between `| audit-merge-23 |`
    /// and `| audit-mm-1 |` in ROWS, the `pub mod` decl present,
    /// and the lane's `Re-aim (audit-merge-24)` marker census back
    /// at its asserted 3 (MODS insert + ROWS insert + END decl) --
    /// `r_audit_merge24::lane_bookkeeping`'s panicking expects are
    /// healed.
    #[test]
    fn corr_rev2_audit_merge24_census_restored() {
        // The canonical state carried both admits.
        let out = Command::new("git")
            .args(["show", "c5101edab:kernel/tests/r01a-host/src/lib.rs"])
            .current_dir(repo_root())
            .output()
            .expect("git show canonical lib.rs");
        let canon = String::from_utf8_lossy(&out.stdout);
        assert!(canon.contains("\"r_audit_merge24\""));
        assert!(canon.contains("\"| audit-merge-24 |\""));
        // The heal commit that lost them is re-verified.
        let out = Command::new("git")
            .args(["show", "305b65309:kernel/tests/r01a-host/src/lib.rs"])
            .current_dir(repo_root())
            .output()
            .expect("git show heal lib.rs");
        let healed = String::from_utf8_lossy(&out.stdout);
        assert!(
            !healed.contains("\"r_audit_merge24\""),
            "heal 305b65309 carried the MODS admit -- the loss \
             attribution is wrong"
        );
        let lib = read_anchor(LIB);
        // Both strings restored, each in its sorted position.
        let m_a = lib.find("\"r_audit_merge23\"").expect("MODS neighbor");
        let m_m = lib.find("\"r_audit_merge24\"").expect("MODS admit");
        let m_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(m_a < m_m && m_m < m_b, "MODS admit unsorted");
        let r_a = lib.find("\"| audit-merge-23 |\"").expect("ROWS neighbor");
        let r_m = lib.find("\"| audit-merge-24 |\"").expect("ROWS admit");
        let r_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(r_a < r_m && r_m < r_b, "ROWS admit unsorted");
        // Decl + the lane's 3-marker census (MODS + ROWS + END
        // decl block) -- the exact asserts lane_bookkeeping made.
        assert!(lib.contains("pub mod r_audit_merge24;"));
        assert_eq!(
            lib.matches("Re-aim (audit-merge-24)").count(),
            3,
            "audit-merge-24 re-aim marker census drifted"
        );
    }

    // === F-W23TCP-REV-3 (n): the endpoint-blind arms are named ===

    /// The two arms are re-derived endpoint-blind from the leg
    /// source -- the SYN arm at `tcp_st <= 1` overwrites
    /// `tcp_lport`/`tcp_gip` unconditionally (a foreign
    /// served-port SYN re-learns the tracked endpoint), and the
    /// RST arm fires before the endpoint match -- and the lane
    /// doc is proven to name the simplification.
    #[test]
    fn corr_rev3_endpoint_blind_arms_named() {
        let leg = read_anchor(LEG);
        // SYN arm: st<=1, unconditional endpoint re-learn.
        let syn_arm = leg
            .find("flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st <= 1")
            .expect("SYN arm gone");
        let syn_body = &leg[syn_arm..syn_arm + 600];
        assert!(
            syn_body.contains("self.tcp_lport = sport;")
                && syn_body.contains("self.tcp_gip = gip;"),
            "the SYN arm no longer re-learns the endpoint blindly"
        );
        // RST arm precedes the endpoint match.
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm gone");
        let ep = leg
            .find("sport == self.tcp_lport && gip == self.tcp_gip")
            .expect("endpoint match gone");
        assert!(rst < ep, "RST arm no longer precedes the endpoint match");
        // The lane doc names both arms.
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("endpoint-blind"),
            "lane doc does not name the endpoint-blind arms"
        );
        assert!(
            doc.contains("foreign SYN"),
            "lane doc does not name the foreign-SYN hijack"
        );
        assert!(
            doc.contains("any endpoint"),
            "lane doc does not name the endpoint-blind RST arm"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w23tcp_rev*` pin is present verbatim in
    /// the frozen review file, all three finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w23tcp_rev1_close_final_ack_attribution",
            "defect_m_w23tcp_rev2_audit_merge24_census_admits",
            "defect_n_w23tcp_rev3_endpoint_blind_arms_unnamed",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for (n, sev) in [(1, "m"), (2, "m"), (3, "n")] {
            assert!(
                doc.contains(&format!("F-{n} ({sev})")),
                "finding F-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, the review doc, and the corrected impl doc/pin/
    /// sidecar/ledger row. No .gitignore negation this lane --
    /// no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w23-tcp-handshake |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w23-tcp-handshake |"));
        assert!(
            impl_row(&ledger).is_ascii(),
            "the impl ledger row gained non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w23_tcp_handshake;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w23_tcp_handshake;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w23_tcp_handshake\""), "MODS admit");
        assert!(lib.contains("\"| corr-w23-tcp-handshake |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=3 {
            assert!(
                corr.contains(&format!("F-W23TCP-REV-{n}")),
                "corr doc missing F-W23TCP-REV-{n}"
            );
        }
        // US-ASCII gate: the lane's authored + corrected
        // record/doc surfaces.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            IMPL_DOC,
            IMPL_SIDECAR,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
