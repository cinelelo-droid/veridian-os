//! Lane `rev-w24-multi-conn`: the hostile independent review of
//! `w24-multi-conn` (impl tip `624f57cca` = P2 of merge
//! `39e328f0a98039f5704e7f087f069ade04989731`, the
//! `wave1/integration` tip this review cut from; impl's own base
//! `daf08698e370be02cc5affd2e8689b837e0c5394`). Verdict:
//! **SOUND** -- 0 critical / 0 major / 0 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW-W24-MULTI-CONN.md`; evidence
//! `kernel/logs/rev-w24-multi-conn/`.
//!
//! Green re-derivation pins cover the claims that held up
//! byte-exact against the committed carrier (sha256 +
//! 383,049 lines vs `.cmd.txt`/sidecar records):
//!
//! - concurrency is REAL: both `connect()`s precede either
//!   `wait_fd` in the committed persona (`a-err=115 b-err=115`),
//!   both `conn=2` SYN prints precede both estab prints on the
//!   wire, and ONE `/proc/net/tcp` read (single `open`+`read`)
//!   carries `0202000A:0007 01` AND `0202000A:0050 01` in the
//!   same dump -- the guest kernel's own table, not a staged
//!   composite.
//! - per-conn seq/ack: A (:7) chains `0xb7bb4994` -> gnxt
//!   `0xb7bb4995` -> data `n=26` -> FIN `0xb7bb49af`
//!   (`=0xb7bb4995+26`) with peer ISN `0x77232000`; B (:80)
//!   chains `0x13b39cbb` with peer response segs `0x77242001+39`,
//!   `0x77242028+22`, `0x7724203e+22`, finack `0x77242054` -- 83
//!   payload bytes = the guest's `b rx total=83`. `pend` frames
//!   bake tuple+seq at stage time (`copy_from_slice`), so
//!   cross-talk is impossible by construction AND
//!   guest-verified: A's `rxd=` hex is `veridian w23 tcp
//!   reply\n` verbatim (memcmp `reply-ok=1`), B's is `W24_BODY`
//!   verbatim.
//! - ISN derivation honest: `tcp_cls` increments only on the
//!   st==3->4 close edge; the st==4 arm serves
//!   `W23_ISN + (tcp_cls+1)<<12` = `0x77232000` for conn #2,
//!   printed verbatim at :288302.
//! - the defect was real: at `39e328f0a^1` a post-close SYN hits
//!   no arm (`<= 1` false, endpoint match needs the old sport,
//!   RST false) -> `tux`.
//! - close orders both directions: guest FINs A-then-B
//!   (:314263 vs :322201), peer FINs B-then-A (:309093 vs
//!   :314264); census fields all re-derived (tcl=2 hcl=2,
//!   tux/trs/tcb hux/hrs/hcb all 0, pdr=0).
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w24mc_rev1_isn_alias_bound` -- the doc's
//!   invariant "seqs never alias across connections" (doc :34;
//!   impl pin :21) is unconditional but falsified on a
//!   reachable model path: the RST arm returns `tcp_st` to 0
//!   without touching `tcp_cls`, and the `<= 1` arm serves the
//!   base `W23_ISN` unconditionally -- a post-RST re-connect
//!   reuses conn #1's exact ISN. Benign (one live tracked
//!   session per port) but the invariant overclaims. FIXED: the
//!   bound is named (doc residuals name the RST-recycle reuse,
//!   or the unconditional phrase is gone from doc+pin).
//! - `defect_n_w24mc_rev2_stale_syn_timewait` -- the residuals
//!   name two corners but miss the lane's own new one: the
//!   st==4 arm accepts ANY `SYN && !ACK` post-close -- a stale
//!   retransmitted SYN of the dead conn would open a phantom
//!   session where silicon's TIME_WAIT absorbs it. Narrow and
//!   unexercised (a real stack emits no SYN retransmits after a
//!   completed handshake) but the new arm's own bound, unnamed.
//!   FIXED: the residuals name it (or the arm guards).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_MULTI_CONN.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-multi-conn.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_multi_conn.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-MULTI-CONN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-multi-conn.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.cmd.txt";
    const CARRIER_SHA: &str = "d59d3bd0f7b4e64ffc5611d7ea433ae3a77d0c8263f8c6fb735240dd0d6277f7";
    /// wave1/integration tip this review cut from (the impl merge).
    const MERGE_TIP: &str = "39e328f0a98039f5704e7f087f069ade04989731";
    /// The impl lane's own base (branch point / merge-base).
    const IMPL_BASE: &str = "daf08698e370be02cc5affd2e8689b837e0c5394";
    /// The impl lane tip (merge P2).
    const IMPL_TIP: &str = "624f57cca";

    /// The wire's :7 reply payload (W23_REPLY) the guest must
    /// byte-match on conn A.
    const REPLY_A: &[u8] = b"veridian w23 tcp reply\n";
    /// The wire's :80 body (W24_BODY) the guest must byte-match
    /// inside conn B's response.
    const BODY_B: &[u8] = b"veridian w24 http fetch body -- wire-served\n";

    /// Last line containing `marker` (the run's final census).
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Pull `key=` fields out of one census line and parse the
    /// value as u64.
    fn field(line: &str, name: &str) -> u64 {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == name.trim_end_matches('=') {
                    return v
                        .split(',')
                        .next()
                        .unwrap_or("0")
                        .parse::<u64>()
                        .unwrap_or(0);
                }
            }
        }
        0
    }

    /// Decode lowercase hex -> bytes.
    fn unhex(s: &str) -> Vec<u8> {
        let b = s.as_bytes();
        assert_eq!(b.len() % 2, 0, "odd hex");
        (0..b.len() / 2)
            .map(|i| {
                let h = |c: u8| -> u8 {
                    match c {
                        b'0'..=b'9' => c - b'0',
                        b'a'..=b'f' => c - b'a' + 10,
                        _ => panic!("bad hex {c}"),
                    }
                };
                (h(b[2 * i]) << 4) | h(b[2 * i + 1])
            })
            .collect()
    }

    /// First line index (0-based) containing `needle`.
    fn line_idx(log: &str, needle: &str) -> usize {
        log.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// `git show <rev>:<path>` -> file contents at that rev.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git log --first-parent --no-merges --name-only --format=
    /// <from>..HEAD` -> files touched by lane-authored non-merge
    /// commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and impl sidecar records; the run
    /// completed honestly (terminal marker observed + teardown
    /// census present).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 383_049, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            ".cmd.txt lost terminal marker"
        );
        assert!(cmd.contains("marker_misses=0"), ".cmd.txt lost miss count");
        assert!(cmd.contains("exit_status=0"), ".cmd.txt lost exit");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        assert!(side.contains("383049"), "sidecar lost line count");
        assert!(
            log.contains("teardown via SYS_PROCESS_EXIT"),
            "teardown missing"
        );
    }

    /// Concurrency is REAL, not serialized: the committed
    /// persona issues both connect()s before awaiting either
    /// (source ordering), both conn-2 wire SYNs precede both
    /// estabs (log ordering), and ONE /proc/net/tcp read carries
    /// both live sessions (st=01 on :7 and :80) plus conn-1's
    /// TIME_WAIT remnant.
    #[test]
    fn concurrency_is_real() {
        let src = read_anchor(NETINIT);
        // Source ordering: O_NONBLOCK both sockets, connect A,
        // connect B, THEN the first wait_fd -- if the persona
        // connected serially the ordering could not hold.
        let nb_a = src
            .find("fcntl(as, F_SETFL, fl | O_NONBLOCK)")
            .expect("as O_NONBLOCK");
        let nb_b = src
            .find("fcntl(bs, F_SETFL, fl | O_NONBLOCK)")
            .expect("bs O_NONBLOCK");
        let conn_a = src.find("connect(as,").expect("connect(as,)");
        let conn_b = src.find("connect(bs,").expect("connect(bs,)");
        let wait_a = src.find("wait_fd(as, POLLOUT").expect("wait_fd(as");
        let wait_b = src.find("wait_fd(bs, POLLOUT").expect("wait_fd(bs");
        assert!(nb_a < nb_b, "nonblock order drifted");
        assert!(conn_a < conn_b, "connect order drifted");
        assert!(conn_b < wait_a, "connect(bs) must precede wait_fd(as)");
        assert!(wait_a < wait_b, "wait order drifted");
        let log = read_anchor(CARRIER_LOG);
        // Both connect()s returned EINPROGRESS (115) -- the
        // nonblocking signature.
        assert!(
            log.contains("w24mc syn a-err=115 b-err=115"),
            "EINPROGRESS pair missing"
        );
        // Wire order: conn-2 :7 SYN < conn-2 :80 SYN < :7 estab
        // < :80 estab -- a serialized persona would put the :80
        // SYN after the :7 estab.
        let syn_a = line_idx(&log, "w23 tcp syn sport=59826 seq=0xb7bb4994 conn=2");
        let syn_b = line_idx(&log, "w24 http syn sport=43764 seq=0x13b39cbb conn=2");
        let est_a = line_idx(&log, "w23 tcp estab seq=0xb7bb4995 ack=0x77232001");
        let est_b = line_idx(&log, "w24 http estab seq=0x13b39cbc ack=0x77242001");
        assert!(syn_a < syn_b, "syn order drifted");
        assert!(
            syn_b < est_a && syn_b < est_b,
            "both SYNs must precede both estabs"
        );
        assert!(est_a < est_b, "estab order drifted");
        // ONE /proc read carries both st=01 rows: the dump opens
        // the file once and reads once into a 2048 buffer.
        let dump_open = src.find("int af = open(\"/proc/net/tcp\", O_RDONLY);\n                    if (af >= 0) {\n                        char buf[2048];\n                        ssize_t r = read(af, buf, sizeof buf - 1);")
            .expect("single-read dump pattern gone");
        let in_both_open_ctx = src.find("both-open=1").unwrap() < dump_open;
        assert!(in_both_open_ctx, "dump must sit inside the both-open gate");
        // The committed dump rows: conn A (sport E9B2 -> :7) and
        // conn B (sport AAF4 -> :80) both at st=01, conn #1 at
        // st=06 -- all inside the one begin-bracketed dump (the
        // same rows recur in the post dump, so search after the
        // begin marker).
        let begin = line_idx(&log, "w24mc tcpdump-both-open begin");
        let after = |needle: &str| -> usize {
            log.lines()
                .enumerate()
                .filter(|(i, l)| *i > begin && l.contains(needle))
                .map(|(i, _)| i)
                .next()
                .unwrap_or(usize::MAX)
        };
        let row_tw = after("0F02000A:E9AC 0202000A:0007 06");
        let row_a = after("0F02000A:E9B2 0202000A:0007 01");
        let row_b = after("0F02000A:AAF4 0202000A:0050 01");
        let a_send = after("w24mc a send rc=26");
        assert!(
            begin < row_tw && row_tw < row_a && row_a < row_b && row_b < a_send,
            "both-open dump row order drifted"
        );
    }

    /// Per-conn seq/ack arithmetic holds on both sockets:
    /// conn A's peer ISN 0x77232000, wnxt edges chain
    /// (synack -> +1 estab -> reply), conn B's peer ISN
    /// 0x77242000 and its response segs chain byte-arithmetically
    /// into the finack; and the staged-pend construction means
    /// no cross-talk by design.
    #[test]
    fn per_conn_seq_ack_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        // Conn A (:7): synack ack is SYN seq + 1; estab ack is
        // peer ISN + 1; FIN seq is the post-data guest edge.
        assert!(log.contains("w23 tcp synack seq=0x77232000 ack=0xb7bb4995 staged"));
        assert!(log.contains("w23 tcp estab seq=0xb7bb4995 ack=0x77232001"));
        assert!(log.contains("w23 tcp data n=26 seq=0xb7bb4995"));
        assert!(log.contains("w23 tcp fin seq=0xb7bb49af"));
        assert_eq!(0xb7bb4994u32 + 1, 0xb7bb4995);
        assert_eq!(0xb7bb4995u32 + 26, 0xb7bb49af);
        assert_eq!(0x77232000u32 + 1, 0x77232001);
        // Conn B (:80): the three response segs chain
        // arithmetically and the finack sits one past the last
        // payload edge; 39+22+22 = 83 = guest's rx total.
        assert!(log.contains("w24 http synack seq=0x77242000 ack=0x13b39cbc staged"));
        assert!(log.contains("w24 http estab seq=0x13b39cbc ack=0x77242001"));
        assert!(log.contains("w24 http req n=37 seq=0x13b39cbc"));
        assert!(log.contains("w24 http seg seq=0x77242001 n=39 staged"));
        assert!(log.contains("w24 http seg seq=0x77242028 n=22 staged"));
        assert!(log.contains("w24 http seg seq=0x7724203e n=22 staged"));
        assert_eq!(0x77242001u32 + 39, 0x77242028);
        assert_eq!(0x77242028u32 + 22, 0x7724203e);
        // The finack sits at the last payload edge (0x77242054);
        // the FIN itself consumes one more seq position.
        assert_eq!(0x7724203eu32 + 22, 0x77242054);
        assert_eq!(39 + 22 + 22, 83);
        assert!(log.contains("w24mc b rx total=83 eof=1"));
        // No cross-talk by construction: pend frames are baked
        // at stage time (copy_from_slice into the pend slot) and
        // the serving arms require the endpoint match.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);"),
            "pend bake shape drifted"
        );
        assert!(
            leg.contains("sport == self.tcp_lport && gip == self.tcp_gip"),
            ":7 endpoint match drifted"
        );
        assert!(
            leg.contains("sport == self.http_lport"),
            ":80 endpoint match drifted"
        );
    }

    /// The guest-verified bytes isolate each conn: A's rxd= hex
    /// decodes to the 23-byte :7 reply verbatim (a memcmp, not a
    /// print), B's rxd= hex decodes to the 44-byte W24_BODY
    /// verbatim, B's rx total equals the staged payload sum, and
    /// A's EOF is rc=0 (peer FIN), not data bleed.
    #[test]
    fn guest_verified_bytes_isolate_conns() {
        let log = read_anchor(CARRIER_LOG);
        let a_rx = log
            .lines()
            .find(|l| l.contains("w24mc a rxd="))
            .expect("a rxd= line");
        let a_hex = a_rx
            .split("rxd=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        let a_bytes = unhex(a_hex);
        assert_eq!(a_bytes, REPLY_A, "A's rx bytes != W23_REPLY");
        assert!(log.contains("w24mc a recv rc=23"), "a recv drifted");
        assert!(log.contains("w24mc a reply-ok=1"), "a reply-ok missing");
        let b_rx = log
            .lines()
            .find(|l| l.contains("w24mc b rxd="))
            .expect("b rxd= line");
        let b_hex = b_rx
            .split("rxd=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        let b_bytes = unhex(b_hex);
        assert_eq!(b_bytes, BODY_B, "B's rx bytes != W24_BODY");
        assert!(log.contains("w24mc b status=200 clen=44 body=44 eof=1 ok=1"));
        assert!(log.contains("w24mc a eof rc=0"), "a eof drifted");
        // The persona's constants match the same wire constants.
        let src = read_anchor(NETINIT);
        assert!(src.contains("veridian w24mc tcp a-data\\n"), "a-data const");
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("0x7723_0000"), "W23_ISN const drifted");
        assert!(leg.contains("0x7724_0000"), "W24_ISN const drifted");
        assert!(leg.contains("veridian w23 tcp reply\\n"), "W23_REPLY const");
        assert!(
            leg.contains("veridian w24 http fetch body -- wire-served\\n"),
            "W24_BODY const"
        );
    }

    /// The per-session ISN derivation is honest: `tcp_cls`
    /// increments only on the st==3->4 confirmed-close edge; the
    /// st==4 arm derives `W23_ISN + (tcp_cls+1)<<12` =
    /// 0x77232000 for conn #2 -- printed verbatim on the wire.
    #[test]
    fn isn_derivation_honest() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("W23_ISN.wrapping_add((self.tcp_cls as u32).wrapping_add(1) << 12)"),
            "st==4 ISN formula drifted"
        );
        assert!(leg.contains("self.tcp_cls += 1;"), "cls increment gone");
        // The only cls mutation site is inside the st==3
        // final-ACK branch (which sets st=4): check the cls+=1
        // lands after a `self.tcp_st == 3` context and before
        // `self.tcp_st = 4` in the serving arm body.
        let serving = leg
            .find("self.tcp_st >= 1 && sport == self.tcp_lport")
            .expect("serving arm");
        let cls_site = leg[serving..].find("self.tcp_cls += 1;").expect("cls site") + serving;
        let st4_site = leg[serving..].find("self.tcp_st = 4;").expect("st=4 site") + serving;
        let st3_ctx = leg[serving..].find("self.tcp_st == 3").expect("st==3 ctx") + serving;
        assert!(st3_ctx < st4_site, "cls/st ordering drifted");
        // cls increments at or before the st=4 assignment block
        // (the final-ACK handler) -- i.e. cls counts CONFIRMED
        // closes only; the RST arm (st=0) never touches it.
        assert!(cls_site > st3_ctx, "cls increment outside st==3 ctx");
        // Wire print: conn #2's synack seq is the derived ISN.
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            0x77230000u32.wrapping_add((1u32).wrapping_add(1) << 12),
            0x77232000
        );
        assert!(log.contains("w23 tcp synack seq=0x77232000 ack=0xb7bb4995 staged"));
        assert!(log.contains("w24 http synack seq=0x77242000 ack=0x13b39cbc staged"));
        // conn= print is tcp_cls + 1 -- the session index.
        assert!(
            leg.contains("print_u64(self.tcp_cls + 1);"),
            "conn= print drifted"
        );
    }

    /// The st==4 re-listen arm sits where silicon semantics need
    /// it -- after the `<= 1` initial-SYN arm (disjoint states),
    /// before the RST arm and the endpoint-match serving arm --
    /// and the defect it fixed was REAL: the pre-merge arm chain
    /// had no door for a post-close :7 SYN (verified against the
    /// merge's first parent).
    #[test]
    fn relisten_arm_real_and_ordered() {
        let leg = read_anchor(LEG_RS);
        let init = leg
            .find("flags & W23_ACK == 0 && self.tcp_st <= 1")
            .expect("<=1 arm");
        let relist = leg
            .find("flags & W23_ACK == 0 && self.tcp_st == 4")
            .expect("st==4 arm");
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm");
        let serving = leg
            .find("self.tcp_st >= 1 && sport == self.tcp_lport")
            .expect("serving arm");
        assert!(
            init < relist && relist < rst && rst < serving,
            ":7 arm ordering drifted"
        );
        // The arm re-learns the endpoint and derives the ISN.
        let arm = &leg[relist..rst];
        for needle in [
            "self.tcp_lport = sport;",
            "self.tcp_gip = gip;",
            "self.tcp_gnxt = seq.wrapping_add(1);",
            "self.tcp_wnxt = isn.wrapping_add(1);",
            "self.tcp_st = 1;",
        ] {
            assert!(arm.contains(needle), "st==4 arm missing {needle}");
        }
        // At the merge's first parent the arm did not exist: a
        // post-close SYN fell to tux (the defect was real).
        let base = git_show(&format!("{MERGE_TIP}^1"), LEG_RS);
        assert!(
            !base.contains("self.tcp_st == 4"),
            "st==4 arm existed pre-merge -- defect story falsified"
        );
        assert!(
            base.contains("self.tcp_st <= 1"),
            "base <=1 arm changed shape"
        );
        assert!(
            base.contains("self.tcp_unx += 1"),
            "base tux fallthrough gone"
        );
    }

    /// Close orders verified both directions on the wire: the
    /// guest FINs A-then-B (A's FIN before B's close), and the
    /// peer FINs B-then-A (B's finack before A's) -- the
    /// asynchronous-order claim is real, not serialized.
    #[test]
    fn close_orders_both_directions() {
        let log = read_anchor(CARRIER_LOG);
        // Conn-2 anchor: everything below is post conn-2 SYNs
        // (conn-1's own fin/closed marks share the needles).
        let c2 = line_idx(&log, "w24 http syn sport=43764 seq=0x13b39cbb conn=2");
        let after = |needle: &str| -> usize {
            log.lines()
                .enumerate()
                .filter(|(i, l)| *i > c2 && l.contains(needle))
                .map(|(i, _)| i)
                .next()
                .unwrap_or(usize::MAX)
        };
        // Peer-side close: B's finack (:309093) precedes A's
        // (:314264) -- B's response completed first.
        let b_finack = after("w24 http finack staged");
        let a_finack = after("w23 tcp finack staged");
        assert!(b_finack < a_finack, "peer finack order drifted");
        // Guest-side close: A's FIN (:314263) precedes B's close
        // (:322201); A's wire close precedes B's.
        let a_fin = after("w23 tcp fin seq=0xb7bb49af");
        let a_closed = after("w23 tcp closed");
        let b_closed = after("w24 http closed");
        assert!(
            a_fin < a_closed && a_closed < b_closed,
            "guest close order drifted"
        );
        // And the guest's own marks: b close rc=0 before
        // a close rc=0 -- the persona closes B's socket first
        // after draining (guest-visible order preserved).
        let b_close = line_idx(&log, "w24mc b close rc=0");
        let a_close = line_idx(&log, "w24mc a close rc=0");
        assert!(b_close < a_close, "socket close order drifted");
        assert!(
            a_close < line_idx(&log, "w24mc done"),
            "done ordering drifted"
        );
    }

    /// Census is field-exact against the print sites: every
    /// claimed field on the last `w15net done:` equals its
    /// re-derived print-site count.
    #[test]
    fn census_byte_exact() {
        let log = read_anchor(CARRIER_LOG);
        let con = last_census(&log, "w15net done:");
        assert!(!con.is_empty(), "census line missing");
        // Closed sessions: two of each service.
        assert_eq!(field(con, "tcl"), 2, "tcl drifted");
        assert_eq!(field(con, "hcl"), 2, "hcl drifted");
        // Error/edge classes: zero.
        for (k, v) in [
            ("tux", 0),
            ("trs", 0),
            ("tcb", 0),
            ("tdp", 0),
            ("hux", 0),
            ("hrs", 0),
            ("hcb", 0),
            ("hdp", 0),
            ("pdr", 0),
            ("serr", 0),
            ("nrst", 0),
        ] {
            assert_eq!(field(con, k), v, "{k} drifted");
        }
        // Handshake counters: 2 syns / 2 synacks / 2 estabs per
        // service pair.
        assert_eq!(field(con, "tsy"), 2, "tsy drifted");
        assert_eq!(field(con, "sya"), 2, "sya drifted");
        assert_eq!(field(con, "tes"), 2, "tes drifted");
        assert_eq!(field(con, "hcn"), 2, "hcn drifted");
        assert_eq!(field(con, "hsy"), 2, "hsy drifted");
        assert_eq!(field(con, "hya"), 2, "hya drifted");
        assert_eq!(field(con, "hes"), 2, "hes drifted");
        assert_eq!(field(con, "hrq"), 2, "hrq drifted");
        // :80 response segs: 3 per session x 2; acks staged: 4
        // per session x 2; finacks 2.
        assert_eq!(field(con, "hsg"), 6, "hsg drifted");
        assert_eq!(field(con, "hak"), 8, "hak drifted");
        assert_eq!(field(con, "hfa"), 2, "hfa drifted");
        // :7 data/ack/reply/fin counts: 2 each.
        assert_eq!(field(con, "tdt"), 2, "tdt drifted");
        assert_eq!(field(con, "tka"), 2, "tka drifted");
        assert_eq!(field(con, "trp"), 2, "trp drifted");
        assert_eq!(field(con, "tfi"), 2, "tfi drifted");
        assert_eq!(field(con, "tfa"), 2, "tfa drifted");
        // The mid-boot census is pre-exchange (no double count).
        let first = log
            .lines()
            .find(|l| l.contains("w15net done:"))
            .expect("first census");
        assert_eq!(field(first, "tcl"), 0, "mid-boot census tcl nonzero");
        // Ordering: w24mc done precedes the post-userspace bound
        // and the teardown census.
        let done = line_idx(&log, "w24mc done");
        let bound = line_idx(&log, "w15 post-userspace bound");
        assert!(done < bound, "done/bound ordering drifted");
    }

    /// Records hold the claimed identities: the lane doc's
    /// census/landmarks, the impl sidecar's sha/lines/VERDICT,
    /// the impl pin's test count, the committed `.cmd.txt`
    /// records, the TRACK-U impl row at the merge tip.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x77232000",
            "0x77242000",
            "connect(as)",
            "0202000A:0007",
            "0202000A:0050",
            "both-open=1",
            "tcl=2",
            "tcp_st == 4",
            "Named residual",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            CARRIER_SHA,
            "383049",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 15, "impl pin test count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(
            cmd.contains("smp=1") && cmd.contains("memory_mib=768"),
            "carrier invocation drifted"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-multi-conn |"));
        // The basis file is the merge-tip text: the volatile
        // TRACK-U row is asserted against what this review read.
        let base_tracker = git_show(MERGE_TIP, TRACKER);
        assert!(base_tracker.contains("| w24-multi-conn |"));
        let base_leg = git_show(MERGE_TIP, LEG_RS);
        assert!(
            base_leg.contains("self.tcp_st == 4"),
            "merge tip lost the re-listen arm"
        );
        // The impl tip is P2 of the merge.
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        assert!(
            is_ancestor(IMPL_BASE, IMPL_TIP),
            "impl base not in impl ancestry"
        );
    }

    /// Scope pins: the impl delta is exactly linux_leg.rs +
    /// net-init.c on the production paths (vmm_smoke + tools are
    /// the declared test domain; zero kernel/src/shared/init
    /// bytes), and this rev lane authors zero production bytes.
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(IMPL_BASE, IMPL_TIP, &["kernel/src", "shared", "init"]);
        assert!(
            prod.is_empty(),
            "impl touched kernel/src/shared/init: {prod:?}"
        );
        let all = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            all,
            vec![
                "tools/linux-guest/src/net-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl production scope drifted: {all:?}"
        );
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negations, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-multi-conn/evidence-slices.log",
            "kernel/logs/rev-w24-multi-conn/source-audit.log",
            "kernel/logs/rev-w24-multi-conn/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_multi_conn\""));
        assert!(lib.contains("| w24-multi-conn-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_multi_conn;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-multi-conn-rev |"));
        assert!(tracker.contains("| w24-multi-conn |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w24-multi-conn/**/*.log",
            "!kernel/logs/rev-w24-multi-conn/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w24_multi_conn;"));
        assert!(successor_admits("| w24-multi-conn-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces --------

    /// F-W24MC-REV-1 (n): the lane doc's invariant "seqs never
    /// alias across connections" (W24_MULTI_CONN.md :34) and the
    /// impl pin's "seq numbers never alias across" are
    /// unconditional -- but `tcp_cls` only counts confirmed
    /// closes (st==3->4); the RST arm returns `tcp_st` to 0
    /// without touching `tcp_cls`, and the `<= 1` arm serves the
    /// base `W23_ISN` unconditionally. A conn RST'd after conn
    /// #1's close re-listens through `<= 1` and reuses conn #1's
    /// exact ISN -- the spaces DO alias. Benign (one live
    /// tracked session per port), but the invariant overclaims.
    /// FIXED (fix-agnostic): the doc names the RST-recycle
    /// base-ISN reuse bound, or the unconditional phrases are
    /// gone from both doc and pin file.
    #[test]
    fn defect_n_w24mc_rev1_isn_alias_bound() {
        // Re-anchor the defect: the RST arm clears st without
        // touching cls; the <=1 arm serves the base ISN.
        let leg = read_anchor(LEG_RS);
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm");
        let window = &leg[rst..rst + 900.min(leg.len() - rst)];
        assert!(
            window.contains("self.tcp_st = 0;"),
            "RST->listen shape gone"
        );
        assert!(!window.contains("tcp_cls"), "RST arm now touches cls");
        let init = leg.find("self.tcp_st <= 1 {").expect("<=1 arm");
        let init_body = &leg[init..init + 2600.min(leg.len() - init)];
        assert!(
            init_body.contains("W23_ISN,")
                || init_body.contains("= W23_ISN")
                || init_body.contains("W23_ISN.wrapping_add(1)"),
            "<=1 arm base-ISN shape gone"
        );
        // FIXED: the bound is named or the claim is bounded.
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let named = doc.contains("recycle")
            || doc.contains("reuses conn")
            || doc.contains("same ISN")
            || doc.contains("base ISN")
            || doc.contains("base `W23_ISN`");
        let bounded = !doc.contains("seqs never alias across connections")
            && !pin.contains("seq numbers never alias across");
        assert!(
            named || bounded,
            "ISN-alias bound still unnamed and the unconditional \
             'never alias' invariant still stands -- the <=1 arm serves \
             the base W23_ISN after any RST-recycle"
        );
    }

    /// F-W24MC-REV-2 (n): the residuals name the F-7-class :7
    /// corner and the `<= 1` endpoint re-learn, but miss the
    /// lane's own new bound: the st==4 re-listen arm accepts
    /// ANY `SYN && !ACK` post-close with no seq/tuple
    /// discrimination -- a stale retransmitted SYN of the dead
    /// conn opens a phantom session where silicon's TIME_WAIT
    /// absorbs it (old-window duplicates are dropped; a new
    /// incarnation needs a fresh ISN the model cannot check).
    /// Narrow (a real stack emits no post-handshake SYN
    /// retransmits) but it is the new arm's own bound, unnamed.
    /// FIXED (fix-agnostic): the doc's residuals name the
    /// stale-SYN / no-TIME_WAIT bound (any of TIME_WAIT, stale,
    /// retransmitted SYN wording), or the arm no longer
    /// unconditionally accepts.
    #[test]
    fn defect_n_w24mc_rev2_stale_syn_timewait() {
        // Re-anchor the defect: the st==4 arm carries no
        // seq/ack/tuple discrimination beyond SYN && !ACK.
        let leg = read_anchor(LEG_RS);
        let relist = leg
            .find("flags & W23_ACK == 0 && self.tcp_st == 4")
            .expect("st==4 arm");
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm");
        let arm = &leg[relist..rst];
        assert!(arm.contains("self.tcp_st = 1;"), "re-listen shape gone");
        // FIXED: the residuals name the bound.
        let doc = read_anchor(LANE_DOC);
        let resid = doc
            .find("Named residual")
            .map(|i| &doc[i..])
            .unwrap_or(doc.as_str());
        let named = resid.contains("TIME_WAIT")
            || resid.contains("time-wait")
            || resid.contains("stale")
            || resid.contains("retransmi");
        // Fix-agnostic source path: the st==4 arm would no
        // longer be a bare unconditional accept (e.g. it gains
        // an endpoint check like the serving arm's).
        let arm_guarded = arm.contains("sport ==") || arm.contains("gip ==");
        assert!(
            named || arm_guarded,
            "stale-SYN/no-TIME_WAIT bound still unnamed -- a \
             retransmitted SYN of a dead conn re-opens a session \
             silicon's TIME_WAIT would absorb"
        );
    }
}
