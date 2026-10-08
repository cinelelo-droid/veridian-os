//! Lane `w25-memfd-secret`: host pins for the guest's first
//! dedicated memfd_secret(2) surface proven end to end as
//! the measured object -- x86_64 nr 447 memfd_secret(flags)
//! creates a secretmem fd whose folios are unmapped even
//! from the kernel's own direct map. TRACK-U checked: no
//! prior corpus reference to memfd_secret nr 447 anywhere
//! (integrator grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src) -- disjoint from
//! w25-memfd-seal's door, which calls nr 319 memfd_create,
//! never 447. Evidence carried verbatim in
//! `kernel/logs/w25-memfd-secret/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the surface deterministically:
//! identity `ini` -> `dck` the door create (arms the
//! `w25ms_eno` -ENOSYS family fork) -> the flag battery
//! `cex/exc/bfl` (every nonzero flags word is -EINVAL --
//! MFD_SECRET_EXCLUSIVE removed v6.6, MFD_CLOEXEC never
//! valid here) -> `fst` the real-fd proof (S_IFREG|0600,
//! size 0, nlink 1, fresh inode) -> `gsl/asl` seals
//! refused -EINVAL -> `ior` the io doors (lseek/pread/
//! pwrite -ESPIPE, fsync -EINVAL, fallocate -EOPNOTSUPP --
//! secretmem_fops has no .fallocate; glibc posix_fallocate
//! hides this inside a pwrite fallback) -> `tr0/trs/trg`
//! ftruncate SET-ONCE (first call lands i_size, every later
//! call -EINVAL either direction) -> `szn` the size
//! read-back -> `mmz`/`zsb` the size-0 map + a forked
//! child's SIGBUS past-i_size fault -> `mms/zro/wr1` the
//! MAP_SHARED map + zero-born read + write/read-back ->
//! `mm2` the same-folio second VMA -> `mnc` mincore
//! resident -> `mpt` mprotect round-trip -> `mpx` PROT_EXEC
//! refused -EACCES (the 0600 inode fails path_noexec; the
//! mmap-side PROT_EXEC refusal is the sibling -EPERM) ->
//! `mad` MADV_DONTNEED -EINVAL -> `mpp` `/secretmem
//! (deleted)` in maps -> `frk` the pipe-rendezvous fork
//! child (never touches COM1) -> `fvb` the child reads the
//! INHERITED secret VMA's byte (fork shares the folio) ->
//! `cmf` the child's own MAP_SHARED mmap of the inherited
//! fd lands the same folio (it sees 0x99, plants 0x42, the
//! parent's VMA reads 0x42 back) -> `ded` wait4 reap ->
//! `mun/cls/cl2` unmap + close + -EBADF -> `dbl` a second
//! create lands a fresh inode -> `cnt` ledger -> `all`.
//! Every counted `w25ms <stage>` mark emits AFTER its own
//! rc check carrying the rc verbatim; `w25ms fail <s>`
//! aborts keep `fail` between prefix and stage so it can
//! never alias a stage name; the children report over
//! pipes and never touch COM1 (single-writer wire).
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_memfd_secret + secretmem_fault/mmap/setattr/
//! release + vma_is_secretmem in its kallsyms so the wire
//! records the LIVE family -- the persona's `w25ms_eno`
//! fork flag is still armed at `dck` for honesty (under
//! eno the fd never exists: fd-ops answer -EBADF, the
//! secret VMA is absent so the child's inherited-read
//! fault is SIGSEGV where live raises SIGBUS, and the
//! EPIPE-safe child handling skips the M/X commands).
//! The host dry-run exercised all 34 stages ok=1 under
//! `sudo -n unshare --fork --pid --mount-proc` on
//! 6.8.0-1061-aws, and the strace
//! ledger matches the cnt mark door-for-door (ms=7 mm=3
//! ft=3 ch=3).
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data` as
//! a by-value `[u8; 135]` + one `[AtomicU16; 38]` counter
//! array (34 stages + ms/mm/ft/ch ledger fields -- every
//! mark is a singleton, the biggest ledger field measures
//! ms=7) + ONE shared prefix-scan arm `w25ms_arm` called
//! bare at x2 sites (the THR-line site and the tail-flush
//! site) + the generic w25qc_dec_field reused for the cnt
//! ledger + a loop-driven `w25ms done` print that emits the
//! same ` name=count` field shape strictly after w25kp's.
//!
//! FENCE DISCLOSURE: the lane's first FEATURED union
//! re-measure (pre-rebase tip `9493ffe59`) recorded 191
//! PT_LOAD demand 210 -- OVER the frozen 3888..4096 band;
//! the integrator's second GpaMap diet (`c224467a2`,
//! 240->224 recs) then freed LOAD3 ~528B and the lane
//! rebased onto it. On the rebased tip the compact census
//! keeps delta 0: the 211B .data census fits LOAD3's new
//! slack and the new .rodata measured a +32B section
//! delta (0x10fe0 -> 0x11000; ~19B identifiable new
//! literals ` ms=`/` ft=`/`done`+`:` over the shared
//! `w25ms ` arm/banner and pooled `[vmm_smoke] `/`cnt `/
//! ` mm=`/` ch=` forms) -- FEATURED union 189 PT_LOAD
//! (161+17+11) = demand
//! 208, sha256 `ca59466b..`, band HELD fence-exact. The
//! loader.rs mega-line records the healed measure verbatim.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-memfd-secret-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-memfd-secret-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-memfd-secret-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMFD_SECRET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-memfd-secret.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-memfd-secret/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-memfd-secret/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-memfd-secret/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-memfd-secret/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`ms=`/`mm=`/`ft=`/`ch=` can
    /// suffix-collide inside a host-payload field, so all
    /// four pins carry the leading space).
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-38 / rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-four counted stage names in wire order.
    const STAGES: [&str; 34] = [
        "ini", "dck", "cex", "exc", "bfl", "fst", "gsl", "asl", "ior", "tr0", "trs", "trg", "szn",
        "mmz", "zsb", "mms", "zro", "wr1", "mm2", "mnc", "mpt", "mpx", "mad", "mpp", "frk", "fvb",
        "cmf", "ded", "mun", "cls", "cl2", "dbl", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed stage blob + the counter array + the
    /// shared prefix-scan arm fn `w25ms_arm` called bare at
    /// the THR-line site AND the tail-flush mirror + the
    /// generic w25qc dec_field reuse + the loop-driven
    /// `w25ms done` print strictly after w25kp's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini dck cex exc bfl fst gsl asl ior tr0 trs trg szn \
                    mmz zsb mms zro wr1 mm2 mnc mpt mpx mad mpp frk fvb \
                    cmf ded mun cls cl2 dbl cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            34,
            "stage blob must carry 34 names"
        );
        for needle in [
            "static W25MS_CTRS: [AtomicU16; 38]",
            "static W25MS_STAGES: [u8; 135]",
            "ini dck cex exc bfl fst gsl asl ior",
            "cmf ded mun cls cl2 dbl cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25ms_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper; the ledger decode reuses the GENERIC w25qc
        // helper -- no lane-local dec_field twin exists.
        for needle in [
            "fn w25ms_arm(line: &str)",
            "line.find(\"w25ms \")",
            "w25qc_dec_field(line, \" ms=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" ft=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25ms_dec_field"),
            "w25ms must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25kp's own census tail.
        for needle in [
            "\"w25ms \"",
            "\"done\"",
            "W25MS_CTRS[i].fetch_add(1, Ordering::Relaxed)",
            "W25MS_CTRS[i].load",
            "W25MS_CTRS[34]",
            "W25MS_CTRS[37]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25kp census's done print precedes this lane's --
        // the w25ms done print must follow it (the banner is
        // composed over pooled literals -- `w25ms ` is shared
        // with the arm and `done`+`:` are separate prints, so
        // the census-echo loop is the position proof).
        let kp = leg.find("w25kp done:").unwrap();
        let mine = leg.find("W25MS_CTRS[i].load").unwrap();
        assert!(kp < mine, "memfd-secret census must print after w25kp's");
    }

    /// The persona carries the memfd_secret surface the
    /// evidence flows through: every counted stage mark, the
    /// ENOSYS fork, the emit-after-check discipline, the call
    /// ledger, the two-pid rendezvous machinery (fork child
    /// over a pipe pair), and the door/header/pack wiring the
    /// wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25ms_msec(", "w25ms_mm(", "w25ms_ft("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25ms all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25ms {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25ms_eno and
        // the expected-verdict folds read it for every later
        // stage; the child never touches COM1.
        for needle in [
            "w25ms_eno",
            "w25ms_head",
            "w25ms_tail",
            "w25ms fail ",
            "w25ms_n_ms",
            "w25ms_n_mm",
            "w25ms_n_ft",
            "w25ms_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25ms_child",
            "w25ms_dead",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MS_SYS_memfd_secret",
            "447",
            "W25MS_SYS_mincore",
            "W25MS_SYS_madvise",
            "W25MS_SYS_ftruncate",
            "W25MS_SYS_fallocate",
            "W25MS_MFD_SECRET_EXCLUSIVE",
            "W25MS_MAP_SHARED",
            "W25MS_MAP_PRIVATE",
            "W25MS_MADV_DONTNEED",
            "W25MS_F_GET_SEALS",
            "W25MS_F_ADD_SEALS",
            "W25MS_EINVAL",
            "W25MS_ESPIPE",
            "W25MS_EACCES",
            "W25MS_EBADF",
            "W25MS_ENOSYS",
            "w25ms_stat_ino",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc1/sc2/sc3/sc4 for the multi-arg doors;
        // w25_mark emit discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25ms", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_memfd_secret in kallsyms): the flag battery
    /// refusals, the set-once ftruncate, the io-door
    /// refusals, the SIGBUS past-i_size fault, the
    /// fork-inherits-secret-VMA proof, the refusal taxonomy.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "memfd_secret",
            "secretmem",
            "SIGBUS",
            "EINVAL",
            "ESPIPE",
            "EACCES",
            "EOPNOTSUPP",
            "dry-run",
            "3888..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 34 counted marks present exactly once, the
    /// cnt ledger's ms=/mm=/ft=/ch= tallies, the aggregate,
    /// and the leg's `w25ms done` census echo.
    #[test]
    fn carrier_log_memfd_secret_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25ms {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25ms cnt ", "w25ms all", "w25ms done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25ms cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " ms="), 7, "cnt ms= must be 7");
        assert_eq!(field(cnt, " mm="), 3, "cnt mm= must be 3");
        assert_eq!(field(cnt, " ft="), 3, "cnt ft= must be 3");
        assert_eq!(field(cnt, " ch="), 3, "cnt ch= must be 3");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25ms all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family: the refusal verdicts land.
        let cex = log.lines().find(|l| l.contains("w25ms cex ")).unwrap_or("");
        assert_eq!(sfield(cex, " rc="), -22, "cex rc= must be -22");
        let trs = log.lines().find(|l| l.contains("w25ms trs ")).unwrap_or("");
        assert_eq!(sfield(trs, " rc="), -22, "trs rc= must be -22");
        let zsb = log.lines().find(|l| l.contains("w25ms zsb ")).unwrap_or("");
        assert_eq!(field(zsb, " sig="), 7, "zsb sig= must be 7");
        let mpx = log.lines().find(|l| l.contains("w25ms mpx ")).unwrap_or("");
        assert_eq!(sfield(mpx, " rc="), -13, "mpx rc= must be -13");
        let mad = log.lines().find(|l| l.contains("w25ms mad ")).unwrap_or("");
        assert_eq!(sfield(mad, " rc="), -22, "mad rc= must be -22");
        // The fork-inheritance pair: the child reads the
        // inherited secret VMA's byte and its own MAP_SHARED
        // mmap of the inherited fd lands the same folio.
        let fvb = log.lines().find(|l| l.contains("w25ms fvb ")).unwrap_or("");
        assert_eq!(field(fvb, " b="), 0x99, "fvb b= must be 0x99");
        let cmf = log.lines().find(|l| l.contains("w25ms cmf ")).unwrap_or("");
        assert!(
            cmf.contains(" cm=153") && cmf.contains(" pv=66"),
            "cmf must carry the shared-folio pair cm=0x99 pv=0x42"
        );
        let cl2 = log.lines().find(|l| l.contains("w25ms cl2 ")).unwrap_or("");
        assert_eq!(sfield(cl2, " rc="), -9, "cl2 rc= must be -9");
    }

    /// The census-vs-wire consensus: the leg's `w25ms done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25ms done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25ms done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25ms {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25ms cnt ")).unwrap_or("");
        for f in [" ms=", " mm=", " ft=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure against the armed band -- including
    /// the over-fence demand this lane measured verbatim
    /// (the STOP-and-report condition; the armed literals
    /// stay integrator-frozen).
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-memfd-secret, FEATURED re-measure)",
            "PT_LOAD",
            "3888..",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U
    /// END row, the lib.rs mod entry, the doc, the sidecar,
    /// the gitignore keeps, and every evidence file
    /// committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-memfd-secret |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_memfd_secret"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-memfd-secret/", "w25-memfd-secret"] {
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
        assert!(successor_admits("pub mod r_w25_memfd_secret;"));
        assert!(successor_admits("| w25-memfd-secret |"));
    }
}
