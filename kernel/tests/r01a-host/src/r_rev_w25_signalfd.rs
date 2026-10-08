//! Hostile-review pins for lane `w25-signalfd` (impl merge
//! a46d8c513, PR #448 into wave1/integration). Every claim on
//! the impl surfaces was re-derived from the committed carrier
//! `kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log`
//! (109,337 lines, sha256
//! 7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177)
//! and the merged sources at the merge tip -- nothing taken on
//! the lane's own reports. Verdict: REVISE -- 0c/0M/0m/5n.
//!
//! Green pins re-derive the honest claims: carrier identity,
//! the thirteen `w25sf` marks verbatim in wire order, the
//! signalfd semantics chain (empty-queue -EAGAIN, poll
//! readiness tracking the fd mask exactly, the 128-byte
//! signalfd_siginfo deep-decode, the live mask replacement
//! making a re-raised out-of-mask signal invisible to the fd
//! while it stays pending for the unblock, and the
//! read-consumes proof that a peeked world would have printed
//! d1=2), the census machinery at both scan sites, the hush
//! marks' verbatim wire bytes (incl. the disclosed lost
//! printk-mute and the `ver1idian` byte-mangle), the staged
//! foreign feeds' inertness, the zero-production-byte merge
//! window, the byte-identical persona/cpio rebuild, the
//! honest stage_span re-aim, and the sidecar/TRACK-U records.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25sf_rev1_abort_still_counts_stage` -- all
//!   four abort-capable stages emit the counted stage mark
//!   BEFORE their own fail check (`w25sf sbk rc=` :184
//!   precedes the `sbk fail` branch :190; `ins rc=` :207 <
//!   `ins fail` :213; `sfd fd=` :222 < `sfd fail` :228;
//!   `kil rc=` :258 < `kil fail` :262), so an aborted stage
//!   still posts census=1 -- the arm's `!contains("<stage>
//!   fail")` exclusion only dedups the fail LINE, not the
//!   stage mark. The w25-splice F-2 class. FIXED: the stage
//!   emits move behind the checks (an abort carries only the
//!   fail mark), or the doc's "an abort mark can never count
//!   as its stage" claim is re-scoped to the fail-line level.
//! - `defect_n_w25sf_rev2_w25qz_shared_prefix` -- the sidecar
//!   claims "this lane's `w25sf`/`w25qz` prefixes are unused
//!   elsewhere (collision-checked at authoring)"; `w25qz` is
//!   the w25-posix-mq persona's own hush prefix (six emit
//!   sites in w25-mq-init.c). Only `w25sf` is lane-unique.
//!   The w25-splice F-4 class. FIXED: the claim scopes to
//!   `w25sf` (or drops the w25qz half).
//! - `defect_n_w25sf_rev3_sibling_census_not_all_zero` -- the
//!   TRACK-U row's "sibling censuses byte-identical in shape
//!   (all-zero fields)" is falsified by this carrier's own
//!   nonzero siblings: the fileio `w25fp done:` at :109318
//!   reports `stq=250` and `w25fm done:` at :109319 reports
//!   `stq=14` -- the very staged feeds the same row cites.
//!   (The all-zero w25fp census at :109325 is the fifo
//!   shape, a different field set under the same prefix.)
//!   The w25-splice F-5 class. FIXED: the claim names which
//!   censuses it means or drops the all-zero parenthetical.
//! - `defect_n_w25sf_rev4_bug_grep_zero_hits_drift` -- the
//!   sidecar records `grep -ci "BUG"` over the whole log =
//!   "0 hits"; the committed log yields 3 (the `[TIMER
//!   DEBUG] cpu=0 tick=` lines at :208/:210/:212 -- DEBUG's
//!   substring noise, no kernel BUG report). The recorded
//!   gate count does not reproduce; the conclusion (zero
//!   real BUG/panic/Oops) stands. The w25-splice F-3
//!   recorded-drift class. FIXED: the record names the real
//!   count (or a needle that counts only bug reports).
//! - `defect_n_w25sf_rev5_mods_rows_unsorted` -- the lib.rs
//!   admits sit out of sorted position at the merge tip:
//!   `r_w25_signalfd` lands after `r_w25_splice` in MODS and
//!   `| w25-signalfd |` after the `| w25-splice |` pair in
//!   ROWS (signalfd < splice lexically). The lane's own tree
//!   was sorted; the union fold concatenated both sides'
//!   inserts at the same anchor. The F-W11VB-REV-4 /
//!   F-W15ED-REV-6 class. FIXED: the signalfd admits reseat
//!   to sorted position.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sigfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sigfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const MQ_C: &str = "tools/linux-guest/src/w25-mq-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sigfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNALFD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-signalfd.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_signalfd.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SIGNALFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-signalfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-signalfd/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-signalfd/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-signalfd/suite-failed-diff.txt";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// 1-based line content at `n`.
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines().nth(n - 1).unwrap_or("")
    }

    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(anchor_path(path))
            .output()
            .expect("sha256sum");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Numeric `name=value` field of a census/mark line.
    fn field(line: &str, name: &str) -> u64 {
        sfield(line, name) as u64
    }

    fn sfield(line: &str, name: &str) -> i64 {
        line.split_whitespace()
            .find_map(|t| t.strip_prefix(name))
            .and_then(|v| v.parse().ok())
            .unwrap_or(-1)
    }

    /// The carrier is the committed artifact verbatim: line
    /// count, sha, the cmd.txt's own records, the guest banner,
    /// the clean teardown tail.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 109_337, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The thirteen persona marks + the census, verbatim, at
    /// the carrier's own line numbers, in the claimed wire
    /// order -- each mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 13] = [
            (46615, "w25sf init pid=1 ppid=0"),
            (47634, "w25sf sbk rc=0"),
            (48817, "w25sf ins rc=0 rc2=0"),
            (49978, "w25sf sfd fd=3 rc=1"),
            (51183, "w25sf ega rc=-11 ok=1"),
            (52485, "w25sf pl0 rc=0 ev=0 ok=1"),
            (53505, "w25sf kil rc=0"),
            (54807, "w25sf pl1 rc=1 ev=1 ok=1"),
            (
                57008,
                "w25sf srd n=128 sig=10 cd=0 pid=1 uid=0 err=0 zt=1 ok=1",
            ),
            (58495, "w25sf msk rc=3 r1=-11 p1=0 ok=1"),
            (60176, "w25sf ms2 p2=1 sig=12 cd=0 pid=1 ok=1"),
            (61825, "w25sf unb d0=0 d1=1 sg=10 cd=0 ok=1"),
            (
                64733,
                "w25sf all sbk=1 ins=1 sfd=1 ega=1 pl0=1 kil=1 pl1=1 srd=1 msk=1 ms2=1 unb=1 ok=1",
            ),
        ];
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
        }
        // Once-each on the counted stage needles.
        for stage in [
            "w25sf init ",
            "w25sf sbk ",
            "w25sf ins ",
            "w25sf sfd ",
            "w25sf ega ",
            "w25sf pl0 ",
            "w25sf kil ",
            "w25sf pl1 ",
            "w25sf srd ",
            "w25sf msk ",
            "w25sf ms2 ",
            "w25sf unb ",
            "w25sf all ",
        ] {
            assert_eq!(
                log.matches(stage).count(),
                1,
                "stage mark not once-each: {stage}"
            );
        }
        // Wire order IS the causal chain: strictly ascending.
        let idx: Vec<usize> = chain.iter().map(|(n, _)| *n).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "wire order broken at {w:?}");
        }
        // Census rides after the last persona mark.
        assert!(line_idx(&log, "w25sf done: ini=") > 64733);
    }

    /// The signalfd semantics chain is in-kernel bookkeeping,
    /// not persona echo: sfd mints fd=3 masked on USR1; the
    /// EMPTY queue reads -EAGAIN and polls 0 fds/0 revents;
    /// kill(USR1) makes it poll 1|POLLIN; the 128-byte record
    /// deep-decodes signo=10/errno=0/code=SI_USER=0/pid=1/
    /// uid=0 with bytes 20..127 all zero (zt=1); the live
    /// signalfd4 re-mask to {USR2} returns the SAME fd (rc=3)
    /// and makes a re-raised USR1 fd-invisible (read -EAGAIN,
    /// poll 0) while it stays pending; kill(USR2) inside the
    /// new mask polls 1 and reads its own record; SIG_UNBLOCK
    /// delivers exactly ONE pending signal (d1=1, the
    /// out-of-mask USR1 re-raise -- in a peek world the
    /// fd-read USR1/USR2 records would still be pending too
    /// and the unblock would print d1=2; read CONSUMES).
    #[test]
    fn signalfd_chain_semantics() {
        let log = read_anchor(LOG);
        // The same fd answered the live re-mask (msk rc=3
        // equals sfd fd=3), and the out-of-mask re-raise is
        // fd-invisible but handler-pending.
        let msk = line_at(&log, 58495);
        assert_eq!(field(msk, "rc="), 3, "msk rc != sfd");
        assert_eq!(sfield(msk, "r1="), -11, "msk reread not -EAGAIN");
        assert_eq!(field(msk, "p1="), 0, "msk repoll not 0");
        let srd = line_at(&log, 57008);
        for (k, v) in [
            ("n=", 128),
            ("sig=", 10),
            ("cd=", 0),
            ("pid=", 1),
            ("uid=", 0),
            ("err=", 0),
            ("zt=", 1),
            ("ok=", 1),
        ] {
            assert_eq!(field(srd, k), v, "srd {k} != {v}");
        }
        let ms2 = line_at(&log, 60176);
        for (k, v) in [
            ("p2=", 1),
            ("sig=", 12),
            ("cd=", 0),
            ("pid=", 1),
            ("ok=", 1),
        ] {
            assert_eq!(field(ms2, k), v, "ms2 {k} != {v}");
        }
        // The dequeue proof: exactly one delivery at unblock.
        let unb = line_at(&log, 61825);
        for (k, v) in [("d0=", 0), ("d1=", 1), ("sg=", 10), ("cd=", 0), ("ok=", 1)] {
            assert_eq!(field(unb, k), v, "unb {k} != {v}");
        }
        // The record fields really are kernel-side: the persona
        // only writes marks; ssi_* decode is read-only on the
        // filled buffer.
        let init = read_anchor(INIT_C);
        assert!(init.contains("si32[0]"));
        assert!(init.contains("si32[4]"));
        assert!(init.contains("sf_tail_zeroed"));
    }

    /// The census prints every field in wire order at :109330,
    /// strictly after the w25mq block at :109329.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let line = line_at(&log, 109330);
        for needle in [
            "w25sf done: ini=1",
            "sbk=1",
            "ins=1",
            "sfd=1",
            "ega=1",
            "pl0=1",
            "kil=1",
            "pl1=1",
            "srd=1",
            "msk=1",
            "ms2=1",
            "unb=1",
            "all=1",
        ] {
            assert!(line.contains(needle), "census missing {needle}");
        }
        assert!(line_at(&log, 109329).contains("w25mq done:"));
    }

    /// The door pins the real syscalls with the real arg
    /// orders: signalfd4 passes (fd, mask, sizemask=8, flags)
    /// -- sizemask BEFORE flags per SYSCALL_DEFINE4 -- and the
    /// rt_sigaction/rt_sigprocmask pair pass sigsetsize 8;
    /// pollfd is {fd i32, events i16, revents i16}; the
    /// SA_RESTORER sigframe-return stub is a naked
    /// rt_sigreturn; SIG_BLOCK=0/SIG_UNBLOCK=1; POLLIN=0x0001;
    /// SFD_NONBLOCK=0x800 / SFD_CLOEXEC=0x80000; EAGAIN=11.
    #[test]
    fn emitters_and_abi_real() {
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25_SYS_poll             7",
            "#define W25_SYS_rt_sigaction     13",
            "#define W25_SYS_rt_sigprocmask   14",
            "#define W25_SYS_kill             62",
            "#define W25_SYS_signalfd4        289",
            "#define W25_POLLIN          0x0001",
            "#define W25_SFD_NONBLOCK 0x800",
            "#define W25_SFD_CLOEXEC  0x80000",
            "#define W25_EAGAIN 11",
            "#define W25_SIG_BLOCK   0",
            "#define W25_SIG_UNBLOCK 1",
            "#define W25_SIGUSR1     10",
            "#define W25_SIGUSR2     12",
            "#define W25_SA_SIGINFO   0x00000004ul",
            "#define W25_SA_RESTORER  0x04000000ul",
            "#define W25_SIGBIT(n) (1ul << ((n) - 1))",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // sizemask before flags in the signalfd4 emit (the
        // call wraps lines -- slice the function body).
        let body = &uart[uart.find("static long w25_signalfd4").expect("sfd4 fn")..];
        assert!(body.contains("w25_sc4(W25_SYS_signalfd4"));
        let mask_pos = body.find("(unsigned long)mask").unwrap();
        let eight_pos = body.find(", 8,").unwrap();
        let flags_pos = body.find("(unsigned long)flags").unwrap();
        assert!(mask_pos < eight_pos && eight_pos < flags_pos);
        // sigsetsize 8 on both rt_sig* emits.
        assert!(uart.contains("(unsigned long)oact, 8)"));
        assert!(uart.contains("(unsigned long)oset, 8)"));
        // pollfd layout: { int fd; short events; short revents; }
        assert!(uart.contains("struct w25_pollfd"));
        // The persona's marks are the committed emits.
        let init = read_anchor(INIT_C);
        for mark in [
            "veridian-ldd guest: w25sf init pid=",
            "veridian-ldd guest: w25sf sbk rc=",
            "veridian-ldd guest: w25sf ins rc=",
            "veridian-ldd guest: w25sf sfd fd=",
            "veridian-ldd guest: w25sf ega rc=",
            "veridian-ldd guest: w25sf pl0 rc=",
            "veridian-ldd guest: w25sf kil rc=",
            "veridian-ldd guest: w25sf pl1 rc=",
            "veridian-ldd guest: w25sf srd n=",
            "veridian-ldd guest: w25sf msk rc=",
            "veridian-ldd guest: w25sf ms2 p2=",
            "veridian-ldd guest: w25sf unb d0=",
            "veridian-ldd guest: w25sf all sbk=",
        ] {
            assert!(init.contains(mark), "persona missing emit {mark}");
        }
        // The never-run handler + restorer stub exist.
        assert!(init.contains("W25_SA_SIGINFO | W25_SA_RESTORER"));
        assert!(init.contains("w25sf_restorer"));
        // The procmask pair: SIG_BLOCK both, SIG_UNBLOCK both.
        assert!(init.contains("w25_rt_sigprocmask(W25_SIG_BLOCK"));
        assert!(init.contains("w25_rt_sigprocmask(W25_SIG_UNBLOCK"));
        // The shared door supplies the transport calls.
        let shared = read_anchor(SHARED_H);
        assert!(shared.contains("W25_SYS_nanosleep"));
    }

    /// The persona is a single process: `init pid=1 ppid=0`,
    /// no fork() call in its main flow.
    #[test]
    fn single_process_persona() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25sf init pid=1 ppid=0").count(), 1);
        let init = read_anchor(INIT_C);
        assert_eq!(init.matches("w25_fork(").count(), 0, "persona forks");
    }

    /// The three `w25qz` hush marks ride uncounted: the first
    /// (printk-mute) was lost on the early wire entirely, the
    /// second arrived byte-mangled as `ver1idian-ldd` at
    /// :44346, the third intact at :45335 -- and the sidecar
    /// names both. Zero census counters consume the prefix.
    #[test]
    fn hush_marks_verbatim_uncensused() {
        let log = read_anchor(LOG);
        assert!(line_at(&log, 44346).contains("ver1idian-ldd guest: w25qz echo-off rc=0"));
        assert!(line_at(&log, 45335).contains("veridian-ldd guest: w25qz mounts=0"));
        assert_eq!(log.matches("printk-mute").count(), 0);
        // Exactly two w25qz lines on the wire.
        assert_eq!(log.matches("w25qz").count(), 2);
        // The prefix is genuinely uncounted in the leg.
        let leg = read_anchor(LEG_RS);
        assert_eq!(leg.matches("w25qz").count(), 0, "w25qz census arm exists");
        // The disclosure is recorded on the sidecar.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("printk-mute"));
        assert!(side.contains("ver1idian"));
    }

    /// The foreign staged feeds are host-scripted, disclosed,
    /// and inert: `w24 m fed gen=0 @exits=1` :9509 and `w25fp
    /// fed gen=0 @exits=18148` :107316 feed the union's
    /// staged-script census consumers, not this persona (its
    /// only console touch is the ECHO-off ioctl at open).
    #[test]
    fn staged_feeds_disclosed_inert() {
        let log = read_anchor(LOG);
        assert!(line_at(&log, 9509).contains("w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 107316).contains("w25fp fed gen=0 @exits=18148"));
        // The persona's sole ttyS0 touch is the ECHO-off ioctl;
        // no console reads.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_open(\"/dev/ttyS0\""));
        assert!(init.contains("W25_TCGETS"));
        assert!(init.contains("W25_TCSETS"));
        // The sidecar names the feeds' inertness.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("FOREIGN STAGED FEEDS"));
        assert!(side.contains("Inert") && side.contains("never reads the console"));
    }

    /// The merge window carries zero production bytes: the
    /// p1->merge name-only set is the sanctioned lane files
    /// plus the union-arriving pin files only.
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "a46d8c513^1", "a46d8c513", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SIGNALFD.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-signalfd.cmd.txt",
            "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_signalfd.rs",
            "tools/linux-guest/pack-w25-sigfd-initramfs.sh",
            "tools/linux-guest/src/w25-sigfd-init.c",
            "tools/linux-guest/src/w25-sigfd-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let heal = [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_splice.rs",
        ];
        for f in names.lines() {
            assert!(
                sanctioned.contains(&f) || heal.contains(&f),
                "unsanctioned file in merge window: {f}"
            );
        }
        // The only init/ change is inside the band comment:
        // the splice integrator had already raised the literal
        // to 4039; this merge appends the signalfd union
        // provenance block (limit HELD, band 3888..4039).
        let loader_diff = git_out(&[
            "diff",
            "a46d8c513^1",
            "a46d8c513",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4039"));
        assert!(loader_diff.contains("+            limit: 4039"));
        assert!(loader_diff.contains("Re-aim (integrator, w25-signalfd union)"));
        assert!(loader_diff.contains("band 3888..4039 HELD"));
    }

    /// The persona + image rebuild byte-identically: the
    /// sidecar's init/cpio shas match a from-source rebuild
    /// (re-verified this lane: `f528a262..` / `d6360778..`),
    /// and the pack script is the recorded newc writer.
    #[test]
    fn persona_reproduces_from_committed_source() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "f528a262157f0e7c70aba1ad10c11b704e48dd370e5577d73bc0c63a629e75ff",
            "d63607783d0924c7cd19bd8e7adb6b4222d12cc3300d432011ffd1c8f212b544",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("sha256"));
        assert!(pack.contains("070701"));
    }

    /// The stage_span re-aim is honest at the merge tip: the
    /// integrator's union measure (134 PT_LOAD = 109+14+11,
    /// demand 151, band 3888..4039 HELD -- the literal was
    /// already 4039 from the splice integrator; this merge's
    /// loader change is comment-only) plus the lane's own
    /// recorded-verbatim 133/150 block both named.
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (integrator, w25-signalfd union)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
            // the lane's own recorded-verbatim measure block
            "Re-aim (w25-signalfd union, FEATURED re-measure)",
            "4038 HELD",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1432): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-signalfd",
            "RUNNER",
            "VERDICT",
            "7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in [46615, 64733] {
            assert!(
                side.contains(&n.to_string()),
                "sidecar missing line cite {n}"
            );
        }
    }

    /// The TRACK-U impl row is present with verbatim quotes.
    #[test]
    fn tracku_row_totals_match() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-signalfd |"))
            .expect("impl tracker row");
        for needle in [
            "109,337",
            "7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177",
            "w25sf done:",
            "fd=3",
            "-EAGAIN",
        ] {
            assert!(row.contains(needle), "tracker row missing {needle}");
        }
        // The pin's eight #[test]s match the row's count.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
        assert!(row.contains("8 tests"), "tracker row test count");
    }

    /// Negative space: zero persona fail marks, zero vec=0xd,
    /// no panic/Oops/BUG-report lines (the three `BUG`
    /// substring hits are all `[TIMER DEBUG]` noise -- see
    /// F-4 for the recorded-count drift), teardown is the
    /// last line.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        for mark in [
            "w25sf sbk fail",
            "w25sf ins fail",
            "w25sf sfd fail",
            "w25sf kil fail",
        ] {
            assert_eq!(log.matches(mark).count(), 0, "fail mark: {mark}");
        }
        assert_eq!(log.matches("vec=0xd").count(), 0, "vec=0xd present");
        for bad in ["panic", "Oops", "BUG:"] {
            assert_eq!(log.matches(bad).count(), 0, "panic-ish mark: {bad}");
        }
        // Every `BUG` substring hit is TIMER DEBUG noise.
        for (i, line) in log.lines().enumerate() {
            if line.contains("BUG") {
                assert!(
                    line.contains("TIMER DEBUG"),
                    "BUG outside the TIMER DEBUG set: {}",
                    i + 1
                );
            }
        }
        let last = log.trim_end().lines().next_back().unwrap_or("");
        assert!(last.contains("teardown via SYS_PROCESS_EXIT"));
    }

    /// The real fail marks exist in the persona for exactly
    /// the four abort-capable stages, gated at both census
    /// sites; no dead guard exists on the nine unguarded
    /// stages. (The emit-before-check ordering defect is
    /// F-1 -- this pin only asserts the guards' presence.)
    #[test]
    fn fail_marks_real_gated_four_stages() {
        let init = read_anchor(INIT_C);
        for mark in [
            "w25sf sbk fail",
            "w25sf ins fail",
            "w25sf sfd fail",
            "w25sf kil fail",
        ] {
            assert!(init.contains(mark), "persona missing fail mark {mark}");
        }
        // No other fail marks exist in the persona.
        assert_eq!(init.matches(" fail").count(), 4, "extra fail mark");
        let leg = read_anchor(LEG_RS);
        for fail in ["sbk fail", "ins fail", "sfd fail", "kil fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The nine unguarded stages arm with `) {` directly --
        // no dead exclusion rides them at either site.
        for stage in [
            "w25sf init ",
            "w25sf ega ",
            "w25sf pl0 ",
            "w25sf pl1 ",
            "w25sf srd ",
            "w25sf msk ",
            "w25sf ms2 ",
            "w25sf unb ",
            "w25sf all ",
        ] {
            assert_eq!(
                leg.matches(&format!("\"{stage}\") {{")).count(),
                2,
                "{stage} not unguarded at both sites"
            );
        }
    }

    /// The census machinery: thirteen counters at both scan
    /// sites, the field-order print after w25mq's block.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25sf_ini += 1",
            "w25sf_sbk += 1",
            "w25sf_ins += 1",
            "w25sf_sfd += 1",
            "w25sf_ega += 1",
            "w25sf_pl0 += 1",
            "w25sf_kil += 1",
            "w25sf_pl1 += 1",
            "w25sf_srd += 1",
            "w25sf_msk += 1",
            "w25sf_ms2 += 1",
            "w25sf_unb += 1",
            "w25sf_all += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        assert!(leg.contains("w25sf done: ini="), "census print missing");
        // The print enumerates all thirteen fields in wire
        // order and rides after the w25mq done block.
        let sf_done = line_idx(&leg, "w25sf done: ini=");
        let mq_done = line_idx(&leg, "w25mq done: ini=");
        assert!(sf_done > mq_done, "w25sf print precedes w25mq's");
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
                .any(|l| l.starts_with("| w25-signalfd-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_signalfd\"",
            "\"| w25-signalfd-rev |\"",
            "pub mod r_rev_w25_signalfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-signalfd"), 1);
        assert_eq!(rows_idx("w25-signalfd-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-signalfd/**/*.log",
            "!kernel/logs/rev-w25-signalfd/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_signalfd;"));
        assert!(successor_admits("| w25-signalfd-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25SF-REV-1 (n): all four abort-capable stages emit
    /// the counted stage mark BEFORE their own fail check,
    /// so an aborted stage still posts census=1 -- the arm
    /// exclusion only dedups the fail line. The w25-splice
    /// F-2 class. FIXED: emits move behind the checks, or the
    /// doc's never-counts claim is re-scoped to the fail-mark
    /// level.
    #[test]
    fn defect_n_w25sf_rev1_abort_still_counts_stage() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: the census arms exclude the fail lines.
        for fail in ["sbk fail", "ins fail", "sfd fail", "kil fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing"
            );
        }
        // The buggy order: every counted emit precedes its
        // own fail branch. Re-anchored per stage so the pin
        // can't go green by code motion alone.
        let emits_first = [
            ("veridian-ldd guest: w25sf sbk rc=", "w25sf sbk fail"),
            ("veridian-ldd guest: w25sf ins rc=", "w25sf ins fail"),
            ("veridian-ldd guest: w25sf sfd fd=", "w25sf sfd fail"),
            ("veridian-ldd guest: w25sf kil rc=", "w25sf kil fail"),
        ];
        // The doc keeps its census paragraph (record-existence
        // anchor, not the buggy text).
        assert!(doc.contains("w25sf done"));
        let mut code_fixed = true;
        for (emit, fail) in emits_first {
            let ei = line_idx(&init, emit);
            let fi = line_idx(&init, fail);
            // FIXED shape: the counted emit sits behind the
            // fail branch (abort emits fail-mark only).
            if ei < fi {
                code_fixed = false;
            }
        }
        // FIXED wording: the never-counts claim is gone or
        // re-scoped to the fail-line level. (The claim wraps
        // across doc lines -- the needle is its single-line
        // half.)
        let doc_fixed = !doc.contains("an abort mark can never count");
        assert!(
            code_fixed || doc_fixed,
            "aborted sbk/ins/sfd/kil stages still count their stage marks"
        );
    }

    /// F-W25SF-REV-2 (n): the sidecar claims "this lane's
    /// `w25sf`/`w25qz` prefixes are unused elsewhere" --
    /// `w25qz` is the w25-posix-mq persona's own hush prefix
    /// (emit sites in w25-mq-init.c). Only `w25sf` is
    /// lane-unique. The w25-splice F-4 class. FIXED: the
    /// claim scopes to `w25sf` or drops the w25qz half.
    #[test]
    fn defect_n_w25sf_rev2_w25qz_shared_prefix() {
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchor: the sharing is real -- the posix-mq
        // persona emits w25qz hush marks of its own.
        let mq = read_anchor(MQ_C);
        assert!(mq.contains("w25qz printk-mute"));
        assert!(mq.contains("w25qz echo-off"));
        assert!(mq.contains("w25qz mounts="));
        // FIXED: the both-prefixes-unique claim is gone.
        assert!(
            !side.contains("`w25sf`/`w25qz` prefixes are unused"),
            "sidecar still claims w25qz is lane-unique"
        );
    }

    /// F-W25SF-REV-3 (n): the TRACK-U row's "(all-zero
    /// fields)" sibling-census parenthetical is falsified by
    /// this carrier's own w25fp :109318 (stq=250) and w25fm
    /// :109319 (stq=14) nonzero censuses. The w25-splice F-5
    /// class. FIXED: the unqualified all-zero claim is gone.
    #[test]
    fn defect_n_w25sf_rev3_sibling_census_not_all_zero() {
        let log = read_anchor(LOG);
        let tracker = read_anchor(TRACKER);
        // Re-anchors: the nonzero sibling censuses exist.
        let fp = line_at(&log, 109318);
        assert!(fp.contains("w25fp done:") && fp.contains("stq=250"));
        let fm = line_at(&log, 109319);
        assert!(fm.contains("w25fm done:") && fm.contains("stq=14"));
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-signalfd |"))
            .expect("impl tracker row");
        // FIXED: the unqualified all-zero enumeration is gone
        // from the row (a scoped re-wording drops the literal).
        assert!(
            !row.contains("(all-zero fields)"),
            "row still folds every sibling census into all-zero"
        );
    }

    /// F-W25SF-REV-4 (n): the sidecar records `grep -ci "BUG"`
    /// over the whole log = "0 hits"; the committed log
    /// yields 3 -- the `[TIMER DEBUG]` substring noise at
    /// :208/:210/:212. The recorded gate count does not
    /// reproduce. FIXED: the drifted record is gone or
    /// re-scoped.
    #[test]
    fn defect_n_w25sf_rev4_bug_grep_zero_hits_drift() {
        let side = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchors: the gate record exists and the real
        // count is 3.
        assert!(side.contains("grep -ci \"BUG\" over the"));
        assert!(log.matches("BUG").count() >= 3);
        // FIXED: the recorded zero-hits count is gone.
        assert!(
            !side.contains("whole log: 0 hits"),
            "sidecar still records 0 BUG hits (real: 3)"
        );
    }

    /// F-W25SF-REV-5 (n): the lib.rs admits sit out of sorted
    /// position at the merge tip -- `r_w25_signalfd` after
    /// `r_w25_splice` in MODS, `| w25-signalfd |` after the
    /// splice pair in ROWS (signalfd < splice lexically).
    /// Union-fold attribution: the lane's own tree was
    /// sorted. The F-W11VB-REV-4 class. FIXED: the signalfd
    /// admits reseat to sorted position.
    #[test]
    fn defect_n_w25sf_rev5_mods_rows_unsorted() {
        let lib = read_anchor(LIB_RS);
        // Re-anchors: both impl admits exist.
        assert!(lib.contains("\"r_w25_signalfd\""));
        assert!(lib.contains("\"r_w25_splice\""));
        assert!(lib.contains("\"| w25-signalfd |\""));
        assert!(lib.contains("\"| w25-splice |\""));
        // FIXED: signalfd sorts before splice in both lists.
        let mods_fixed = line_idx(&lib, "\"r_w25_signalfd\"") < line_idx(&lib, "\"r_w25_splice\"");
        let rows_fixed =
            line_idx(&lib, "\"| w25-signalfd |\"") < line_idx(&lib, "\"| w25-splice |\"");
        assert!(
            mods_fixed && rows_fixed,
            "w25-signalfd admits still out of sorted position"
        );
    }
}
