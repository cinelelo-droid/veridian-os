//! CORRECTIVE leg -- lane `corr-w24-http-fetch` closing all
//! eight findings of the hostile review `rev-w24-http-fetch`
//! (verdict REVISE -- 0c/0M/4m/4n, report
//! `docs/reviews/REVIEW-W24-HTTP-FETCH.md`). The
//! `defect_*_w24hf_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). Seven closures
//! are doc/record-side (the impl lane doc, the impl sidecar,
//! the impl TRACK-U row, the impl pin file's comment, and
//! `.gitignore`); F-W24HF-REV-7 is a real state-machine fix in
//! the :80 peer walk (`vmm_smoke/src/linux_leg.rs`, the lane's
//! declared test domain). Zero kernel/src/shared/init/tools
//! bytes.
//!
//! No corrective carrier re-run is owed: the exchange stays
//! unreached under the same pre-existing guest-tick bound the
//! w24-guest-tick lane owns (the impl stays honest-PARTIAL),
//! and the committed carrier stays the runtime evidence under
//! the frozen pins. Each fix's obligation is re-derived
//! host-side below -- committed logs are re-censused live and
//! the corrected state walk is re-read off the leg source, not
//! paraphrased.
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W24HF-REV-1 (m) -- the frozen probe was narrated
//!      "ACK|DRIVER written" on three surfaces; the committed
//!      io trace shows status writes `v=0x0` (reset) then
//!      `v=0x1` (bare ACKNOWLEDGE) only -- DRIVER was never
//!      written. The lane doc, both sidecar lines, and the
//!      impl pin's tick-block comment now name the committed
//!      trace.
//!  F-W24HF-REV-2 (m) -- the `.gitignore` comment claimed the
//!      committed carrier records the full exchange; it now
//!      names the env-blocked stall evidence + the two
//!      discrimination carriers.
//!  F-W24HF-REV-3 (m) -- "11 tests" miscounted on the impl
//!      sidecar + TRACK-U row; both now count the pin file's
//!      real 13 `#[test]`s.
//!  F-W24HF-REV-4 (m) -- the TRACK-U row claimed the w23
//!      session's chain ran in the same carrier; its :7
//!      ledger is all-zero (`tsy=0 ... tdp=0`) -- the ifindex
//!      fail parks the whole net roster before either
//!      session. The row now names the committed outcome.
//!  F-W24HF-REV-5 (n) -- the sidecar's `due=15339` was the
//!      stall-tip log's value; the committed carrier prints
//!      `due=15654`. The needle names the carrier's own
//!      value.
//!  F-W24HF-REV-6 (n) -- the :80 RST arm resets the live
//!      session before the endpoint match; the lane doc now
//!      names it endpoint-blind (the w23 doc convention).
//!  F-W24HF-REV-7 (n) -- a FIN riding the completing ACK was
//!      accepted without consuming the FIN (the guest's next
//!      segment landed beyond the live edge -> `hux`). Real
//!      fix in the peer walk: the syn_rcvd arm is no longer
//!      `else if`-bound to the serving walk -- a segment that
//!      just completed the handshake flows through the st==2
//!      arms in the same pass, so the riding FIN (or payload)
//!      is consumed there. The doc names the corner and the
//!      consumed shape.
//!  F-W24HF-REV-8 (n) -- "the post-init park bound" named no
//!      bound that exists; the doc now names the fired bound
//!      verbatim (`w15 post-userspace bound: 8192 kernel
//!      exits`, tripping while pid1 sat parked in `pause()`,
//!      `nr=34`).
//!
//! Corr doc `docs/tracku/CORR_W24_HTTP_FETCH.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-http-fetch.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_http_fetch.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HTTP-FETCH.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_HTTP_FETCH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-http-fetch.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_FETCH.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-http-fetch.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_http_fetch.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w24-http-fetch";

    const CARRIER: &str = "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log";
    const STALL_TIP: &str = "kernel/logs/w24-http-fetch/stall-tip-567084fe9.log";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The :80 arm's source window: from the `dport ==
    /// W24_HTTP_PORT` branch to the end of the enclosing
    /// IPv4/proto-6 handler.
    fn http_arm(leg: &str) -> &str {
        let at = leg.find("dport == W24_HTTP_PORT").expect(":80 arm");
        let w = &leg[at..];
        let end = w
            .find("self.tx_frame_len = 0;")
            .map(|i| at + i)
            .unwrap_or(leg.len());
        &leg[at..end]
    }

    // === F-W24HF-REV-1: the frozen probe's trace is named ===

    /// Re-derived off the committed carrier: the complete
    /// status-port io trace is five accesses -- reset wr v=0x0,
    /// two reads, the bare ACKNOWLEDGE wr v=0x1, one readback --
    /// and `v=0x3` (DRIVER) was never written. Then every
    /// corrected surface asserts the honest trace and no lane
    /// surface still narrates "ACK|DRIVER" as written.
    #[test]
    fn corr_rev1_stall_narrated_honestly() {
        let log = read_anchor(CARRIER);
        // The committed trace, re-walked in order.
        let seq = [
            "w15 io wr off=20 n=1 v=0x0",
            "w15 io rd off=20 n=1 v=0x0",
            "w15 io rd off=20 n=1 v=0x0",
            "w15 io wr off=20 n=1 v=0x1",
            "w15 io rd off=20 n=1 v=0x1",
        ];
        let mut at = 0;
        for n in seq {
            at = log[at..].find(n).map(|i| at + i + n.len()).expect(n);
        }
        assert!(
            !log.contains("w15 io wr off=20 n=1 v=0x3"),
            "a DRIVER status write appeared on the carrier"
        );
        assert!(
            log.contains("io=3,2 dfeat=0 acc=0 st=5 dok=0"),
            "the frozen-probe census drifted"
        );
        assert!(
            log.contains("status=0x00000001"),
            "the guest sysfs readback (bare ACK) drifted"
        );
        // Every corrected surface names the committed trace and
        // none still asserts DRIVER was written.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("never returned to write DRIVER"),
            "lane doc does not name the committed trace"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            sc.contains("never\n           returned to write DRIVER")
                || sc.contains("never returned to write DRIVER"),
            "impl sidecar does not name the committed trace"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("DRIVER\n    /// never written") || pin.contains("DRIVER never written"),
            "impl pin comment does not name the committed trace"
        );
        for (surface, text) in [
            ("lane doc", doc.as_str()),
            ("impl sidecar", sc.as_str()),
            ("impl pin", pin.as_str()),
        ] {
            assert!(
                !text.contains("ACK|DRIVER written"),
                "{surface} still narrates 'ACK|DRIVER written'"
            );
        }
    }

    // === F-W24HF-REV-2: the .gitignore comment names the stall ===

    /// Re-derived: the committed carrier records zero exchange
    /// bytes (all-zero `hcn..hdp`, no `w24` guest marks) -- the
    /// env-blocked stall plus the two discrimination carriers.
    /// The comment now names that content and no longer claims
    /// the full exchange.
    #[test]
    fn corr_rev2_gitignore_names_stall() {
        let log = read_anchor(CARRIER);
        assert!(
            log.contains(
                "hcn=0 hsy=0 hya=0 hes=0 hrq=0 hbd=0 hsg=0 hak=0 hfa=0 hcl=0 hux=0 hrs=0 hcb=0 hdp=0"
            ),
            "the :80 ledger is no longer all-zero on the carrier"
        );
        assert!(
            !log.contains("w24 http syn") && !log.contains("w24 done"),
            "the carrier shows exchange bytes -- recheck the claim"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            !gi.contains("records the full HTTP exchange"),
            ".gitignore still overclaims the committed carrier"
        );
        for needle in ["env-blocked stall", "discrimination"] {
            assert!(gi.contains(needle), ".gitignore does not name {needle}");
        }
        // The negation itself is intact.
        assert!(
            gi.contains("!kernel/logs/w24-http-fetch/**/*.log"),
            "gitignore lost the lane negation"
        );
    }

    // === F-W24HF-REV-3: the pin file's real count is named ===

    /// Re-counted live off the impl pin file: 13 `#[test]`s.
    /// Both miscounted surfaces now name it.
    #[test]
    fn corr_rev3_test_count_recounted() {
        let pin = read_anchor(IMPL_PIN);
        let n = pin.matches("#[test]").count();
        assert_eq!(n, 13, "impl pin #[test] count drifted");
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("13\n    tests"), "impl sidecar not recounted");
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-http-fetch");
        assert!(row.contains("13 tests"), "TRACK-U row not recounted");
        for (surface, text) in [("impl sidecar", sc.as_str()), ("TRACK-U row", row)] {
            assert!(
                !text.contains("11 tests"),
                "{surface} still miscounts 11 tests"
            );
        }
    }

    // === F-W24HF-REV-4: the row names the committed outcome ===

    /// Re-censused off the carrier: the :7 ledger is all-zero
    /// (the w19 netinit fail parks the whole net roster before
    /// either session). The row now names that outcome and no
    /// longer claims the w23 chain ran+passed on this carrier.
    #[test]
    fn corr_rev4_row_names_committed_outcome() {
        let log = read_anchor(CARRIER);
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:"))
            .last()
            .expect("w15net census line");
        assert!(
            census.contains(
                "tsy=0 sya=0 tes=0 tdt=0 tka=0 trp=0 tfi=0 tfa=0 tcl=0 tux=0 trs=0 tcb=0 tdp=0"
            ),
            "the :7 ledger is no longer all-zero on the carrier"
        );
        assert!(
            log.contains("w19 netinit fail ifindex"),
            "the roster-park fail drifted"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-http-fetch");
        assert!(
            !row.contains("regression: both pass"),
            "TRACK-U row still claims the w23 chain ran+passed"
        );
        assert!(
            row.contains("unreached") && row.contains("post-tick-lane"),
            "TRACK-U row does not name the committed outcome"
        );
    }

    // === F-W24HF-REV-5: the due needle names its own carrier ===

    /// Re-extracted: the committed carrier prints `due=15654`,
    /// the stall-tip discrimination log `due=15339`. The sidecar
    /// EVIDENCE bullet now names the carrier's own value.
    #[test]
    fn corr_rev5_due_needle_own_value() {
        let log = read_anchor(CARRIER);
        assert!(log.contains("due=15654"), "carrier w23 done due= drifted");
        assert!(
            !log.contains("due=15339"),
            "the stall-tip value is present on the carrier?!"
        );
        let stall = read_anchor(STALL_TIP);
        assert!(
            stall.contains("due=15339"),
            "stall-tip due= drifted (the misattributed source)"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            sc.contains("due=15654"),
            "impl sidecar does not name the carrier's value"
        );
        assert!(
            !sc.contains("due=15339"),
            "impl sidecar still cites the stall-tip value"
        );
    }

    // === F-W24HF-REV-6: the :80 RST arm is named blind ===

    /// Re-derived from the leg: the `flags & W23_RST` arm sits
    /// BEFORE the endpoint-gated session arm (`self.http_st >=
    /// 1 && sport == http_lport && gip == http_gip`) inside the
    /// :80 branch -- a served-port RST from any endpoint
    /// resets the live session. The lane doc now names the
    /// blindness verbatim.
    #[test]
    fn corr_rev6_rst_arm_named_blind() {
        let leg = read_anchor(LEG_RS);
        let arm = http_arm(&leg);
        let rst = arm.find("flags & W23_RST != 0").expect(":80 RST arm");
        let ep = arm
            .find("self.http_st >= 1")
            .expect(":80 endpoint-gated session arm");
        assert!(
            rst < ep,
            ":80 RST arm no longer precedes the endpoint match"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("endpoint-blind"),
            "lane doc does not name the endpoint-blind RST arm"
        );
        assert!(
            doc.contains("RST from any endpoint"),
            "lane doc does not name the any-endpoint exposure"
        );
    }

    // === F-W24HF-REV-7: the riding FIN is really consumed ===

    /// Re-derived from the leg: the syn_rcvd arm is no longer
    /// `else if`-bound to the serving walk -- a segment that
    /// just completed the handshake flows through the st==2
    /// arms in the same pass, where a FIN is consumed into
    /// `http_gnxt` (+1) and answered FIN|ACK -> st=3. The
    /// failed-completing-ACK `unx` count is preserved (the
    /// st==1 arm's own else) and cannot double-count. The lane
    /// doc names the corner and the consumed shape.
    #[test]
    fn corr_rev7_fin_on_completing_ack_consumed() {
        let leg = read_anchor(LEG_RS);
        let arm = http_arm(&leg);
        // The st==1 arm is standalone now: no `else if` binds
        // the st==2 walk to it anywhere in the :80 machine.
        let st1 = arm.find("if self.http_st == 1").expect("st==1 arm");
        let st2 = arm.find("if self.http_st == 2").expect("st==2 arm");
        assert!(st1 < st2, "st==2 walk must follow the st==1 arm");
        assert!(
            !arm.contains("else if self.http_st == 2"),
            "st==2 is still else-bound to st==1 -- a just-\
             established segment never reaches the serving walk"
        );
        // Inside the st==2 arm, the empty-close arm consumes the
        // riding FIN: gnxt +1, FIN|ACK staged, st=3.
        let w2 = &arm[st2..];
        let fin = w2
            .find("flags & W23_FIN != 0 && self.http_st == 2")
            .expect("st==2 empty-close arm");
        let close = &w2[fin..];
        for needle in [
            "self.http_gnxt",
            "wrapping_add(1)",
            "W23_FIN | W23_ACK",
            "self.http_st = 3;",
        ] {
            assert!(close.contains(needle), "empty-close arm lost {needle}");
        }
        // The trailing else guards st != 1: a failed completing
        // ACK counted unx inside the st==1 arm and must not be
        // double-counted by the catch-all.
        assert!(
            arm.contains("else if self.http_st != 1"),
            "the catch-all must skip st==1 (its own else counts unx)"
        );
        // The lane doc names the corner + the consumed shape.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("FIN riding the completing ACK")
                || doc.contains("FIN on the completing ACK"),
            "lane doc does not name the syn_rcvd FIN corner"
        );
        assert!(
            doc.contains("consumed into\n    `http_gnxt`")
                || doc.contains("consumed into `http_gnxt`"),
            "lane doc does not name the consumed shape"
        );
    }

    // === F-W24HF-REV-8: the fired bound is named verbatim ===

    /// Re-derived off the carrier: the bound that fired is `w15
    /// post-userspace bound: 8192 kernel exits`, tripping while
    /// pid1 sat parked in `pause()` (`nr=34` on the w18 frame).
    /// The lane doc names it and drops the nonexistent name.
    #[test]
    fn corr_rev8_fired_bound_named() {
        let log = read_anchor(CARRIER);
        for needle in [
            "w15 post-userspace bound: 8192 kernel exits",
            "w18 frame pid=1 comm=0x74696e690x0 nr=34",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("post-userspace bound"),
            "lane doc does not name the fired bound verbatim"
        );
        assert!(
            doc.contains("pause()") && doc.contains("nr=34"),
            "lane doc does not name the parked pid1 it tripped on"
        );
        assert!(
            !doc.contains("post-init park bound"),
            "lane doc still names a bound that does not exist"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w24hf_rev*` pin is present verbatim in
    /// the frozen review file, all eight finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the eight findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24hf_rev1_stall_narrated_past_driver",
            "defect_m_w24hf_rev2_gitignore_overclaims_carrier",
            "defect_m_w24hf_rev3_test_count_miscount",
            "defect_m_w24hf_rev4_row_claims_w23_chain_ran",
            "defect_n_w24hf_rev5_due_needle_wrong_log",
            "defect_n_w24hf_rev6_rst_arm_endpoint_blind_unnamed",
            "defect_n_w24hf_rev7_fin_on_completing_ack_unnamed",
            "defect_n_w24hf_rev8_park_bound_misnamed",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=8 {
            assert!(
                doc.contains(&format!("F-W24HF-REV-{n}")),
                "finding F-W24HF-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            8,
            "addendum must close exactly the eight findings"
        );
    }

    // === scope ===

    /// The lane's only mechanism change is the :80 peer walk in
    /// `vmm_smoke/src/linux_leg.rs` (the declared test domain):
    /// the lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`tools` bytes, and the only
    /// `vmm_smoke/src` file it touches is linux_leg.rs.
    #[test]
    fn corr_scope_is_test_domain() {
        let mb = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        let base = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        assert!(!base.is_empty(), "merge-base empty");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "kernel/src",
                "shared",
                "init",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "corr lane authored production bytes: {names}"
        );
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "vmm_smoke/src",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let vmm = String::from_utf8_lossy(&out2.stdout);
        assert_eq!(
            vmm.trim(),
            "vmm_smoke/src/linux_leg.rs",
            "unexpected vmm_smoke bytes in the lane delta: {vmm}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, and the corrected impl
    /// surfaces. No .gitignore negation this lane -- no log
    /// files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-http-fetch |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-http-fetch |"));
        assert!(
            tracker_row(&ledger, "w24-http-fetch").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_http_fetch;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_http_fetch;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_http_fetch\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-http-fetch |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=8 {
            assert!(
                corr.contains(&format!("F-W24HF-REV-{n}")),
                "corr doc missing F-W24HF-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
