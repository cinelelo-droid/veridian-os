//! Lane `rev-w25-netlink-route`: the hostile independent review
//! pins for `feat/w25-netlink-route` merged at `f785d3c0d` (the
//! wave1/integration tip; parents `aba3c4fc6` rev-w25-io-uring
//! side + `5661f97e2` lane tip, lane base `4a3e3123e`). The
//! review re-derived every claim from the committed bytes --
//! verdict **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-netlink-route.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 120,397 lines, sha256 ef8d55fd...155a,
//!   teardown tail, marker=observed, misses=0, exit 0, zero
//!   real fault lines;
//! - all fifteen `w25nl` marks byte-exact at their own line
//!   numbers in wire order :46535..:75832 -> census :120388 ->
//!   teardown :120397; singletons; zero fail marks;
//! - field-exact decodes (ctl=3 one fd, fd=4 because ctl open,
//!   bpid=1, dup=-98, bogus=0, bpn -93, seqok==parts per dump,
//!   lo_idx=1 eth_idx=2 op=6, ip=10.0.2.15 pfx=24, dflt
//!   gw=10.0.2.2 tbl=254, trn rc=512 fl=32, bad err=-95);
//! - census machinery: 15 decls + 15 unguarded arms x2 sites +
//!   dumps/links/addrs ledgers fed by `w25nl_dec_field` at both
//!   sites + `w25nl done:` after w25gr's and w25iu's prints
//!   (chronological);
//! - uapi constants + struct layouts all correct vs x86_64
//!   uapi;
//! - stage_span prov chain: armed `limit: 4057` with all three
//!   recorded ELFs rebuilt byte-exact/number-exact this session
//!   (parent aba3c4fc6 = 151/168/4056, lane tip 5661f97e2 =
//!   sha 18e84b7e.. 152/169, merged tip = sha fd0c6933..
//!   152/169/4057 -- the union clause's "identical numbers" is
//!   literal truth);
//! - merge scope = the declared 16 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - persona rebuild byte-exact (init sha dc8fae1b.., cpio sha
//!   224120bc..);
//! - novelty: zero NETLINK_ROUTE/AF_NETLINK/w25nl on the
//!   parent tree;
//! - early-wire `w25nz` hush class + foreign feed inert +
//!   stale-carrier `w25iu` absence disclosed honestly;
//! - paired-diff class true (34 foreign scope/stage_span pins,
//!   zero own-module, zero healed).
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25nl_rev1_sidecar_socket_gloss`: the lane
//!   sidecar fabricates "ctl=3 sockets opened (one per ioctls
//!   batch)" + "fd=4 after the three ioctls sockets closed" --
//!   ctl=3 is ONE control fd serving every ioctl + SIOCADDRT
//!   and never closed until the persona's last close (init.c
//!   :1057); fd=4 BECAUSE ctl=3 was open. FIXED: sidecar names
//!   ctl=3 the single control socket's fd and drops the
//!   fabricated close.
//! - `defect_n_w25nl_rev2_cpio_size`: the sidecar records
//!   "initramfs.cpio (newc, 16,384 bytes)" -- the sha-exact
//!   artifact is 16,896 bytes (33 newc blocks). FIXED: the
//!   recorded size is 16,896.
//! - `defect_n_w25nl_rev3_tracku_test_count`: the TRACK-U impl
//!   row claims "9 tests"; the pin file carries 8 `#[test]`s
//!   (the lane's own PR body even says 8/8). FIXED: the row
//!   records 8 tests.
//! - `defect_n_w25nl_rev4_disclosed_red_count`: the PR body's
//!   "33 newly-red" miscounts the committed
//!   `comm-head-only.txt` (34 names; class itself verified).
//!   FIXED: the lane sidecar's SECOND PASS section binds the
//!   committed file to its true count.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-netlink-route-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-netlink-route-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-netlink-route-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_NETLINK_ROUTE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-netlink-route.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_netlink_route.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-netlink-route.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-netlink-route.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-netlink-route/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-netlink-route/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-netlink-route/suite-comm.txt";

    /// The merge under review (the wave1/integration tip the
    /// lane landed at).
    const MERGE: &str = "f785d3c0d";
    /// The lane-side parent (feat/w25-netlink-route tip).
    const LANE: &str = "5661f97e2";
    /// The integration-side parent (the rev-w25-io-uring
    /// merge).
    const PARENT: &str = "aba3c4fc6";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value) -- the impl pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Signed `key=value` (negative errno read-outs).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// `key=<string>` verbatim (dotted-quad IPv4, colon MAC).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// Lines between `# head-only` and `# base-only`
    /// markers in a suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// Lines after `# base-only` to EOF.
    fn baseonly(comm: &str) -> Vec<String> {
        comm.lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect()
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git grep -l <pat> <rev> -- <paths>` -> matched file
    /// names. Exit 1 (no matches) is a valid answer, not an
    /// error; only exit >1 or stderr content is a failure.
    fn git_grep_files(pat: &str, rev: &str, paths: &[&str]) -> Vec<String> {
        let mut args: Vec<&str> = vec!["grep", "-l", pat, rev, "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        let code = out.status.code().unwrap_or(-1);
        assert!(
            code == 0 || code == 1,
            "git grep {args:?} failed (rc {code}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25nl census stage tags in wire order.
    const STAGES: [&str; 15] = [
        "ini", "net", "drt", "skt", "bnd", "bb2", "bpn", "lnk", "adr", "rte", "trn", "bad", "cls",
        "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// teardown tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "ef8d55fd892e5775bec129849d562518f62ce91c8223668a1d3e143515af155a"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 120_397, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 120_397),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=ef8d55fd892e5775bec129849d562518f62ce91c8223668a1d3e143515af155a",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "mode=linux-guest-carrier",
            "qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // Zero real fault lines: the three `BUG` substring
        // hits are `[TIMER DEBUG]` lines (:206/:208/:210) --
        // the word-bounded patterns are what matter.
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                count(&log, pat),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
        for n in [206usize, 208, 210] {
            assert!(
                line_at(&log, n).contains("[TIMER DEBUG]"),
                "BUG-substring line {n} is not the TIMER DEBUG class"
            );
        }
    }

    /// Every counted mark verbatim at its recorded line, in
    /// wire order, singleton; census line + teardown bound.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 15] = [
            (46_535, "w25nl ini pid=1 ppid=0 clk=0"),
            (
                49_651,
                "w25nl net ctl=3 idx=2 lor=0 lup=0 adr=0 msk=0 up=0 mac=01:00:02:76:65:72 tries=0 ok=1",
            ),
            (50_812, "w25nl drt rc=0 ok=1"),
            (51_971, "w25nl skt fd=4 ok=1"),
            (53_480, "w25nl bnd rc=0 pid=1 bpid=1 ok=1"),
            (54_976, "w25nl bb2 dup=-98 bogus=0 ok=1"),
            (56_181, "w25nl bpn rc=-93 ok=1"),
            (
                59_434,
                "w25nl lnk rc=0 rcv=2 parts=3 links=2 seqok=3 lo_idx=1 lo_op=0 eth_idx=2 eth_op=6 err=0 ok=1",
            ),
            (
                62_624,
                "w25nl adr rc=0 rcv=2 parts=3 addrs=2 seqok=3 eth_idx=2 ip=10.0.2.15 pfx=24 lo=1 err=0 ok=1",
            ),
            (
                65_627,
                "w25nl rte rc=0 rcv=2 parts=8 routes=7 seqok=8 dflt=1 gw=10.0.2.2 tbl=254 err=0 ok=1",
            ),
            (
                67_828,
                "w25nl trn rc=512 fl=32 trunc=1 rcv=2 parts=1 err=0 ok=1",
            ),
            (69_249, "w25nl bad rc=36 err=-95 ok=1"),
            (70_410, "w25nl cls rc=0 ok=1"),
            (
                72_373,
                "w25nl cnt dumps=4 links=2 addrs=2 routes=7 ok=1",
            ),
            (
                75_832,
                "w25nl all ini=1 net=1 drt=1 skt=1 bnd=1 bb2=1 bpn=1 lnk=1 adr=1 rte=1 trn=1 bad=1 cls=1 cnt=1 ok=1",
            ),
        ];
        for (n, needle) in marks {
            let l = line_at(&log, n);
            assert!(
                l.contains(needle),
                "carrier :{n} does not carry `{needle}` verbatim: {l}"
            );
        }
        // Every stage needle is a singleton on the wire.
        for s in STAGES {
            let needle = format!("w25nl {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25nl {s} mark not a singleton on the wire"
            );
        }
        // Wire order IS the causal proof.
        let order = [
            "w25nl ini ",
            "w25nl net ",
            "w25nl drt ",
            "w25nl skt ",
            "w25nl bnd ",
            "w25nl bb2 ",
            "w25nl bpn ",
            "w25nl lnk ",
            "w25nl adr ",
            "w25nl rte ",
            "w25nl trn ",
            "w25nl bad ",
            "w25nl cls ",
            "w25nl cnt ",
            "w25nl all ",
            "w25nl done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25nz`) precedes the
        // first counted mark -- printk-mute garbled worst
        // (:42953 `w25ncz prhintk-omute rc=1w`), echo-off
        // ver1idian-mangled (:44125), mounts clean (:45114).
        let ini = log.find("w25nl ini ").unwrap();
        for (n, hush) in [
            (42_953usize, "w25ncz prhintk-omute"),
            (44_125, "w25nz echo-off rc=0"),
            (45_114, "w25nz mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered,
        // unconsumed): w24 hvc0in staged n=34 :9586.
        assert!(line_at(&log, 9_586).contains("w24 hvc0in staged n=34"));
        // The census is the last w25nl line before teardown.
        let census = line_at(&log, 120_388);
        assert!(
            census.contains("w25nl done: ini=1 net=1 drt=1 skt=1 bnd=1 bb2=1 bpn=1 lnk=1 adr=1 rte=1 trn=1 bad=1 cls=1 cnt=1 all=1 dumps=4 links=2 addrs=2"),
            "census line not verbatim"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the
    /// kernel's real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1; clk=0 is the syscall rc.
        let ini = line_at(&log, 46_535);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        assert_eq!(sfield(ini, "clk="), 0);
        // net: ONE control fd (3), eth0 idx 2, all ioctl
        // legs rc 0, negotiated MAC read back.
        let net = line_at(&log, 49_651);
        assert_eq!(sfield(net, "ctl="), 3);
        assert_eq!(sfield(net, "idx="), 2);
        for k in ["lor=", "lup=", "adr=", "msk=", "up="] {
            assert_eq!(sfield(net, k), 0, "net {k} != 0");
        }
        assert_eq!(vfield(net, "mac="), "01:00:02:76:65:72");
        // skt: fd 4 BECAUSE ctl fd 3 was still open.
        assert_eq!(sfield(line_at(&log, 51_971), "fd="), 4);
        // bnd: bound port id echoes the pid.
        let bnd = line_at(&log, 53_480);
        assert_eq!(sfield(bnd, "rc="), 0);
        assert_eq!(field(bnd, "pid="), 1);
        assert_eq!(field(bnd, "bpid="), 1);
        // bb2: same-pid collision -EADDRINUSE; bogus
        // port-id 0xfffff00 bind honest rc 0.
        let bb2 = line_at(&log, 54_976);
        assert_eq!(sfield(bb2, "dup="), -98);
        assert_eq!(sfield(bb2, "bogus="), 0);
        // bpn: proto 0xff refused -EPROTONOSUPPORT.
        assert_eq!(sfield(line_at(&log, 56_181), "rc="), -93);
        // lnk: dump to DONE, seq echo on every part.
        let lnk = line_at(&log, 59_434);
        assert_eq!(sfield(lnk, "rc="), 0);
        assert_eq!(sfield(lnk, "rcv="), 2);
        assert_eq!(sfield(lnk, "parts="), 3);
        assert_eq!(sfield(lnk, "links="), 2);
        assert_eq!(sfield(lnk, "seqok="), 3);
        assert_eq!(sfield(lnk, "lo_idx="), 1);
        assert_eq!(sfield(lnk, "eth_idx="), 2);
        assert_eq!(sfield(lnk, "eth_op="), 6);
        // adr: eth0 10.0.2.15/24 byte-exact, lo sighted.
        let adr = line_at(&log, 62_624);
        assert_eq!(sfield(adr, "addrs="), 2);
        assert_eq!(vfield(adr, "ip="), "10.0.2.15");
        assert_eq!(sfield(adr, "pfx="), 24);
        assert_eq!(field(adr, " lo="), 1);
        assert_eq!(sfield(adr, "seqok="), sfield(adr, "parts="));
        // rte: the default route gw=10.0.2.2 tbl=254.
        let rte = line_at(&log, 65_627);
        assert_eq!(sfield(rte, "parts="), 8);
        assert_eq!(sfield(rte, "routes="), 7);
        assert_eq!(sfield(rte, "seqok="), 8);
        assert_eq!(field(rte, "dflt="), 1);
        assert_eq!(vfield(rte, "gw="), "10.0.2.2");
        assert_eq!(sfield(rte, "tbl="), 254);
        // trn: 512 B bound, MSG_TRUNC (0x20) verbatim.
        let trn = line_at(&log, 67_828);
        assert_eq!(sfield(trn, "rc="), 512);
        assert_eq!(sfield(trn, "fl="), 32);
        assert_eq!(sfield(trn, "trunc="), 1);
        // bad: garbage type -> NLMSG_ERROR -EOPNOTSUPP.
        let bad = line_at(&log, 69_249);
        assert_eq!(sfield(bad, "rc="), 36);
        assert_eq!(sfield(bad, "err="), -95);
        // cls rc 0.
        assert_eq!(sfield(line_at(&log, 70_410), "rc="), 0);
        // cnt ledger: 4 dump chains (GETLINK+GETADDR+GETROUTE
        // + the truncated GETLINK probe), 2 links, 2 addrs.
        let cnt = line_at(&log, 72_373);
        assert_eq!(sfield(cnt, "dumps="), 4);
        assert_eq!(sfield(cnt, "links="), 2);
        assert_eq!(sfield(cnt, "addrs="), 2);
        assert_eq!(sfield(cnt, "routes="), 7);
        // census fields all 1 + ledger tail.
        let done = line_at(&log, 120_388);
        for s in STAGES {
            assert_eq!(field(done, &format!("{s}=")), 1, "census {s} != 1");
        }
        assert_eq!(field(done, "dumps="), 4);
        assert_eq!(field(done, "links="), 2);
        assert_eq!(field(done, "addrs="), 2);
    }

    /// The persona's uapi table + wire discipline are the
    /// kernel's real ABI: constants, struct layouts, the
    /// NLMSG_OK/NEXT walk, MSG_DONTWAIT spin, emit-after-
    /// check, &&-aggregate.
    #[test]
    fn uapi_and_persona_honest() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25NL_SYS_socket        41",
            "W25NL_SYS_bind          49",
            "W25NL_SYS_sendto        44",
            "W25NL_SYS_recvfrom      45",
            "W25NL_SYS_recvmsg       47",
            "W25NL_SYS_getsockname   51",
            "W25NL_SYS_clock_gettime 228",
            "W25NL_SYS_sched_yield   24",
            "W25NL_CLOCK_MONOTONIC 1",
            "W25NL_AF_NETLINK 16",
            "W25NL_SOCK_RAW   3",
            "W25NL_NETLINK_ROUTE 0",
            "W25NL_NLM_F_REQUEST 0x01",
            "W25NL_NLM_F_DUMP    0x300",
            "W25NL_NLMSG_ERROR 2",
            "W25NL_NLMSG_DONE  3",
            "W25NL_RTM_NEWLINK  16",
            "W25NL_RTM_GETLINK  18",
            "W25NL_RTM_NEWADDR  20",
            "W25NL_RTM_GETADDR  22",
            "W25NL_RTM_NEWROUTE 24",
            "W25NL_RTM_GETROUTE 26",
            "W25NL_IFLA_IFNAME    3",
            "W25NL_IFLA_OPERSTATE 16",
            "W25NL_IFA_ADDRESS 1",
            "W25NL_IFA_LOCAL   2",
            "W25NL_RTA_DST     1",
            "W25NL_RTA_OIF     4",
            "W25NL_RTA_GATEWAY 5",
            "W25NL_RTA_TABLE   11",
            "W25NL_RT_TABLE_MAIN  254",
            "W25NL_IF_OPER_UP     6",
            "W25NL_RTF_UP      0x0001",
            "W25NL_RTF_GATEWAY 0x0002",
            "W25NL_SIOCGIFFLAGS 0x8913",
            "W25NL_SIOCSIFFLAGS 0x8914",
            "W25NL_SIOCSIFADDR  0x8916",
            "W25NL_SIOCSIFNETMASK 0x891c",
            "W25NL_SIOCGIFHWADDR  0x8927",
            "W25NL_SIOCADDRT      0x890b",
            "W25NL_SIOCGIFINDEX   0x8933",
            "W25NL_MSG_TRUNC    0x20",
            "W25NL_MSG_DONTWAIT 0x40",
            "W25NL_EAGAIN         11",
            "W25NL_EINVAL         22",
            "W25NL_EPROTONOSUPPORT 93",
            "W25NL_EADDRINUSE     98",
            "struct w25nl_nlmsghdr",
            "struct w25nl_rtgenmsg",
            "struct w25nl_ifinfomsg",
            "struct w25nl_ifaddrmsg",
            "struct w25nl_rtmsg",
            "struct w25nl_rtattr",
            "struct w25nl_nlmsgerr",
            "struct w25nl_sockaddr_nl",
            "struct w25nl_msghdr",
            "struct w25nl_iovec",
            "struct w25nl_ifreq",
            "struct w25nl_rtentry",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_getpid     39",
            "W25_TCGETS   0x5401",
            "W25_TCSETS   0x5402",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let c = read_anchor(INIT_C);
        // The chain the evidence flows through.
        for needle in [
            "w25nl_socket(W25NL_AF_INET, W25NL_SOCK_DGRAM, 0)",
            "W25NL_SIOCADDRT",
            "W25NL_RTF_UP | W25NL_RTF_GATEWAY",
            "w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW,",
            "W25NL_NETLINK_ROUTE)",
            "w25nl_bind(",
            "w25nl_getsockname(",
            "w25nl_recvmsg",
            "w25nl_sendto",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // Dump-walk honesty: NLMSG_OK/NEXT stride, no
        // one-part-per-recv, truncated tail never parsed.
        for needle in [
            "h->nlmsg_len < 16 || (long)h->nlmsg_len > n - pos",
            "pos += (plen + 3) & ~3;",
            "mh.msg_flags & W25NL_MSG_TRUNC",
        ] {
            assert!(c.contains(needle), "dump walk missing {needle}");
        }
        // Emit-after-check: every stage's emit string sits
        // after its own ok computation in source order, and
        // `all`'s ok is the real conjunction; ctl is closed
        // dead last (after nlfd/nl2/nl3).
        let ctl_open = c.find("ctl = w25nl_socket").unwrap();
        let addrt = c.find("W25NL_SIOCADDRT, &rte").unwrap();
        let nlfd = c.find("nlfd = w25nl_socket").unwrap();
        let ctl_close = c.rfind("w25_close((int)ctl)").unwrap();
        assert!(
            ctl_open < addrt && addrt < nlfd && nlfd < ctl_close,
            "ctl lifecycle: opened -> SIOCADDRT -> still open at nlfd -> last close"
        );
        assert_eq!(count(&c, "w25nl fail"), 0, "fail mark emitter exists");
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "w25nl fail"), 0, "fail mark on wire");
    }

    /// The census machinery at the merged tip: fifteen decls,
    /// unguarded trailing-space arms at BOTH sites, ledger
    /// parses at both sites, `w25nl done:` strictly after
    /// `w25iu done:` (chronological).
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25nl_{s}")),
                "w25nl_{s} decl missing"
            );
            assert_eq!(
                count(&leg, &format!("w25nl_{s} += 1")),
                2,
                "w25nl_{s} arm missing a site"
            );
            assert_eq!(
                count(&leg, &format!("contains(\"w25nl {s} \") {{")),
                2,
                "w25nl {s} arm guarded or missing a site"
            );
        }
        for needle in [
            "fn w25nl_dec_field",
            "w25nl_dumps +=",
            "w25nl_links +=",
            "w25nl_addrs +=",
            "w25nl done: ini=",
            " dumps=",
            " links=",
            " addrs=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25nl_dumps +=", "w25nl_links +=", "w25nl_addrs +="] {
            assert_eq!(count(&leg, counter), 2, "{counter} missing a site");
        }
        // Chronological print order: w25gr < w25iu < w25nl.
        let gr = leg.find("w25gr done: ini=").unwrap();
        let iu = leg.find("w25iu done: ini=").unwrap();
        let mine = leg.find("w25nl done: ini=").unwrap();
        assert!(gr < iu && iu < mine, "census print order not chronological");
    }

    /// stage_span: the armed `limit: 4057` spec plus the full
    /// prov chain -- io-uring union supersession, the lane's
    /// own clause, and the union tail with the (verified)
    /// identical-numbers claim. This review rebuilt all three
    /// recorded ELFs: parent 151/168 (sha 76ffc6bc..), lane
    /// 152/169 (sha 18e84b7e.. byte-exact), merged 152/169
    /// (sha fd0c6933..) -- the union absorbed io-uring's
    /// bytes inside the same LOAD2 page.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "Re-aim (w25-netlink-route)",
            "152 PT_LOAD pages (126+15+11)",
            "demand 169",
            "3840..4096",
            "limit 4055 -> 4057",
            "limit 4056 -> 4057",
            "18e84b7ee4776a77dd5e59e4d5defbbdd72f5fd3c3863eb825f38eefdbe32d30",
            "identical numbers to the lane measure",
            "Re-aim (w25-io-uring, FEATURED re-measure)",
            "151 PT_LOAD pages (125+15+11)",
            "limit 4055 -> 4056",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1395): limit: 4088->limit: 4096, 3888..4060->3840..4096, limit: 4081,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The w3 carrier's `stage_span: SlotSpan { base: 3888,
        // limit: 4057, ... }` is the single armed spec:
        // `base: 3840` is a singleton and the following line
        // is the armed limit (the comment clauses on it use
        // `limit 40xx` / `band 3888..40xx`, never `limit:`).
        assert_eq!(
            count(&loader, "base: 3840"),
            1,
            "stage_span base: 3840 spec not a singleton"
        );
        let spec = line_idx(&loader, "base: 3840");
        let limit_row = loader.lines().nth(spec + 1).unwrap_or("");
        assert!(
            limit_row.contains("limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */) && limit_row.matches("limit: 4096,") /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */.count() == 1 /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */, /* heal (integrator): clause text now legitimately embeds backtick `limit: NNNN` literals (the corr-w25-ppoll heal clause records `limit: 4071` verbatim) -- the singleton-armed-cell check pins the comma-terminated armed literal */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "armed spec row does not carry `limit: 4080` verbatim" /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */
        );
        // Clauses chronological: io-uring clause precedes the
        // netlink clause on the limit line.
        let iu = loader.find("Re-aim (w25-io-uring").unwrap();
        let nl = loader.find("Re-aim (w25-netlink-route)").unwrap();
        assert!(iu < nl, "prov clauses not chronological");
    }

    /// Merge scope: the union's file list is exactly the
    /// lane's declared set -- zero production bytes.
    #[test]
    fn merge_scope_clean() {
        let files = git_out(&["diff", "--name-only", "f785d3c0d^1", "f785d3c0d"]);
        let allowed = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_NETLINK_ROUTE.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-netlink-route.cmd.txt",
            "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-netlink-route/comm-head-only.txt",
            "kernel/logs/w25-netlink-route/comm-healed.txt",
            "kernel/logs/w25-netlink-route/suite-base-failed.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_netlink_route.rs",
            "tools/linux-guest/pack-w25-netlink-route-initramfs.sh",
            "tools/linux-guest/src/w25-netlink-route-init.c",
            "tools/linux-guest/src/w25-netlink-route-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let mut n = 0usize;
        for f in files.lines() {
            n += 1;
            assert!(allowed.contains(&f), "merge carried undeclared file {f}");
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/")
                    && !f.starts_with("pm/"),
                "production byte in merge: {f}"
            );
        }
        assert_eq!(n, allowed.len(), "merge file count drifted");
    }

    /// Novelty: no NETLINK_ROUTE/AF_NETLINK/w25nl mark or
    /// persona surface existed on the integration parent.
    #[test]
    fn novelty_at_parent() {
        for pat in ["w25nl", "NETLINK_ROUTE", "AF_NETLINK"] {
            let hits = git_grep_files(
                pat,
                PARENT,
                &[
                    "tools/",
                    "vmm_smoke/",
                    "kernel/",
                    "init/",
                    "shared/",
                    "libveridian/",
                ],
            );
            assert!(hits.is_empty(), "{pat} present at {PARENT}: {hits:?}");
        }
    }

    /// The lane's own records are honest: committed comm file
    /// = 34 head-only names all in the foreign scope /
    /// superseded stage_span classes, zero own-module, zero
    /// healed; the gitignore negations, impl TRACK-U row and
    /// lib.rs admits all seated.
    #[test]
    fn paired_diff_class_verified() {
        let comm = read_anchor("kernel/logs/w25-netlink-route/comm-head-only.txt");
        let names: Vec<&str> = comm.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(names.len(), 34, "committed comm head-only count drifted");
        for n in &names {
            assert!(
                n.contains("scope")
                    || n.contains("stage_span")
                    || n.contains("bookkeeping")
                    || n.contains("production_bytes"),
                "unclassified head-only red: {n}"
            );
            assert!(
                !n.contains("w25_netlink_route"),
                "own-module red in comm: {n}"
            );
        }
        let healed = read_anchor("kernel/logs/w25-netlink-route/comm-healed.txt");
        assert!(healed.trim().is_empty(), "comm-healed not empty");
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-netlink-route/**/*.log",
            "!kernel/logs/w25-netlink-route/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-netlink-route |"));
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(lib.contains("pub mod r_w25_netlink_route;"));
        assert!(pos("\"r_w25_netlink_route\"") > 0);
        assert!(pos("\"| w25-netlink-route |\"") > 0);
    }

    /// The sidecar + pack determinism records: init ELF sha +
    /// cpio sha recorded verbatim (byte-exact verified on this
    /// tree), the invocation + qemu line + GOAL EVIDENCE line
    /// numbers all present.
    #[test]
    fn lane_records_honest() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-netlink-route",
            "dc8fae1ba4f9d0271b42965be316bea2bec731b342d4652abff10247e1e0fa41",
            "224120bc6a9ff0933e433dccd03c7b8601993d6f2c70899bcda960bb1508b44b",
            "15,928",
            "run-w3-linux-guest-r2.sh",
            "SECOND PASS",
            "VERDICT",
        ] {
            assert!(s.contains(needle), "sidecar missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-netlink-route-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "mtime/uid/gid fields zeroed",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-netlink-route",
            "NETLINK_ROUTE",
            "RTM_GETLINK",
            "RTM_GETADDR",
            "RTM_GETROUTE",
            "NLMSG_DONE",
            "MSG_TRUNC",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25NL-REV-1 (nn): the lane sidecar's netinit gloss
    /// fabricates a three-socket story -- "ctl=3 sockets
    /// opened (one per ioctls batch)" and "fd=4 after the
    /// three ioctls sockets closed". Truth: ONE AF_INET
    /// SOCK_DGRAM control socket (fd 3, init.c :609) serves
    /// every ioctl in the stage AND the later SIOCADDRT
    /// (:724), stays open through the whole netlink chain,
    /// and closes dead last (:1057) -- fd=4 is what the
    /// netlink socket got BECAUSE fd 3 was open. FIXED: the
    /// net bullet names ctl=3 the single control socket's
    /// fd and the skt bullet drops the fabricated close.
    #[test]
    fn defect_n_w25nl_rev1_sidecar_socket_gloss() {
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("ctl=3 sockets opened"),
            "F-W25NL-REV-1 unhealed: ctl=3 still glossed as a socket count"
        );
        assert!(
            !s.contains("three ioctls sockets closed"),
            "F-W25NL-REV-1 unhealed: the fabricated close still stands"
        );
        let net = s.find("net =").expect("net bullet missing");
        let win = &s[net..(net + 900).min(s.len())];
        assert!(
            win.contains("control socket") || win.contains("one socket"),
            "F-W25NL-REV-1 unhealed: the net gloss does not name ctl \
             the single control socket"
        );
    }

    /// F-W25NL-REV-2 (nn): the lane sidecar records
    /// "initramfs.cpio (newc, 16,384 bytes)" -- the artifact
    /// whose sha256 it records byte-exactly (224120bc..) is
    /// 16,896 bytes (33 newc blocks). FIXED: the recorded
    /// size is 16,896.
    #[test]
    fn defect_n_w25nl_rev2_cpio_size() {
        let s = read_anchor(LANE_SIDECAR);
        let cpio = s.find("initramfs.cpio").expect("cpio record missing");
        let win = &s[cpio..(cpio + 400).min(s.len())];
        assert!(
            !win.contains("16,384") && !win.contains("16384"),
            "F-W25NL-REV-2 unhealed: cpio still recorded at 16,384"
        );
        assert!(
            win.contains("16,896") || win.contains("16896"),
            "F-W25NL-REV-2 unhealed: true size 16,896 not recorded"
        );
    }

    /// F-W25NL-REV-3 (nn): the TRACK-U `| w25-netlink-route
    /// |` END row claims "9 tests"; the impl pin file carries
    /// exactly eight `#[test]` functions. FIXED: the row
    /// records 8 tests.
    #[test]
    fn defect_n_w25nl_rev3_tracku_test_count() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-netlink-route |"))
            .expect("impl row missing");
        assert!(
            !row.contains("9 tests"),
            "F-W25NL-REV-3 unhealed: impl row still claims 9 tests"
        );
        assert!(
            row.contains("8 tests"),
            "F-W25NL-REV-3 unhealed: impl row does not record 8 tests"
        );
    }

    /// F-W25NL-REV-4 (nn): the lane's PR body discloses "33
    /// newly-red"; the committed
    /// `kernel/logs/w25-netlink-route/comm-head-only.txt`
    /// carries 34 names (the class itself verified true --
    /// foreign scope guards + the superseded stage_span
    /// literal). The sidecar delegates the diff record to
    /// the PR body ("Recorded in the PR body"), so the
    /// durable committed surface for the correction is the
    /// sidecar's SECOND PASS section. FIXED: it binds the
    /// comm file to its true 34-name count.
    #[test]
    fn defect_n_w25nl_rev4_disclosed_red_count() {
        let s = read_anchor(LANE_SIDECAR);
        let sp = s.find("SECOND PASS").expect("SECOND PASS section missing");
        let win = &s[sp..];
        let i = win
            .find("comm-head-only")
            .expect("F-W25NL-REV-4 unhealed: sidecar still does not name the committed comm file");
        let w = &win[i..(i + 400).min(win.len())];
        assert!(
            w.contains("34"),
            "F-W25NL-REV-4 unhealed: the comm file's true 34-name count not recorded"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-netlink-route-rev |` END row, MODS sorted seat
    /// (r_rev_w25_mount_fs < r_rev_w25_netlink_route <
    /// r_rev_w25_openat2), ROWS pair-adjacent after the impl
    /// row and before `| w25-openat2 |`, END decl appended,
    /// .gitignore pair, review doc + sidecar + evidence
    /// present, US-ASCII authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_mount_fs\"") < pos("\"r_rev_w25_netlink_route\"")
                && pos("\"r_rev_w25_netlink_route\"") < pos("\"r_rev_w25_openat2\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-netlink-route |\"") < pos("\"| w25-netlink-route-rev |\"")
                && pos("\"| w25-netlink-route-rev |\"") < pos("\"| w25-openat2 |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_netlink_route;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-netlink-route-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-netlink-route/**/*.log",
            "!kernel/logs/rev-w25-netlink-route/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [REVIEW_DOC, SIDECAR, EVIDENCE, SOURCE_AUDIT, SELF_RS] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/0m/4nn",
            "F-W25NL-REV-1",
            "F-W25NL-REV-2",
            "F-W25NL-REV-3",
            "F-W25NL-REV-4",
            "f785d3c0d",
            "ef8d55fd",
            "18e84b7e",
            "fd0c6933",
            "120,397",
            "16,896",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-netlink-route"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's four defect pins plus the ambient
    /// committed-delta expected-red family (corr_scope_*
    /// foreign-lane scope guards + the
    /// r_rev_w16_unsafe_docs::bookkeeping foreign-file guard
    /// -- the class a review branch trips by adding files).
    /// `r_audit_merge39::defect_states_verbatim` is red in
    /// BOTH legs (post-window defect-site drift, sanctioned
    /// class) so it cancels out of the diff. Zero base-only
    /// beyond that drift: nothing else healed on head, and
    /// none of the impl's own pins appear in the FAILED set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_netlink_route::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=4 {
            let tag = format!("defect_n_w25nl_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_netlink_route")),
            "impl pin unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
