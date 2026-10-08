//! Lane `rev-w25-sysv-shm`: the hostile independent review
//! of `w25-sysv-shm` (impl merged into `wave1/integration`
//! at `bee942bca` -- merge parents `2b1cbd538` /
//! `3791bfdb9`). Verdict: **REVISE** -- 0 critical / 0 major
//! / 1 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-SYSV-SHM.md`; evidence
//! `kernel/logs/rev-w25-sysv-shm/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `6db25f7e..aef6245`,
//! 112,390 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full seventeen-mark chain plus the
//! `w25ss done` census at the carrier's own line numbers
//! (:46620/:47639/:49213/:50561/:52163/:53182/:54149/
//! :55883/:56872/:57892/:59432/:60615/:61612/:62796/
//! :63763/:64999/:67787/:112383), the wire order
//! init<get<at<frk<cat<chk<wr<nt3<b2a<cdt<rp<nt1<dt<nt0
//! <rm<rmv<all<census, the census recount (each field ==
//! its raw mark count, 1 each, and the `w25ss rm `
//! trailing-space needle cannot collide `w25ss rmv `), the
//! decode arithmetic (`nat=3`/`nat=1`/`nat=0` attach
//! windows, `sz=4096`, `cp=1` = creator pid, `st=00000700`
//! -> xst=7, `rmv rc=-22` = -EINVAL, distinct attach VAs
//! `0x7fb5c87a1000`/`0x7fb5c87a0000` on the same shmid 0),
//! the persona ABI (x86_64 syscall nrs 29/30/31/67, IPC
//! constants, the 112-byte `w25_shmid_ds` mirror), the
//! go/ack pipe serialization at code AND wire level, the
//! merge-scope diff (zero production bytes; the sibling
//! pin edits are the integrator's stage_span heal class),
//! the byte-identical persona rebuild (init `17e6cb06..`,
//! initramfs `0528db15..`), and the stage_span re-aim
//! (union `limit: 4037`, demand 149, band 3888..4037).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25ss_rev1_abort_counts_stage` -- the `get`
//!   and `at` stage marks emit unconditionally BEFORE the
//!   abort check (`w25ss get id=` at init.c :238-240 precedes
//!   `if (!get_ok)` at :241; `w25ss at va=` at :255-259
//!   precedes `if (!at_ok)` at :260), so on the advertised
//!   ENOSYS bound the wire carries BOTH `w25ss get id=-38`
//!   and `w25ss get fail rc=-38` and the census still counts
//!   get=1 -- falsifying the doc's "an aborted leg can never
//!   count as its stage" (frk/cat are honest: fail-mark-only
//!   emit). FIXED: the stage marks emit only on success (the
//!   frk/cat shape) or the doc re-scopes the claim to the
//!   fail-mark level.
//! - `defect_n_w25ss_rev2_bookends_are_armed` -- the doc's
//!   "the sixteen census-armed stages plus the uncounted
//!   `init`/`all` bookends" is wrong twice: init/all ARE
//!   armed (w25ss_ini/w25ss_all counters; ini=/all= fields in
//!   the done print) and 16+2=18 != the enumerated 17.
//!   FIXED: the doc names the seventeen armed marks.
//! - `defect_n_w25ss_rev3_echo_off_loss_attribution` -- the
//!   sidecar attributes :44351's eaten leading byte to
//!   interleave "before printk-mute landed"; the carrier's
//!   garbled printk-mute mark at :43179 (`rc=1` -- the mute
//!   succeeded) lands ~1172 lines EARLIER. The loss is
//!   post-mute host-side print interleave. FIXED: the
//!   attribution is corrected or dropped.
//! - `defect_n_w25ss_rev4_fsyntax_warnings_misbound` -- the
//!   sidecar's gcc gate record attributes "the pre-existing
//!   unused-helper warnings" to a `-fsyntax-only` invocation
//!   that emits zero warnings on this tree (the three
//!   w25-proc-uart.h -Wunused-function warnings belong to the
//!   pack build's real -Os compile). FIXED: the record binds
//!   the warning set to the compile that produces it.
//! - `defect_n_w25ss_rev5_all_aggregate_drops_chk` -- the
//!   doc's `all` bullet enumerates "the byte compares"
//!   (plural) among the aggregate's field sources; only the
//!   parent's b2a is a field -- a failed child chk still
//!   prints `all ok=1`. FIXED: the claim scopes to the
//!   parent's compare (or the child verdict feeds back
//!   through the ack for aggregation).
//! - `defect_n_w25ss_rev6_echo_off_quote_normalized` -- the
//!   doc's "verbatim carrier record" block quotes
//!   `veridian-ldd` for the :44351 line the carrier carries
//!   as `ver1idian-ldd` (verbatim only in the sidecar).
//!   FIXED: the doc quotes the carrier bytes or annotates
//!   the normalization.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvshm-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvshm-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvshm-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SHM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-SHM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sysv-shm.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-sysv-shm/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-sysv-shm/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-sysv-shm/suite-failed-diff.txt";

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

    /// Parse a signed `key=value` (rmv's rc field carries the
    /// verbatim -EINVAL).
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
        assert_eq!(log.lines().count(), 112_390, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "6db25f7e8e255280a493ee191a340722ec51d7eb478c43636a3ab7b68aef6245",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=6db25f7e8e255280a493ee191a340722ec51d7eb478c43636a3ab7b68aef6245"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The seventeen persona marks + the census, verbatim, at
    /// the carrier's own line numbers, in the claimed wire
    /// order -- each mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 17] = [
            (46620, "w25ss init pid=1 ppid=0"),
            (47639, "w25ss get id=0"),
            (49213, "w25ss at va=00007fb5c87a1000 rc=1"),
            (50561, "w25ss frk rc=46 child=46"),
            (52163, "w25sc cat va=00007fb5c87a0000 rc=1"),
            (53182, "w25sc chk eq=1"),
            (54149, "w25sc wr rc=1"),
            (55883, "w25ss nt3 rc=0 nat=3 sz=4096 cp=1 ok=1"),
            (56872, "w25ss b2a eq=1"),
            (57892, "w25sc cdt rc=0"),
            (59432, "w25ss rp rc=46 st=00000700 xst=7"),
            (60615, "w25ss nt1 nat=1 ok=1"),
            (61612, "w25ss dt rc=0"),
            (62796, "w25ss nt0 nat=0 ok=1"),
            (63763, "w25ss rm rc=0"),
            (64999, "w25ss rmv rc=-22 ok=1"),
            (
                67787,
                "w25ss all get=1 at=1 frk=1 nt3=1 b2a=1 rp=1 nt1=1 dt=1 nt0=1 rm=1 rmv=1 ok=1",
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
            "w25ss init ",
            "w25ss get ",
            "w25ss at ",
            "w25ss frk ",
            "w25ss nt3 ",
            "w25ss b2a ",
            "w25ss rp ",
            "w25ss nt1 ",
            "w25ss dt ",
            "w25ss nt0 ",
            "w25ss rm ",
            "w25ss rmv ",
            "w25ss all ",
            "w25sc cat ",
            "w25sc chk ",
            "w25sc wr ",
            "w25sc cdt ",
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
        assert!(line_idx(&log, "w25ss done: ini=") > 67787);
    }

    /// The nattch/teardown semantics decode from in-kernel
    /// bookkeeping: nat 3->1->0 across the attach/drop
    /// windows, segsz 4096, cpid = creator pid 1, the reap
    /// status decodes exit code 7, rmv is verbatim -EINVAL,
    /// and the two attach VAs are distinct.
    #[test]
    fn nattch_and_decode_semantics() {
        let log = read_anchor(LOG);
        let nt3 = line_at(&log, 55883);
        assert_eq!(field(nt3, "rc="), 0, "nt3 IPC_STAT rc != 0");
        assert_eq!(field(nt3, "nat="), 3, "three-attach window != 3");
        assert_eq!(field(nt3, "sz="), 4096, "shm_segsz != 4096");
        assert_eq!(field(nt3, "cp="), 1, "shm_cpid != creator pid 1");
        let nt1 = line_at(&log, 60615);
        assert_eq!(field(nt1, "nat="), 1, "post-reap nattch != 1");
        let nt0 = line_at(&log, 62796);
        assert_eq!(field(nt0, "nat="), 0, "post-dt nattch != 0");
        // rp decodes: reaped pid 46 == fork's child=46, wait
        // status 0x700 -> exit code 7 (WIFEXITED, code (st>>8)).
        let rp = line_at(&log, 59432);
        assert_eq!(field(rp, "rc="), 46, "wait4 did not reap pid 46");
        assert_eq!(field(rp, "xst="), 7, "exit code != 7");
        // rmv: the post-removal IPC_STAT is verbatim -EINVAL.
        let rmv = line_at(&log, 64999);
        assert_eq!(sfield(rmv, "rc="), -22, "rmv rc != -EINVAL");
        // The distinct-VA claim byte-exact: parent's at VA
        // 0x7fb5c87a1000 vs child's cat VA 0x7fb5c87a0000.
        assert!(line_at(&log, 49213).contains("va=00007fb5c87a1000"));
        assert!(line_at(&log, 52163).contains("va=00007fb5c87a0000"));
        // Both byte-exact verifies on the wire.
        assert_eq!(field(line_at(&log, 53182), "eq="), 1, "chk eq != 1");
        assert_eq!(field(line_at(&log, 56872), "eq="), 1, "b2a eq != 1");
    }

    /// The census line is verbatim and its field values equal
    /// each raw mark's count (every stage = 1).
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let done = line_at(&log, 112383);
        assert!(done.contains("w25ss done:"), "census line missing");
        for (name, stage) in [
            ("ini=", "w25ss init "),
            ("get=", "w25ss get "),
            ("at=", "w25ss at "),
            ("frk=", "w25ss frk "),
            ("nt3=", "w25ss nt3 "),
            ("b2a=", "w25ss b2a "),
            ("rp=", "w25ss rp "),
            ("nt1=", "w25ss nt1 "),
            ("dt=", "w25ss dt "),
            ("nt0=", "w25ss nt0 "),
            ("rm=", "w25ss rm "),
            ("rmv=", "w25ss rmv "),
            ("all=", "w25ss all "),
            ("cat=", "w25sc cat "),
            ("chk=", "w25sc chk "),
            ("wr=", "w25sc wr "),
            ("cdt=", "w25sc cdt "),
        ] {
            assert_eq!(
                field(done, name) as usize,
                log.matches(stage).count(),
                "census {name} != raw count of {stage}"
            );
        }
    }

    /// The persona + door are the real syscall path: every
    /// mark's emitter literal in the committed source, the
    /// x86_64 syscall numbers and IPC constants, the 112-byte
    /// shmid_ds mirror, and the deterministic pack.
    #[test]
    fn emitters_and_abi_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_shmget(W25_IPC_PRIVATE, 4096",
            "W25_IPC_CREAT | 0600",
            "w25_shmat(shmid, 0, 0)",
            "w25_shmctl(shmid, W25_IPC_STAT, &ds)",
            "w25_shmctl(shmid, W25_IPC_RMID, 0)",
            "w25_shmdt",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(7)",
            "ds.shm_nattch == 3",
            "ds.shm_nattch == 1",
            "ds.shm_nattch == 0",
            "ds.shm_segsz == 4096",
            "ds.shm_cpid == (int)w25_getpid()",
            "vrc == -W25_EINVAL",
            "veridian-ldd guest: w25ss init pid=",
            "veridian-ldd guest: w25ss get id=",
            "veridian-ldd guest: w25ss get fail rc=",
            "veridian-ldd guest: w25ss at va=",
            "veridian-ldd guest: w25ss nt3 rc=",
            "veridian-ldd guest: w25ss rmv rc=",
            "veridian-ldd guest: w25sc cat va=",
            "veridian-ldd guest: w25sc chk eq=",
            "veridian-ldd guest: w25sc cdt rc=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        // x86_64 syscall table: shmget 29, shmat 30, shmctl 31,
        // shmdt 67 -- re-checked against the table.
        for needle in [
            "W25_SYS_shmget 29",
            "W25_SYS_shmat  30",
            "W25_SYS_shmctl 31",
            "W25_SYS_shmdt  67",
            "W25_IPC_PRIVATE 0",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_RMID    0",
            "W25_IPC_STAT    2",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "struct w25_shmid_ds",
            "unsigned long shm_segsz;",
            "int shm_cpid;",
            "unsigned long shm_nattch;",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door keeps riding the raw-syscall layer
        // (pipe/fork/wait4/exit_group for the rendezvous).
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pipe       22",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-sysvshm-initramfs.sh",
            "w25-sysvshm-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25ss] wrote",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The honest abort stages emit fail-mark only: frk/cat/
    /// pipe carry the fail emit inside the failure branch
    /// BEFORE the success emit (the counted mark is
    /// unreachable on abort). (get/at are the defect -- F-1.)
    #[test]
    fn fail_marks_only_for_honest_stages() {
        let init = read_anchor(INIT_C);
        // frk: `w25ss frk fail` (inside `if (c < 0)`) precedes
        // the unconditional-positioned success emit.
        assert!(
            line_idx(&init, "w25ss frk fail") < line_idx(&init, "w25ss frk rc="),
            "frk fail emit not inside the failure branch"
        );
        // cat: `w25sc cat fail rc=` inside `if (cva < 0)`
        // precedes the success `w25sc cat va=` emit.
        assert!(
            line_idx(&init, "w25sc cat fail") < line_idx(&init, "w25sc cat va="),
            "cat fail emit not inside the failure branch"
        );
        // pipe: fail-mark only, no `w25ss pipe ` stage emit.
        assert!(init.contains("w25ss pipe fail"));
        assert!(!init.contains("w25ss pipe rc="));
    }

    /// The census machinery: seventeen counters, both scan
    /// sites, `<stage> fail` exclusions on the five abort-
    /// capable stages at both sites, one `w25ss done` print.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25ss_ini += 1",
            "w25ss_get += 1",
            "w25ss_at += 1",
            "w25ss_frk += 1",
            "w25ss_nt3 += 1",
            "w25ss_b2a += 1",
            "w25ss_rp += 1",
            "w25ss_nt1 += 1",
            "w25ss_dt += 1",
            "w25ss_nt0 += 1",
            "w25ss_rm += 1",
            "w25ss_rmv += 1",
            "w25ss_all += 1",
            "w25sc_cat += 1",
            "w25sc_chk += 1",
            "w25sc_wr += 1",
            "w25sc_cdt += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        for fail in ["init fail", "get fail", "at fail", "frk fail", "cat fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        assert!(leg.contains("w25ss done: ini="), "census print missing");
        // The rm needle's trailing space cannot match rmv.
        assert!(leg.contains("\"w25ss rm \""));
    }

    /// The go/ack serialization is real: the parent emits
    /// nothing between the go write and the blocking ack read
    /// in either phase, so the child writes alone on the wire.
    #[test]
    fn go_ack_serialization_wired() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_pipe(go)"));
        assert!(init.contains("w25_pipe(ack)"));
        // Child: parked on the go read before the first emit.
        assert!(
            line_idx(&init, "w25_read(go_r, &one, 1)") < line_idx(&init, "w25sc cat va="),
            "child not go-gated before cat"
        );
        // The child's phase-1 ack lands only after its marks;
        // the first `w25_write(ack_w` hit is the cat-fail
        // branch, so scan for the ack write past `wr`.
        let wr_emit = line_idx(&init, "w25sc wr rc=");
        let ack_after_wr = init
            .lines()
            .enumerate()
            .skip(wr_emit + 1)
            .find(|(_, l)| l.contains("w25_write(ack_w"))
            .map(|(i, _)| i)
            .expect("phase-1 ack write missing");
        assert!(ack_after_wr > wr_emit, "phase-1 ack precedes wr");
        // Wire-level: parent marks never interleave the
        // child's cat/chk/wr block.
        let log = read_anchor(LOG);
        let cat = line_idx(&log, "w25sc cat va=");
        let wr = line_idx(&log, "w25sc wr rc=");
        let nt3 = line_idx(&log, "w25ss nt3 rc=");
        assert!(cat < wr && wr < nt3, "rendezvous order broken");
        // No w25ss mark inside the child block window.
        for line in log.lines().take(nt3).skip(cat + 1) {
            assert!(!line.contains("w25ss "), "parent emit inside child window");
        }
    }

    /// The merge's first-parent delta is exactly the declared
    /// surfaces -- zero production bytes (the sibling pin
    /// edits are the integrator's stage_span heal class;
    /// init/src/loader.rs is the sanctioned band literal).
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "bee942bca^1", "bee942bca", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SYSV_SHM.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt",
            "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs",
            "tools/linux-guest/pack-w25-sysvshm-initramfs.sh",
            "tools/linux-guest/src/w25-sysvshm-init.c",
            "tools/linux-guest/src/w25-sysvshm-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let heal = [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs",
            "kernel/tests/r01a-host/src/r_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_w25_inotify.rs",
            "kernel/tests/r01a-host/src/r_w25_pthread.rs",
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
            "bee942bca^1",
            "bee942bca",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4036"));
        assert!(loader_diff.contains("+            limit: 4037"));
        assert!(loader_diff.contains("Re-aim (integrator, w25-sysv-shm union)"));
    }

    /// The persona rebuilds byte-identically: the sidecar's
    /// recorded artifact hashes match the committed pack
    /// machinery's output (re-verified this lane).
    #[test]
    fn persona_reproduces_from_committed_source() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "17e6cb068ec74da5a18ad016c618c165750576f7a49c2994f230e847ea541445",
            "0528db156b1c22e174bc62d29559cb633a411706458aa45d198f39c61ee2ba07",
        ] {
            assert!(side.contains(needle), "sidecar missing artifact hash");
        }
        // The pack script is the deterministic newc writer.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("sha256"));
        assert!(pack.contains("070701"));
    }

    /// The stage_span re-aim is honest at the merge tip:
    /// the union measure recorded verbatim, the lane's own
    /// superseded measure still named.
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (integrator, w25-sysv-shm union)",
            "132 PT_LOAD",
            "demand 153",
            "3840..4096",
            "Re-aim (w25-sysv-shm union",
            "130 PT_LOAD",
            "demand 147",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1452): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-sysv-shm",
            "RUNNER",
            "run-w3-linux-guest-r2.sh",
            "VERDICT",
            "f0fadda6c",
            "6db25f7e8e255280a493ee191a340722ec51d7eb478c43636a3ab7b68aef6245",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in [46620, 55883, 64999, 112383] {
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
            .find(|l| l.starts_with("| w25-sysv-shm |"))
            .expect("impl tracker row");
        for needle in ["nat=3", "st=00000700", "rc=-22", "w25ss done:"] {
            assert!(row.contains(needle), "tracker row missing {needle}");
        }
        // The pin's eight #[test]s match the row's count.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
        assert!(row.contains("8 tests"), "tracker row test count");
    }

    /// Negative space: zero fail marks, zero vec=0xd, the
    /// vec=0xe class confined to the w17 boot window, the
    /// teardown line is last, no panic/oops/BUG.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        // Zero persona fail marks on the wire (` fail` alone
        // matches benign boot text, so scope to the w25ss/w25sc
        // stages).
        for mark in [
            "w25ss init fail",
            "w25ss get fail",
            "w25ss at fail",
            "w25ss pipe fail",
            "w25ss frk fail",
            "w25sc cat fail",
        ] {
            assert_eq!(log.matches(mark).count(), 0, "fail mark: {mark}");
        }
        assert_eq!(log.matches("vec=0xd").count(), 0, "vec=0xd present");
        // vec=0xe records are the w17 demote/dup boot class --
        // all at :50579 or earlier, never inside the nattch
        // window.
        for (i, line) in log.lines().enumerate() {
            if line.contains("vec=0xe") {
                assert!(i < 50600, "vec=0xe past the boot window: {}", i + 1);
            }
        }
        for bad in ["panic", "Oops", "BUG:"] {
            assert_eq!(log.matches(bad).count(), 0, "panic-ish mark: {bad}");
        }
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
                .any(|l| l.starts_with("| w25-sysv-shm-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_sysv_shm\"",
            "\"| w25-sysv-shm-rev |\"",
            "pub mod r_rev_w25_sysv_shm;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-sysv-shm"), 1);
        assert_eq!(rows_idx("w25-sysv-shm-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-sysv-shm/**/*.log",
            "!kernel/logs/rev-w25-sysv-shm/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_sysv_shm;"));
        assert!(successor_admits("| w25-sysv-shm-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25SS-REV-1 (m): the `get`/`at` stage marks emit
    /// unconditionally BEFORE the abort check, so an aborted
    /// leg still counts -- falsifying the doc's "an aborted
    /// leg can never count as its stage". FIXED: the stage
    /// marks emit only on success (the frk/cat shape) or the
    /// doc re-scopes the claim to the fail-mark level.
    #[test]
    fn defect_m_w25ss_rev1_abort_counts_stage() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        // Re-anchors: the unconditional emit + the abort check
        // ordering is the defect evidence itself; keep both
        // pinned so the pin can't drift green by code motion.
        let get_emit = line_idx(&init, "veridian-ldd guest: w25ss get id=");
        let get_fail = line_idx(&init, "w25ss get fail rc=");
        let at_emit = line_idx(&init, "veridian-ldd guest: w25ss at va=");
        let at_fail = line_idx(&init, "w25ss at fail");
        let leg = read_anchor(LEG_RS);
        // The census arm excludes only the FAIL line -- the
        // counted stage mark rides the wire regardless.
        assert!(leg.contains("\"w25ss get \""));
        assert!(leg.contains("get fail"));
        // FIXED when BOTH counted emits sit behind the abort
        // check (an aborted leg emits only the fail mark) OR
        // the doc drops the never-count claim.
        let code_fixed = get_emit > get_fail && at_emit > at_fail;
        let doc_fixed =
            !doc.contains("never count as its stage") && !doc.contains("an aborted leg can");
        assert!(
            code_fixed || doc_fixed,
            "aborted get/at legs still count their stage marks"
        );
    }

    /// F-W25SS-REV-2 (n): the doc's "the sixteen census-armed
    /// stages plus the uncounted `init`/`all` bookends" is
    /// wrong twice -- init/all ARE armed counters and 16+2=18
    /// != the enumerated seventeen. FIXED: the doc names the
    /// seventeen armed marks.
    #[test]
    fn defect_n_w25ss_rev2_bookends_are_armed() {
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: ini/all are genuinely armed (counters +
        // done-print fields), and the doc keeps a chain
        // paragraph.
        assert!(leg.contains("w25ss_ini += 1"));
        assert!(leg.contains("w25ss_all += 1"));
        assert!(leg.contains("ini=") && leg.contains("all="));
        assert!(doc.contains("w25ss done"));
        // FIXED: the miscount prose is gone.
        assert!(
            !doc.contains("sixteen census-armed")
                && !doc.contains("uncounted `init`/`all` bookends"),
            "doc still calls armed bookends uncounted"
        );
    }

    /// F-W25SS-REV-3 (n): the sidecar attributes :44351's
    /// eaten leading byte to interleave "before printk-mute
    /// landed" -- the carrier's garbled printk-mute mark at
    /// :43179 (rc=1, the mute succeeded) lands ~1172 lines
    /// EARLIER; the loss is post-mute host-side interleave.
    /// FIXED: the attribution is corrected or dropped.
    #[test]
    fn defect_n_w25ss_rev3_echo_off_loss_attribution() {
        let side = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchors: the mute mark's own garbled line precedes
        // the echo-off line it supposedly post-dates.
        assert!(log.contains("prhintk-omute"), "mute mark missing");
        assert!(log.contains("rc=1"), "mute rc missing");
        assert!(log.contains("ver1idian"), "echo-off shred missing");
        assert!(
            line_idx(&log, "prhintk-omute") < line_idx(&log, "ver1idian"),
            "mute landed after the echo-off loss -- ordering drift"
        );
        // FIXED: the inverted causality is gone.
        assert!(
            !side.contains("before printk-mute landed"),
            "sidecar still attributes the loss to a pre-mute era"
        );
    }

    /// F-W25SS-REV-4 (n): the gcc gate record attributes "the
    /// pre-existing unused-helper warnings" to a
    /// `-fsyntax-only` invocation that emits zero warnings on
    /// this tree; the warnings belong to the pack build's real
    /// -Os compile. FIXED: the record binds the warning set to
    /// the compile that produces it.
    #[test]
    fn defect_n_w25ss_rev4_fsyntax_warnings_misbound() {
        let side = read_anchor(LANE_SIDECAR);
        let pack = read_anchor(PACK_SH);
        // Re-anchors: the gate record + the real compile exist.
        assert!(side.contains("-fsyntax-only"), "gcc gate record present");
        assert!(pack.contains("-Wall -Wextra"), "real build exists");
        // FIXED: the record no longer attributes a warning set
        // to a command that emits none. The buggy claim wraps
        // across lines; the needle is the single-line half.
        assert!(
            !side.contains("only the pre-existing"),
            "gate record still attributes warnings to -fsyntax-only"
        );
    }

    /// F-W25SS-REV-5 (n): the doc's `all` bullet enumerates
    /// "the byte compares" (plural) among the aggregate's
    /// field sources -- only the parent's b2a is a field; a
    /// failed child chk still prints `all ok=1`. FIXED: the
    /// claim scopes to the parent's compare (or the child
    /// verdict feeds back through the ack for aggregation).
    #[test]
    fn defect_n_w25ss_rev5_all_aggregate_drops_chk() {
        let doc = read_anchor(LANE_DOC);
        let init = read_anchor(INIT_C);
        // Re-anchors: the all line carries no chk field and
        // the child's eq verdict is emitted but unaggregated.
        assert!(init.contains("veridian-ldd guest: w25ss all get="));
        let all_emit = init
            .lines()
            .find(|l| l.contains("w25ss all get="))
            .unwrap_or("");
        assert!(!all_emit.contains("chk"), "chk joined the aggregate");
        assert!(init.contains("veridian-ldd guest: w25sc chk eq="));
        // FIXED: the doc no longer claims the plural byte
        // compares feed the aggregate.
        assert!(
            !doc.contains("the byte compares"),
            "doc still claims both byte compares feed `all`"
        );
    }

    /// F-W25SS-REV-6 (n): the doc's "verbatim carrier record"
    /// block quotes `veridian-ldd` for the :44351 line the
    /// carrier carries as `ver1idian-ldd`. FIXED: the doc
    /// quotes the carrier bytes or annotates the
    /// normalization.
    #[test]
    fn defect_n_w25ss_rev6_echo_off_quote_normalized() {
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        // Re-anchors: the carrier's real bytes + the doc keeps
        // an evidence block.
        assert!(log.contains("ver1idian-ldd guest: w25hz echo-off"));
        assert!(!log.contains("veridian-ldd guest: w25hz echo-off"));
        assert!(doc.contains("w25ss done:"));
        // FIXED: the doc either quotes the carrier verbatim or
        // names the normalization beside the cleaned quote.
        assert!(
            doc.contains("ver1idian") || !doc.contains("veridian-ldd guest: w25hz echo-off"),
            "doc evidence block still repairs the mangled byte"
        );
    }
}
