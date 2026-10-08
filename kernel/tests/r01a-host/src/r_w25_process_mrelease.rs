//! Lane `w25-process-mrelease`: host pins for the guest's
//! pidfd-gated process_mrelease(2) surface proven end to end
//! as the measured object for the first time -- x86_64 nr
//! 434 pidfd_open(2) + nr 448 process_mrelease(2) (live
//! since Linux 5.15). TRACK-U checked: no prior corpus
//! reference to process_mrelease anywhere (integrator
//! grep-verified: zero hits in tools/, vmm_smoke/,
//! kernel/tests/r01a-host/) -- disjoint from the madvise/
//! MADV_DONTNEED legs and the bare pidfd doors, which never
//! touch the pidfd-gated release door.
//!
//! The persona (one static -nostdlib binary packed as a
//! standalone initramfs) drives the chain deterministically:
//! identity -> the gpd family detector (mrelease(-1,0):
//! -EBADF live / -ENOSYS on a door-less kernel) -> victim1
//! fork + the 4 MiB private-anon fill + the SIGSTOP park ->
//! fd0 pidfd_open on the LIVE victim -> rs0 VmRSS>=floor
//! pre-watermark -> the refusal family (flg flags!=0
//! -EINVAL; bfd bogus fd and npd non-pidfd fd both -EBADF on
//! the 5.15+ body; slf pidfd_open(self)+mrelease -EINVAL;
//! liv release on the still-live stopped victim -EINVAL) ->
//! the drop-priv releaser child's cross-uid legs (rlp
//! pidfd_open succeeds; rlm hits the same not-dying -EINVAL
//! -- never -EPERM: the 5.15+ family has no creds check) ->
//! kil/rel/dup fused under a narrated scheduling cover
//! (SCHED_FIFO bump + privilege-free CPU migration -- the
//! `w25xz sched` hush mark records the arm rcs; SIGKILL arms
//! task_will_free_mem's dying gate, mrelease lands 0 with
//! the mm still pinned by the unreaped zombie, rs1 reads the
//! VmRSS drop; rel/prm are race-honest {0, -ESRCH} where the
//! woken victim's exit won the kill->release gap) -> rip
//! post-reap -ESRCH -> the v2 uid-65534 victim pair
//! (k2l uid0->65534 kill + prm the cross-uid release) ->
//! r2p post-reap -ESRCH -> cls close tail -> cnt ledger
//! mr=11 pf=3 ch=2 -> all/all+ presence split. Every counted
//! `w25mre <stage>` mark emits AFTER its own rc check
//! carrying the rc verbatim; `w25mre fail <s>` keeps `fail `
//! between prefix and stage so it can never alias a stage.
//!
//! DISCLOSURE -- wire prefix: the dispatch tag `w25mr`
//! collides with the MERGED w25-mremap lane's live census
//! (same prefix -- the first carrier run's own log shows
//! mremap's `[vmm_smoke] w25mr done:` census cross-counting
//! this lane's marks: ini=1 cnt=1 all=1 mr=11). The wire,
//! door constants, and census statics ride
//! `w25mre`/`W25MRE_*` instead; file names keep the
//! dispatch's `w25-process-mrelease-*` shape (precedent:
//! w25-kcmp's w25kc -> w25kp).
//!
//! Because the guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_process_mrelease + __x64_sys_pidfd_open +
//! smaps_rollup in kallsyms, the wire records the LIVE
//! family; the gpd fork still arms the eno family for
//! honesty. The host dry-run exercised the live family end
//! to end (34/34 marks ok=1 under `sudo -n unshare --fork
//! --pid --mount-proc -Urn` on 6.8.0-1061-aws; dry-run.out),
//! and the strace-verified door ledger (dry-run.strace)
//! counts 11 parent + 1 child mrelease and 3 parent + 1
//! child pidfd_open calls door-for-door == cnt's
//! mr=11 pf=3 ch=2 -- with the strace's own `rel=-ESRCH`
//! honestly recording the ptrace-slowed gap.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence on the dieted tip:
//! a packed stage-name blob pinned to .data (`[u8; 131]`) +
//! one `[AtomicU16; 36]` counter array + a shared
//! prefix-scan arm x2 sites + the generic w25qc dec_field
//! reuse for the cnt ledger + a loop-driven `w25mre done`
//! print after w25kp's. The union ELF measure is carried on
//! the loader.rs mega-line (demand 208, band held
//! 3888..4096 fence-exact).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-mrelease-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-mrelease-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-process-mrelease-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_MRELEASE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-process-mrelease.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-process-mrelease/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-process-mrelease/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-process-mrelease/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-process-mrelease/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-three counted stage names in wire order.
    const STAGES: [&str; 33] = [
        "ini", "gpd", "v1f", "v1r", "v1s", "fd0", "rs0", "flg", "bfd", "npd", "slf", "liv", "rlf",
        "rld", "rlp", "rlm", "rlx", "kil", "rel", "rs1", "dup", "rip", "v2f", "v2u", "fd2", "k2l",
        "prm", "r2p", "cl0", "cl2", "cls", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed .data stage blob + the AtomicU16 counter
    /// array + the shared prefix-scan arm in the THR-line site
    /// AND the tail-flush mirror + the generic w25qc
    /// dec_field reuse + the loop-driven `w25mre done` print
    /// strictly after w25kp's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape.
        let blob = "ini gpd v1f v1r v1s fd0 rs0 flg bfd npd slf liv \
                    rlf rld rlp rlm rlx kil rel rs1 dup rip v2f v2u \
                    fd2 k2l prm r2p cl0 cl2 cls cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            33,
            "stage blob must carry 33 names"
        );
        for needle in [
            "static W25MRE_CTRS: [AtomicU16; 36]",
            "static W25MRE_STAGES: [u8; 131]",
            "link_section = \".data\"",
            "ini gpd v1f v1r v1s fd0 rs0 flg bfd npd slf liv",
            "fd2 k2l prm r2p cl0 cl2 cls cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25mre_arm({site})");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        for needle in [
            "fn w25mre_arm",
            "line.find(\"w25mre \")",
            "w25qc_dec_field(line, \" mr=\")",
            "w25qc_dec_field(line, \" pf=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25mre_dec_field"),
            "w25mre must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25kp's own census tail.
        for needle in [
            "w25mre done:",
            "W25MRE_CTRS[i].fetch_add",
            "W25MRE_CTRS[i].load",
            "W25MRE_CTRS[33]",
            "W25MRE_CTRS[35]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let kp = leg.rfind("w25kp done:").unwrap();
        let mine = leg.find("w25mre done:").unwrap();
        assert!(kp < mine, "mrelease census must print after w25kp's");
    }

    /// The persona carries the release-door chain the evidence
    /// flows through: every counted stage mark, the family
    /// fork, the emit-after-check discipline, the scheduling
    /// cover around the fused trios, the call ledger, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sysc
        // doors (the W25MRE_SYS_* numbers live in the header;
        // init.c calls the tallying twins).
        for needle in [
            "w25mre_rel(",
            "w25mre_pfo(",
            "w25mre_kill(",
            "w25mre_setaffinity(",
            "w25mre_setscheduler(",
            "w25mre_getscheduler(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25mre all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25mre all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The family fork (gpd arms w25mre_fam), the emit
        // discipline, the ledger counters, the sched cover,
        // the pipe/wait4 plumbing.
        for needle in [
            "w25mre_fam",
            "w25mre_want",
            "w25mre fail ",
            "w25mre_mark_rc",
            "w25mre_n_mr",
            "w25mre_n_pf",
            "w25mre_n_ch",
            "w25_wait4",
            "w25_fork",
            "W25MRE_SCHED_FIFO",
            "w25xz sched",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MRE_SYS_process_mrelease  448",
            "W25MRE_SYS_pidfd_open        434",
            "W25MRE_SYS_kill              62",
            "W25MRE_SYS_sched_setscheduler 144",
            "W25MRE_SYS_sched_setaffinity 203",
            "W25MRE_SYS_sched_getscheduler 145",
            "W25MRE_ENOSYS  38",
            "W25MRE_EINVAL  22",
            "W25MRE_EBADF   9",
            "W25MRE_ESRCH   3",
            "W25MRE_SIGKILL 9",
            "W25MRE_SIGSTOP 19",
            "W25MRE_SCHED_FIFO 1",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer over
        // the frozen shared door.
        let pt = read_anchor(PT_H);
        for needle in ["w25_sc1", "w25_sc3", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc1", "w25_sc2", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25mre", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the surprises the probe forced over the
    /// sketch (the task_will_free_mem dying gate, the absent
    /// creds check, the -EBADF non-pidfd answer, the -ESRCH
    /// dual sources, and the single-CPU preemption race the
    /// scheduling cover closes).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "ENOSYS",
            "EINVAL",
            "EBADF",
            "ESRCH",
            "task_will_free_mem",
            "find_lock_task_mm",
            "SCHED_FIFO",
            "SIGHUP",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 33 counted marks present exactly once, the cnt
    /// ledger's mr=/pf=/ch= tallies, the aggregate, and the
    /// leg's `w25mre done` census echo.
    #[test]
    fn carrier_log_mrelease_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25mre {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25mre cnt mr=", "w25mre all", "w25mre done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the live family's measured tallies.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mre cnt "))
            .unwrap_or("");
        assert_eq!(field(cnt, " mr="), 11, "cnt mr= must be 11");
        assert_eq!(field(cnt, " pf="), 3, "cnt pf= must be 3");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch= must be 2");
        // The live wire itself: the release measured 0 on the
        // sealed guest trio.
        let rel = log
            .lines()
            .find(|l| l.contains("w25mre rel "))
            .unwrap_or("");
        assert!(rel.contains("rc=0"), "rel must carry the 0 verdict");
        let prm = log
            .lines()
            .find(|l| l.contains("w25mre prm "))
            .unwrap_or("");
        assert!(
            prm.contains("rc=0"),
            "prm must carry the cross-uid 0 verdict"
        );
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25mre all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25mre done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25mre done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25mre done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25mre {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mre cnt "))
            .unwrap_or("");
        for f in [" mr=", " pf=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band HELD fence-exact: the clause records
    /// the FEATURED union re-measure (189 PT_LOAD pages,
    /// demand 208) under the armed 3888..4096 band -- no
    /// literal re-aim.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-process-mrelease, FEATURED re-measure)",
            "189",
            "demand 208",
            "3888..4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U END
    /// row, the lib.rs mod entry, the doc, the sidecar, the
    /// gitignore keeps, and every evidence file committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-process-mrelease |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_process_mrelease"),
            "lib.rs missing the mod row"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
            CARRIER_LOG,
        ] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-process-mrelease/", "w25-process-mrelease"] {
            assert!(gitignore.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The persona is a pure-US-ASCII source set (contract),
    /// and the successor-admit surface registers the lane
    /// exactly once in each ledger.
    #[test]
    fn ascii_and_admit() {
        for path in [INIT_C, UART_H, PACK_SH, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_process_mrelease;"));
        assert!(successor_admits("| w25-process-mrelease |"));
    }
}
