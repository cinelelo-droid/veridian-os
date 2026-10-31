//! Lane `rev-w23-tcp-handshake`: the hostile independent
//! review of `w23-tcp-handshake` (impl `f12a298fc`, merged into
//! `wave1/integration` at `34071fa66`). Verdict: **REVISE** --
//! 0 critical / 0 major / 2 minor / 1 note. Review doc
//! `docs/reviews/REVIEW-W23-TCP-HANDSHAKE.md`; evidence
//! `kernel/logs/rev-w23-tcp-handshake/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! guest's first real TCP session re-derives verbatim from the
//! committed carrier (SYN `seq=0x3841ec35` -> SYN-ACK
//! `0x77230000`/`0x3841ec36` -> estab -> data 22B -> ACK +
//! staged 23B reply -> `recv()` verbatim -> FIN
//! `0x3841ec4c` -> FIN|ACK -> closed -> `shutw`/`eof`/`close`
//! marks -> TIME_WAIT row -> `w23 done`); the synthesized
//! peer's constants, checksum gate, and every state-walk arm
//! (ckb drop, SYN restage, RST->listen, edge/dup handling, tux)
//! audit honest in `linux_leg.rs`; the final `w15net done:`
//! census carries `tsy/sya/tes/tdt/tka/trp/tfi/tfa/tcl` = 1 and
//! `tux/trs/tcb/tdp` = 0 byte-for-byte; the guest persona's
//! `net-init.c` shape matches; the lib.rs decl set at tip is
//! pre-merge base + `r_w23_tcp_handshake` exactly; and the
//! merge authored zero kernel/src/shared/init bytes.
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w23tcp_rev1_close_final_ack_attribution` -- four
//!   lane surfaces attribute the session's final ACK to
//!   `close()` and the sidecar chains `close rc=0` -> `closed`,
//!   but the committed log lands `w23 tcp closed` (:262892)
//!   BEFORE every post-shutdown guest mark (`shutw` :263910,
//!   `eof` :264912, `close` :265771): the final ACK is the
//!   guest TCP stack's automatic ACK of the peer's FIN on
//!   FIN|ACK receipt (TIME_WAIT), emitted ~1000 mark-lines
//!   before `close()` returns. FIXED: every surface names the
//!   stack-level emission / the true log order.
//! - `defect_m_w23tcp_rev2_audit_merge24_census_admits` --
//!   `"r_audit_merge24"` and `"| audit-merge-24 |"` census
//!   strings are absent at tip (and at base `6c39bde8a`):
//!   dropped by heal `305b65309`, carried through merge
//!   `34071fa66`, leaving `r_audit_merge24::lane_bookkeeping`
//!   red. FIXED: both census strings restored sorted.
//! - `defect_n_w23tcp_rev3_endpoint_blind_arms_unnamed` -- the
//!   SYN-restage arm re-learns the tracked endpoint from ANY
//!   served-port SYN in `st<=1` and the RST arm resets the
//!   session before the endpoint match, while the doc narrates
//!   a "faithful peer" without naming the simplification.
//!   FIXED: the lane doc names the endpoint-blind arms.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NET_INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const LOG: &str = "kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W23_TCP_HANDSHAKE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w23_tcp_handshake.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-TCP-HANDSHAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w23-tcp-handshake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Byte-offset of a needle's first hit (for ordered-needle
    /// assertions).
    fn at(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle}"))
    }

    /// The full session walk re-derives verbatim and in order
    /// from the committed carrier: every stage needle exists at
    /// the logged bytes, in the logged sequence.
    #[test]
    fn session_walk_rederives_verbatim() {
        let log = read_anchor(LOG);
        let needles = [
            "[vmm_smoke] w23 tcp syn seg=",
            "[vmm_smoke] w23 tcp syn sport=57434 seq=0x3841ec35",
            "[vmm_smoke] w23 tcp synack seq=0x77230000 ack=0x3841ec36 staged",
            "[vmm_smoke] w23 tcp estab seq=0x3841ec36 ack=0x77230001",
            "w23 connect pr=1 err=0",
            "[vmm_smoke] w23 tcp data n=22 seq=0x3841ec36",
            "[vmm_smoke] w23 tcp ack staged",
            "[vmm_smoke] w23 tcp reply n=23 staged",
            "w23 send rc=22",
            "w23 recv rc=23",
            "w23 rxd=766572696469616e2077323320746370207265706c790a",
            "[vmm_smoke] w23 tcp fin seq=0x3841ec4c",
            "[vmm_smoke] w23 tcp finack staged",
            "[vmm_smoke] w23 tcp closed",
            "w23 shutw rc=0",
            "w23 eof rc=0",
            "w23 close rc=0",
            "w23 tcpdump begin",
            "w23 done",
            "w19 netinit park",
        ];
        let mut prev = 0usize;
        for n in needles {
            let pos = at(&log, n);
            assert!(pos >= prev, "needle {n} out of order");
            prev = pos;
        }
        // The bounded-60 SYN dump carries the real wire bytes:
        // eth dst gw 52:55:0a:00:02:02 / src 02:76:65:72:69:64,
        // IPv4 10.0.2.15 -> 10.0.2.2, sport 0xe05a dport 7,
        // seq 0x3841ec35, win 0xfaf0, TCP cksum 0xa6c0, MSS opt.
        for hex in [
            "0x520x550xa0x00x20x2",     // gw MAC
            "0x760x650x720x690x64",     // "verid" tail of src MAC
            "0xa0x00x20xf0xa0x00x20x2", // 10.0.2.15 -> 10.0.2.2
            "0xe00x5a0x00x7",           // sport 57434 dport 7
            "0x380x410xec0x35",         // guest ISN
        ] {
            assert!(log.contains(hex), "syn seg dump missing {hex}");
        }
        // The rxd hex decodes verbatim to "veridian w23 tcp reply\n".
        assert!(log.contains("rxd=766572696469616e2077323320746370207265706c790a"));
        // The guest's own /proc/net/tcp shows the TIME_WAIT row.
        assert!(log.contains("0F02000A:E05A 0202000A:0007 06"));
        // Exactly one session: each stage counter print occurs
        // at its <=4 cap but the staged prints happen once.
        assert_eq!(count_lines(&log, "w23 tcp syn sport="), 1);
        assert_eq!(count_lines(&log, "w23 tcp synack seq="), 1);
        assert_eq!(count_lines(&log, "w23 tcp estab"), 1);
        assert_eq!(count_lines(&log, "w23 tcp finack staged"), 1);
        assert_eq!(count_lines(&log, "w23 tcp closed"), 1);
        // Zero deviations on the wire.
        assert_eq!(count_lines(&log, "w23 tcp unx"), 0);
        assert_eq!(count_lines(&log, "w23 tcp rst"), 0);
        assert_eq!(count_lines(&log, "w23 tcp ckbad"), 0);
        assert_eq!(count_lines(&log, "w23 tcp dup"), 0);
    }

    /// The wire's seq/ack arithmetic is self-consistent: SYN-ACK
    /// acks gseq+1; the data edge advances gnxt by 22 (FIN at
    /// 0x3841ec4c); wnxt advances by the 23B reply before the
    /// FIN|ACK.
    #[test]
    fn wire_seq_ack_arithmetic_consistent() {
        let log = read_anchor(LOG);
        // guest ISN 0x3841ec35; +1 = synack ack; +22 data edge =
        // the FIN seq.
        assert_eq!(0x3841ec35u32.wrapping_add(1), 0x3841ec36);
        assert_eq!(0x3841ec36u32.wrapping_add(22), 0x3841ec4c);
        assert!(log.contains("synack seq=0x77230000 ack=0x3841ec36"));
        assert!(log.contains("estab seq=0x3841ec36 ack=0x77230001"));
        assert!(log.contains("data n=22 seq=0x3841ec36"));
        assert!(log.contains("fin seq=0x3841ec4c"));
    }

    /// The peer's constants, checksum gate, and every state-walk
    /// arm audit honest in linux_leg.rs.
    #[test]
    fn peer_state_walk_source_audit() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W23_SVC_PORT: u16 = 7;",
            "const W23_ISN: u32 = 0x7723_0000;",
            "const W23_WIN: u16 = 29200;",
            "const W23_REPLY: &[u8] = b\"veridian w23 tcp reply\\n\";",
            "fn w23_tcp_cksum(sip: &[u8; 4], dip: &[u8; 4], seg: &[u8]) -> u16",
            "dport == W23_SVC_PORT",
            "self.tcp_ckb += 1;",
            "self.tcp_syn += 1;",
            "self.tcp_st = 1;",
            "self.tcp_rst += 1;",
            "self.tcp_st = 0;",
            "self.tcp_st = 2;",
            "self.tcp_dtx += 1;",
            "self.tcp_aks += 1;",
            "self.tcp_rpl += 1;",
            "self.tcp_fin += 1;",
            "self.tcp_fna += 1;",
            "self.tcp_st = 3;",
            "self.tcp_st = 4;",
            "self.tcp_cls += 1;",
            "self.tcp_dup += 1;",
            "self.tcp_unx += 1;",
            "seq.wrapping_sub(self.tcp_gnxt) > 0x8000_0000",
            "self.tcp_wnxt.wrapping_sub(1)",
            "ackn == self.tcp_wnxt",
            "sport == self.tcp_lport && gip == self.tcp_gip",
        ] {
            assert!(leg.contains(needle), "peer arm missing {needle}");
        }
        // The checksum gate drops silently (only a <=4-capped
        // ckbad print, no answer staged).
        let ckbad_at = leg.find("self.tcp_ckb += 1;").expect("ckb arm");
        let syn_arm_at = leg.find("flags & W23_SYN != 0").expect("syn arm");
        assert!(ckbad_at < syn_arm_at, "checksum gate precedes SYN arm");
        // The RST arm precedes the endpoint match (F-3 is about
        // the doc not naming it; the arm order itself is real).
        let rst_at = leg.find("flags & W23_RST != 0").expect("rst arm");
        let ep_at = leg
            .find("sport == self.tcp_lport && gip == self.tcp_gip")
            .expect("endpoint match");
        assert!(rst_at < ep_at, "RST arm order drifted");
    }

    /// The final `w15net done:` census carries the peer ledger
    /// verbatim: tsy/sya/tes/tdt/tka/trp/tfi/tfa/tcl = 1 each,
    /// tux/trs/tcb/tdp = 0, dok=1.
    #[test]
    fn census_ledger_verbatim() {
        let log = read_anchor(LOG);
        let c = last_census(&log, "w15net done:");
        for (name, want) in [
            ("tsy=", 1u64),
            ("sya=", 1),
            ("tes=", 1),
            ("tdt=", 1),
            ("tka=", 1),
            ("trp=", 1),
            ("tfi=", 1),
            ("tfa=", 1),
            ("tcl=", 1),
            ("tux=", 0),
            ("trs=", 0),
            ("tcb=", 0),
            ("tdp=", 0),
            ("dok=", 1),
            ("asol=", 1),
            ("arep=", 1),
        ] {
            assert_eq!(field(c, name), want, "census {name} drifted");
        }
        // The census print sites emit exactly these fields.
        let leg = read_anchor(LEG_RS);
        for n in [
            "tsy=", "sya=", "tes=", "tdt=", "tka=", "trp=", "tfi=", "tfa=", "tcl=", "tux=", "trs=",
            "tcb=", "tdp=",
        ] {
            assert!(leg.contains(n), "census print missing {n}");
        }
    }

    /// The guest persona in net-init.c matches the claimed
    /// syscall shape.
    #[test]
    fn guest_persona_source_audit() {
        let c = read_anchor(NET_INIT_C);
        for needle in ["SOCK_STREAM", "10.0.2.2", "SHUT_WR", "rxd=", "w23 done"] {
            assert!(c.contains(needle), "net-init.c missing {needle}");
        }
        // The wire carries no checksum offload: virtio_net
        // negotiates MAC|STATUS only.
        let net = read_anchor(NET_RS);
        assert!(net.contains("VIRTIO_NET_F_MAC"));
        assert!(net.contains("VIRTIO_NET_F_STATUS"));
        assert!(
            !net.contains("VIRTIO_NET_F_CSUM"),
            "checksum offload feature present -- peer gate claim needs it absent"
        );
    }

    /// lib.rs decl-set completeness: every `pub mod r_` decl at
    /// the pre-merge base `6c39bde8a` is still declared at HEAD,
    /// and this lane's impl decl is present.
    #[test]
    fn lib_rs_decl_set_complete_vs_base() {
        let out = Command::new("git")
            .args(["show", "6c39bde8a:kernel/tests/r01a-host/src/lib.rs"])
            .current_dir(repo_root())
            .output()
            .expect("git show base lib.rs");
        let base = String::from_utf8_lossy(&out.stdout);
        let head = read_anchor(LIB_RS);
        let base_decls: Vec<&str> = base
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub mod r_"))
            .collect();
        assert!(
            base_decls.len() > 600,
            "base decl census implausible: {}",
            base_decls.len()
        );
        for d in &base_decls {
            assert!(
                head.lines().map(str::trim).any(|l| l == *d),
                "pre-existing decl lost at tip: {d}"
            );
        }
        assert!(head.contains("pub mod r_w23_tcp_handshake;"));
    }

    /// Sorted MODS/ROWS admits for both lanes' strings.
    #[test]
    fn sorted_admit_positions() {
        let lib = read_anchor(LIB_RS);
        // impl lane admits (unchanged from merge):
        let m_a = lib
            .find("\"r_w22_second_boot_bound\"")
            .expect("MODS neighbor");
        let m_m = lib.find("\"r_w23_tcp_handshake\"").expect("MODS admit");
        assert!(m_a < m_m, "impl MODS admit unsorted");
        let r_a = lib
            .find("\"| w23-second-pass-rev |\"")
            .expect("ROWS neighbor");
        let r_m = lib.find("\"| w23-tcp-handshake |\"").expect("ROWS admit");
        let r_b = lib
            .find("\"| w23-tcp-handshake-rev |\"")
            .expect("ROWS admit");
        assert!(r_a < r_m && r_m < r_b, "ROWS admits unsorted");
        // this lane's admits:
        let mm_a = lib
            .find("\"r_rev_w23_second_pass\"")
            .expect("MODS neighbor");
        let mm_m = lib.find("\"r_rev_w23_tcp_handshake\"").expect("MODS admit");
        let mm_b = lib
            .find("\"r_rev_w9_native_halt_console\"")
            .expect("MODS neighbor");
        assert!(mm_a < mm_m && mm_m < mm_b, "rev MODS admit unsorted");
    }

    /// Production scope: this review lane authors zero bytes in
    /// kernel/src, shared, init, vmm_smoke/src, tools (rev-branch
    /// diff vs merge 34071fa66); the impl diff authored zero
    /// kernel/src/shared/init bytes.
    #[test]
    fn zero_production_bytes() {
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "34071fa66..HEAD",
                "--",
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke/src",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "rev lane authored production bytes: {names}"
        );
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "6ab2df637..f12a298fc",
                "--",
                "kernel/src",
                "shared",
                "init",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let impl_names = String::from_utf8_lossy(&out2.stdout);
        assert!(
            impl_names.trim().is_empty(),
            "impl lane touched kernel/src/shared/init: {impl_names}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w23-tcp-handshake/evidence-slices.log",
            "kernel/logs/rev-w23-tcp-handshake/source-audit.log",
            "kernel/logs/rev-w23-tcp-handshake/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w23_tcp_handshake\""));
        assert!(lib.contains("| w23-tcp-handshake-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("w23-tcp-handshake-rev"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w23-tcp-handshake/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w23_tcp_handshake;"));
        assert!(successor_admits("| w23-tcp-handshake-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    /// F-W23TCP-REV-1 (m): four lane surfaces attribute the
    /// session's final ACK to `close()` (lane doc "close() emits
    /// the final ACK", TRACK-U row "`close()` final ACK",
    /// sidecar chain "`w23 close rc=0` -> `[vmm_smoke] w23 tcp
    /// closed`", impl pin header "close() emits the final
    /// ACK"). The committed log falsifies the ordering: `w23
    /// tcp closed` (:262892) lands BEFORE `w23 shutw rc=0`
    /// (:263910), `w23 eof rc=0` (:264912), `w23 close rc=0`
    /// (:265771) -- guest marks drain byte-wise through COM1
    /// VM-exits so line order is real-time; the final ACK is
    /// the guest TCP stack's automatic ACK of the peer's FIN
    /// (TIME_WAIT at :274035), emitted before userspace caught
    /// up. FIXED: no surface attributes the final ACK to
    /// close(), and the doc names the stack-level emission.
    #[test]
    fn defect_m_w23tcp_rev1_close_final_ack_attribution() {
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let sc = read_anchor(LANE_SIDECAR);
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w23-tcp-handshake |"))
            .unwrap_or("");
        assert!(
            !doc.contains("close() emits the final ACK")
                && !doc.contains("close()` emits the final ACK"),
            "lane doc still attributes the final ACK to close()"
        );
        let honest = doc.contains("TIME_WAIT")
            || doc.contains("timewait")
            || doc.contains("TCP stack")
            || doc.contains("stack's")
            || doc.contains("guest stack");
        assert!(
            honest,
            "lane doc does not name the stack-level emission of \
             the final ACK (guest stack ACKs the peer's FIN on \
             receipt; `closed` precedes the drained marks)"
        );
        assert!(
            !row.contains("`close()` final ACK") && !row.contains("close() final ACK"),
            "TRACK-U row still attributes the final ACK to close()"
        );
        assert!(
            !sc.contains("w23 close rc=0` -> `[vmm_smoke] w23 tcp closed`"),
            "sidecar still chains close() -> closed against the \
             logged order (closed :262892 precedes close :265771)"
        );
        assert!(
            !pin.contains("close() emits the final ACK"),
            "impl pin header still attributes the final ACK to close()"
        );
    }

    /// F-W23TCP-REV-2 (m): `"r_audit_merge24"` and
    /// `"| audit-merge-24 |"` MODS/ROWS census strings are
    /// absent at tip (decl `pub mod r_audit_merge24;` survives;
    /// the census admits were dropped by heal `305b65309` and
    /// carried through merge `34071fa66`), so
    /// `r_audit_merge24::lane_bookkeeping` panics at tip -- a
    /// pre-existing base defect surfaced by this review's
    /// heal-claim audit. FIXED: both census strings restored in
    /// their sorted positions.
    #[test]
    fn defect_m_w23tcp_rev2_audit_merge24_census_admits() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_audit_merge24\""),
            "MODS census string for audit-merge-24 missing at tip"
        );
        assert!(
            lib.contains("\"| audit-merge-24 |\""),
            "ROWS census string for audit-merge-24 missing at tip"
        );
    }

    /// F-W23TCP-REV-3 (n): the SYN-restage arm re-learns the
    /// tracked endpoint from ANY served-port SYN while
    /// `tcp_st <= 1` (`self.tcp_lport = sport; self.tcp_gip =
    /// gip;` unconditional in the arm) and the RST arm resets
    /// `tcp_st = 0` BEFORE the endpoint match -- a foreign SYN
    /// in syn_rcvd hijacks the tracked session and a stray
    /// served-port RST kills it. Defensible inside the "one
    /// tracked connection" bound but unnamed in the doc.
    /// FIXED: the lane doc names the endpoint-blind arms.
    #[test]
    fn defect_n_w23tcp_rev3_endpoint_blind_arms_unnamed() {
        let doc = read_anchor(LANE_DOC);
        let honest = doc.contains("endpoint-blind")
            || doc.contains("any endpoint")
            || doc.contains("foreign SYN")
            || doc.contains("foreign endpoint");
        assert!(
            honest,
            "lane doc does not name the endpoint-blind \
             SYN-restage/RST arms (foreign SYN in syn_rcvd \
             re-learns the endpoint; any served-port RST resets)"
        );
    }
}
