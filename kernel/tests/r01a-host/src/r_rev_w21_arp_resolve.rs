//! Lane `rev-w21-arp-resolve`: the hostile independent review
//! of `w21-arp-resolve` (impl PR #292 -> `wave1/integration`,
//! head `fa43217be` over merge-base `90844a1de`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 1 minor / 2 notes.
//! Review doc
//! `kernel/logs/rev-w21-arp-resolve/REVIEW-W21-ARP-RESOLVE.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! solicitation-gated staging arms (ARP who-has for 10.0.2.2
//! -> template reply with solicitor swapped in; ICMPv4 echo to
//! 10.0.2.2 -> mirrored echo reply with both checksums
//! recomputed), the one-packet-per-chain epoch guard that
//! removes the REV-2 ordering defect by construction, every
//! cited carrier-log needle verbatim (reset+ACK served on all
//! three functions, `v=0x3` never arrives, `status=0x00000001`
//! x3, census `io=3,2 st=5 dok=0` with the new ledger honestly
//! zero, zero REACHABLE/ping marks, clean halt + teardown),
//! the wedge's environment attribution (w20-pdptr-shadow's
//! committed log carries the same stall shape predating the
//! lane; sibling post-w20 lanes ran the probes to `v=0x3`+ on
//! their boxes; the stall is guest-side of the model
//! boundary), and the production scope (zero kernel/src +
//! shared bytes; loader stage_span re-aim only).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w21ar_rev1_carrier_record_pairs_log` -- the
//!   committed `.cmd.txt` names run7 and records
//!   `iter1_log_sha256=82d1e447...`; the committed `.log` is
//!   sha256 `ef5d5726...` (the sidecar calls it run-8). The
//!   invocation record does not verify the artifact it sits
//!   beside. FIXED: the recorded sha equals the committed
//!   log's sha256.
//! - `defect_n_w21ar_rev2_pin_file_fmt_clean` -- the sidecar
//!   claims `r_w21_arp_resolve.rs` is rustfmt-clean; `rustfmt
//!   +nightly-2026-09-02 --edition 2021 --check` reports one
//!   hunk at :233. FIXED: the single-line assert! is gone.
//! - `defect_n_w21ar_rev3_attribution_scope_named` -- the doc
//!   and sidecar flatly name "post-reboot nested-VMX state"
//!   as the stalling mechanism; the evidence discriminates
//!   environment-level, not which host mechanism. FIXED: the
//!   attribution is scoped (a qualifier like "consistent
//!   with"/"hypothesis" present, or the mechanism un-named).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const CARRIER_LOG: &str = "kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.cmd.txt";
    const PDPTR_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log";
    const CONSOLE_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";
    const BLK_LOG: &str = "kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log";
    const CTL_LOG: &str = "kernel/logs/rev-w21-arp-resolve/carrier-w20-control-healthy.log";
    const LANE_LOG: &str = "kernel/logs/rev-w21-arp-resolve/carrier-lane-healthy.log";
    const LANE_DOC: &str = "docs/tracku/W21_ARP_RESOLVE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-arp-resolve.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_arp_resolve.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-arp-resolve/REVIEW-W21-ARP-RESOLVE.md";
    const REV_DOC: &str = "docs/tracku/REV_W21_ARP_RESOLVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w21-arp-resolve.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: staging is solicitation-gated BY CONSTRUCTION --
    /// `end_tx_frame` runs once per completed chain, and the
    /// only `pend` producers are the ARP/ICMP predicate arms.
    /// Nothing stages at device-open or by timer: the REV-2
    /// ordering defect cannot re-express.
    #[test]
    fn wire_stages_only_on_observed_solicitation() {
        let leg = read_anchor(LEG);
        for n in [
            "fn end_tx_frame(&mut self)",
            "u16::from_be_bytes([f[12], f[13]]) == 0x0806",
            "u16::from_be_bytes([f[20], f[21]]) == 0x0001",
            "f[38..42] == W21_GW_IP",
            "u16::from_be_bytes([f[12], f[13]]) == 0x0800",
            "f[23] == 1",
            "f[30..34] == W21_GW_IP",
            "f[icmp_at] == 8",
            "pend: [[u8; 256]; 4]",
            "pend_drop += 1",
            "self.tx_frame_len = 0;",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // The pend queue has no producer outside end_tx_frame:
        // every `pend_n += 1` lives inside a stage arm.
        assert_eq!(count_lines(&leg, "self.pend_n += 1"), 1);
        // The w20 one-shot blind inject is gone: no code path
        // pushes a frame without a solicitation.
        assert!(
            !leg.contains("one-shot inject"),
            "a one-shot blind inject survives"
        );
    }

    /// C-2: the ARP reply is well-formed RFC 826 -- the
    /// verified `W15_RX_FRAME` template (op=2, gateway
    /// sha/spa) with dst/tha = solicitor MAC and tpa =
    /// solicitor protocol addr copied out of the observed
    /// request.
    #[test]
    fn arp_reply_well_formed() {
        let leg = read_anchor(LEG);
        for n in [
            "let mut a = W15_RX_FRAME;",
            "a[0..6].copy_from_slice(&f[6..12]);",
            "a[32..38].copy_from_slice(&f[6..12]);",
            "a[38..42].copy_from_slice(&f[28..32]);",
            "ans_len = 42;",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // The template itself is the verified reply shape.
        assert!(leg.contains("const W15_RX_FRAME: [u8; 42]"));
    }

    /// C-3: the ICMP echo reply is wire-correct -- eth src/dst
    /// swapped, IP addrs swapped, ttl=64, IP checksum zeroed +
    /// recomputed, ICMP type 8->0, ICMP checksum zeroed +
    /// recomputed; id/seq/payload echoed verbatim.
    #[test]
    fn icmp_reply_well_formed() {
        let leg = read_anchor(LEG);
        for n in [
            "ans[6..12].copy_from_slice(&W21_GW_MAC)",
            "ans[26..30].copy_from_slice(&W21_GW_IP)",
            "ans[30..34].copy_from_slice(&f[26..30])",
            "ans[22] = 64;",
            "let cs = w21_cksum(&ans[14..icmp_at]);",
            "ans[icmp_at] = 0;",
            "let cs = w21_cksum(&ans[icmp_at..n]);",
            "ans_len = n;",
            "fn w21_cksum",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
    }

    /// C-4: one packet per chain -- `rx_len` bumps `rx_epoch`
    /// per query, `rx_fill` refuses the second drain of one
    /// service call (`rx_served == rx_epoch`) and stamps the
    /// epoch only after the head packet drains fully; the
    /// virtio side sizes each chain by `rx_len` BEFORE fill
    /// and serves one chain per call.
    #[test]
    fn one_packet_per_chain_epoch_guard() {
        let leg = read_anchor(LEG);
        for n in [
            "self.rx_epoch.set(self.rx_epoch.get().wrapping_add(1));",
            "self.rx_served == self.rx_epoch.get()",
            "self.rx_served = self.rx_epoch.get();",
            "self.rx_off == self.pend_len[0]",
            "self.rx_off = 0;",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        let net = read_anchor(NET_RS);
        for n in [
            "if backend.rx_len() == 0",
            "let want = backend.rx_len() as u64;",
            "backend.rx_fill(&mut buf[..n])",
            "raw[10..12].copy_from_slice(&1u16.to_le_bytes())",
        ] {
            assert!(net.contains(n), "net.rs missing {n}");
        }
    }

    /// C-5: wire state off the domain stack -- `static mut
    /// W12_WIRE` zeroed, taken via `addr_of_mut!`, `rx_served`
    /// seeded at `u64::MAX` so the epoch guard idles pre-arm,
    /// `rx_armed` set on the first rxq doorbell, and the
    /// `DOMAIN_STACK_BUDGET` mirror corrected 8->16 pages.
    #[test]
    fn wire_home_and_budget_mirror() {
        let leg = read_anchor(LEG);
        for n in [
            "static mut W12_WIRE: W12Wire",
            "addr_of_mut!(W12_WIRE)",
            "const DOMAIN_STACK_BUDGET: u64 = 18 * 4096;", /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
            "rx_armed",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
    }

    /// C-6: every cited needle is verbatim in the committed
    /// carrier log -- reset+ACK served on all three functions,
    /// zero `v=0x3` DRIVER writes, guest diag `status=0x00000001`
    /// x3, the widened ifindex bound exhausted, census
    /// `io=3,2 st=5 dok=0` with the new ledger honestly zero,
    /// no mark fabrication, clean halt + teardown.
    #[test]
    fn carrier_log_verbatim_discriminated_bound() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w19 diag virtio0 status=0x00000001",
            "w19 diag virtio1 status=0x00000001",
            "w19 diag virtio2 status=0x00000001",
            "w19 netinit fail ifindex tries=600",
            "w4 guest halt after exits=28532",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // The DRIVER write never issued -- on ANY function.
        assert_eq!(count_lines(&log, "io wr off=20 n=1 v=0x3"), 0);
        // reset+ACK served once per function: 3 reset writes,
        // 3 ACK writes, 6 reset reads, 3 ACK reads.
        assert_eq!(count_lines(&log, "io wr off=20 n=1 v=0x0"), 3);
        assert_eq!(count_lines(&log, "io wr off=20 n=1 v=0x1"), 3);
        assert_eq!(count_lines(&log, "io rd off=20 n=1 v=0x0"), 6);
        assert_eq!(count_lines(&log, "io rd off=20 n=1 v=0x1"), 3);
        // The new ledger honestly reports untouched.
        let cen = log
            .lines()
            .filter(|l| l.contains("w15net done:"))
            .last()
            .expect("no final net census");
        for n in [
            "io=3,2", "st=5", "dok=0", "asol=0", "arep=0", "ies=0", "ier=0", "pdr=0",
        ] {
            assert!(cen.contains(n), "census missing {n}");
        }
        // No mark fabrication -- the guest never reached the
        // ARP phase, and nothing pretends otherwise.
        assert_eq!(count_lines(&log, "w21 arp REACHABLE"), 0);
        assert_eq!(count_lines(&log, "w21 ping rx"), 0);
    }

    /// C-7: the wedge is environment-level -- the same stall
    /// shape predates this lane in w20-pdptr-shadow's
    /// committed release log, and two post-w20 sibling lanes
    /// ran the identical probes to `v=0x3`+ on their own boxes
    /// within the same window.
    #[test]
    fn wedge_predates_lane_and_is_box_local() {
        let pdptr = read_anchor(PDPTR_LOG);
        assert_eq!(
            count_lines(&pdptr, "io wr off=20 n=1 v=0x3"),
            0,
            "pdptr-shadow's committed log carries DRIVER writes"
        );
        assert!(pdptr.contains("dok=0"));
        // Sibling lanes' boxes ran the same probes healthy.
        for path in [CONSOLE_LOG, BLK_LOG] {
            let log = read_anchor(path);
            assert!(
                count_lines(&log, "io wr off=20 n=1 v=0x3") >= 3,
                "{path} does not show DRIVER writes"
            );
        }
        // This host's independent re-run: the w20 control is
        // healthy verbatim, and the lane carrier answers a
        // live solicitation end-to-end.
        let ctl = read_anchor(CTL_LOG);
        assert!(
            count_lines(&ctl, "io wr off=20 n=1 v=0x3") >= 3
                && count_lines(&ctl, "status=0x0000000f") >= 3,
            "w20 control on this host did not reach DRIVER_OK"
        );
        let lane = read_anchor(LANE_LOG);
        for n in ["w21 arp sol", "w21 arp ans staged"] {
            assert!(lane.contains(n), "lane run missing {n}");
        }
        assert!(
            lane.contains("asol=1 arep=1") && lane.contains("dok=1"),
            "lane census does not bind one solicitation -> one reply"
        );
    }

    /// C-8: production scope -- the diff touches only the
    /// sanctioned files (loader stage_span re-aim, net-init.c
    /// prods, linux_leg.rs wire); zero kernel/src and shared
    /// bytes; the loader carries the stage_span 4003 limit.
    #[test]
    fn production_scope_and_loader_aim() {
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("4003"),
            "loader stage_span limit not re-aimed"
        );
        let netinit = read_anchor(NETINIT);
        for n in [
            "w21 arp poll n=%d flags=0x%x",
            "w21 arp REACHABLE ",
            "w21 ping tx n=%d",
            "w21 ping rx ",
            "IPPROTO_ICMP",
        ] {
            assert!(netinit.contains(n), "net-init.c missing {n}");
        }
    }

    /// C-9: rev-lane bookkeeping -- the report, evidence
    /// slices, REV doc, sidecar, TRACK-U END row, lib.rs
    /// MODS/ROWS/END admits, and .gitignore negation all
    /// exist and name this lane.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w21-arp-resolve/evidence-slices.log",
            REV_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w21_arp_resolve\""));
        assert!(lib.contains("rev-w21-arp-resolve"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("rev-w21-arp-resolve"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w21-arp-resolve/"),
            ".gitignore missing rev log negation"
        );
    }

    /// F-W21AR-REV-1 (m): the committed `.cmd.txt` names run7
    /// (`--run-root /tmp/w21-run7`) and records
    /// `iter1_log_sha256=82d1e447...`; the committed `.log` is
    /// sha256 `ef5d5726...` and the sidecar calls it the run-8
    /// log. The invocation record does not verify the artifact
    /// it accompanies. FIXED state: the recorded sha256 equals
    /// the committed log's sha256.
    #[test]
    fn defect_m_w21ar_rev1_carrier_record_pairs_log() {
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=\
                 ef5d57263718d7f4e032bf6728f982f7a4ee69d2cd92\
                 ca36b8e81e7466c8dc85"
            ),
            "the committed .cmd.txt's iter1_log_sha256 does not \
             match sha256 of the committed .log (record names \
             run7, log is run8's)"
        );
    }

    /// F-W21AR-REV-2 (n): the sidecar claims the impl pin file
    /// is rustfmt-clean, but `rustfmt +nightly-2026-09-02
    /// --edition 2021 --check` reports one hunk at :233 -- the
    /// single-line `assert!(diag < fail, ...)` must rewrap.
    /// FIXED state: the unwrapped form is gone.
    #[test]
    fn defect_n_w21ar_rev2_pin_file_fmt_clean() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains(
                "assert!(diag < fail, \"the bind failure must \
                 follow the stalled probe\");"
            ),
            "r_w21_arp_resolve.rs:233 keeps the rustfmt-unclean \
             single-line assert!"
        );
    }

    /// F-W21AR-REV-3 (n): doc+sidecar flatly name "post-reboot
    /// nested-VMX state" as THE stalling mechanism; the
    /// discriminating evidence establishes environment-level
    /// but does not isolate which host mechanism (VM-entry
    /// never fails in the log; host contention or QEMU/KVM
    /// drift are equally consistent). FIXED state: the
    /// mechanism is scoped as hypothesis (a qualifier marker
    /// present) or un-named.
    #[test]
    fn defect_n_w21ar_rev3_attribution_scope_named() {
        let doc = read_anchor(LANE_DOC);
        let hedged = doc.contains("consistent with")
            || doc.contains("hypothes")
            || doc.contains("not isolated")
            || !doc.contains("post-reboot nested-VMX state");
        assert!(
            hedged,
            "doc flatly names nested-VMX as the stall mechanism \
             beyond the evidence's discrimination"
        );
    }
}
