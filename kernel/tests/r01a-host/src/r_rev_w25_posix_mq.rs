//! Lane `rev-w25-posix-mq`: the hostile independent review
//! of `w25-posix-mq` (impl merged into `wave1/integration`
//! at `1c243ad57` -- merge parents `5f806601d` /
//! `ac9f74145`; the merge also is the integration tip at
//! review cut). Verdict: **REVISE** -- 0 critical / 0 major
//! / 2 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-POSIX-MQ.md`; evidence
//! `kernel/logs/rev-w25-posix-mq/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `359e9880..e4474d4`,
//! 109,488 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the hush marks plus the full twelve-stage
//! chain and `w25mq all` at the carrier's own line numbers
//! (:43187/:44359/:45348 hush uncounted; :46628/:48049/
//! :49915/:51151/:52594/:53940/:55577/:57530/:59105/:60843/
//! :62145/:64890 marks; census :109480), the wire order
//! init<opn<att<ega<snd<ful<rcv<nfy<tmo<inh<unl<all<census,
//! the census recount (each field == its raw mark count, 1
//! each; the `w25mq opn ` needle is the only stage needing
//! an `opn fail` exclusion), the field decodes (att fl=2048
//! mx=4 ms=64, ega/ful -11 = -EAGAIN, rcv PRIORITY order
//! 30,7,5,0 vs send order 5,30,0,7, nfy sg=10 cd=-3
//! =SIGUSR1/SI_MESGQ f1/f2/f3 = 1/1/2, tmo rc=-110 ms=399
//! measured CLOCK_MONOTONIC against a CLOCK_REALTIME
//! deadline, inh frk=46 xst=7 rp=9 cp=K7, unl u=0 nx=-2
//! =-ENOENT), the persona ABI (x86_64 syscall nrs
//! 240/241/242/243/244/245 + 228/13/15, the 8-long
//! w25_mq_attr and the 64-byte w25_sigevent read at the
//! kernel's own 32-byte offsets), the fork inheritance
//! (child emits nothing -- its verdict rides the queue as
//! the "K7"@9 reply), the merge-scope diff (zero production
//! bytes; the sibling pin edits are the integrator's
//! stage_span heal class), the byte-identical persona
//! rebuild (init `0b0071cf..`, initramfs `d78469df..`), and
//! the stage_span re-aim (union `limit: 4038`, demand 150,
//! band 3888..4038; the lane's own 149/4037 measure kept
//! verbatim in the same provenance line).
//!
//! Seven `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the impl +
//! merge surfaces:
//!
//! - `defect_m_w25mq_rev1_abort_counts_stage` -- the `opn`
//!   stage mark emits unconditionally BEFORE the abort
//!   check (`w25mq opn a=` emit at init.c :238-243 precedes
//!   `if (!ok_opn)` at :244), so on an aborted open the
//!   wire carries BOTH the counted `w25mq opn a=-13 b=-1`
//!   and the excluded `w25mq opn fail` -- the census still
//!   counts opn=1. The doc's "an abort mark can never count
//!   as its stage" only holds for the fail line; the lane's
//!   own recorded first run (`/w25mq` -> `opn a=-13`) is a
//!   counted abort mark. Same class as F-W25SS-REV-1.
//!   FIXED: the stage emit sits behind the abort check or
//!   the doc re-scopes the claim to the fail-mark level.
//! - `defect_m_w25mq_rev2_am32_stale_needle_is_live` -- the
//!   merge's stage_span heal re-aimed
//!   `r_audit_merge32.rs::defect_m_am32_1`'s stale-side
//!   needle to the LIVE literal: the discharged pin now
//!   asserts `matches("limit: 4043") == 1` AND
//!   `!contains("limit: 4043")` -- unsatisfiable by
//!   construction, red forever for a reason unrelated to
//!   the class it pins. (The contradiction was authored at
//!   bee942bca; this merge re-authored it at 4038 -- the
//!   lane side carried the correct stale-side shape
//!   `!contains("limit: 4035")`, whose honest re-aim is the
//!   last-merged literal 4037, not the live one.) FIXED:
//!   the stale-side needle names the superseded literal
//!   (`!contains("limit: 4037")` at this cut) or drops.
//! - `defect_n_w25mq_rev3_tracku_minted_name` -- the TRACK-U
//!   impl row says the persona "mints `/w25mq`"; the code
//!   opens the bare key `w25mq` and the lane's own doc +
//!   header record the '/' form provably -EACCES (`opn
//!   a=-13` on the first run). FIXED: the row names the
//!   bare key.
//! - `defect_n_w25mq_rev4_mute_mark_attribution` -- the
//!   sidecar attributes the hush mark's garble to
//!   interleave "before printk-mute landed"; the mark
//!   carries `rc=1` (the mute write succeeded) and the
//!   garble persists into the NEXT mark (`ver1idian-ldd`
//!   at :44359) -- the loss is post-mute host-side print
//!   interleave, the attribution is inverted. Same class
//!   as F-W25SS-REV-3. FIXED: corrected or dropped.
//! - `defect_n_w25mq_rev5_getattr_both_claim` -- init.c's
//!   header + stage comments claim mq_getsetattr "reports
//!   the creation shape on both (descriptions)" with
//!   "flags differ by description"; the code calls it on
//!   mqd1 only -- mqd2's blocking shape (fl=0) is never
//!   read back and no wire record exists for it. FIXED:
//!   the comments scope to mqd1 or mqd2 is actually read.
//! - `defect_n_w25mq_rev6_nfy_rc_mislabel` -- the `w25mq
//!   nfy rc=` field prints `n0`, the rt_sigaction return;
//!   the mq_notify rc lands in `r` (checked in the arm
//!   guard, never printed), so a failed mq_notify would
//!   print `rc=0`. FIXED: the mark's rc field reports the
//!   notify call (or the sigaction rc is relabeled).
//! - `defect_n_w25mq_rev7_heal_comment_arithmetic` -- the
//!   merge's demand-literal bumps wrote two inconsistent
//!   records: `r_rev_w25_sysv_shm.rs` :32 now reads "union
//!   `limit: 4037`, demand 150, band 3888..4037" (the 4037
//!   union was demand 149) and `r_audit_merge32.rs` :651
//!   records the w25-inotify union as "demand 150 = 131
//!   PT_LOAD 106+14+11" (131 PT_LOAD + 16 stack + DDENV is
//!   demand 148). Both lines authored at 1c243ad57. FIXED:
//!   the historical-union comments stop tracking the live
//!   demand.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mq-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mq-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_MQ.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-mq.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_posix_mq.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const REV_SYSV: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-POSIX-MQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-posix-mq.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-posix-mq/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-posix-mq/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-posix-mq/suite-failed-diff.txt";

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

    /// Parse a signed `key=value` (ega/ful/tmo carry verbatim
    /// -EAGAIN/-ETIMEDOUT, nfy's cd= carries -SI_MESGQ).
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
    /// kernel banner, the teardown tail, the runner record.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 109_488, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "359e9880790b70c0f1144c971e9cfbd3861d125919979c5969f9a6c56e4474d4",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=359e9880790b70c0f1144c971e9cfbd3861d125919979c5969f9a6c56e4474d4"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The hush marks + the twelve stage marks + the `all`
    /// aggregate, verbatim, at the carrier's own line numbers,
    /// in the claimed wire order -- each mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        // Uncounted hush marks (w25qz/its garbled shred) ride
        // the same wire before the chain.
        assert!(line_at(&log, 43187).contains("w25qcz prhintk-omute  rc=1w"));
        assert!(line_at(&log, 44359).contains("w25qz echo-off rc=0"));
        assert!(line_at(&log, 45348).contains("w25qz mounts=0"));
        let chain: [(usize, &str); 12] = [
            (46628, "w25mq init pid=1 ppid=0"),
            (48049, "w25mq opn a=3 b=4 mx=4 ms=64"),
            (49915, "w25mq att rc=0 fl=2048 mx=4 ms=64 cur=0 ok=1"),
            (51151, "w25mq ega rc=-11 ok=1"),
            (52594, "w25mq snd r0=0 r1=0 r2=0 ok=1"),
            (53940, "w25mq ful s4=0 s5=-11 ok=1"),
            (55577, "w25mq rcv p0=30 p1=7 p2=5 p3=0 ok=1"),
            (57530, "w25mq nfy rc=0 sg=10 cd=-3 f1=1 f2=1 f3=2 ok=1"),
            (59105, "w25mq tmo rc=-110 ms=399 ok=1"),
            (60843, "w25mq inh frk=46 xst=7 rp=9 cp=K7 ok=1"),
            (62145, "w25mq unl u=0 nx=-2 ok=1"),
            (
                64890,
                "w25mq all opn=1 att=1 ega=1 snd=1 ful=1 rcv=1 nfy=1 tmo=1 inh=1 unl=1 ok=1",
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
            "w25mq init ",
            "w25mq opn ",
            "w25mq att ",
            "w25mq ega ",
            "w25mq snd ",
            "w25mq ful ",
            "w25mq rcv ",
            "w25mq nfy ",
            "w25mq tmo ",
            "w25mq inh ",
            "w25mq unl ",
            "w25mq all ",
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
        // Census rides after the last persona mark, strictly
        // after the w25in census print.
        let census = line_idx(&log, "w25mq done: ini=");
        assert!(census > 64890);
        let ino_done = line_idx(&log, "w25in done: ini=");
        assert!(ino_done < census, "w25mq census not after w25in");
    }

    /// The mark semantics decode from in-kernel bookkeeping:
    /// the attr read-back (nonblock flag, shape, empty), both
    /// -EAGAIN edges, PRIORITY-order drain, the one-shot
    /// notification consumed + re-armed, a real ~300ms
    /// CLOCK_REALTIME timeout measured on CLOCK_MONOTONIC,
    /// the fork child's inherited-description reply, and the
    /// unlink retiring the name under live descriptors.
    #[test]
    fn mq_semantics_decode() {
        let log = read_anchor(LOG);
        // att: mq_getsetattr on mqd1 read back fl=2048
        // (O_NONBLOCK), maxmsg 4, msgsize 64, empty.
        let att = line_at(&log, 49915);
        assert_eq!(field(att, "fl="), 2048, "att fl != O_NONBLOCK");
        assert_eq!(field(att, "mx="), 4, "att maxmsg != 4");
        assert_eq!(field(att, "ms="), 64, "att msgsize != 64");
        assert_eq!(field(att, "cur="), 0, "att curmsgs != 0");
        // ega/ful: verbatim -EAGAIN edges (-11).
        assert_eq!(sfield(line_at(&log, 51151), "rc="), -11, "ega rc");
        assert_eq!(sfield(line_at(&log, 53940), "s5="), -11, "ful s5");
        assert_eq!(field(line_at(&log, 53940), "s4="), 0, "ful s4");
        // rcv: drain order is PRIORITY 30,7,5,0 -- not the
        // 5,30,0,7 send order.
        let rcv = line_at(&log, 55577);
        let prios: Vec<u64> = ["p0=", "p1=", "p2=", "p3="]
            .iter()
            .map(|k| field(rcv, k))
            .collect();
        assert_eq!(prios, vec![30, 7, 5, 0], "drain not priority order");
        // nfy: one-shot SIGEV_SIGNAL consumed on delivery,
        // re-arm fires once more.
        let nfy = line_at(&log, 57530);
        assert_eq!(field(nfy, "sg="), 10, "si_signo != SIGUSR1");
        assert_eq!(sfield(nfy, "cd="), -3, "si_code != SI_MESGQ");
        assert_eq!(field(nfy, "f1="), 1, "first fire count != 1");
        assert_eq!(field(nfy, "f2="), 1, "consumed re-send fired");
        assert_eq!(field(nfy, "f3="), 2, "re-arm fire count != 2");
        // tmo: -ETIMEDOUT with a measured ~300ms window.
        let tmo = line_at(&log, 59105);
        assert_eq!(sfield(tmo, "rc="), -110, "tmo rc != -ETIMEDOUT");
        let ms = field(tmo, "ms=");
        assert!((150..5000).contains(&ms), "tmo window {ms}ms");
        // inh: the child's inherited-mqd1 recv + inherited-mqd2
        // reply, reaped exit 7.
        let inh = line_at(&log, 60843);
        assert_eq!(field(inh, "frk="), 46, "fork child pid != 46");
        assert_eq!(field(inh, "xst="), 7, "reaped exit != 7");
        assert_eq!(field(inh, "rp="), 9, "reply prio != 9");
        assert!(inh.contains("cp=K7"), "reply content not K7");
        // unl: name retired under live descriptions; re-open
        // -ENOENT.
        let unl = line_at(&log, 62145);
        assert_eq!(field(unl, "u="), 0, "unlink rc != 0");
        assert_eq!(sfield(unl, "nx="), -2, "re-open != -ENOENT");
        // The `all` aggregate reports every per-stage verdict 1.
        let all = line_at(&log, 64890);
        for k in [
            "opn=", "att=", "ega=", "snd=", "ful=", "rcv=", "nfy=", "tmo=", "inh=", "unl=",
        ] {
            assert_eq!(field(all, k), 1, "all {k} != 1");
        }
    }

    /// The census line is verbatim and its field values equal
    /// each raw mark's count (every stage = 1); the `opn` arm's
    /// `opn fail` exclusion is what its field counts.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let done = line_at(&log, 109480);
        assert!(done.contains("w25mq done:"), "census line missing");
        for (name, stage) in [
            ("ini=", "w25mq init "),
            ("att=", "w25mq att "),
            ("ega=", "w25mq ega "),
            ("snd=", "w25mq snd "),
            ("ful=", "w25mq ful "),
            ("rcv=", "w25mq rcv "),
            ("nfy=", "w25mq nfy "),
            ("tmo=", "w25mq tmo "),
            ("inh=", "w25mq inh "),
            ("unl=", "w25mq unl "),
            ("all=", "w25mq all "),
        ] {
            assert_eq!(
                field(done, name) as usize,
                log.matches(stage).count(),
                "census {name} != raw count of {stage}"
            );
        }
        // opn's field equals the stage marks minus fail marks.
        let opn_count = log.matches("w25mq opn ").count() - log.matches("w25mq opn fail").count();
        assert_eq!(
            field(done, "opn=") as usize,
            opn_count,
            "census opn != counted marks"
        );
    }

    /// The persona + door are the real syscall path: every
    /// mark's emitter literal in the committed source, the
    /// x86_64 syscall numbers and mqueue/signal constants, the
    /// ABI mirrors, and the deterministic pack.
    #[test]
    fn emitters_and_abi_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mq_open(\"w25mq\"",
            "O_RDWR | W25_O_CREAT | W25_O_EXCL | O_NONBLOCK",
            "w25_mq_open(\"w25mq\", O_RDWR, 0, 0)",
            "w25_mq_getsetattr((int)mqd1, 0, &oattr)",
            "w25_mq_timedsend((int)mqd1",
            "w25_mq_timedreceive((int)mqd1",
            "w25_mq_timedreceive((int)mqd2",
            "w25_mq_notify((int)mqd1, &sev)",
            "w25_mq_unlink(\"w25mq\")",
            "w25_rt_sigaction(W25_SIGUSR1, act, 0)",
            "w25_fork()",
            "w25_wait4(pid, &ws, 0)",
            "w25_exit_group(7)",
            "mq_sev_signal(&sev, W25_SIGUSR1, 0x5157)",
            "ok_tmo = r == -W25_ETIMEDOUT && ms >= 150 && ms < 5000",
            "veridian-ldd guest: w25mq init pid=",
            "veridian-ldd guest: w25mq opn a=",
            "veridian-ldd guest: w25mq opn fail",
            "veridian-ldd guest: w25mq att rc=",
            "veridian-ldd guest: w25mq ega rc=",
            "veridian-ldd guest: w25mq snd r0=",
            "veridian-ldd guest: w25mq ful s4=",
            "veridian-ldd guest: w25mq rcv p0=",
            "veridian-ldd guest: w25mq nfy rc=",
            "veridian-ldd guest: w25mq tmo rc=",
            "veridian-ldd guest: w25mq inh frk=",
            "veridian-ldd guest: w25mq unl u=",
            "veridian-ldd guest: w25mq all opn=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        // x86_64 syscall table: mq_open 240, mq_unlink 241,
        // mq_timedsend 242, mq_timedreceive 243, mq_notify 244,
        // mq_getsetattr 245, clock_gettime 228, rt_sigaction 13,
        // rt_sigreturn 15 -- re-checked against the table.
        for needle in [
            "W25_SYS_mq_open        240",
            "W25_SYS_mq_unlink      241",
            "W25_SYS_mq_timedsend   242",
            "W25_SYS_mq_timedreceive 243",
            "W25_SYS_mq_notify      244",
            "W25_SYS_mq_getsetattr  245",
            "W25_SYS_clock_gettime  228",
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigreturn   15",
            "W25_O_CREAT      00000100",
            "W25_O_EXCL       00000200",
            "W25_EAGAIN       11",
            "W25_ENOENT       2",
            "W25_ETIMEDOUT    110",
            "W25_CLOCK_REALTIME  0",
            "W25_CLOCK_MONOTONIC 1",
            "W25_SIGEV_SIGNAL 0",
            "W25_SIGUSR1      10",
            "W25_SI_MESGQ     (-3)",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "struct w25_mq_attr",
            "long mq_reserved[4];",
            "struct w25_sigevent",
            "unsigned long w[8];",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door keeps riding the raw-syscall layer
        // (fork/wait4/exit_group/getpid for the fork leg).
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
            "W25_SYS_getpid     39",
            "w25_com1_raw",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-mq-initramfs.sh",
            "w25-mq-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The `opn` stage is the only abort-capable one: its fail
    /// mark emits only inside the failure branch, and the
    /// census exclusion exists at BOTH scan sites. (The
    /// unconditional counted emit is the defect -- F-1.)
    #[test]
    fn abort_mark_exclusion_shape() {
        let init = read_anchor(INIT_C);
        // `w25mq opn fail` is emitted inside `if (!ok_opn)`
        // followed by park() -- the only abort path.
        let fail = line_idx(&init, "w25mq opn fail");
        let park_after = init
            .lines()
            .enumerate()
            .skip(fail)
            .take(4)
            .filter(|(_, l)| l.contains("park()"))
            .map(|(i, _)| i)
            .last()
            .expect("opn fail does not park");
        assert!(park_after > fail);
        // No other stage carries a fail mark: `w25mq * fail`
        // marks exist only for opn.
        for line in init.lines() {
            if line.contains("w25mq ") && line.contains(" fail") {
                assert!(line.contains("opn fail"), "other fail mark: {line}");
            }
        }
        // The census exclusion exists at both sites (the leg
        // reuses `opn fail` on other lanes' arms, so pin the
        // w25mq arm's adjacent guard line, not a count).
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let mut arms = 0;
        for (i, l) in lines.iter().enumerate() {
            if l.contains("\"w25mq opn \"") {
                arms += 1;
                assert!(
                    lines[i + 1].contains("opn fail"),
                    "w25mq opn arm at :{} lacks the fail exclusion",
                    i + 1
                );
            }
        }
        assert_eq!(arms, 2, "opn arm not at both scan sites");
    }

    /// The census machinery: twelve counters, both scan sites
    /// (THR-fed arm + tail-flush mirror), one `w25mq done`
    /// print ordered after the w25in block.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25mq_ini += 1",
            "w25mq_opn += 1",
            "w25mq_att += 1",
            "w25mq_ega += 1",
            "w25mq_snd += 1",
            "w25mq_ful += 1",
            "w25mq_rcv += 1",
            "w25mq_nfy += 1",
            "w25mq_tmo += 1",
            "w25mq_inh += 1",
            "w25mq_unl += 1",
            "w25mq_all += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        for decl in [
            "let mut w25mq_ini",
            "let mut w25mq_opn",
            "let mut w25mq_att",
            "let mut w25mq_ega",
            "let mut w25mq_snd",
            "let mut w25mq_ful",
            "let mut w25mq_rcv",
            "let mut w25mq_nfy",
            "let mut w25mq_tmo",
            "let mut w25mq_inh",
            "let mut w25mq_unl",
            "let mut w25mq_all",
        ] {
            assert!(leg.contains(decl), "counter decl missing: {decl}");
        }
        assert!(leg.contains("w25mq done: ini="), "census print missing");
        // decl order: w25mq counters decl'd after w25in; the
        // done print sits after the w25in block in source AND
        // on the wire.
        assert!(
            line_idx(&leg, "let mut w25in_ini") < line_idx(&leg, "let mut w25mq_ini"),
            "w25mq decls not after w25in block"
        );
        assert!(
            line_idx(&leg, "w25in done: ini=") < line_idx(&leg, "w25mq done: ini="),
            "w25mq done print not after w25in block"
        );
        // The w25mq/w25qz prefixes collide with no other census
        // (collision-checked at authoring): no other counter
        // uses either stem.
        assert_eq!(leg.matches("w25qz").count(), 0, "w25qz used by leg");
        assert_eq!(
            leg.matches("\"w25mq ").count(),
            24,
            "w25mq needle count != 24 (12 arms x 2 sites)"
        );
    }

    /// The fork leg's serialization is real: the child emits
    /// nothing on the wire -- its verdict rides the queue
    /// itself as the "K7"@9 reply; every w25mq line in the
    /// carrier is a parent emit or the census.
    #[test]
    fn fork_child_silent_on_wire() {
        let init = read_anchor(INIT_C);
        // The pre-fork "P"@7 queues before w25_fork; the child
        // branch receives on inherited mqd1 and replies on
        // inherited mqd2, then exit_group(7) -- no emit calls
        // inside the child block.
        assert!(
            line_idx(&init, "\"P\", 1, 7, 0") < line_idx(&init, "w25_fork()"),
            "pre-fork P not queued before fork"
        );
        let fork_at = line_idx(&init, "if (pid == 0) {");
        let exit_at = line_idx(&init, "w25_exit_group(7)");
        for (i, line) in init.lines().enumerate() {
            if i > fork_at && i < exit_at {
                assert!(
                    !line.contains("w25_ln_str") && !line.contains("w25_mark"),
                    "child emits on the wire: {line}"
                );
            }
        }
        // Wire-level: exactly 13 lines carry `w25mq` -- the 12
        // marks (init..unl + all) + the census print. No child
        // marks exist.
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().filter(|l| l.contains("w25mq")).count(),
            13,
            "extra w25mq lines on the wire"
        );
    }

    /// The merge's first-parent delta is exactly the declared
    /// surfaces -- zero production bytes (the sibling pin
    /// edits are the integrator's stage_span heal class;
    /// init/src/loader.rs is the sanctioned band literal).
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "1c243ad57^1", "1c243ad57", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_POSIX_MQ.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-posix-mq.cmd.txt",
            "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_posix_mq.rs",
            "tools/linux-guest/pack-w25-mq-initramfs.sh",
            "tools/linux-guest/src/w25-mq-init.c",
            "tools/linux-guest/src/w25-mq-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let heal = [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs",
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs",
            "kernel/tests/r01a-host/src/r_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_w25_inotify.rs",
            "kernel/tests/r01a-host/src/r_w25_pthread.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs",
        ];
        for f in names.lines() {
            assert!(
                sanctioned.contains(&f) || heal.contains(&f),
                "unsanctioned file in merge window: {f}"
            );
        }
        // The only init/ change is the band literal + the
        // provenance comment appended on the same line.
        let loader_diff = git_out(&[
            "diff",
            "1c243ad57^1",
            "1c243ad57",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4037"));
        assert!(loader_diff.contains("+            limit: 4038"));
        assert!(loader_diff.contains("Re-aim (integrator, w25-posix-mq union)"));
    }

    /// The persona rebuilds byte-identically: the sidecar's
    /// recorded artifact hashes match the committed pack
    /// machinery's output (re-verified this lane: gcc
    /// -static -nostdlib -Os build + newc pack produce init
    /// `0b0071cf..` / initramfs `d78469df..`).
    #[test]
    fn persona_reproduces_from_committed_source() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "0b0071cf4fcb61f441a592da576ce3c5abb8124c5123e7923e4ba3eee822910c",
            "d78469df8e34e05696a0d7676340e7779dfb42fc7f6ef158c35d8306f1a14f6d",
        ] {
            assert!(side.contains(needle), "sidecar missing artifact hash");
        }
        // The pack script is the deterministic newc writer.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("070701"));
        assert!(pack.contains("-Os -Wall -Wextra"));
        assert!(pack.contains("w25-mq-init.c"));
    }

    /// The stage_span re-aim is honest at the merge tip: the
    /// union measure recorded verbatim AND the lane's own
    /// superseded measure still named in the same chain.
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (integrator, w25-posix-mq union)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
            "Re-aim (w25-posix-mq union, FEATURED re-measure)",
            "132 PT_LOAD pages (107+14+11)",
            "demand 149",
            "lane measure recorded verbatim against its own tip",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1399): limit: 4043->limit: 4096, 3888..4041->3840..4096, limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert_eq!(
            loader.matches("limit: 4096").count(),
            1,
            "live limit row census != 1"
        );
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-posix-mq",
            "RUNNER",
            "run-w3-linux-guest-r2.sh",
            "VERDICT",
            "2b1cbd538",
            "359e9880790b70c0f1144c971e9cfbd3861d125919979c5969f9a6c56e4474d4",
            "pack-w25-mq-initramfs.sh",
            "--linux-guest-carrier",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in [46628, 48049, 57530, 64890, 109480] {
            assert!(
                side.contains(&n.to_string()),
                "sidecar missing line cite {n}"
            );
        }
    }

    /// The TRACK-U impl row is present with verbatim quotes
    /// and its test count matches the impl pin.
    #[test]
    fn tracku_row_totals_match() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-posix-mq |"))
            .expect("impl tracker row");
        for needle in ["rc=-11", "rc=-110", "cp=K7", "w25mq done:", "w25mq all"] {
            assert!(row.contains(needle), "tracker row missing {needle}");
        }
        // The pin's eight #[test]s match the row's count.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
        assert!(row.contains("8 tests"), "tracker row test count");
        // The loader census cell held 5_260 with the lane's
        // recount recorded on the comment.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_260"));
        assert!(lib.contains("Re-aim (w25-posix-mq): arm holds 5_260"));
    }

    /// Negative space: zero w25mq fail marks, zero vec=0xd,
    /// the vec=0xe class confined to the boot window + w17
    /// host bookkeeping, the teardown line is last, no
    /// panic/oops/BUG: (the 3 "BUG" substring hits are
    /// `[TIMER DEBUG]` lines only).
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        // Zero persona fail marks on the wire.
        for mark in [
            "w25mq init fail",
            "w25mq opn fail",
            "w25mq att fail",
            "w25mq ega fail",
            "w25mq snd fail",
            "w25mq ful fail",
            "w25mq rcv fail",
            "w25mq nfy fail",
            "w25mq tmo fail",
            "w25mq inh fail",
            "w25mq unl fail",
            "w25mq all fail",
        ] {
            assert_eq!(log.matches(mark).count(), 0, "fail mark: {mark}");
        }
        assert_eq!(log.matches("vec=0xd").count(), 0, "vec=0xd present");
        // vec=0xe records are the w17 boot-window class -- the
        // only hits past the persona's init mark are `[HYP] w17`
        // host bookkeeping, never guest vec=0xe faults.
        for (i, line) in log.lines().enumerate() {
            if line.contains("vec=0xe") {
                assert!(
                    i < 46628 || line.contains("[HYP]"),
                    "guest vec=0xe past boot window: {}",
                    i + 1
                );
            }
        }
        for bad in ["panic", "Oops", "BUG:"] {
            assert_eq!(log.matches(bad).count(), 0, "panic-ish mark: {bad}");
        }
        for line in log.lines() {
            if line.contains("BUG") {
                assert!(line.contains("[TIMER DEBUG]"), "BUG hit: {line}");
            }
        }
        // Teardown is the last line.
        let last = log.trim_end().lines().next_back().unwrap_or("");
        assert!(last.contains("teardown via SYS_PROCESS_EXIT"));
    }

    /// The foreign staged feeds are disclosed and inert: the
    /// sibling lanes' staged-script machinery fired inside
    /// this run and the persona never read the console.
    #[test]
    fn foreign_staged_feeds_inert() {
        let log = read_anchor(LOG);
        assert!(line_at(&log, 9508).contains("w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 107407).contains("w25fp fed gen=0 @exits=18165"));
        assert!(line_at(&log, 109470).contains("w25fp done: img=0 gen=0 stq=250"));
        assert!(line_at(&log, 109471).contains("w25fm done: img=0 gen=0 stq=14"));
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("FOREIGN STAGED FEEDS"), "disclosure missing");
        // The persona opens /dev/ttyS0 only for the ECHO-off
        // ioctl -- never a read.
        let init = read_anchor(INIT_C);
        assert!(init.contains("/dev/ttyS0"));
        assert!(init.contains("ECHO") || init.contains("ECHOMASK"));
        assert!(!init.contains("w25_read("), "persona reads the console");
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
                .any(|l| l.starts_with("| w25-posix-mq-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_posix_mq\"",
            "\"| w25-posix-mq-rev |\"",
            "pub mod r_rev_w25_posix_mq;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-posix-mq"), 1);
        assert_eq!(rows_idx("w25-posix-mq-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-posix-mq/**/*.log",
            "!kernel/logs/rev-w25-posix-mq/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_posix_mq;"));
        assert!(successor_admits("| w25-posix-mq-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25MQ-REV-1 (m): the `opn` stage mark emits
    /// unconditionally BEFORE the abort check, so an aborted
    /// open still counts opn=1 -- the `opn fail` exclusion only
    /// excludes the fail line, falsifying the doc's "an abort
    /// mark can never count as its stage". The lane's own
    /// recorded first run (`/w25mq` -> `opn a=-13`) is exactly
    /// a counted abort mark. FIXED: the counted emit sits
    /// behind the abort check or the doc re-scopes the claim.
    #[test]
    fn defect_m_w25mq_rev1_abort_counts_stage() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        // Re-anchors: the unconditional emit + the abort check
        // ordering is the defect evidence itself; keep both
        // pinned so the pin can't drift green by code motion.
        let opn_emit = line_idx(&init, "veridian-ldd guest: w25mq opn a=");
        let opn_fail = line_idx(&init, "w25mq opn fail");
        let leg = read_anchor(LEG_RS);
        // The census arm excludes only the FAIL line -- the
        // counted stage mark rides the wire regardless.
        assert!(leg.contains("\"w25mq opn \""));
        assert!(leg.contains("opn fail"));
        // FIXED when the counted emit sits behind the abort
        // check (an aborted open emits only the fail mark) OR
        // the doc drops the never-count claim.
        let code_fixed = opn_emit > opn_fail;
        let doc_fixed =
            !doc.contains("never count as its stage") && !doc.contains("abort mark can");
        assert!(
            code_fixed || doc_fixed,
            "an aborted open still counts its stage mark"
        );
    }

    /// F-W25MQ-REV-2 (m): this merge's heal re-aimed
    /// `r_audit_merge32.rs::defect_m_am32_1`'s stale-side
    /// needle to the LIVE literal -- the discharged pin now
    /// asserts `matches("limit: 4043") == 1` AND
    /// `!contains("limit: 4043")`, unsatisfiable by
    /// construction (the contradiction was authored at
    /// bee942bca and re-authored here; the honest stale-side
    /// literal at this cut is 4037). FIXED: the stale needle
    /// names a superseded literal -- at this tip, 4037.
    #[test]
    fn defect_m_w25mq_rev2_am32_stale_needle_is_live() {
        let audit = read_anchor(AUDIT32);
        let loader = read_anchor(LOADER_RS);
        // Re-anchors: the pin + the live row exist.
        assert!(audit.contains("defect_m_am32_1_loader_marker_orphan"));
        assert!(audit.contains("matches(\"limit: 4096\")")); /* heal (w25-heal-mechanical, AMBIENT_RED L1398): limit: 4043->limit: 4096, limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert_eq!(loader.matches("limit: 4096").count(), 1);
        // FIXED: the stale-side needle tracks the last-merged
        // literal (4037 at this cut), not the live one -- or
        // the contradictory needle is gone entirely.
        let buggy = audit.contains("!loader.contains(\"limit: 4038\")");
        assert!(
            !buggy,
            "m-AM32-1 stale-side needle still names the live literal"
        );
    }

    /// F-W25MQ-REV-3 (n): the TRACK-U impl row says the
    /// persona "mints `/w25mq`" -- the code opens the bare
    /// key `w25mq`; the '/' form provably -EACCES under this
    /// kernel per the lane's own first-run record. FIXED: the
    /// row names the bare key.
    #[test]
    fn defect_n_w25mq_rev3_tracku_minted_name() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-posix-mq |"))
            .expect("impl tracker row");
        let init = read_anchor(INIT_C);
        // Re-anchors: the row exists and the code mints the
        // bare key.
        assert!(init.contains("w25_mq_open(\"w25mq\""));
        // FIXED: the row no longer claims the '/' name.
        assert!(
            !row.contains("mints `/w25mq`"),
            "TRACK-U row still mints `/w25mq`"
        );
    }

    /// F-W25MQ-REV-4 (n): the sidecar attributes the hush
    /// mark's garble to interleave "before printk-mute
    /// landed" -- the mark's own `rc=1` says the mute write
    /// succeeded, and the garble persists into the NEXT mark
    /// (`ver1idian-ldd` at :44359). The loss is post-mute
    /// host-side print interleave. FIXED: corrected or
    /// dropped.
    #[test]
    fn defect_n_w25mq_rev4_mute_mark_attribution() {
        let side = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchors: the garbled mute mark + the persisting
        // garble exist in the carrier order recorded.
        assert!(log.contains("prhintk-omute"), "mute mark missing");
        assert!(log.contains("rc=1w"), "mute rc shred missing");
        assert!(log.contains("ver1idian"), "echo-off shred missing");
        assert!(
            line_idx(&log, "prhintk-omute") < line_idx(&log, "ver1idian"),
            "mute mark no longer precedes the echo-off shred"
        );
        // FIXED: the inverted causality is gone.
        assert!(
            !side.contains("before printk-mute landed"),
            "sidecar still attributes the garble to a pre-mute era"
        );
    }

    /// F-W25MQ-REV-5 (n): init.c's header + stage comments
    /// claim mq_getsetattr "reports the creation shape on
    /// both" with "flags differ by description" -- the code
    /// calls it on mqd1 only; mqd2's blocking shape is never
    /// read. FIXED: the comments scope to mqd1 or mqd2 is
    /// actually read.
    #[test]
    fn defect_n_w25mq_rev5_getattr_both_claim() {
        let init = read_anchor(INIT_C);
        // Re-anchors: the single getsetattr call on mqd1 and
        // the comments exist.
        assert!(init.contains("w25_mq_getsetattr((int)mqd1, 0, &oattr)"));
        // FIXED: either a read on mqd2 exists or the "both
        // descriptions" / "flags differ" claims are gone.
        let mqd2_read = init.contains("w25_mq_getsetattr((int)mqd2");
        let comments_fixed = !init.contains("shape on both") && !init.contains("flags differ by");
        assert!(
            mqd2_read || comments_fixed,
            "getattr comments still claim both descriptions"
        );
    }

    /// F-W25MQ-REV-6 (n): the `w25mq nfy rc=` field prints
    /// `n0` -- the rt_sigaction return; the mq_notify rc lands
    /// in `r` and is never printed, so a failed mq_notify would
    /// still show `rc=0`. FIXED: the mark's rc field reports
    /// the notify call (or the sigaction rc is relabeled).
    #[test]
    fn defect_n_w25mq_rev6_nfy_rc_mislabel() {
        let init = read_anchor(INIT_C);
        // Re-anchors: both calls exist and n0 captures the
        // sigaction rc.
        assert!(init.contains("r = w25_rt_sigaction(W25_SIGUSR1, act, 0);"));
        assert!(init.contains("n0 = r;"));
        assert!(init.contains("r = w25_mq_notify((int)mqd1, &sev);"));
        // FIXED: the `rc=` field's printed value is no longer
        // n0.
        let rc_emit = line_idx(&init, "w25mq nfy rc=");
        let prints_n0 = init
            .lines()
            .skip(rc_emit)
            .take(4)
            .any(|l| l.contains("mq_ln_long(&ln, n0)"));
        assert!(!prints_n0, "nfy rc= still prints the sigaction rc");
    }

    /// F-W25MQ-REV-7 (n): this merge's demand-literal bumps
    /// left two inconsistent union records on the healed pin
    /// files -- `r_rev_w25_sysv_shm.rs` :32 pairs `limit:
    /// 4037` with demand 150 (its union was 149) and
    /// `r_audit_merge32.rs` :651 records the w25-inotify
    /// union as "demand 150 = 131 PT_LOAD" (131 PT_LOAD is
    /// demand 148). FIXED: the historical-union comments
    /// stop tracking the live demand.
    #[test]
    fn defect_n_w25mq_rev7_heal_comment_arithmetic() {
        let rev = read_anchor(REV_SYSV);
        let audit = read_anchor(AUDIT32);
        // Re-anchors: the comment sites exist.
        assert!(rev.contains("union `limit: 4037`"));
        assert!(audit.contains("131 PT_LOAD"));
        // FIXED: the inconsistent pairings are gone.
        assert!(
            !rev.contains("`limit: 4037`, demand 150"),
            "rev-sysv-shm comment still pairs 4037 with demand 150"
        );
        assert!(
            !audit.contains("demand 150 = 131 PT_LOAD"),
            "audit32 comment still pairs 131 PT_LOAD with demand 150"
        );
    }
}
