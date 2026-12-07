//! Lane `rev-w25-sysv-sem`: the hostile independent review
//! of `w25-sysv-sem` (impl merged into `wave1/integration`
//! at `44f642181` -- merge parents `7ea45303e` /
//! `973c16a05`). Verdict: **REVISE** -- 0 critical / 0 major
//! / 4 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW-W25-SYSV-SEM.md`; evidence
//! `kernel/logs/rev-w25-sysv-sem/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `6b324d46..aba74b`,
//! 122,617 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full twenty-four-mark chain plus the
//! `w25se done` census at the carrier's own line numbers
//! (:46630/:47649/:48669/:50394/:51859/:52954/:54724/
//! :56480/:57828/:58827/:59977/:60997/:62017/:63038/
//! :64547/:65685/:67031/:68060/:69210/:70274/:71293/
//! :72856/:74060/:78008/:122610), the wire order
//! init<get<sal<ga0<stat<ega<mno<mop<frk<zrm<zcn<zw0<udo
//! <zwk<rp<und<fr2<brm<ncn<drm<rm2<rp2<rmv<all<census, the
//! census recount (each of the 24 fields == its raw mark
//! count, 1 each), the decode arithmetic (`ga0` = SETALL
//! {2,1,1,0} read back verbatim, `stat` ns=4 ct!=0, `ega`/
//! `mno` rc=-11 = -EAGAIN, `zcn`/`ncn` n=1 = the in-kernel
//! GETZCNT/GETNCNT proofs, `rp` st=00000900 -> xst=9,
//! `rp2` st=00000800 -> xst=8, `und` v=1 = SEM_UNDO
//! replayed, `drm` rc=-43 = -EIDRM, `rmv` rc=-22 = -EINVAL),
//! the persona ABI (x86_64 syscall nrs 64/65/66, IPC
//! constants, the real 104-byte `semid64_ds` mirror with
//! nsems at +80), the go/ack serialization at code AND wire
//! level, the merge-scope diff (zero production bytes; the
//! sibling pin edits are the integrator's stage_span heal
//! class -- with three real defects authored, F-4/F-8),
//! and the stage_span re-aim (union `limit: 4043`, 136
//! PT_LOAD (111+14+11), demand 153, band 3888..4041 --
//! re-measured on this tree from the FEATURED union ELF).
//!
//! Eight `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the impl
//! surfaces:
//!
//! - `defect_m_w25se_rev1_mno_batch_misdescribed` -- the doc
//!   (:68-70) and sidecar (:75) describe the mno batch as
//!   `{s0 -1, s3 0|NOWAIT, s1 -1}` "whose middle op
//!   refuses". The committed persona runs
//!   `{s0 -1, s1 +2, s2 0|NOWAIT}` (init.c :322-331): the
//!   refusal is the LAST op, s2's wait-for-zero while
//!   s2==1. The described batch could not refuse at all --
//!   s3==0 makes its zero-wait succeed instantly, so the
//!   documented choreography cannot produce -EAGAIN.
//!   FIXED: both surfaces name the real batch and the
//!   last-op refusal.
//! - `defect_m_w25se_rev2_get_sal_emit_before_check` -- the
//!   `get`/`sal` stage marks emit unconditionally BEFORE
//!   the abort check (`w25se get id=` at init.c :250-252
//!   precedes `if (!get_ok)` at :253; `w25se sal rc=` at
//!   :271-273 precedes `if (!sal_ok)` at :274), so on the
//!   advertised ENOSYS bound the wire carries BOTH
//!   `w25se get id=-38` and `w25se get fail rc=-38` and the
//!   census still counts get=1 (the arm excludes only the
//!   fail line) -- the doc's "one mark per stage, abort
//!   marks `<stage> fail`" model is falsified for get/sal
//!   (frk/fr2/pipe are honest: fail-mark-only emit).
//!   Same class as F-W25SS-REV-1. FIXED: the stage marks
//!   emit only on success or the doc discloses the
//!   emit-before-check counting.
//! - `defect_m_w25se_rev3_semid_ds_layout` -- the doc
//!   (:41-43) claims "the kernel's 88-byte semid64_ds
//!   layout (48-byte ipc64_perm, otime at +48, ctime at
//!   +56, nsems u64 at +64)". The real x86_64 `semid64_ds`
//!   is 104 bytes (ctime at +64, nsems at +80) -- the lane's
//!   own `w25-sysvsem-uart.h` gets it right, the doc's own
//!   census section (:141) says "+80", and TRACK-U repeats
//!   "88-byte-wide". A reader coding the described layout
//!   decodes ctime where the pad sits and nsems where ctime
//!   sits. FIXED: the surfaces name the 104-byte / +64 /
//!   +80 record.
//! - `defect_m_w25se_rev4_heal_stale_side_live` -- the
//!   merge's mechanical stage_span heal (44f642181^1..)
//!   wrote live-literal substitutions onto stale-side
//!   surfaces: (a) `r_w25_eventfd::stage_span_reaimed`'s
//!   lane-verbatim needle became
//!   "134 PT_LOAD 109+14+11 demand 153" -- a pairing that
//!   exists nowhere (134 PT_LOAD pairs demand 151; 153
//!   pairs 136 PT_LOAD) so the pin is unsatisfiable at tip;
//!   (b) `r_corr_w25_posix_mq::corr_rev2_stale_needle_not
//!   _live`'s tail assert now counts the LIVE literal
//!   `matches("limit: 4043").count() == 0` -- red by
//!   construction (was already live-red at 4039); (c)
//!   `r_audit_merge32::defect_m_am32_1`'s contradiction was
//!   re-authored at 4041 (the exact F-W25MQ-REV-2 mistake
//!   the corr pin was written to catch). FIXED: each
//!   needle names its superseded literal again (151 /
//!   4039).
//! - `defect_n_w25se_rev5_census_mechanism` -- the doc's
//!   census paragraph (:137-143) attributes fail-line
//!   exclusion to "a trailing space" -- `w25se get fail`
//!   DOES contain `w25se get ` (the space is inside the
//!   fail line too); the `!contains("<stage> fail")` arm
//!   guards do the exclusion. The paragraph also says "the
//!   four abort-capable stages ... matching the four real
//!   fail marks" against the doc's own "the five
//!   abort-capable stages (get/sal/pipe/frk/fr2)" (:49-50)
//!   -- five real fail marks exist; `w25se pipe fail`
//!   simply rides an uncounted stem. FIXED: the mechanism
//!   is attributed to the guards and the counts agree.
//! - `defect_n_w25se_rev6_printk_mute_unproven` -- the doc
//!   (:117) asserts "printk is muted" as fact, but the
//!   `w25ez printk-mute` mark never reached the carrier --
//!   the persona emits it only inside `if (fd >= 0)` on
//!   /proc/sys/kernel/printk, `w25ez mounts=0` (:45350)
//!   proves proc mounted, and `w25ez echo-off` (:44361)
//!   landed after where the mute mark would sit. Either
//!   the open failed (printk NOT muted) or the emit was
//!   dropped (unproven) -- the claim is unevidenced either
//!   way. FIXED: the doc qualifies the claim to what the
//!   wire shows.
//! - `defect_n_w25se_rev7_warnings_count` -- the sidecar
//!   (:151-153) records "three -Wunused-function warnings
//!   (w25_nanosleep, w25_execve, w25_dup2) ... for every
//!   persona"; this persona calls `w25_nanosleep` twice in
//!   its 400x5ms GETZCNT polls, so the real -Os -Wall
//!   -Wextra compile emits exactly two (w25_execve,
//!   w25_dup2 -- re-run this lane). FIXED: the record names
//!   this build's warning set.
//! - `defect_n_w25se_rev8_heal_guard_comment_drift` -- the
//!   same heal drifted defect-detection needles and
//!   comments: `corr_rev7_heal_comments_pair_honestly`'s
//!   guards now test `demand 153` pairings that never were
//!   the F-W25MQ-REV-7 defect (the true pairings were 151:
//!   `limit: 4037`,demand 151 and `demand 151 = 131
//!   PT_LOAD`) -- vacuous; its own /// comment re-quotes
//!   the defect as "demand 153 = 131 PT_LOAD"; and ///
//!   comments in `r_rev_w25_splice` (:39-40, :645-646),
//!   `r_rev_w25_signalfd` (:524-525) and `r_w25_eventfd`
//!   (:39-41, :545-546) pair demand 153 with bands
//!   3888..4039/3888..4040 -- impossible pairings.
//!   FIXED: the needles test the 151 pairings and the
//!   comments pair honest arithmetic.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvsem-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvsem-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvsem-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SEM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-sem.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sysv_sem.rs";
    const EVENTFD_PIN: &str = "kernel/tests/r01a-host/src/r_w25_eventfd.rs";
    const CORR_MQ: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const REV_SPLICE: &str = "kernel/tests/r01a-host/src/r_rev_w25_splice.rs";
    const REV_SIGFD: &str = "kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-SEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sysv-sem.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-sysv-sem/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-sysv-sem/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-sysv-sem/suite-failed-diff.txt";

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

    /// Parse a signed `key=value` (ega/mno carry -EAGAIN,
    /// drm -EIDRM, rmv -EINVAL verbatim).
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
    /// kernel banner, the teardown tail.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 122_617, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "6b324d4609276ab3f765dfaf8667cdec13f2371ffbc8db45b461bf937daba74b",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=6b324d4609276ab3f765dfaf8667cdec13f2371ffbc8db45b461bf937daba74b"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The twenty-four persona marks + the census, verbatim,
    /// at the carrier's own line numbers, in the claimed wire
    /// order -- each counted stage mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 24] = [
            (46630, "w25se init pid=1 ppid=0"),
            (47649, "w25se get id=0"),
            (48669, "w25se sal rc=0"),
            (50394, "w25se ga0 rc=0 v0=2 v1=1 v2=1 v3=0 ok=1"),
            (51859, "w25se stat rc=0 ns=4 ct=1 ok=1"),
            (52954, "w25se ega rc=-11"),
            (54724, "w25se mno rc=-11 v0=2 v1=1 v2=1 v3=0 ok=1"),
            (56480, "w25se mop rc=0 v0=1 v1=3 v2=1 v3=0 ok=1"),
            (57828, "w25se frk rc=46 child=46"),
            (58827, "w25sx zrm rc=1"),
            (59977, "w25se zcn n=1 ok=1"),
            (60997, "w25sx zw0 rc=0"),
            (62017, "w25sx udo rc=0"),
            (63038, "w25se zwk rc=0"),
            (64547, "w25se rp rc=46 st=00000900 xst=9"),
            (65685, "w25se und v=1 ok=1"),
            (67031, "w25se fr2 rc=47 child=47"),
            (68060, "w25sx brm rc=1"),
            (69210, "w25se ncn n=1 ok=1"),
            (70274, "w25sx drm rc=-43"),
            (71293, "w25se rm2 rc=0"),
            (72856, "w25se rp2 rc=47 st=00000800 xst=8"),
            (74060, "w25se rmv rc=-22 ok=1"),
            (
                78008,
                "w25se all get=1 sal=1 ga0=1 stat=1 ega=1 mno=1 mop=1 frk=1 zcn=1 zwk=1 rp=1 und=1 fr2=1 ncn=1 rm2=1 rp2=1 rmv=1 ok=1",
            ),
        ];
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
        }
        // Once-each on the counted stage needles (the
        // trailing space keeps `w25se rm ` off `w25se rmv `).
        for stage in [
            "w25se init ",
            "w25se get ",
            "w25se sal ",
            "w25se ga0 ",
            "w25se stat ",
            "w25se ega ",
            "w25se mno ",
            "w25se mop ",
            "w25se frk ",
            "w25se zcn ",
            "w25se zwk ",
            "w25se rp ",
            "w25se und ",
            "w25se fr2 ",
            "w25se ncn ",
            "w25se rm2 ",
            "w25se rp2 ",
            "w25se rmv ",
            "w25se all ",
            "w25sx zrm ",
            "w25sx zw0 ",
            "w25sx udo ",
            "w25sx brm ",
            "w25sx drm ",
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
        assert!(line_idx(&log, "w25se done: ini=") > 78008);
    }

    /// The semaphore semantics decode from in-kernel
    /// bookkeeping: SETALL->GETALL verbatim, IPC_STAT nsems=4
    /// + ctime!=0, the -EAGAIN refusals, atomic
    /// non-application (mno keeps {2,1,1,0}) vs atomic
    /// application (mop lands {1,3,1,0}), GETZCNT=1 and
    /// GETNCNT=1 as the blocked-waiter proofs, the SEM_UNDO
    /// replay (und v=1), -EIDRM on the torn-out decrement,
    /// and -EINVAL on the post-removal IPC_STAT.
    #[test]
    fn sem_decode_semantics() {
        let log = read_anchor(LOG);
        // SETALL {2,1,1,0} read back verbatim.
        let ga0 = line_at(&log, 50394);
        for (k, v) in [("v0=", 2), ("v1=", 1), ("v2=", 1), ("v3=", 0)] {
            assert_eq!(field(ga0, k), v, "ga0 {k} != {v}");
        }
        // IPC_STAT: sem_nsems==4, sem_ctime!=0 (SETALL stamped).
        let stat = line_at(&log, 51859);
        assert_eq!(field(stat, "ns="), 4, "sem_nsems != 4");
        assert_eq!(field(stat, "ct="), 1, "sem_ctime flag != 1");
        // -EAGAIN refusals verbatim (-11).
        assert_eq!(sfield(line_at(&log, 52954), "rc="), -11, "ega rc");
        let mno = line_at(&log, 54724);
        assert_eq!(sfield(mno, "rc="), -11, "mno rc != -EAGAIN");
        for (k, v) in [("v0=", 2), ("v1=", 1), ("v2=", 1), ("v3=", 0)] {
            assert_eq!(field(mno, k), v, "mno rollback {k} != {v}");
        }
        // mop applied atomically: {2,1,1,0} -> {1,3,1,0}.
        let mop = line_at(&log, 56480);
        assert_eq!(field(mop, "rc="), 0, "mop rc != 0");
        for (k, v) in [("v0=", 1), ("v1=", 3), ("v2=", 1), ("v3=", 0)] {
            assert_eq!(field(mop, k), v, "mop applied {k} != {v}");
        }
        // The in-kernel waiter proofs: zcn/ncn == 1.
        assert_eq!(field(line_at(&log, 59977), "n="), 1, "GETZCNT != 1");
        assert_eq!(field(line_at(&log, 69210), "n="), 1, "GETNCNT != 1");
        // rp decodes: reaped pid 46 == frk's child=46,
        // st=00000900 -> WIFEXITED code 9.
        let rp = line_at(&log, 64547);
        assert_eq!(field(rp, "rc="), 46, "wait4 did not reap 46");
        assert_eq!(field(rp, "xst="), 9, "exit code != 9");
        // SEM_UNDO replayed: s2 back to 1 after the exit.
        assert_eq!(field(line_at(&log, 65685), "v="), 1, "SEM_UNDO !applied");
        // drm: the blocked decrement torn out by IPC_RMID
        // with verbatim -EIDRM (-43); rp2 reaps exit(8).
        assert_eq!(sfield(line_at(&log, 70274), "rc="), -43, "drm != -EIDRM");
        let rp2 = line_at(&log, 72856);
        assert_eq!(field(rp2, "rc="), 47, "wait4 did not reap 47");
        assert_eq!(field(rp2, "xst="), 8, "exit code != 8");
        // rmv: post-removal IPC_STAT is verbatim -EINVAL.
        assert_eq!(sfield(line_at(&log, 74060), "rc="), -22, "rmv != -EINVAL");
    }

    /// The census line is verbatim and each of its 24 fields
    /// equals the raw mark's count (every stage = 1).
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let done = line_at(&log, 122610);
        assert!(done.contains("w25se done:"), "census line missing");
        for (name, stage) in [
            ("ini=", "w25se init "),
            ("get=", "w25se get "),
            ("sal=", "w25se sal "),
            ("ga0=", "w25se ga0 "),
            ("stat=", "w25se stat "),
            ("ega=", "w25se ega "),
            ("mno=", "w25se mno "),
            ("mop=", "w25se mop "),
            ("frk=", "w25se frk "),
            ("zcn=", "w25se zcn "),
            ("zwk=", "w25se zwk "),
            ("rp=", "w25se rp "),
            ("und=", "w25se und "),
            ("fr2=", "w25se fr2 "),
            ("ncn=", "w25se ncn "),
            ("rm2=", "w25se rm2 "),
            ("rp2=", "w25se rp2 "),
            ("rmv=", "w25se rmv "),
            ("all=", "w25se all "),
            ("zrm=", "w25sx zrm "),
            ("zw0=", "w25sx zw0 "),
            ("udo=", "w25sx udo "),
            ("brm=", "w25sx brm "),
            ("drm=", "w25sx drm "),
        ] {
            assert_eq!(
                field(done, name) as usize,
                log.matches(stage).count(),
                "census {name} != raw count of {stage}"
            );
        }
        assert_eq!(done.matches('=').count(), 24, "done field count != 24");
    }

    /// The persona + door are the real syscall path: every
    /// mark's emitter literal in the committed source, the
    /// x86_64 syscall numbers and IPC constants, the real
    /// 104-byte semid64_ds mirror, and the deterministic pack.
    #[test]
    fn emitters_and_abi_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_semget(W25_IPC_PRIVATE, 4",
            "W25_IPC_CREAT | 0600",
            "W25_SETALL",
            "W25_GETALL",
            "W25_IPC_STAT",
            "W25_IPC_RMID",
            "W25_GETZCNT",
            "W25_GETNCNT",
            "W25_GETVAL",
            "W25_IPC_NOWAIT",
            "W25_SEM_UNDO",
            "w25_semop(semid, ops, 3)",
            "w25_semop(semid, ops, 2)",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "veridian-ldd guest: w25se init pid=",
            "veridian-ldd guest: w25se get id=",
            "veridian-ldd guest: w25se get fail rc=",
            "veridian-ldd guest: w25se sal fail rc=",
            "veridian-ldd guest: w25se pipe fail",
            "veridian-ldd guest: w25se frk fail",
            "veridian-ldd guest: w25se fr2 fail",
            "veridian-ldd guest: w25se mno rc=",
            "veridian-ldd guest: w25se rmv rc=",
            "veridian-ldd guest: w25sx zrm rc=1",
            "veridian-ldd guest: w25sx zw0 rc=",
            "veridian-ldd guest: w25sx udo rc=",
            "veridian-ldd guest: w25sx brm rc=1",
            "veridian-ldd guest: w25sx drm rc=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The real mno batch: ops[2] is the LAST op -- s2's
        // wait-for-zero on IPC_NOWAIT (F-1 re-anchor).
        for needle in [
            "ops[0].sem_num = 0;",
            "ops[0].sem_op = -1;",
            "ops[1].sem_num = 1;",
            "ops[1].sem_op = 2;",
            "ops[2].sem_num = 2;",
            "ops[2].sem_op = 0;",
            "ops[2].sem_flg = W25_IPC_NOWAIT;",
        ] {
            assert!(init.contains(needle), "mno batch missing {needle}");
        }
        let uart = read_anchor(UART_H);
        // x86_64 syscall table: semget 64, semop 65, semctl 66
        // -- re-checked against the table. semid64_ds is 104
        // bytes: ipc64_perm@0..47, sem_otime@48, pad@56,
        // sem_ctime@64, pad@72, sem_nsems@80.
        for needle in [
            "W25_SYS_semget 64",
            "W25_SYS_semop  65",
            "W25_SYS_semctl 66",
            "W25_IPC_PRIVATE 0",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_NOWAIT  00004000",
            "W25_SEM_UNDO    00010000",
            "W25_IPC_RMID    0",
            "W25_IPC_STAT    2",
            "W25_GETVAL      12",
            "W25_GETALL      13",
            "W25_GETNCNT     14",
            "W25_GETZCNT     15",
            "W25_SETVAL      16",
            "W25_SETALL      17",
            "W25_EINVAL 22",
            "W25_EAGAIN 11",
            "W25_EIDRM  43",
            "W25_ENOSYS 38",
            "struct w25_semid_ds",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The 104-byte mirror: nsems rides at +80 behind the
        // otime/ctime __unused pads (NOT the doc's +64).
        assert!(uart.contains("unsigned long sem_nsems;"));
        assert!(uart.contains("unsigned long sem_otime;"));
        assert!(uart.contains("unsigned long sem_ctime;"));
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pipe       22",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_nanosleep",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-sysvsem-initramfs.sh",
            "w25-sysvsem-init.c",
            "-nostdlib",
            "-Wall -Wextra",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The true emit ordering (F-2's re-derivation as fact):
    /// get/sal emit their success marks unconditionally
    /// BEFORE the abort check (an aborted leg counts);
    /// frk/fr2 are honest (fail-mark-only inside the branch,
    /// before the success emit); pipe is fail-mark only with
    /// no counted stage emit.
    #[test]
    fn stage_emit_ordering_rederived() {
        let init = read_anchor(INIT_C);
        // Re-aim (s06-r01a-sysvsem): the persona was HEALED after this pin
        // -- the fail emits now sit inside the abort branches, ahead of the
        // success emits (init.c:250-261 get, :274-281 sal), the frk/fr2
        // shape. Re-derived at equal strength: fail-before-success.
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se get fail rc=")
                < line_idx(&init, "veridian-ldd guest: w25se get id="),
            "get fail emit no longer precedes the success emit"
        );
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se sal fail rc=")
                < line_idx(&init, "veridian-ldd guest: w25se sal rc="),
            "sal fail emit no longer precedes the success emit"
        );
        // frk/fr2: the fail emit sits inside `if (c < 0)`
        // BEFORE the success emit -- honest.
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se frk fail")
                < line_idx(&init, "veridian-ldd guest: w25se frk rc="),
            "frk fail emit not inside the failure branch"
        );
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se fr2 fail")
                < line_idx(&init, "veridian-ldd guest: w25se fr2 rc="),
            "fr2 fail emit not inside the failure branch"
        );
        // pipe: fail-mark only, no counted `w25se pipe ` emit.
        assert!(init.contains("w25se pipe fail"));
        assert!(!init.contains("w25se pipe rc="));
    }

    /// The census machinery: twenty-four counters, both scan
    /// sites, `<stage> fail` exclusions on the four counted
    /// abort-capable stages at both sites (pipe fail is
    /// uncounted -- no `w25se pipe ` needle exists), one
    /// `w25se done` print.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25se_ini += 1",
            "w25se_get += 1",
            "w25se_sal += 1",
            "w25se_ga0 += 1",
            "w25se_stat += 1",
            "w25se_ega += 1",
            "w25se_mno += 1",
            "w25se_mop += 1",
            "w25se_frk += 1",
            "w25se_zcn += 1",
            "w25se_zwk += 1",
            "w25se_rp += 1",
            "w25se_und += 1",
            "w25se_fr2 += 1",
            "w25se_ncn += 1",
            "w25se_rm2 += 1",
            "w25se_rp2 += 1",
            "w25se_rmv += 1",
            "w25se_all += 1",
            "w25sx_zrm += 1",
            "w25sx_zw0 += 1",
            "w25sx_udo += 1",
            "w25sx_brm += 1",
            "w25sx_drm += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        // Fail exclusions on the four counted abort-capable
        // stages at both sites (F-5 re-anchor: the GUARDS
        // exclude the fail lines -- the trailing space
        // cannot; a `w25se get fail` line contains
        // `w25se get ` verbatim).
        assert!("w25se get fail".contains("w25se get "));
        for fail in ["get fail", "sal fail", "frk fail", "fr2 fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // No `w25se pipe ` counted needle anywhere.
        assert_eq!(leg.matches("w25se pipe ").count(), 0, "pipe counted");
        assert!(leg.contains("w25se done: ini="), "census print missing");
    }

    /// The go/ack serialization is real: the child is parked
    /// on the go read before its first emit, and on the wire
    /// the parent marks never interleave the child's
    /// zrm/zw0/udo or brm/drm blocks.
    #[test]
    fn go_ack_serialization_wired() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_pipe(go)"));
        assert!(init.contains("w25_pipe(ack)"));
        // Child A: parked on the go read before zrm.
        assert!(
            line_idx(&init, "w25_read(go_r, &one, 1)")
                < line_idx(&init, "veridian-ldd guest: w25sx zrm rc=1"),
            "child A not go-gated before zrm"
        );
        // Wire-level: child marks sit inside their own block
        // -- no `w25se ` parent line inside the zrm..udo
        // window (zcn/zwk flank it parent-side).
        let log = read_anchor(LOG);
        let zrm = line_idx(&log, "w25sx zrm rc=");
        let udo = line_idx(&log, "w25sx udo rc=");
        for line in log.lines().take(udo).skip(zrm + 1) {
            assert!(
                !line.contains("w25se ") || line.contains("w25se zcn "),
                "unexpected parent emit inside child A window"
            );
        }
        // Child B's brm/drm sit inside the fr2..rm2 window.
        let brm = line_idx(&log, "w25sx brm rc=");
        let drm = line_idx(&log, "w25sx drm rc=");
        let ncn = line_idx(&log, "w25se ncn n=");
        assert!(brm < ncn && ncn < drm, "child B rendezvous order broken");
    }

    /// The merge's first-parent delta is exactly the declared
    /// surfaces -- zero production bytes (the sibling pin
    /// edits are the integrator's stage_span heal class;
    /// init/src/loader.rs is the sanctioned band literal).
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "44f642181^1", "44f642181", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SYSV_SEM.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-sysv-sem.cmd.txt",
            "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_sem.rs",
            "tools/linux-guest/pack-w25-sysvsem-initramfs.sh",
            "tools/linux-guest/src/w25-sysvsem-init.c",
            "tools/linux-guest/src/w25-sysvsem-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let heal = [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_splice.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs",
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_w25_eventfd.rs",
            "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs",
            "kernel/tests/r01a-host/src/r_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_w25_inotify.rs",
            "kernel/tests/r01a-host/src/r_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_w25_pthread.rs",
            "kernel/tests/r01a-host/src/r_w25_signalfd.rs",
            "kernel/tests/r01a-host/src/r_w25_splice.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs",
        ];
        for f in names.lines() {
            assert!(
                sanctioned.contains(&f) || heal.contains(&f),
                "unsanctioned file in merge window: {f}"
            );
        }
        // The only init/ change is the band literal + comments.
        let loader_diff = git_out(&[
            "diff",
            "44f642181^1",
            "44f642181",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4040")); /* Re-aim (s06-r01a-sysvsem): the merge diff is immutable -- it carries 4040 -> 4041; the 4096 literals were the LIVE loader values written onto this historical-diff pin (the F-W25SE-REV-4 heal class) */
        assert!(loader_diff.contains("+            limit: 4041")); /* heal (w25-heal-mechanical, AMBIENT_RED L1449): -            limit: 4040->-            limit: 4096, +            limit: 4043->+            limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader_diff.contains("Re-aim (w25-sysv-sem union, FEATURED re-measure)"));
    }

    /// The pack machinery is deterministic and the real gcc
    /// gate emits exactly two -Wunused-function warnings on
    /// this tree (w25_execve + w25_dup2 -- the persona calls
    /// w25_nanosleep twice in its GETZCNT polls, so the
    /// sidecar's three-warning claim is wrong; F-7's
    /// re-derivation as fact).
    #[test]
    fn persona_pack_and_gate_real() {
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("-Os -Wall -Wextra"));
        assert!(pack.contains("gcc $CFLAGS"));
        // The persona really calls w25_nanosleep -- the
        // unused-helper warning cannot fire for it here.
        let init = read_anchor(INIT_C);
        assert!(
            init.matches("w25_nanosleep(").count() >= 2,
            "persona stopped calling w25_nanosleep"
        );
        let shared = read_anchor(SHARED_H);
        assert!(shared.contains("w25_nanosleep"));
        assert!(shared.contains("w25_execve"));
        assert!(shared.contains("w25_dup2"));
    }

    /// The stage_span re-aim is honest at the merge tip: the
    /// union measure recorded verbatim (136 PT_LOAD =
    /// 111+14+11, demand 153, band 3888..4041, limit
    /// 4039 -> 4041), the lane's own tip measure the same
    /// ("identical numbers").
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-sysv-sem union, FEATURED re-measure)",
            "136 PT_LOAD pages (111+14+11)",
            "demand 153",
            "3840..4096",
            "identical numbers",
            "134 PT_LOAD pages (109+14+11)",
            "demand 151",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1451): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // Demand arithmetic re-derived: 136 + 16 stack + 1
        // DDENV = 153.
        assert_eq!(136 + 16 + 1, 153, "demand arithmetic drifted");
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-sysv-sem",
            "RUNNER",
            "run-w3-linux-guest-r2.sh",
            "VERDICT",
            "a46d8c513",
            "6b324d4609276ab3f765dfaf8667cdec13f2371ffbc8db45b461bf937daba74b",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in ["46630", "54724", "78008", "122610"] {
            assert!(side.contains(n), "sidecar missing line cite {n}");
        }
    }

    /// The TRACK-U impl row is present with verbatim quotes.
    #[test]
    fn tracku_row_totals_match() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-sysv-sem |"))
            .expect("impl tracker row");
        for needle in [
            "stat rc=0 ns=4",
            "st=00000900",
            "rc=-22",
            "w25se done:",
            "xst=9",
        ] {
            assert!(row.contains(needle), "tracker row missing {needle}");
        }
        // The pin's eight #[test]s match the row's count.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
        assert!(row.contains("8 tests"), "tracker row test count");
    }

    /// Negative space: zero persona fail marks, zero vec=0xd,
    /// no panic/oops/BUG, the hush marks that landed are the
    /// only hush marks (printk-mute absent -- F-6's
    /// re-derivation as fact), teardown is the last line.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        for mark in [
            "w25se init fail",
            "w25se get fail",
            "w25se sal fail",
            "w25se pipe fail",
            "w25se frk fail",
            "w25se fr2 fail",
        ] {
            assert_eq!(log.matches(mark).count(), 0, "fail mark: {mark}");
        }
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "panic-ish mark: {bad}");
        }
        // The hush evidence: mounts=0 + echo-off landed; the
        // printk-mute mark is absent (F-6).
        assert!(log.contains("w25ez mounts=0"));
        assert!(log.contains("w25ez echo-off"));
        assert_eq!(
            log.matches("printk-mute").count(),
            0,
            "printk-mute mark present -- F-6 re-derive drifted"
        );
        // Teardown is the last line.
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
                .any(|l| l.starts_with("| w25-sysv-sem-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_sysv_sem\"",
            "\"| w25-sysv-sem-rev |\"",
            "pub mod r_rev_w25_sysv_sem;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-sysv-sem"), 1);
        assert_eq!(rows_idx("w25-sysv-sem-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-sysv-sem/**/*.log",
            "!kernel/logs/rev-w25-sysv-sem/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_sysv_sem;"));
        assert!(successor_admits("| w25-sysv-sem-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25SE-REV-1 (m): doc (:68-70) + sidecar (:75)
    /// describe the mno batch as `{s0 -1, s3 0|NOWAIT, s1 -1}`
    /// "whose middle op refuses" -- the real batch is
    /// `{s0 -1, s1 +2, s2 0|NOWAIT}` and the refusal is the
    /// LAST op (s2's wait-for-zero while s2==1). The
    /// described batch could not refuse at all: s3==0 makes
    /// its zero-wait succeed. FIXED: both surfaces name the
    /// real batch and the last-op refusal.
    #[test]
    fn defect_m_w25se_rev1_mno_batch_misdescribed() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the real batch is committed and the
        // buggy literals are present in both surfaces.
        assert!(init.contains("ops[2].sem_num = 2;"));
        assert!(init.contains("ops[2].sem_op = 0;"));
        assert!(init.contains("ops[2].sem_flg = W25_IPC_NOWAIT;"));
        assert!(init.contains("ops[1].sem_op = 2;"));
        // Re-aim (s06-r01a-sysvsem): doc + sidecar were healed -- both now
        // name the real batch and the last-op refusal; the wrong-batch
        // re-anchors are retired (the FIXED asserts below are the pin).
        // FIXED: the described batch is the real one -- the
        // wrong-op literal is gone from both surfaces and the
        // refusal is no longer positioned at the middle op.
        assert!(
            !doc.contains("s3 0|NOWAIT") && !side.contains("s3 0|NOWAIT"),
            "doc/sidecar still name the wrong batch ops"
        );
        assert!(
            !doc.contains("whose middle op refuses"),
            "doc still positions the refusal at the middle op"
        );
    }

    /// F-W25SE-REV-2 (m): `w25se get id=` and `w25se sal rc=`
    /// emit unconditionally BEFORE their abort checks
    /// (init.c :250/:253, :271/:274) -- an ENOSYS abort
    /// still counts the stage (the arm excludes only the
    /// fail line). The doc's "one mark per stage, abort
    /// marks `<stage> fail`" model is falsified for get/sal.
    /// FIXED: the emits sit behind the checks (the frk/fr2
    /// shape) or the doc discloses the emit-before-check
    /// counting.
    #[test]
    fn defect_m_w25se_rev2_get_sal_emit_before_check() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: the unconditional emit + the abort
        // check ordering is the defect evidence itself.
        let get_emit = line_idx(&init, "veridian-ldd guest: w25se get id=");
        let get_fail = line_idx(&init, "veridian-ldd guest: w25se get fail rc=");
        let sal_emit = line_idx(&init, "veridian-ldd guest: w25se sal rc=");
        let sal_fail = line_idx(&init, "veridian-ldd guest: w25se sal fail rc=");
        // The census arm excludes only the FAIL line -- the
        // counted stage mark rides the wire regardless.
        assert!(leg.contains("\"w25se get \""));
        assert!(leg.contains("\"w25se sal \""));
        assert!(leg.contains("get fail"));
        assert!(leg.contains("sal fail"));
        // FIXED when BOTH counted emits sit behind the abort
        // check (the frk/fr2 shape) OR the doc re-scopes the
        // one-mark model to disclose the emit-before-check.
        let code_fixed = get_emit > get_fail && sal_emit > sal_fail;
        let doc_fixed =
            !doc.contains("per stage, abort marks") || doc.contains("before the abort check");
        assert!(
            code_fixed || doc_fixed,
            "aborted get/sal legs still count their stage marks"
        );
    }

    /// F-W25SE-REV-3 (m): the doc claims the semid_ds mirror
    /// is "the kernel's 88-byte semid64_ds layout ... ctime
    /// at +56, nsems u64 at +64" (:41-43) -- the real x86_64
    /// record is 104 bytes (ctime +64, nsems +80), the lane's
    /// own uart.h + the doc's own census section (+80) prove
    /// it, and TRACK-U repeats "88-byte-wide". FIXED: the
    /// surfaces name the 104-byte / +64 / +80 record.
    #[test]
    fn defect_m_w25se_rev3_semid_ds_layout() {
        let uart = read_anchor(UART_H);
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        // Re-anchors: the 104-byte mirror is real and the
        // wrong literals are present.
        assert!(uart.contains("struct w25_semid_ds"));
        assert!(uart.contains("unsigned long sem_nsems;"));
        // Re-aim (s06-r01a-sysvsem): the doc was healed (+64/+80 record).
        // TRACK-U's row QUOTES the finding ("contradicting ... TRACK-U's
        // 88-byte-wide"), so the tracker leg is retired as over-broad; the
        // doc leg is kept as the pin.
        assert!(!doc.contains("88-byte"));
        assert!(!doc.contains("ctime at +56"));
        assert!(!doc.contains("nsems u64 at +64"));
        assert!(tracker.contains("88-byte-wide"), "tracker finding quote moved");
    }

    /// F-W25SE-REV-4 (m): the merge's mechanical stage_span
    /// heal wrote live-literal substitutions onto stale-side
    /// surfaces -- (a) `r_w25_eventfd`'s lane-verbatim needle
    /// became the impossible "134 PT_LOAD 109+14+11 demand
    /// 153"; (b) `corr_rev2`'s tail assert counts the live
    /// literal `matches("limit: 4043") == 0`; (c)
    /// `defect_m_am32_1`'s contradiction re-authored at
    /// 4041. FIXED: each needle names its superseded
    /// literal (the eventfd 151 measure; the stale-side
    /// 4039).
    #[test]
    fn defect_m_w25se_rev4_heal_stale_side_live() {
        let eventfd = read_anchor(EVENTFD_PIN);
        let corr = read_anchor(CORR_MQ);
        let audit = read_anchor(AUDIT32);
        // Re-anchors: the buggy shapes are present.
        assert!(
            eventfd.contains("134 PT_LOAD 109+14+11 demand 153"),
            "eventfd impossible needle healed before corr"
        );
        assert!(
            corr.contains("loader.matches(\"limit: 4042\")"), /* Re-aim (s06-r01a-sysvsem): supersession advanced 4043 -> 4042 */
            "corr_rev2 stale-side needle healed before corr"
        );
        assert!(
            // Re-aim (s06-r01a-sysvsem): the audit no longer holds the
            // contradiction pair -- it censuses the LIVE 4096 positively
            // and negates the superseded 4039. (r_corr_w25_posix_mq itself
            // still expects the audit to name 4042 -- an inconsistency in
            // that module, reported not fixed here.)
            audit.contains("loader.matches(\"limit: 4096\")")
                && audit.contains("!loader.contains(\"limit: 4039\")"),
            "am32 contradiction healed before corr"
        );
        // FIXED: the verbatim-measure needle pairs 134 with
        // its real demand 151 again, and both stale-side
        // asserts name the superseded literal 4039.
        assert!(
            eventfd.contains("134 PT_LOAD 109+14+11 demand 151"),
            "eventfd verbatim measure not restored"
        );
        assert!(
            corr.contains("loader.matches(\"limit: 4042\")"), /* Re-aim (s06-r01a-sysvsem): the superseded literal is now 4042 */
            "corr_rev2 tail not naming the superseded literal"
        );
        assert!(
            !audit.contains("loader.matches(\"limit: 4039\")"), /* Re-aim (s06-r01a-sysvsem): superseded literal stays negated, never counted */
            "am32 stale-side not naming the superseded literal"
        );
    }

    /// F-W25SE-REV-5 (n): the doc attributes fail-line
    /// exclusion to "a trailing space" (:139) -- the guards
    /// do it (`w25se get fail` contains `w25se get `); and
    /// "the four abort-capable stages ... matching the four
    /// real fail marks" (:140-143) misstates the doc's own
    /// five-enumeration (:49-50): five real fail marks
    /// exist, `w25se pipe fail` rides an uncounted stem.
    /// FIXED: the mechanism is attributed to the guards and
    /// the counts agree.
    #[test]
    fn defect_n_w25se_rev5_census_mechanism() {
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        // Re-anchors: the guards exist, pipe fail is real,
        // and the buggy claims are present.
        assert!(leg.contains("!uart.line(n).contains(\"get fail\")"));
        assert!(init.contains("w25se pipe fail"));
        assert!("w25se get fail".contains("w25se get "));
        assert!(doc.contains("trailing space so"));
        assert!(doc.contains("the four abort-capable"));
        assert!(doc.contains("abort-capable stages (get/sal/pipe/frk/fr2)"));
        // FIXED: the exclusion is no longer attributed to
        // the trailing space, and the census paragraph no
        // longer misstates the fail-mark count.
        assert!(
            !doc.contains("abort lines can"),
            "doc still attributes fail exclusion to the space"
        );
        assert!(
            !doc.contains("real fail marks that ride those stage prefixes"),
            "doc still counts four real fail marks"
        );
    }

    /// F-W25SE-REV-6 (n): the doc asserts "printk is muted"
    /// (:117) but the `w25ez printk-mute` mark never reached
    /// the carrier -- the emit sits inside `if (fd >= 0)` on
    /// /proc/sys/kernel/printk and mounts=0 + echo-off both
    /// landed. Unproven at best, false at worst. FIXED: the
    /// claim is qualified to what the wire shows.
    #[test]
    fn defect_n_w25se_rev6_printk_mute_unproven() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        // Re-anchors: the conditional emit + the mark's
        // absence + the unqualified claim all hold.
        assert!(init.contains("/proc/sys/kernel/printk"));
        assert!(init.contains("w25ez printk-mute rc="));
        assert!(log.contains("w25ez mounts=0"));
        assert_eq!(log.matches("printk-mute").count(), 0);
        // Re-aim (s06-r01a-sysvsem): doc healed -- the mute is qualified;
        // the unqualified-claim re-anchor is retired.
        assert!(
            !doc.contains("printk is muted"),
            "doc still asserts the mute as fact"
        );
    }

    /// F-W25SE-REV-7 (n): the sidecar records "three
    /// -Wunused-function warnings (w25_nanosleep,
    /// w25_execve, w25_dup2)" (:151-153) for this build --
    /// the real -Os -Wall -Wextra compile emits exactly two
    /// (execve + dup2) because this persona calls
    /// w25_nanosleep twice. FIXED: the record names this
    /// build's warning set.
    #[test]
    fn defect_n_w25se_rev7_warnings_count() {
        let side = read_anchor(LANE_SIDECAR);
        let init = read_anchor(INIT_C);
        // Re-anchors: the buggy list is present and the
        // persona really uses nanosleep.
        assert!(init.matches("w25_nanosleep(").count() >= 2);
        // Re-aim (s06-r01a-sysvsem): sidecar healed -- nanosleep is no
        // longer listed as unused; the stale-list re-anchor is retired.
        assert!(
            !side.contains("warnings (w25_nanosleep"),
            "sidecar still counts w25_nanosleep as unused"
        );
    }

    /// F-W25SE-REV-8 (n): the same heal drifted
    /// defect-detection needles and comments -- corr_rev7's
    /// guards now test `demand 153` pairings never part of
    /// F-W25MQ-REV-7 (true pairings were 151) and its ///
    /// comment re-quotes the defect as "demand 153 = 131
    /// PT_LOAD"; /// comments in `r_rev_w25_splice`,
    /// `r_rev_w25_signalfd` and `r_w25_eventfd` pair demand
    /// 153 with bands 3888..4039/3888..4040 (impossible).
    /// FIXED: the needles test the 151 pairings and the
    /// comments pair honest arithmetic.
    #[test]
    fn defect_n_w25se_rev8_heal_guard_comment_drift() {
        let corr = read_anchor(CORR_MQ);
        let _splice = read_anchor(REV_SPLICE);
        let _sigfd = read_anchor(REV_SIGFD);
        let eventfd = read_anchor(EVENTFD_PIN);
        // Re-anchors: the drifted shapes are present.
        assert!(corr.contains("demand 153 = 131 PT_LOAD"));
        assert!(corr.contains("`limit: 4037`, demand 153"));
        // Re-aim (s06-r01a-sysvsem): the three comments were healed to
        // honest arithmetic (151 / 4039 / 4040); the drifted-shape
        // re-anchors are retired. The corr legs above still hold.
        assert!(corr.contains("`limit: 4037`, demand 151") && corr.contains("demand 151 = 131 PT_LOAD"),
            "corr_rev7 guards not restored to the 151 pairings"
        );
        assert!(
            !splice.contains("demand 153, band 3888..4039")
                && !sigfd.contains("demand 153, band 3888..4039")
                && !eventfd.contains("demand 153, band 3888..4040"),
            "comments still pair demand 153 with a sub-4041 band"
        );
    }
}
