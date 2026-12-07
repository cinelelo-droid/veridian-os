//! Lane `rev-w25-syslog-kmsg`: the hostile independent review
//! of `w25-syslog-kmsg` (impl merged into `wave1/integration`
//! at `5ec3f3167` -- merge parents `62a270504` / `d6c72117b`;
//! the lane tip is one impl commit on the recorded merge-base
//! `62a270504` -- the w25-sysv-sem merge). This review lane
//! cut from the merge tip itself, so every anchor below is
//! verified against the tree a PR merges into today. Verdict:
//! **REVISE** -- 0 critical / 0 major / 1 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW-W25-SYSLOG-KMSG.md`;
//! evidence `kernel/logs/rev-w25-syslog-kmsg/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `344f251c..10cb2a`,
//! 114,040 lines, `terminal_marker=observed`, clean
//! SYS_PROCESS_EXIT teardown as the last line), the full
//! twelve-mark chain plus the hush marks plus the census at
//! the carrier's own line numbers (:44341 echo-off carrying
//! the disclosed `ver1idian` mangle, :45330 mounts=0, :46773
//! init, :47934 opn fd=3, :49094 wrt n=27, :50374 szb n=
//! 262144, :51632 szu n=25366, :52978 red n=512 pri=5,
//! :54562 su2 a=25366 b=24854 t=1, :57306 d2q rdc=53 hit=1,
//! :60719 dbg pos=25343, :63865 ral n=25366 hit=1 cnt=1
//! pri=13, :65308 inv rc=-22 rc2=-22, :66522 enf rc=-2,
//! :69429 all, :114032 census), the wire order
//! init<opn<wrt<szb<szu<red<su2<d2q<ral<inv<enf<all<census,
//! the census recount (each of the 12 fields == its raw mark
//! count, 1 each), the cross-mark decode arithmetic (su2
//! a-b == red n == 512; d2q/ral `rec=` both carrying the
//! byte-verbatim `<13>[   66.978127] w25km-ring-token-7f3d2a`
//! record), the persona ABI (syslog nr 103; actions READ=2 /
//! READ_ALL=3 / SIZE_UNREAD=9 / SIZE_BUFFER=10; -EINVAL=22,
//! -ENOENT=2), the merge-scope diff (13 files; ZERO
//! kernel/src/shared/libveridian bytes), and the stage_span
//! re-aim (`limit: 4042` at review cut, 137 PT_LOAD
//! (112+14+11), demand 154 -- re-measured on this tree from
//! the FEATURED union ELF with the agent.ld rustflags; the
//! w25-sysv-msq union then fused my arms on top and the
//! integrator re-aimed to `limit: 4043` (138 PT_LOAD
//! (113+14+11), demand 155) -- sanctioned supersession,
//! re-measured live on the merged tree; lib.rs loader arm
//! 5_260 == live `wc -l` recount).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25km_rev1_first_kmsg_claim_falsified` -- the
//!   doc (:38-42) and TRACK-U row claim "no prior leg touched
//!   the printk ring at all ... was never exercised". w19-
//!   rng-bind's `rng-probe` ran `SYSLOG_ACTION_SIZE_BUFFER` +
//!   `SYSLOG_ACTION_READ_ALL` in the guest and dumped ring
//!   lines verbatim into its own committed carrier
//!   (`kernel/logs/w19-rng-bind/carrier-release.host-smp1-
//!   m768.log` `:59350`+ `[rngprobe] dmesg:` stream, cmdline
//!   `rngprobe` armed :16820); `con-probe` probes `/dev/kmsg`
//!   (:241). The ring's arena-byte size op and the record
//!   line shape were both exercised before. Same class as
//!   F-W24VR-REV-2 (m). The genuinely-first set -- /dev/kmsg
//!   WRITE record inject, the type-2 READ cursor +
//!   SIZE_UNREAD byte accounting, byte-exact record
//!   verification, the errno doors -- is real; the blanket
//!   "at all" is not. FIXED: the surfaces name the true
//!   first-set.
//! - `defect_n_w25km_rev2_dbg_pos_scan_sentinel` -- the
//!   uncounted `w25kz dbg` diagnostic scans `ti` comparing 24
//!   bytes (`k < 24`) against `W25KM_TOKEN` -- 23 visible
//!   chars + its NUL terminator (init.c :482-486). The dump
//!   buffer is NUL-free devkmsg text, so `k == 24` can never
//!   hold; the loop always exhausts at `ti = n - 23` and
//!   `pos=` prints the scan-end sentinel, not the found
//!   index. On the recorded wire it is accidentally right:
//!   pos=25343 == 25366-23 is the token's true offset only
//!   because the token's record closes the buffer. FIXED:
//!   compare the token's real length (23), or name the field
//!   the exhaustion bound it is.
//! - `defect_n_w25km_rev3_opn_wrt_emit_before_check` -- same
//!   mechanism family as F-W25SE-REV-2 (m): `w25km opn fd=`
//!   (init.c :323-327) and `w25km wrt n=` (:336-341) emit
//!   unconditionally BEFORE their abort checks (`if (fd < 0)`
//!   :328 park, `if (!ok_wrt)` :342 park), so an aborted leg
//!   still counts the stage field (the census arm excludes
//!   only the separate `<stage> fail` line). Mitigated to (n)
//!   vs the sibling: the counted marks self-describe `ok=0`
//!   (the sibling's carried a bare `id=-38`), the doc's
//!   exclusion claim is verbatim-true (it promises only that
//!   the abort MARK never counts as its stage), and the abort
//!   stays diagnosable (later fields stay 0). FIXED: the
//!   emits sit behind the checks OR the doc discloses the
//!   emit-before-check counting.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_syslog_kmsg.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-kmsg-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-kmsg-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-kmsg-initramfs.sh";
    const RNGPROBE_C: &str = "tools/linux-guest/src/rng-probe.c";
    const CONPROBE_C: &str = "tools/linux-guest/src/con-probe.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSLOG_KMSG.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_syslog_kmsg.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSLOG-KMSG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-syslog-kmsg.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.cmd.txt";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const EVIDENCE: &str = "kernel/logs/rev-w25-syslog-kmsg/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-syslog-kmsg/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-syslog-kmsg/suite-failed-diff.txt";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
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

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (inv carries -EINVAL, enf
    /// -ENOENT verbatim).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, the
    /// kernel banner, the recorded invocation fields, the
    /// teardown tail.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 114_040, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The twelve persona marks + the hush marks + the census,
    /// verbatim, at the carrier's own line numbers, in the
    /// claimed wire order -- each counted stage mark exactly
    /// once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 15] = [
            (44341, "w25kz echo-off rc=0"),
            (45330, "w25kz mounts=0"),
            (46773, "w25km init pid=1 ppid=0 mnt=0"),
            (47934, "w25km opn fd=3 ok=1"),
            (49094, "w25km wrt n=27 ok=1"),
            (50374, "w25km szb n=262144 ok=1"),
            (51632, "w25km szu n=25366 ok=1"),
            (52978, "w25km red n=512 pri=5 ok=1"),
            (54562, "w25km su2 a=25366 b=24854 t=1 ok=1"),
            (57306, "w25km d2q rdc=53 hit=1"),
            (60719, "w25kz dbg pos=25343"),
            (63865, "w25km ral n=25366 hit=1 cnt=1 pri=13"),
            (65308, "w25km inv rc=-22 rc2=-22 ok=1"),
            (66522, "w25km enf rc=-2 ok=1"),
            (69429, "w25km all ini=1 opn=1 wrt=1 szb=1"),
        ];
        for (n, needle) in chain {
            let line = line_at(&log, n);
            assert!(
                line.contains(needle),
                "carrier :{n} lost `{needle}`: {line}"
            );
        }
        // The disclosed byte-mangle on the first hush mark is
        // on the wire verbatim (ver1idian, not veridian).
        assert!(line_at(&log, 44341).contains("ver1idian-ldd"));
        // Each counted stage mark lands exactly once.
        for stage in [
            "init ", "opn ", "wrt ", "szb ", "szu ", "red ", "su2 ", "d2q ", "ral ", "inv ",
            "enf ", "all ",
        ] {
            let needle = format!("w25km {stage}");
            assert_eq!(
                log.matches(&needle).count(),
                1,
                "stage mark {needle} count != 1"
            );
        }
    }

    /// The record-decode arithmetic re-derived cross-mark:
    /// su2's a-b byte delta equals red's own record length;
    /// d2q/ral carry the byte-verbatim record including its
    /// printk timestamp; the errno doors carry -EINVAL/-ENOENT.
    #[test]
    fn record_decode_semantics() {
        let log = read_anchor(LOG);
        let red = line_at(&log, 52978);
        assert_eq!(field(red, "n="), 512, "red record length");
        assert_eq!(field(red, "pri="), 5, "red record pri");
        let su2 = line_at(&log, 54562);
        let (a, b, t) = (field(su2, "a="), field(su2, "b="), field(su2, "t="));
        assert_eq!(a, 25_366, "su2 pre-read SIZE_UNREAD");
        assert_eq!(b, 24_854, "su2 post-read SIZE_UNREAD");
        assert_eq!(t, 1, "su2 bounded retry count");
        assert_eq!(
            a - b,
            field(red, "n="),
            "SIZE_UNREAD byte delta != the dequeued record's own length"
        );
        let d2q = line_at(&log, 57306);
        assert_eq!(field(d2q, "rdc="), 53, "d2q drain count");
        assert_eq!(field(d2q, "hit="), 1, "d2q token hit");
        assert!(
            d2q.contains("rec=<13>[   66.978127] w25km-ring-token-7f3d2a ok=1"),
            "d2q rec= not byte-verbatim"
        );
        let ral = line_at(&log, 63865);
        assert_eq!(field(ral, "n="), 25_366, "ral dump bytes");
        assert_eq!(field(ral, "hit="), 1, "ral substring hits");
        assert_eq!(field(ral, "cnt="), 1, "ral parsed token records");
        assert_eq!(field(ral, "pri="), 13, "ral record pri (8+level)");
        assert!(
            ral.contains("rec=<13>[   66.978127] w25km-ring-token-7f3d2a ok=1"),
            "ral rec= not byte-verbatim"
        );
        let inv = line_at(&log, 65308);
        assert_eq!(sfield(inv, "rc="), -22, "syslog(99) -> -EINVAL");
        assert_eq!(sfield(inv, "rc2="), -22, "syslog(READ_ALL,-1) -> -EINVAL");
        let enf = line_at(&log, 66522);
        assert_eq!(sfield(enf, "rc="), -2, "open(missing) -> -ENOENT");
    }

    /// The census line itself: all twelve fields == 1 at
    /// :114032, strictly after the w25sf census block, and the
    /// w25sig post-check rides the same run all-zero.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 114_032);
        assert!(census.contains("w25km done:"), ":114032 is not the census");
        for f in [
            "ini=", "opn=", "wrt=", "szb=", "szu=", "red=", "su2=", "d2q=", "ral=", "inv=", "enf=",
            "all=",
        ] {
            assert_eq!(field(census, f), 1, "census field {f} != 1");
        }
        // Print order: the w25km census block sits strictly
        // after the w25sf block (the claimed insertion point).
        assert!(
            line_at(&log, 114_031).contains("w25sf done:"),
            "w25sf census not the line before"
        );
        // The w25-signal-delivery post-check rides the same
        // run with all six fields 0.
        let sig = line_at(&log, 114_015);
        assert!(sig.contains("w25sig done:"));
        for f in ["ins=", "snd=", "dlv=", "hdl=", "ret=", "seg="] {
            assert_eq!(field(sig, f), 0, "w25sig field {f} != 0");
        }
        // Foreign staged feeds disclosed verbatim: w24 mount
        // gen=0, w25fp feed gen=0, the fileio/file-mmap stq
        // counts riding their own done lines.
        assert!(line_at(&log, 9511).contains("w24 m fed gen=0"));
        assert!(line_at(&log, 107_395).contains("w25fp fed gen=0"));
        assert!(line_at(&log, 114_018).contains("stq=250"));
        assert!(line_at(&log, 114_019).contains("stq=49"));
    }

    /// The persona's syscall door + constants are real: nr
    /// 103, the four action numbers, the errno returns, the
    /// O_WRONLY inject, the record helpers, the pack script.
    #[test]
    fn emitters_and_abi_real() {
        let uart = read_anchor(UART_H);
        for needle in [
            "sys_syslog",
            "103",
            "SYSLOG_ACTION_READ",
            "SYSLOG_ACTION_READ_ALL",
            "SYSLOG_ACTION_SIZE_UNREAD",
            "SYSLOG_ACTION_SIZE_BUFFER",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "\"/dev/kmsg\"",
            "O_WRONLY",
            "W25KM_TOKEN",
            "\"<5>\"",
            "km_parse_rec",
            "km_is_token_text",
            "km_is_token_rec",
            "km_find_token",
            "W25_SYSLOG_READ_ALL",
            "W25_SYSLOG_SIZE_UNREAD",
            "W25_SYSLOG_SIZE_BUFFER",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // The written record is the one-27-byte token write.
        assert!(init.contains("\"w25km-ring-token-7f3d2a\""));
        assert!(init.contains("sizeof(W25KM_MSG) - 1"));
        // errno literals on the wire match -EINVAL/-ENOENT.
        let log = read_anchor(LOG);
        assert!(line_at(&log, 65308).contains("rc=-22 rc2=-22"));
        assert!(line_at(&log, 66522).contains("rc=-2"));
        // The pack script exists and builds the -nostdlib
        // persona + the newc cpio with its dev nodes.
        let pack = read_anchor(PACK_SH);
        for needle in ["-nostdlib", "newc", "console", "ttyS0"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The census machinery at BOTH uart scan sites: twelve
    /// counter decls after the w25sf block, twelve THR-line
    /// arms + the tail-flush mirror, the opn/wrt `<stage>
    /// fail` exclusions on both sites, and the census print
    /// sitting after the w25sf print.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for ctr in [
            "w25km_ini",
            "w25km_opn",
            "w25km_wrt",
            "w25km_szb",
            "w25km_szu",
            "w25km_red",
            "w25km_su2",
            "w25km_d2q",
            "w25km_ral",
            "w25km_inv",
            "w25km_enf",
            "w25km_all",
        ] {
            assert_eq!(
                leg.matches(&format!("{ctr} += 1")).count(),
                2,
                "{ctr} arm count != 2 sites"
            );
        }
        // The fail exclusions ride both arm sites.
        assert!(
            leg.matches("!uart.line(n).contains(\"opn fail\")").count() >= 1
                && leg
                    .matches("!uart.line(uart.pending()).contains(\"opn fail\")")
                    .count()
                    >= 1,
            "opn fail exclusion missing on one site"
        );
        assert!(
            leg.matches("!uart.line(n).contains(\"wrt fail\")").count() >= 1
                && leg
                    .matches("!uart.line(uart.pending()).contains(\"wrt fail\")")
                    .count()
                    >= 1,
            "wrt fail exclusion missing on one site"
        );
        // The census print sits after the w25sf census print.
        let sf_idx = line_idx(&leg, "\"[vmm_smoke] w25sf done: ini=\"");
        let km_idx = line_idx(&leg, "\"[vmm_smoke] w25km done: ini=\"");
        assert!(km_idx > sf_idx, "w25km census print not after w25sf");
    }

    /// The merge window re-enumerated file-by-file: exactly
    /// the thirteen sanctioned files, zero production bytes.
    #[test]
    fn merge_scope_zero_production() {
        let diff = git_out(&["diff", "--name-only", "62a270504", "5ec3f3167"]);
        let mut names: Vec<&str> = diff.lines().collect();
        names.sort_unstable();
        let expect = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SYSLOG_KMSG.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt",
            "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_syslog_kmsg.rs",
            "tools/linux-guest/pack-w25-kmsg-initramfs.sh",
            "tools/linux-guest/src/w25-kmsg-init.c",
            "tools/linux-guest/src/w25-kmsg-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        assert_eq!(names.len(), 13, "merge window file count drifted");
        assert_eq!(names, expect, "merge window file set drifted");
        for bad in ["kernel/src/", "shared/", "libveridian/", "kernel/payloads/"] {
            assert!(
                !names.iter().any(|n| n.starts_with(bad)),
                "production bytes in merge window: {bad}"
            );
        }
        // The only production-adjacent edit is the sanctioned
        // loader band literal (+1/-1 on the limit line).
        let ld = git_out(&[
            "diff",
            "--numstat",
            "62a270504",
            "5ec3f3167",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(
            ld.starts_with("1\t1\t"),
            "loader.rs delta not the sanctioned +1/-1: {ld}"
        );
    }

    /// The persona build + pack + invocation record is real:
    /// the source files exist, the recorded init/initramfs
    /// sha256s and the 10904-byte size ride the sidecar, the
    /// carrier cmd.txt records the observed terminal marker.
    #[test]
    fn persona_pack_and_gate_real() {
        for path in [INIT_C, UART_H, PACK_SH] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        let init = read_anchor(INIT_C);
        assert!(init.contains("_start"));
        assert!(init.contains("w25kz printk-mute"));
        assert!(init.contains("w25kz echo-off"));
        assert!(init.contains("w25kz mounts="));
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("10904 bytes"));
        assert!(
            side.contains("ffb02217964f45c22b4a5f001ea6133032e38c46ca52d5592e4a7f3e29f5667d"),
            "recorded init sha256 missing"
        );
        assert!(
            side.contains("8f32fa97f882ee2033fa1d72d72fdf1757dd4f8c8967c9096858292ccf8ad023"),
            "recorded initramfs sha256 missing"
        );
        assert!(side.contains("--linux-guest-carrier"));
        assert!(side.contains("w22-virtio-console"));
    }

    /// The stage_span re-aim is honest arithmetic on the
    /// re-measured FEATURED union ELF. At the review cut the
    /// lane's union entry measured 137 PT_LOAD pages
    /// (112+14+11) + 16 stack + DDENV = demand 154, band
    /// 3888..4042 inside fence headroom 4042..4096, loader
    /// `limit: 4042`; the w25-sysv-msq union fused the w25sm
    /// arms underneath and the integrator re-aimed the same
    /// line to `limit: 4043` (138 PT_LOAD (113+14+11), demand
    /// 155, band 3888..4043 inside 4043..4096) -- the
    /// sanctioned union supersession class, re-measured on
    /// this merged tree (readelf per-segment page-span
    /// 113+14+11). The lib.rs arm cell 5_260 equals the live
    /// line recount (each re-aim folds +0 lines inside the
    /// same limit line).
    /* Re-aim (rev-w25-syslog-kmsg): needle re-aimed from the
     * review-cut `limit: 4042` to the live fused literal
     * `limit: 4043` -- the w25-sysv-msq landing (in the PR's
     * wave1/integration merge window) unioned the w25km census
     * arms on top of the w25sm arms and re-measured the
     * FEATURED union ELF at demand 155; sanctioned union
     * supersession, not a defect (same class the lane's own
     * `union supersession re-derived` entries record). */
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        let lim = line_idx(&loader, "limit: 4096") /* heal (w25-heal-mechanical, AMBIENT_RED L1440): limit: 4043 -> limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */;
        let line = loader.lines().nth(lim).unwrap_or("");
        // The lane's own union provenance entry rides the line.
        assert!(line.contains("w25-syslog-kmsg"));
        assert!(line.contains("137 PT_LOAD"));
        assert!(line.contains("(112+14+11)"));
        assert!(line.contains("demand 154"));
        assert!(line.contains("3888..4042"));
        assert!(line.contains("4042..4096"));
        // 112+14+11 = 137; 137+16+1 = 154; 3888+154 = 4042.
        assert_eq!(112 + 14 + 11, 137);
        assert_eq!(137 + 16 + 1, 154);
        assert_eq!(3888 + 154, 4042);
        // The lane-tip verbatim measure rides the same line.
        assert!(line.contains("4040"));
        assert!(line.contains("135 PT_LOAD"));
        // The live fused entry (integrator union over sysv-msq).
        assert!(line.contains("138 PT_LOAD"));
        assert!(line.contains("(113+14+11)"));
        assert!(line.contains("demand 155"));
        assert!(line.contains("3888..4043"));
        assert!(line.contains("4043..4096"));
        // 113+14+11 = 138; 138+16+1 = 155; 3888+155 = 4043.
        assert_eq!(113 + 14 + 11, 138);
        assert_eq!(138 + 16 + 1, 155);
        assert_eq!(3888 + 155, 4043);
        // lib.rs loader arm cell = the live wc -l recount.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_260"));
        assert_eq!(loader.lines().count(), crate::pins::INIT_LOADER_RS_LOC, "loader arm cell drifted");
    }

    /// The sidecar records the run honestly: the marks at
    /// their cited line numbers, the lost printk-mute mark,
    /// the ver1idian mangle, the foreign feeds, the zero-
    /// fault claim, the rebase disclosure.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25km init",
            "w25km opn",
            "w25km wrt",
            "w25km szb",
            "w25km szu",
            "w25km red",
            "w25km su2",
            "w25km d2q",
            "w25km ral",
            "w25km inv",
            "w25km enf",
            "w25km all",
            "printk-mute",
            "ver1idian",
            "w24 m fed",
            "w25fp fed",
            "114,040",
            "344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The zero-fault claim is recorded and re-verified on
        // the wire (panic/BUG:/Oops/vec=0xd all absent).
        let log = read_anchor(LOG);
        for bad in ["Kernel panic", "BUG:", "Oops", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "fault mark {bad}");
        }
    }

    /// The TRACK-U row exists and its claims re-derive: the
    /// sha, line count, the stage-mark chain cites, the
    /// census claim, the zero-production-bytes note.
    #[test]
    fn tracku_row_consistent() {
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w25-syslog-kmsg |"))
            .unwrap_or("");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        for needle in [
            "344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a",
            "114,040",
            ":46773",
            ":69429",
            ":114032",
            "12 fields all 1",
            "ZERO kernel/src/shared",
            "r_w25_syslog_kmsg",
            "w25-syslog-kmsg: x1",
        ] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
    }

    /// Negative space: no panic-class marks, the disclosed
    /// lost mark stays lost, the `w25kz` prefix is exactly the
    /// three disclosed hush/diag marks, no stray `w25km fail`
    /// marks, teardown last.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("printk-mute").count(), 0);
        assert_eq!(log.matches("w25kz").count(), 3, "w25kz count drifted");
        for bad in ["w25km opn fail", "w25km wrt fail"] {
            assert_eq!(log.matches(bad).count(), 0, "abort mark {bad}");
        }
        let last = log.trim_end().lines().next_back().unwrap_or("");
        assert!(last.contains("teardown via SYS_PROCESS_EXIT"));
    }

    /// This review lane's own bookkeeping: TRACK-U rev row,
    /// lib.rs x3 admits (sorted MODS + pair-adjacent ROWS +
    /// END decl), .gitignore negations, evidence files,
    /// US-ASCII on authored surfaces.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .any(|l| l.starts_with("| w25-syslog-kmsg-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_syslog_kmsg\"",
            "\"| w25-syslog-kmsg-rev |\"",
            "pub mod r_rev_w25_syslog_kmsg;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-syslog-kmsg"), 1);
        assert_eq!(rows_idx("w25-syslog-kmsg-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-syslog-kmsg/**/*.log",
            "!kernel/logs/rev-w25-syslog-kmsg/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_syslog_kmsg;"));
        assert!(successor_admits("| w25-syslog-kmsg-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25KM-REV-1 (m): doc (:38-42) + TRACK-U claim "no
    /// prior leg touched the printk ring at all ... was never
    /// exercised". w19-rng-bind's `rng-probe` ran
    /// `SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL`
    /// inside the guest and dumped ring lines verbatim into
    /// its own committed carrier (`[rngprobe] dmesg:` stream,
    /// cmdline `rngprobe` armed); con-probe probes
    /// `/dev/kmsg`. The blanket FIRST is falsified -- same
    /// class as F-W24VR-REV-2. The genuinely-first set
    /// (/dev/kmsg write-inject, type-2 READ + SIZE_UNREAD
    /// accounting, byte-exact record verify, errno doors) is
    /// real. FIXED: both surfaces name the true first-set.
    #[test]
    fn defect_m_w25km_rev1_first_kmsg_claim_falsified() {
        // Re-derive the falsification: rng-probe's source
        // touches the ring, and w19's committed carrier shows
        // it ran in the guest.
        let rng = read_anchor(RNGPROBE_C);
        assert!(rng.contains("SYSLOG_ACTION_SIZE_BUFFER"));
        assert!(rng.contains("SYSLOG_ACTION_READ_ALL"));
        let con = read_anchor(CONPROBE_C);
        assert!(con.contains("\"/dev/kmsg\""));
        let w19 = read_anchor(W19_LOG);
        assert!(w19.contains("rngprobe"), "w19 cmdline gate lost");
        assert!(
            w19.contains("[rngprobe] dmesg:"),
            "w19 carrier lost the ring dump evidence"
        );
        // Neutral re-anchors that survive a doc rewrite.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("printk ring"));
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w25-syslog-kmsg |"))
            .unwrap_or("");
        assert!(!row.is_empty());
        // FIXED state: neither surface still asserts the
        // falsified blanket non-contact. The doc's claim wraps
        // across lines ("no prior leg touched the" :38 ->
        // "printk ring at all" :39), so the doc needle is the
        // wrap-safe tail; the TRACK-U row is one line.
        assert!(
            !doc.contains("printk ring at all"),
            "doc still claims the falsified blanket FIRST"
        );
        assert!(
            !row.contains("no prior leg touched the printk ring"),
            "TRACK-U row still claims the falsified blanket FIRST"
        );
    }

    /// F-W25KM-REV-2 (n): the `w25kz dbg` pos= field is the
    /// scan-exhaustion sentinel, not the token's found index
    /// -- the inner compare runs `k < 24` against a 23-char
    /// token + NUL, so `k == 24` never holds in the NUL-free
    /// dump and the loop exits at `n - 23` (25366-23 = 25343
    /// on this wire, accidentally the token's offset because
    /// the token's record closes the buffer). FIXED: the
    /// compare bound is the token length, or the field names
    /// the bound it actually is.
    #[test]
    fn defect_n_w25km_rev2_dbg_pos_scan_sentinel() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchors: the dead-match shape is committed and
        // the recorded pos is the exhaustion sentinel.
        assert!(init.contains("#define W25KM_TOKEN \"w25km-ring-token-7f3d2a\""));
        let dbg = line_at(&log, 60719);
        let ral = line_at(&log, 63865);
        assert_eq!(field(dbg, "pos="), 25_343);
        assert_eq!(field(ral, "n="), 25_366);
        assert_eq!(
            field(ral, "n=") - 23,
            field(dbg, "pos="),
            "pos= no longer the n-23 exhaustion sentinel"
        );
        // FIXED: the dead 24-byte compare is gone (the loop
        // bound names the real token length) or the mark no
        // longer presents pos= as a found index.
        assert!(
            !init.contains("for (k = 0; k < 24; k++)") || !init.contains("dbg pos="),
            "the dbg scan's dead NUL compare still prints pos= as a found index"
        );
    }

    /// F-W25KM-REV-3 (n): `w25km opn fd=` (:323-327) and
    /// `w25km wrt n=` (:336-341) emit before their abort
    /// checks (:328 / :342 park) -- the same mechanism family
    /// as F-W25SE-REV-2 (m); an aborted leg still counts the
    /// stage field via the premature mark. Mitigated to (n):
    /// the counted marks self-describe `ok=0` and the doc's
    /// exclusion claim is verbatim-true (the abort mark
    /// itself never counts). FIXED: the emits sit behind the
    /// checks or the doc discloses the emit-before-check
    /// counting.
    #[test]
    fn defect_n_w25km_rev3_opn_wrt_emit_before_check() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: emit-before-check ordering + the census
        // exclusions are committed.
        let opn_emit = line_idx(&init, "veridian-ldd guest: w25km opn fd=");
        let opn_fail = line_idx(&init, "veridian-ldd guest: w25km opn fail");
        let wrt_emit = line_idx(&init, "veridian-ldd guest: w25km wrt n=");
        let wrt_fail = line_idx(&init, "veridian-ldd guest: w25km wrt fail");
        assert!(leg.contains("\"w25km opn \""));
        assert!(leg.contains("\"w25km wrt \""));
        assert!(leg.contains("opn fail"));
        assert!(leg.contains("wrt fail"));
        // The marks self-describe their verdict (ok= field) --
        // the (n) mitigation, kept as a re-anchor.
        assert!(init.contains(" ok="));
        // FIXED when BOTH counted emits sit behind the abort
        // check OR the doc discloses the emit-before-check
        // counting.
        let code_fixed = opn_emit > opn_fail && wrt_emit > wrt_fail;
        let doc_fixed =
            !doc.contains("abort mark can never count") || doc.contains("before the abort check");
        assert!(
            code_fixed || doc_fixed,
            "aborted opn/wrt legs still count their stage marks"
        );
    }
}
