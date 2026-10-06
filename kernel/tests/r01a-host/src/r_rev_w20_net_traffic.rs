//! Lane `rev-w20-net-traffic`: the hostile independent review
//! of `w20-net-traffic` (PR #275 -> `wave1/integration`; merged
//! at `d3749bbe9` over first parent `75c67cb33`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 2 minor / 2 notes.
//! Review doc `kernel/logs/rev-w20-net-traffic/
//! REVIEW-W20-NET-TRAFFIC.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`289dfdd63bdab0f7...`) + 259,454 line
//! count + verbatim census tails, `txk=1` as a real
//! guest-originated descriptor drain (doorbell-page NPF + frame
//! heads + netinit send marks), `rxk=1` proven by the GUEST's
//! `/proc/net/dev` counters verbatim plus the reply predating
//! the solicitation, the MSI latch `addr=0xfee00000` and the
//! 11+3+1=15 delivery split, the notify-cap whole-region shape
//! (single emit site, `NOTIFY_ELEM_BYTES` residual only in the
//! in-page bound), LINK_UP reaching the guest (`carrier=1`,
//! `oper=up`), all-three-fn binding, the w19 baseline's THREE
//! setup passes re-counted from the io trace, and the
//! zero-`kernel/src` merge scope.
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w20nt_rev1_loop_ran_three_times` -- the doc says
//!   the wedged guest ran the vq-setup loop TWICE; the committed
//!   baseline carries three passes (two per-vq, one shared).
//! - `defect_m_w20nt_rev2_arp_cause_is_ordering` -- the bound
//!   blames a field mismatch; the reply's fields DO satisfy the
//!   solicitation (`spa=10.0.2.2` is the who-has target). The
//!   real cause is ordering: the one-shot reply was delivered
//!   ~3,479 log lines before the first solicitation existed and
//!   Linux drops unsolicited ARP replies. Same false claim in
//!   the pin docstring, the net-init comment, and TRACK-U.
//! - `defect_n_w20nt_rev3_npf1_uncommitted` -- `npf=1 txk=0` is
//!   uncommitted-probe evidence cited as measured/observed.
//! - `defect_n_w20nt_rev4_used12_in_tracker` -- the TRACK-U row
//!   quotes `used=1`; the committed census says `used=12`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT_C: &str = "tools/linux-guest/src/net-init.c";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w20_net_traffic.rs";
    const CARRIER_LOG: &str = "kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log";
    const BASELINE_LOG: &str = "kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W20_NET_TRAFFIC.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w20-net-traffic/REVIEW-W20-NET-TRAFFIC.md";
    const REV_DOC: &str = "docs/tracku/REV_W20_NET_TRAFFIC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w20-net-traffic.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w20-net-traffic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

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

    /// The TRACK-U row for a lane name.
    fn tracker_row(tracker: &str, lane: &str) -> String {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("TRACK-U row missing: {lane}"))
            .to_string()
    }

    /// Run a git command in the repo root.
    fn git(root: &std::path::Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === A. Canonical log integrity + census verbatim ===

    /// The canonical log re-derived: sha256, line count, the
    /// final census line's verbatim counters, and the ordered
    /// evidence chain the lane's claims rest on.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 259_454, "carrier line count");
        for needle in [
            "dok=1 fok=2 qpgm=18 qen=2 vecw=6 isr=0 dcfg=7 qsel=14 qsz=4",
            "noff=2 qnd=0 rst=0 npf=2 atx=43159 arx=2 dsc=12 etx=0 erx=0",
            "txk=1 rxk=1 rxp=0 txc=11 txb=742 arm=1 rxf=1 rxb=42",
            "used=12 irq=11 held=0 msd=11 serr=0 scq=0 b0=0x1400",
            "b1=0x10000000 cmd=0x407 nrst=0",
        ] {
            assert!(log.contains(needle), "census tail missing {needle}");
        }
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("289dfdd63bdab0f7"),
            "canonical log sha drifted: {hex}"
        );
    }

    // === B. txk=1 is a real guest chain ===

    /// The TX event is guest-originated: the q=1 doorbell-page
    /// NPF is emitted on the guest's own MMIO write, and the two
    /// printed frame heads decode to the guest's IPv6-multicast
    /// autoconf emit and the AF_PACKET `veridian w20 raw` probe
    /// (dst 52:55:0a:00:02:02, etype 0x88b5) that net-init sent
    /// (`rawtx rc=30`) plus three UDP sends (rc=23).
    #[test]
    fn tx_is_real_guest_chain() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w19 bell q=1 gpa=0x10001000",
            "w19 tx frame=0x330x330x00x00x00x160x20x76",
            "w19 tx frame=0x520x550xa0x00x20x20x20x76",
            "w19 netinit rawtx rc=30",
            "w19 netinit tx n=0 rc=23",
            "w19 netinit tx n=1 rc=23",
            "w19 netinit tx n=2 rc=23",
        ] {
            assert!(log.contains(needle), "tx evidence missing {needle}");
        }
        // txk counts a doorbell-page fault on the TX page -- the
        // model only increments it when the guest writes the
        // queue-1 notify GPA, not on any inject path.
        let leg = read_anchor(LEG_RS);
        // Re-aim (sweep-ext-virtq): the txq arm dispatches on the
        // decoded `notify_qid == Q_TX` now (notify_decode replaced
        // the `page == nb2 + 0x1000` literal).
        for needle in [
            "if notify_qid == crate::virtio::net::Q_TX {",
            "w15_cen.txk += 1;",
            "w19 bell q=",
        ] {
            assert!(leg.contains(needle), "txk accounting missing {needle}");
        }
    }

    // === C. rxk=1 proven by guest counters ===

    /// The RX consumption is proven guest-side: the `/proc/net/
    /// dev` line shows exactly the served frame's 42 bytes, and
    /// the ARP table shows the solicited entry still INCOMPLETE
    /// (flags 0x0) -- the bound's bottom line verbatim.
    #[test]
    fn rx_guest_counter_proven() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w19 bell q=0 gpa=0x10000000",
            "w19 rx frame=0x20x760x650x720x690x64",
            "eth0:      42       1    0    0    0     0          0         0      248       4",
            "10.0.2.2         0x1         0x0         00:00:00:00:00:00     *        eth0",
            "w19 netinit carrier=1",
            "w19 netinit oper=up",
        ] {
            assert!(log.contains(needle), "rx evidence missing {needle}");
        }
    }

    /// Ordering truth pin (F-W20NT-REV-2's correct mechanism):
    /// the synthetic reply is served at device-open, thousands of
    /// lines before the first UDP send that would create the
    /// solicitation. Unsolicited ARP replies create no neighbour
    /// entry, and the one-shot wire never answers the later
    /// who-hases -- INCOMPLETE by ordering, not by fields.
    #[test]
    fn rx_reply_predates_solicitation() {
        let log = read_anchor(CARRIER_LOG);
        let served = line_of(&log, "w19 rx frame=");
        let first_send = line_of(&log, "w19 netinit tx n=0");
        let arp_dump = line_of(&log, "10.0.2.2 ");
        assert!(
            served < first_send,
            "reply at {served} must precede first send at {first_send}"
        );
        assert!(first_send < arp_dump, "send must precede arp dump");
        // The wire serves W15_RX_FRAME exactly once: rx_len is a
        // single-frame latch gated on rx_armed.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("W15_RX_FRAME") && leg.contains("rx_armed"),
            "one-shot RX wire markers missing"
        );
    }

    // === D. MSI latch + delivery split ===

    /// Every MSI-X completion latched addr=0xfee00000; the net
    /// fn accounts for exactly 11 (0x25 once + 0x26 ten times)
    /// and the system total 15 = 11 net + 3 rng + 1 blk.
    #[test]
    fn msi_delivery_chain() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            count_lines(&log, "w14 irq inject addr=0xfee00000"),
            15,
            "inject count drifted"
        );
        assert_eq!(
            count_lines(&log, "data=0x25") + count_lines(&log, "data=0x26"),
            11,
            "net delivery count drifted"
        );
        for needle in [
            "w14 net done: cfg=211,28 bar=6,10 capwr=2 en=1 fm=0 vec=0x0,0x1,0x2 vprog=3 tblwr=15 tblrd=11 pba=0 dec=11,0,0,0 msi=11,0,0,0,0,0",
            "w14 blk done: cfg=209,28 bar=6,10 capwr=2 en=1 fm=0 vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=1 pba=0 dec=1,0,0,0 msi=1,0,0,0,0,0",
            "w14 rng done: cfg=192,28 bar=6,10 capwr=2 en=1 fm=0 vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=3 pba=0 dec=3,0,0,0 msi=3,0,0,0,0,0",
            "w14 done: msi_delivered=15 msi_seen=15 latched=15 nonapic=0 remote=0 undec=0 illegal=0 parked=0",
        ] {
            assert!(log.contains(needle), "msi census missing {needle}");
        }
    }

    // === E. The two test-domain fixes ===

    /// The notify cap's `length` now publishes the whole doorbell
    /// region (`notify_len` = NQ * multiplier, pow2 = the BAR's
    /// own size), and `NOTIFY_ELEM_BYTES` survives only at its
    /// declaration and the `queue_notify` in-page bound -- the
    /// single shared emit site means no other fn carries 4.
    #[test]
    fn notify_cap_whole_region() {
        let pci = read_anchor(PCI_RS);
        assert!(
            pci.contains("(NQ as u64 * NOTIFY_MULTIPLIER as u64).next_power_of_two()"),
            "notify_len formula missing"
        );
        assert!(
            pci.contains("bar_size[NOTIFY_BAR] = notify_len"),
            "BAR no longer sized by notify_len"
        );
        // Exactly two residual uses: the const decl and the
        // in-page element bound inside queue_notify.
        assert_eq!(
            count_lines(&pci, "NOTIFY_ELEM_BYTES"),
            3,
            "NOTIFY_ELEM_BYTES use count drifted (decl + doc + bound)"
        );
        assert!(
            pci.contains("in_page >= NOTIFY_ELEM_BYTES"),
            "in-page bound residual missing"
        );
        // The cap emit passes notify_len, not the element size.
        assert!(
            !pci.contains("NOTIFY_ELEM_BYTES as u32"),
            "cap emit still uses the single-element length"
        );
    }

    /// LINK_UP is published on the serving wire's W12 cfg and
    /// reaches the guest's linkwatch: carrier=1 + operstate=up.
    #[test]
    fn link_up_reaches_guest() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("net::NetDeviceCfg::new(net::LEG_MAC, net::STATUS_LINK_UP)"),
            "W12 cfg no longer publishes STATUS_LINK_UP"
        );
        let log = read_anchor(CARRIER_LOG);
        for needle in ["w19 netinit carrier=1", "w19 netinit oper=up"] {
            assert!(log.contains(needle), "linkwatch evidence missing {needle}");
        }
    }

    /// The w19 baseline re-counted: the io trace carries THREE
    /// setup passes (q0 vector writes x3, q1 per-vq x2 + shared
    /// x1, three 0xffff teardowns, then status 0x8b), and the
    /// quoted census encodes the same (noff=6 = 3x2 notify_off
    /// reads, qsz=12 = 3x2x2 size accesses, qen=0 vecw=30).
    #[test]
    fn baseline_ran_three_setup_passes() {
        let log = read_anchor(BASELINE_LOG);
        assert_eq!(
            count_lines(&log, "w15 io wr off=26 n=2 v=0x1"),
            4,
            "q0-vector writes drifted (3 attempts + shared q1)"
        );
        assert_eq!(
            count_lines(&log, "w15 io wr off=26 n=2 v=0x2"),
            2,
            "q1 per-vq writes drifted"
        );
        assert_eq!(
            count_lines(&log, "w15 io wr off=26 n=2 v=0xffff"),
            3,
            "teardown writes drifted -- three passes"
        );
        for needle in [
            "w15 io wr off=20 n=1 v=0x8b",
            "qpgm=48 qen=0 vecw=30",
            "noff=6",
            "qsz=12",
        ] {
            assert!(log.contains(needle), "baseline missing {needle}");
        }
    }

    // === F. Scope: zero kernel/src bytes ===

    /// The merge diff touches only test-domain files: the
    /// vmm_smoke model, the guest tool, host pins, docs, logs,
    /// tracker, gitignore. No `kernel/src` path and no kernel
    /// `*.rs` outside `kernel/tests`.
    #[test]
    fn zero_kernel_src_scope() {
        let root = repo_root();
        let diff = git(&root, &["diff", "--name-only", "d3749bbe9^1", "d3749bbe9"]);
        let files: Vec<&str> = diff.lines().collect();
        assert!(!files.is_empty(), "merge diff empty");
        for f in &files {
            assert!(!f.starts_with("kernel/src"), "kernel/src byte touched: {f}");
            if f.starts_with("kernel/") && f.ends_with(".rs") {
                assert!(
                    f.starts_with("kernel/tests/"),
                    "kernel *.rs outside tests: {f}"
                );
            }
        }
        for needle in [
            "vmm_smoke/src/virtio/pci.rs",
            "vmm_smoke/src/linux_leg.rs",
            "tools/linux-guest/src/net-init.c",
            "kernel/tests/r01a-host/src/r_w20_net_traffic.rs",
            "kernel/tests/r01a-host/src/r31_1.rs",
        ] {
            assert!(
                files.iter().any(|f| *f == needle),
                "claimed fix site {needle} absent from merge diff"
            );
        }
    }

    // === G. defect_* pins (expected-red until a corr lane) ===

    /// F-W20NT-REV-1 (m): the doc says the wedged guest "ran the
    /// whole vq-setup loop TWICE (per-vq vector policy, then
    /// shared)"; the committed baseline carries three passes
    /// (two per-vq, one shared) -- the doc's own quoted census
    /// encodes it (`noff=6`, `qsz=12`). Corrected state: the
    /// narration names three passes (or drops the count).
    #[test]
    fn defect_m_w20nt_rev1_loop_ran_three_times() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("vq-setup loop TWICE"),
            "F-W20NT-REV-1: doc still claims the loop ran TWICE -- \
             the committed w19 baseline carries three passes \
             (two per-vq + one shared)"
        );
    }

    /// F-W20NT-REV-2 (m): the named bound misattributes the
    /// INCOMPLETE ARP entry to a field mismatch. The committed
    /// reply's fields satisfy the solicitation exactly
    /// (sender 10.0.2.2 is the who-has target); the real cause
    /// is ordering -- the one-shot reply precedes the first
    /// solicitation and Linux ignores unsolicited replies. The
    /// false claim lives in the doc Bound, the impl pin
    /// docstring ("pre-seeds the guest ARP cache"), the net-init
    /// comment ("completes the exchange"), and the TRACK-U row.
    /// Corrected state: all four surfaces attribute it to
    /// ordering / one-shot service, not fields.
    #[test]
    fn defect_m_w20nt_rev2_arp_cause_is_ordering() {
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let netinit = read_anchor(NETINIT_C);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w20-net-traffic");
        assert!(
            !doc.contains("fields do not satisfy")
                && !pin.contains("pre-seeds the guest ARP cache")
                && !netinit.contains("completes the exchange")
                && !row.contains("fields do not satisfy"),
            "F-W20NT-REV-2: the field-mismatch mechanism is still \
             asserted -- the reply's spa=10.0.2.2 already satisfies \
             the solicitation; the INCOMPLETE entry is an ordering \
             artifact (reply precedes who-has, unsolicited replies \
             create no neighbour entry, the wire is one-shot)"
        );
    }

    /// F-W20NT-REV-3 (n): `npf=1 txk=0` is cited as
    /// measured/observed in the doc, sidecar, and TRACK-U, but
    /// no committed artifact carries the intermediate state
    /// (every committed `dok=1` census reads `npf=2 txk=1`).
    /// Corrected state: marked uncommitted-probe evidence, or
    /// the citation dropped.
    #[test]
    fn defect_n_w20nt_rev3_npf1_uncommitted() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w20-net-traffic");
        let doc_ok = !doc.contains("npf=1") || doc.contains("uncommitted");
        let side_ok = !sidecar.contains("npf=1") || sidecar.contains("uncommitted");
        let row_ok = !row.contains("npf=1") || row.contains("uncommitted");
        assert!(
            doc_ok && side_ok && row_ok,
            "F-W20NT-REV-3: `npf=1 txk=0` is still cited as \
             committed-measurement class -- no committed log \
             carries a dok=1 census with txk=0"
        );
    }

    /// F-W20NT-REV-4 (n): the TRACK-U row's RX-evidence census
    /// quote reads `used=1`; the committed census line reads
    /// `used=12`. Corrected state: `used=12` in the row.
    #[test]
    fn defect_n_w20nt_rev4_used12_in_tracker() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w20-net-traffic");
        assert!(
            row.contains("used=12"),
            "F-W20NT-REV-4: TRACK-U row still misquotes the \
             census as `used=1` -- the committed line reads \
             `used=12`"
        );
    }

    // === H. Review bookkeeping ===

    /// This lane's own admits: TRACK-U END row, lib.rs x3
    /// (sorted MODS + pair-adjacent ROWS + END decl), the
    /// .gitignore negation, the sidecar, the review doc, and
    /// the docs/tracku review lane doc. Authored lines are
    /// US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w20-net-traffic-rev |"),
            "TRACK-U review row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w20_net_traffic\"",
            "\"| w20-net-traffic-rev |\"",
            "pub mod r_rev_w20_net_traffic;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w20-net-traffic", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w20-net-traffic/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W20NT-REV-1",
            "F-W20NT-REV-4",
            "289dfdd63bdab0f7",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let rev_doc = read_anchor(REV_DOC);
        assert!(
            rev_doc.contains("rev-w20-net-traffic"),
            "tracku review doc missing"
        );
        assert!(successor_admits("pub mod r_rev_w20_net_traffic;"));
        assert!(successor_admits("| w20-net-traffic-rev |"));
        // US-ASCII on authored lines.
        for path in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let text = read_anchor(path);
            assert!(text.is_ascii(), "non-ASCII bytes in authored file {path}");
        }
    }
}
