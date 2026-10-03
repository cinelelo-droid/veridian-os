//! Lane `rev-w24-http-fetch`: the hostile independent
//! review of `w24-http-fetch` (impl head `8a459f352`, merged
//! into `wave1/integration` at `dbecbdf84`; lane branched at
//! the merge tip `dbecbdf84`). Verdict: **REVISE** -- 0
//! critical / 0 major / 4 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW-W24-HTTP-FETCH.md`; evidence
//! `kernel/logs/rev-w24-http-fetch/`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the wire's :80 peer is a complete independent
//! checksum-gated TCP session machine (own endpoint/seq
//! edges, ISN `0x7724_0000` + `hcn<<12`, headers + 2-segment
//! body + server-initiated FIN|ACK, `hcn..hdp` census), the
//! guest HTTP client is a real SOCK_STREAM exchange (37B
//! `GET /w24` request -> parse `HTTP/1.0 ` + Content-Length
//! vs body bytes -> EOF on FIN -> close), the yield-spin
//! conversion is total (zero usleep/SO_RCVTIMEO/timed-poll
//! calls remain; `pause()` is the deliberate park), the
//! pre-existing tick bound is verbatim on all three
//! committed carriers (io=3,2 st=5 dok=0; pid1 nr=230 wedge
//! on the pre-yield-spin trees vs pause nr=34 park + the
//! honest `w19 netinit fail ifindex` on the lane's own),
//! `dok=1` holds on the w23 canonical control, and the
//! PARTIAL verdict is declared on every surface.
//!
//! Eight `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24hf_rev1_stall_narrated_past_driver` --
//!   three surfaces (lane doc :139, impl sidecar :21 + :41)
//!   narrate "ACK|DRIVER written"; the committed io trace
//!   shows status writes `v=0x0` (reset) then `v=0x1` (bare
//!   ACKNOWLEDGE) only -- DRIVER was never written, the probe
//!   froze between ACK and DRIVER. FIXED: the surfaces name
//!   the committed trace.
//! - `defect_m_w24hf_rev2_gitignore_overclaims_carrier` --
//!   the .gitignore comment claims the committed carrier
//!   "records the full HTTP exchange verbatim"; it records
//!   the env-blocked stall (all-zero `hcn..hdp`, no `w24`
//!   marks). FIXED: the comment names the committed content.
//! - `defect_m_w24hf_rev3_test_count_miscount` -- "11 tests"
//!   on two surfaces (sidecar :95, TRACK-U row) vs the pin
//!   file's 13. FIXED: corrected.
//! - `defect_m_w24hf_rev4_row_claims_w23_chain_ran` -- the
//!   TRACK-U row claims the w23 session's chain "runs in the
//!   same carrier (regression: both pass)"; the carrier's :7
//!   ledger is all-zero (tsy=0) -- the ifindex fail parks
//!   the roster before either session. FIXED: the row names
//!   the committed outcome.
//! - `defect_n_w24hf_rev5_due_needle_wrong_log` -- the
//!   sidecar's `due=15339` is the stall-tip log's value; the
//!   committed carrier prints `due=15654`. FIXED: the needle
//!   names the carrier's own value.
//! - `defect_n_w24hf_rev6_rst_arm_endpoint_blind_unnamed` --
//!   the :80 RST arm resets the live session before the
//!   endpoint match (the F-W23TCP-REV-3 class). FIXED: a
//!   lane surface names the blindness.
//! - `defect_n_w24hf_rev7_fin_on_completing_ack_unnamed` --
//!   a FIN riding the syn_rcvd completing ACK is accepted
//!   without consuming the FIN (next segment -> `hux`),
//!   inherited verbatim from the :7 arm. FIXED: the doc
//!   names the arm shape.
//! - `defect_n_w24hf_rev8_park_bound_misnamed` -- "the
//!   post-init park bound" names no bound; `w15
//!   post-userspace bound: 8192 kernel exits` fired after
//!   init parked in `pause()` (nr=34). FIXED: the doc names
//!   the fired bound verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const CARRIER: &str = "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.cmd.txt";
    const STALL_TIP: &str = "kernel/logs/w24-http-fetch/stall-tip-567084fe9.log";
    const STALL_W23: &str = "kernel/logs/w24-http-fetch/stall-w23tree-f12a298fc.log";
    const W23_CONTROL: &str = "kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_FETCH.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-http-fetch.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_http_fetch.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HTTP-FETCH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-http-fetch.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs";

    /// The TRACK-U row for the impl lane (line-anchored: the
    /// row prose quotes lane labels).
    fn impl_row() -> String {
        let tr = read_anchor(TRACKER);
        tr.lines()
            .find(|l| l.starts_with("| w24-http-fetch |"))
            .expect("impl TRACK-U row")
            .to_string()
    }

    /// A char-boundary-safe window: the `span` bytes starting
    /// at byte offset `at` (aligned downward to a boundary).
    fn window_at(s: &str, at: usize, span: usize) -> &str {
        let mut end = (at + span).min(s.len());
        while end < s.len() && !s.is_char_boundary(end) {
            end -= 1;
        }
        &s[at..end]
    }

    /// A char-boundary-safe window: the `span` bytes ending at
    /// byte offset `end` (aligned upward to a boundary).
    fn window_before(s: &str, end: usize, span: usize) -> &str {
        let mut start = end.saturating_sub(span);
        while start > 0 && !s.is_char_boundary(start) {
            start += 1;
        }
        &s[start..end]
    }

    // ---- Green re-derivation: mechanism completeness -------

    /// The wire :80 peer re-derives from the committed source:
    /// own constants, own endpoint/seq-edge fields, the
    /// checksum gate, the state-walk arms in order, the
    /// computed Content-Length, the bounded pend.
    #[test]
    fn wire_peer_machine_rederives() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_HTTP_PORT: u16 = 80",
            "const W24_ISN: u32 = 0x7724_0000",
            "dport == W24_HTTP_PORT",
            "http_lport",
            "http_gip",
            "http_gnxt",
            "http_wnxt",
            "http_st",
            "self.http_ckb += 1", // bad-checksum drop gate
            "self.http_syn += 1",
            "self.http_est += 1",
            "self.http_req += 1",
            "self.http_seg += 1",
            "self.http_ack += 1",
            "self.http_fna += 1",
            "self.http_cls += 1",
            "self.http_unx += 1",
            "self.http_rst += 1",
            "self.http_dup += 1",
            "fn w24_tcp_seg",
            "fn w24_http_head",
            "fn w23_tcp_cksum",
        ] {
            assert!(leg.contains(needle), "wire :80 missing {needle}");
        }
        // arm ordering inside the :80 arm: checksum gate -> SYN
        // -> RST (endpoint-blind, F-6) -> endpoint gate -> st walk
        let arm = leg.find("dport == W24_HTTP_PORT").expect(":80 arm");
        let w80 = &leg[arm..];
        let ckb = w80.find("self.http_ckb += 1").expect("cksum arm");
        let syn = w80.find("self.http_syn += 1").expect("SYN arm");
        let rst = w80.find("self.http_rst += 1").expect("RST arm");
        let eps = w80.find("self.http_st >= 1").expect("endpoint gate");
        assert!(
            ckb < syn && syn < rst && rst < eps,
            ":80 arm order drifted: cksum<SYN<RST<endpoint"
        );
        // Content-Length computed from the body's own length
        let head = window_at(
            &leg,
            leg.find("fn w24_http_head").expect("head builder"),
            2000,
        );
        assert!(
            head.contains("body.len()"),
            "Content-Length not computed from body"
        );
        assert!(head.contains("404 Not Found"), "404 arm missing");
        // the :80 arm sits inside the shared IPv4/proto-6/GW gate
        let gw = leg.find("dport == W23_SVC_PORT").expect(":7 arm");
        assert!(gw < arm, ":80 arm must follow the :7 arm");
    }

    /// The guest HTTP client block re-derives: the real
    /// request bytes, the nonblocking connect + SO_ERROR gate,
    /// the recv-to-EOF loop, the parse needles, and the close
    /// ordering -- all inside the w24 block after `w23 done`.
    #[test]
    fn guest_client_block_rederives() {
        let c = read_anchor(NETINIT);
        let w23 = c.find("w23 done").expect("w23 block end");
        let w24 = window_at(&c, w23, 12000);
        for needle in [
            "socket(AF_INET, SOCK_STREAM, IPPROTO_TCP)",
            "htons(80)",
            "O_NONBLOCK",
            "connect(",
            "wait_fd(hs, POLLOUT",
            "SO_ERROR",
            "GET /w24 HTTP/1.0\\r\\nHost: veridian\\r\\n\\r\\n",
            "send(hs, req",
            "recv_wait(hs, rb + total",
            "w24 rx total=",
            "memcmp(rb, \"HTTP/1.0 \", 9)",
            "Content-Length:",
            "body == (size_t)clen",
            "w24 status=%d ",
            "clen=%d body=%zu eof=%d ok=%d",
            "w24 rxd=%s",
            "close(hs)",
            "w24 tcpdump begin",
            "w24 done",
            "w19 netinit park",
        ] {
            assert!(w24.contains(needle), "guest w24 missing {needle}");
        }
        // ordering: connect before send before recv-loop before
        // status print before rxd before close before tcpdump
        // before done
        let seq = [
            "connect(hs",
            "send(hs, req",
            "recv_wait(hs, rb + total",
            "w24 status=%d",
            "w24 rxd=%s",
            "close(hs)",
            "w24 tcpdump begin",
            "w24 done",
        ];
        let mut at = w23;
        for n in seq {
            let here = c[at..].find(n).map(|i| at + i).expect(n);
            at = here + n.len();
        }
    }

    /// The yield-spin conversion is total and honest: helpers
    /// exist, zero blocking timed waits remain (usleep /
    /// SO_RCVTIMEO / timed poll / nanosleep calls), `pause()`
    /// is the only blocking call left (the designed park).
    #[test]
    fn yield_spin_conversion_is_total() {
        let c = read_anchor(NETINIT);
        for needle in [
            "static long long mono_ms(void)",
            "static void spin_step(",
            "static void spin_ms(",
            "static int wait_fd(",
            "static ssize_t recv_wait(",
            "sched_yield()",
            "CLOCK_MONOTONIC",
        ] {
            assert!(c.contains(needle), "yield-spin missing {needle}");
        }
        // no timed blocking waits survive: comments may name
        // `usleep()` (empty-paren mention) but no call with an
        // argument may remain
        let mut idx = 0;
        while let Some(i) = c[idx..].find("usleep(") {
            let at = idx + i;
            assert_eq!(
                c.as_bytes()[at + "usleep(".len()],
                b')',
                "a real usleep call survives at byte {at}"
            );
            idx = at + "usleep(".len();
        }
        for banned in ["nanosleep(", "SO_RCVTIMEO", "clock_nanosleep("] {
            assert!(!c.contains(banned), "blocking wait survives: {banned}");
        }
        // poll only ever with a zero timeout inside wait_fd;
        // comments may name `poll()` (empty-paren mention)
        let mut idx = 0;
        while let Some(i) = c[idx..].find("poll(") {
            let at = idx + i;
            if c.as_bytes()[at + "poll(".len()] != b')' {
                let w = window_at(&c, at, 24);
                assert!(
                    w.contains(", 0)"),
                    "timed poll survives at byte {at}: {w:?}"
                );
            }
            idx = at + 5;
        }
        // pause() is the deliberate blocking park -- exactly one
        assert_eq!(
            c.matches("pause()").count(),
            1,
            "pause() call count drifted"
        );
    }

    // ---- Green re-derivation: stall attribution -------------

    /// The committed carrier carries the verbatim stall
    /// evidence: the five-access io trace (reset + bare ACK,
    /// never DRIVER), the frozen census, the tick-deficiency
    /// needles, the yield-spin fail, the pause park, the
    /// teardown.
    #[test]
    fn carrier_stall_evidence_verbatim() {
        let log = read_anchor(CARRIER);
        // ordered io trace: reset -> rd x2 -> ACK wr -> rd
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
        // DRIVER (0x3) never written on the net function
        assert!(
            !log.contains("w15 io wr off=20 n=1 v=0x3"),
            "DRIVER write appeared -- trace changed"
        );
        for needle in [
            "veridian-ldd guest: w19 diag net=lo",
            "veridian-ldd guest: w19 netinit fail ifindex tries=",
            "io=3,2 dfeat=0 acc=0 st=5 dok=0",
            "pit_edges=0 rtc_fires=0",
            "io_dlv=0",
            "w23 done: vec30=0 io=0 pic=0 nmi=1 ipi=0 due=15654",
            "w15 post-userspace bound: 8192 kernel exits",
            "w18 frame pid=1 comm=0x74696e690x0 nr=34",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "hcn=0 hsy=0 hya=0 hes=0 hrq=0 hbd=0 hsg=0 hak=0 hfa=0 hcl=0 hux=0 hrs=0 hcb=0 hdp=0",
            "tsy=0 sya=0 tes=0 tdt=0 tka=0 trp=0 tfi=0 tfa=0 tcl=0 tux=0 trs=0 tcb=0 tdp=0",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // the yield-spin survived to the fail; the roster parked
        assert!(
            !log.contains("w19 netinit park") && !log.contains("w24 done"),
            "roster ran past the ifindex fail on the carrier"
        );
    }

    /// Both discrimination carriers reproduce the identical
    /// stall on trees without the lane's diff: pid1 wedges in
    /// clock_nanosleep nr=230 (never reaching the fail print),
    /// same io=3,2 st=5 dok=0 freeze, net=lo.
    #[test]
    fn stall_discriminators_verbatim() {
        for path in [STALL_TIP, STALL_W23] {
            let log = read_anchor(path);
            for needle in [
                "w18 frame pid=1 comm=0x74696e690x0 nr=230",
                "net=lo",
                "io=3,2 dfeat=0 acc=0 st=5 dok=0",
                "pit_edges=0 rtc_fires=0",
            ] {
                assert!(log.contains(needle), "{path} missing {needle}");
            }
            assert!(
                !log.contains("w19 netinit fail"),
                "{path}: pre-yield-spin tree reached the fail print"
            );
        }
        // the w23 tree's fabricated vec30 ticks (pre-irq-storm
        // fix) did not prevent the identical stall
        assert!(
            read_anchor(STALL_W23).contains("vec30=10"),
            "w23tree vec30 fabrication census drifted"
        );
        // control: the w23 canonical run bound dok=1 with a
        // clean :7 session
        let ctl = read_anchor(W23_CONTROL);
        assert!(
            ctl.contains(
                "tsy=1 sya=1 tes=1 tdt=1 tka=1 trp=1 tfi=1 tfa=1 tcl=1 tux=0 trs=0 tcb=0 tdp=0"
            ),
            "w23 canonical clean-session census drifted"
        );
        assert!(ctl.contains("dok=1"), "w23 canonical dok=1 control drifted");
    }

    /// The PARTIAL verdict is declared on every authored
    /// surface.
    #[test]
    fn partial_verdict_declared_everywhere() {
        assert!(read_anchor(LANE_DOC).contains("PARTIAL"));
        assert!(impl_row().contains("PARTIAL"));
        assert!(read_anchor(LANE_SIDECAR).contains("PARTIAL"));
        let lib = read_anchor(LIB_RS);
        let decl_at = lib
            .find("pub mod r_w24_http_fetch;")
            .expect("impl END decl");
        assert!(
            window_before(&lib, decl_at, 2400).contains("PARTIAL"),
            "END-decl comment lost the PARTIAL verdict"
        );
    }

    /// The committed carrier's identity recomputes to the
    /// .cmd.txt record (sha256 + line count).
    #[test]
    fn carrier_identity_recomputes() {
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains("fbdede72621b98117d104dcb2379ca87cbfdef534959b76b1dadc71e672e146e"),
            "cmd.txt sha256 record drifted"
        );
        let log = read_anchor(CARRIER);
        assert_eq!(log.lines().count(), 199762, "carrier line count drifted");
    }

    // ---- Bookkeeping ----------------------------------------

    /// The impl authored zero kernel/src/shared/init bytes (the
    /// lane's tools/ + vmm_smoke/src surfaces are its declared
    /// mechanism scope); this review lane authors zero
    /// production bytes (kernel/src, shared, init,
    /// vmm_smoke/src, tools) vs the merge tip.
    #[test]
    fn zero_production_bytes() {
        // first-parent walk: only commits this lane authored,
        // robust to later wave1/integration merges landing in
        // the branch (their commits live on the second parent).
        let out = Command::new("git")
            .args([
                "log",
                "--first-parent",
                "--no-merges",
                "--name-only",
                "--format=",
                "dbecbdf84..HEAD",
                "--",
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke/src",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "rev lane authored production bytes: {names}"
        );
        // impl-side: the three lane commits
        // (567084fe9..8a459f352) touch no kernel/src/shared/init
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "567084fe9..8a459f352",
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

    /// lib.rs decl-set completeness: every `pub mod r_` decl at
    /// the pre-merge base `1822e413f` is still declared at
    /// HEAD, and the impl decl is present.
    #[test]
    fn lib_rs_decl_set_complete_vs_base() {
        let out = Command::new("git")
            .args(["show", "1822e413f:kernel/tests/r01a-host/src/lib.rs"])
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
        assert!(head.contains("pub mod r_w24_http_fetch;"));
        assert!(head.contains("pub mod r_rev_w24_http_fetch;"));
    }

    /// Sorted MODS/ROWS admits for the impl lane and this lane.
    #[test]
    fn sorted_admit_positions() {
        let lib = read_anchor(LIB_RS);
        // impl lane admits (unchanged from the merge)
        let a = lib.find("\"r_w23_tcp_handshake\"").expect("MODS neighbor");
        let m = lib.find("\"r_w24_http_fetch\"").expect("impl MODS");
        let b = lib.find("\"r_wave_a_c6\"").expect("MODS neighbor");
        assert!(a < m && m < b, "impl MODS admit unsorted");
        let ra = lib
            .find("\"| w23-tcp-handshake-rev |\"")
            .expect("ROWS neighbor");
        let rm = lib.find("\"| w24-http-fetch |\"").expect("impl ROWS");
        let rb = lib.find("\"| w24-virtio-rng |\"").expect("ROWS neighbor");
        assert!(ra < rm && rm < rb, "impl ROWS admit unsorted");
        // this lane's admits
        let ma = lib
            .find("\"r_rev_w23_tcp_handshake\"")
            .expect("rev MODS neighbor");
        let mm = lib
            .find("\"r_rev_w24_http_fetch\"")
            .expect("rev MODS admit");
        let mb = lib
            .find("\"r_rev_w9_native_halt_console\"")
            .expect("rev MODS neighbor");
        assert!(ma < mm && mm < mb, "rev MODS admit unsorted");
        let rra = lib
            .find("\"| w24-http-fetch |\"")
            .expect("rev ROWS neighbor");
        let rrm = lib
            .find("\"| w24-http-fetch-rev |\"")
            .expect("rev ROWS admit");
        assert!(rra < rrm, "rev ROWS admit not pair-adjacent");
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII authored
    /// bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-http-fetch/evidence-slices.log",
            "kernel/logs/rev-w24-http-fetch/source-audit.log",
            "kernel/logs/rev-w24-http-fetch/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER,
            STALL_TIP,
            STALL_W23,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_http_fetch\""));
        assert!(lib.contains("| w24-http-fetch-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-http-fetch-rev |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-http-fetch/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_http_fetch;"));
        assert!(successor_admits("| w24-http-fetch-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    // ---- Defect pins (expected-red until corr) --------------

    /// F-W24HF-REV-1 (m): three committed surfaces narrate the
    /// frozen probe as "ACK|DRIVER written" -- the lane doc
    /// ("(ACK|DRIVER written, never a feature read)") and the
    /// impl sidecar twice ("(ACK|DRIVER written, no feature
    /// reads)", "status ACK|DRIVER written once"). The
    /// committed io trace shows status writes `v=0x0` (reset)
    /// then `v=0x1` (bare ACKNOWLEDGE) only -- DRIVER (0x3)
    /// was never written; the probe froze between the ACK
    /// write and the DRIVER write. FIXED: all three surfaces
    /// name the committed trace.
    #[test]
    fn defect_m_w24hf_rev1_stall_narrated_past_driver() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("ACK|DRIVER"),
            "lane doc still narrates 'ACK|DRIVER written' -- the \
             committed trace shows reset + bare ACKNOWLEDGE only"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("ACK|DRIVER"),
            "impl sidecar still narrates 'ACK|DRIVER written'"
        );
    }

    /// F-W24HF-REV-2 (m): the .gitignore comment claims the
    /// committed carrier "records the full HTTP exchange
    /// verbatim" -- it records the env-blocked stall
    /// (all-zero `hcn..hdp`, no `w24` guest marks). FIXED: the
    /// comment names the committed content (the tick-block
    /// stall + the two discrimination carriers).
    #[test]
    fn defect_m_w24hf_rev2_gitignore_overclaims_carrier() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            !gi.contains("records the full HTTP exchange"),
            ".gitignore still claims the committed carrier \
             records the full exchange -- it records the stall"
        );
    }

    /// F-W24HF-REV-3 (m): "11 tests" miscounted on two
    /// surfaces (impl sidecar SCOPE bullet, TRACK-U row); the
    /// pin file has 13 `#[test]`s. FIXED: corrected.
    #[test]
    fn defect_m_w24hf_rev3_test_count_miscount() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("11 tests"),
            "impl sidecar still miscounts 11 tests (13 exist)"
        );
        assert!(
            !impl_row().contains("11 tests"),
            "TRACK-U row still miscounts 11 tests (13 exist)"
        );
    }

    /// F-W24HF-REV-4 (m): the TRACK-U row claims "the w23
    /// session's own chain runs in the same carrier
    /// (regression: both pass)" -- the committed carrier's :7
    /// ledger is all-zero (`tsy=0 ... tdp=0`); the w23 session
    /// never ran on this boot. FIXED: the row names the
    /// committed outcome.
    #[test]
    fn defect_m_w24hf_rev4_row_claims_w23_chain_ran() {
        let row = impl_row();
        assert!(
            !row.contains("regression: both pass"),
            "TRACK-U row still claims the w23 chain ran+passed \
             in the committed carrier (tsy=0)"
        );
    }

    /// F-W24HF-REV-5 (n): the impl sidecar EVIDENCE needle
    /// `due=15339` is attributed under "what the committed log
    /// carries verbatim" -- the carrier prints `due=15654`;
    /// 15339 is the stall-tip log's value. FIXED: the needle
    /// names the carrier's own value.
    #[test]
    fn defect_n_w24hf_rev5_due_needle_wrong_log() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("due=15339"),
            "impl sidecar still attributes due=15339 to the \
             committed carrier (its own value is due=15654)"
        );
    }

    /// F-W24HF-REV-6 (n): the :80 RST arm is endpoint-blind --
    /// `flags & W23_RST` resets the live session to listen
    /// before the `http_lport`/`http_gip` endpoint match (the
    /// same class the w23 review charged as F-W23TCP-REV-3).
    /// FIXED: a lane surface names the arm's blindness.
    #[test]
    fn defect_n_w24hf_rev6_rst_arm_endpoint_blind_unnamed() {
        let doc = read_anchor(LANE_DOC);
        let honest = doc.contains("endpoint-blind")
            || doc.contains("any endpoint")
            || doc.contains("any-endpoint")
            || doc.contains("any :80 RST")
            || doc.contains("foreign RST");
        assert!(
            honest,
            "no lane surface names the endpoint-blind :80 RST \
             arm (any served-port RST resets the live session \
             before the endpoint match)"
        );
    }

    /// F-W24HF-REV-7 (n): a FIN riding the completing ACK in
    /// syn_rcvd is accepted as the handshake completion
    /// without consuming the FIN into `http_gnxt` -- the next
    /// segment lands beyond the live edge -> `hux`. The shape
    /// is inherited verbatim from the :7 peer's identical arm;
    /// no surface names the corner. FIXED: the doc names the
    /// arm shape.
    #[test]
    fn defect_n_w24hf_rev7_fin_on_completing_ack_unnamed() {
        let doc = read_anchor(LANE_DOC);
        let honest = doc.contains("FIN riding the completing")
            || doc.contains("FIN on the completing")
            || doc.contains("completing-ACK FIN")
            || doc.contains("FIN in syn_rcvd")
            || doc.contains("FIN+ACK completing");
        assert!(
            honest,
            "lane doc does not name the syn_rcvd FIN corner \
             (a FIN on the completing ACK goes unconsumed; the \
             next segment counts hux)"
        );
    }

    /// F-W24HF-REV-8 (n): the lane doc claims the run "tears
    /// down on the post-init park bound" -- no bound by that
    /// name exists; the bound that fired is `w15
    /// post-userspace bound: 8192 kernel exits` after init
    /// parked in `pause()` (`nr=34` on the w18 frame). FIXED:
    /// the doc names the fired bound verbatim.
    #[test]
    fn defect_n_w24hf_rev8_park_bound_misnamed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("post-init park bound"),
            "lane doc still names a 'post-init park bound' that \
             does not exist -- the fired bound is 'w15 \
             post-userspace bound'"
        );
        assert!(
            doc.contains("post-userspace bound"),
            "lane doc does not name the fired bound verbatim"
        );
    }
}
