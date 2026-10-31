//! CORRECTIVE leg -- lane `corr-w24-multi-conn` closing the
//! two findings of the hostile review `rev-w24-multi-conn`
//! (verdict SOUND -- 0c/0M/0m/2n, report
//! `docs/reviews/REVIEW-W24-MULTI-CONN.md`). The
//! `defect_n_w24mc_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). Both
//! findings are n-class bounds on the :7 re-listen arms, and
//! both close by real mechanism in
//! `vmm_smoke/src/linux_leg.rs` (the declared test domain):
//!
//!  F-W24MC-REV-1 (n) -- "seqs never alias across
//!      connections" overclaimed: the RST arm returned
//!      `tcp_st` to 0 without retiring the incarnation, so a
//!      post-RST reconnect through the `<= 1` arm re-served
//!      conn #1's exact base ISN (`0x77230000`) to a
//!      different session. The `<= 1` arm now retires the
//!      dead incarnation lazily at the recycled listen
//!      (`st==0 && tcp_syn != 0` is airtight -- `tcp_st`
//!      reaches 0 only via the RST arm and only after a SYN
//!      was served) and derives off the same
//!      `W23_ISN + (tcp_cls + 1) << 12` stream the `st==4`
//!      arm serves: conn #1 still gets `0x77230000`, every
//!      later incarnation a fresh seq space.
//!  F-W24MC-REV-2 (n) -- the `st==4` re-listen arm accepted
//!      ANY `SYN && !ACK` post-close, so a stale
//!      retransmitted SYN of the dead conn would open a
//!      phantom session where silicon's TIME_WAIT absorbs
//!      it. The arm now guards on the dead conn's exact
//!      endpoint (`sport == tcp_lport && gip == tcp_gip`):
//!      the stale retransmit is absorbed and counted `tdp`
//!      with nothing staged; only a NEW tuple re-listens.
//!
//! No corrective carrier re-run is owed: conn #1 still
//! derives `0x77230000` and conn #2 `0x77232000` byte-exact
//! (the persona's conn-2 sport `59826` differs conn-1's
//! learned `59820`, so the guard does not gate it), the
//! stale-SYN absorb and recycled-listen paths are
//! unreachable from the shipped persona, and no emitted
//! line changes -- the committed carrier
//! `kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log`
//! stays the runtime evidence under the frozen pins, and
//! each fix's obligation is re-derived host-side below.
//! Zero kernel/src/shared/init/libveridian/tools bytes; the
//! only `vmm_smoke/src` file touched is linux_leg.rs.
//!
//! Corr doc `docs/tracku/CORR_W24_MULTI_CONN.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-multi-conn.cmd.txt`;
//! gate logs `kernel/logs/corr-w24-multi-conn/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_multi_conn.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-MULTI-CONN.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_MULTI_CONN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-multi-conn.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_MULTI_CONN.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-multi-conn.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-multi-conn";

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

    /// The `<= 1` initial-SYN arm's body (arm start -> the
    /// `st == 4` re-listen arm).
    fn init_arm(leg: &str) -> &str {
        let init = leg
            .find("flags & W23_ACK == 0 && self.tcp_st <= 1")
            .expect("<=1 arm");
        let relist = leg
            .find("flags & W23_ACK == 0 && self.tcp_st == 4")
            .expect("st==4 arm");
        &leg[init..relist]
    }

    /// The `st == 4` re-listen arm's body (arm start -> the
    /// RST arm).
    fn relisten_arm(leg: &str) -> &str {
        let relist = leg
            .find("flags & W23_ACK == 0 && self.tcp_st == 4")
            .expect("st==4 arm");
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm");
        &leg[relist..rst]
    }

    // === F-W24MC-REV-1: the recycled listen retires its dead
    //     incarnation, so a post-RST reconnect derives a fresh
    //     ISN off the same stream conn #2 uses ===

    /// Re-derived: the defect's shape stood as reviewed -- the
    /// RST arm clears `tcp_st` to 0 without touching `tcp_cls`
    /// and the `<= 1` arm served the base `W23_ISN`
    /// unconditionally, so a post-RST reconnect aliased conn
    /// #1's `0x77230000`. The fix is a mechanism, not a
    /// narration: the `<= 1` arm now detects the recycled
    /// listen (`st==0` can only be reached post-SYN through
    /// the RST arm), retires the dead incarnation into
    /// `tcp_cls` there (the RST arm itself stays cls-free --
    /// the frozen re-anchor holds), and derives the ISN off
    /// the same `closes+recycles+1 << 12` stream the pinned
    /// `st==4` arm uses -- the first incarnation still gets
    /// `0x77230000`, every later one a space no served
    /// session ever held.
    #[test]
    fn corr_rev1_rst_recycle_retires_incarnation() {
        let leg = read_anchor(LEG_RS);
        // The RST arm's own window is still cls-free: the
        // retirement is lazy at the re-listen, the one site
        // the model still consults the ISN slot in.
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm");
        let window = &leg[rst..rst + 900.min(leg.len() - rst)];
        assert!(
            window.contains("self.tcp_st = 0;"),
            "RST->listen shape gone"
        );
        assert!(!window.contains("tcp_cls"), "RST arm touches cls");
        // The <=1 arm now carries the recycled-listen
        // retirement and the stream derivation.
        let arm = init_arm(&leg);
        for needle in [
            "if self.tcp_st == 0 && self.tcp_syn != 0 {",
            "self.tcp_cls += 1;",
            "let isn = W23_ISN.wrapping_add(if self.tcp_cls == 0 {",
            "(self.tcp_cls as u32).wrapping_add(1) << 12",
            "self.tcp_wnxt = isn.wrapping_add(1);",
        ] {
            assert!(arm.contains(needle), "<=1 arm missing {needle}");
        }
        // The retirement guard precedes the syn counter's own
        // increment (the airtightness is the pre-increment
        // value -- tcp_syn == 0 only on the very first SYN).
        let guard = arm
            .find("if self.tcp_st == 0 && self.tcp_syn != 0 {")
            .expect("recycle guard");
        let syn_bump = arm.find("self.tcp_syn += 1;").expect("syn bump");
        assert!(guard < syn_bump, "guard reads post-increment tcp_syn");
        // Arithmetic, re-derived: conn #1 keeps the base ISN
        // verbatim on the wire (:254095), conn #2 keeps its
        // committed :288302 derivation, and a recycled listen
        // at cls==1 derives 0x77232000 -- never the base
        // space conn #1 used.
        let derive = |cls: u64| -> u32 {
            0x7723_0000u32.wrapping_add(if cls == 0 {
                0
            } else {
                (cls as u32).wrapping_add(1) << 12
            })
        };
        assert_eq!(derive(0), 0x7723_0000, "conn #1 ISN drifted");
        assert_eq!(derive(1), 0x7723_2000, "post-retirement ISN drifted");
        assert_ne!(derive(1), derive(0), "post-RST reconnect aliases conn #1");
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w23 tcp synack seq=0x77230000 ack=0xbf053784 staged"),
            "conn #1 synack drifted off the base ISN"
        );
        assert!(
            log.contains("w23 tcp synack seq=0x77232000 ack=0xb7bb4995 staged"),
            "conn #2 synack drifted off the stream ISN"
        );
        // FIXED surface: the lane doc names the RST-recycle
        // base-ISN reuse bound.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("recycle")
                || doc.contains("reuses conn")
                || doc.contains("same ISN")
                || doc.contains("base ISN")
                || doc.contains("base `W23_ISN`"),
            "lane doc never named the RST-recycle base-ISN reuse"
        );
    }

    // === F-W24MC-REV-2: the st==4 arm guards on the dead
    //     conn's exact endpoint -- a stale same-tuple SYN is
    //     absorbed like silicon's TIME_WAIT, only a new tuple
    //     re-listens ===

    /// Re-derived: the defect's shape stood as reviewed -- the
    /// `st == 4` arm was a bare unconditional accept, so a
    /// stale retransmitted SYN of the dead conn would have
    /// re-opened a phantom session on its seq space. The fix
    /// is a mechanism: the arm now splits on the learned
    /// endpoint -- the same-tuple SYN is the stale TIME_WAIT
    /// retransmit (counted `tdp`, nothing staged), and only a
    /// NEW tuple takes the re-listen body (endpoint re-learn,
    /// the pinned `(tcp_cls+1)<<12` ISN, `st = 1`). The lane
    /// doc's residuals name the bound too.
    #[test]
    fn corr_rev2_stale_syn_timewait_guard() {
        let leg = read_anchor(LEG_RS);
        let arm = relisten_arm(&leg);
        // The guard sits at the arm's head: endpoint-equality
        // is the stale-retransmit discriminator silicon's
        // TIME_WAIT applies (the dead conn's tuple is still
        // learned at st==4).
        let bind = arm.find("let stale_tw").expect("stale binding");
        assert!(
            arm.contains("sport == self.tcp_lport") && arm.contains("gip == self.tcp_gip"),
            "stale-tuple guard absent"
        );
        let dup = arm.find("self.tcp_dup += 1;").expect("dup count");
        assert!(bind < dup, "absorb path missing");
        // The absorb stages nothing -- no pend write before
        // the new-tuple accept body opens.
        let accept = arm.find("if !stale_tw").expect("new-tuple accept");
        assert!(dup < accept, "dup count outside the stale arm");
        assert!(
            !arm[dup..accept].contains("self.pend"),
            "the stale absorb stages a pend frame"
        );
        // The accept body is unchanged: the five re-listen
        // needles plus the pinned ISN stream.
        for needle in [
            "self.tcp_lport = sport;",
            "self.tcp_gip = gip;",
            "self.tcp_gnxt = seq.wrapping_add(1);",
            "self.tcp_wnxt = isn.wrapping_add(1);",
            "self.tcp_st = 1;",
            "W23_ISN.wrapping_add((self.tcp_cls as u32).wrapping_add(1) << 12)",
            "print_u64(self.tcp_cls + 1);",
        ] {
            assert!(
                arm[accept..].contains(needle),
                "accept body missing {needle}"
            );
        }
        // The committed conn-2 SYN is a NEW tuple: sport 59826
        // differs conn-1's learned 59820, so the guard does
        // not gate the exercised path.
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w23 tcp syn sport=59820"),
            "conn #1 sport drifted"
        );
        assert!(
            log.contains("w23 tcp syn sport=59826"),
            "conn #2 sport drifted"
        );
        assert_ne!(59826u16, 59820u16);
        // FIXED surface: the residuals name the stale-SYN /
        // no-TIME_WAIT bound.
        let doc = read_anchor(LANE_DOC);
        let resid = doc
            .find("Named residual")
            .map(|i| &doc[i..])
            .unwrap_or(doc.as_str());
        assert!(
            resid.contains("TIME_WAIT")
                || resid.contains("time-wait")
                || resid.contains("stale")
                || resid.contains("retransmi"),
            "residuals never named the stale-SYN/TIME_WAIT bound"
        );
    }

    // === defect pins + addendum ===

    /// The two `defect_n_w24mc_rev*` pins are present verbatim
    /// in the frozen review file, the two finding ids are
    /// named in the review doc, and the corrective addendum
    /// closes exactly the two findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_n_w24mc_rev1_isn_alias_bound",
            "defect_n_w24mc_rev2_stale_syn_timewait",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W24MC-REV-1", "F-W24MC-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        // The review doc's addendum is append-only at END --
        // the LAST marked section closes exactly the two
        // findings.
        let addendum = doc
            .rsplit("## Corrective addendum (corr-w24-multi-conn)")
            .next()
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "addendum must close exactly the two findings"
        );
    }

    // === scope ===

    /// The lane's only mechanism change is the :7 peer walk in
    /// `vmm_smoke/src/linux_leg.rs` (the declared test
    /// domain): the lane's delta vs the integration base
    /// carries zero `kernel/src`/`shared`/`init`/`tools`
    /// bytes, the only `vmm_smoke/src` file it touches is
    /// linux_leg.rs, and the frozen review pin file is
    /// zero-diff.
    #[test]
    fn corr_scope_is_test_domain() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(&base, &["kernel/src", "shared", "init", "tools"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let vmm = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            vmm,
            vec!["vmm_smoke/src/linux_leg.rs".to_string()],
            "unexpected vmm_smoke bytes in the lane delta: {vmm:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(frozen.is_empty(), "the frozen review pin file was edited");
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the
    /// review doc, and the corrected lane doc/sidecar.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-multi-conn |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-multi-conn |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_multi_conn;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_multi_conn;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_multi_conn\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-multi-conn |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24MC-REV-1", "F-W24MC-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The gate logs land under
        // kernel/logs/corr-w24-multi-conn/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w24-multi-conn/**/*.log",
            "!kernel/logs/corr-w24-multi-conn/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Lane-authored + corrected docs carry US-ASCII
        // (linux_leg.rs itself carries pre-existing
        // non-ASCII outside this lane's hunks -- the same
        // convention every arm-touching corr sibling
        // records; the lane's own added bytes are ASCII).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        // And the bytes this lane added to linux_leg.rs are
        // ASCII -- re-derived per edited region, not a
        // whole-file claim.
        let leg = read_anchor(LEG_RS);
        for (name, window) in [
            ("init arm", init_arm(&leg)),
            ("relisten arm", relisten_arm(&leg)),
        ] {
            assert!(window.is_ascii(), "non-ASCII in {name}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
