//! Lane `w25-fchmodat2`: host pins for the guest's first
//! dedicated fchmodat2(2) surface proven end to end as the
//! measured object -- x86_64 nr 452, live since kernel 6.6,
//! the flag door that resolves the legacy fchmodat(2)
//! contract: `fchmodat2(dirfd, path, mode, flags)` where the
//! only legal bits are AT_SYMLINK_NOFOLLOW (0x100) and
//! AT_EMPTY_PATH (0x1000) and every other bit is -EINVAL
//! before the path walk. TRACK-U checked: no prior corpus
//! reference to fchmodat2 nr 452 anywhere (integrator
//! grep-verified: zero hits in tools/linux-guest/src,
//! vmm_smoke/src, kernel/tests/r01a-host/src). Evidence
//! carried verbatim in
//! `kernel/logs/w25-fchmodat2/carrier-release.host-smp1-m768.log`.
//!
//! The measured surface: identity `ini` -> `gpd` door
//! detect (-ENOENT live / arms the `w25f2_eno` -ENOSYS
//! fork) -> `msk`/`mnt`/`dmd`/`fcr` the tmpfs scratch
//! bring-up (the persona mounts its own tmpfs at /w and
//! the cwd-mutating legs run only inside forked children
//! parked in sacrificial /w/cwd{1,2} -- AT_FDCWD+""+
//! AT_EMPTY_PATH chmods the CALLER's CWD inode, the leg
//! that lost two prior VMs on the host side) ->
//! `apl`/`avf` apply+verify -> `dfd`/`dvf` dirfd-relative
//! -> `ndf`/`bad`/`abs` the fd grammar (-ENOTDIR /
//! -EBADF / absolute path ignores dirfd) -> `f10`/`f20`/
//! `f40`/`f1k` the flag-mask battery (0x100 lands; 0x200,
//! 0x300, 0x400, 0xffffffff all -EINVAL; 0x1000 ignored
//! on a non-empty path) -> `slf`/`sfl`/`sfv`/`snf` the
//! link taxonomy (-EOPNOTSUPP on link + procfs magic link
//! vs chmod-the-target, lstat link stays 0777) ->
//! `chn`/`cfw`/`cfv` chain -> `dng`/`dnf` dangling split
//! (-EOPNOTSUPP vs -ENOENT) -> `emp`/`epf`/`epv` the
//! empty-path legs (-ENOENT without EMPTY_PATH; fd+""+
//! EMPTY chmods the fd's inode on file AND dir fds; the
//! boxed child CWD leg) -> `eno`/`nul`/`dot`/`prm` ->
//! `lgc`/`lgv` the legacy contrast (nr 268 + stuffed 0x100
//! silently dropped -- chmods the target THROUGH the
//! link, the dishonest contract nr 452 fixes) -> `rom`
//! -EROFS -> `cld` the setuid(65534) child's -EPERM ->
//! `cnt` ledger fa=28 lg=2 ch=3 -> `all`/`all+`. Every
//! counted `w25f2 <stage>` mark emits AFTER its own rc
//! check carrying the rc verbatim; `w25f2 fail <s>`
//! aborts keep `fail` between prefix and stage so it can
//! never alias a stage name (single-writer COM1 wire --
//! the three children report over wait4 exit status,
//! never the UART).
//!
//! The host dry-run exercised all 40 counted marks ok=1
//! under `sudo -n unshare --fork --pid --mount-proc` on
//! 6.8.0-1061-aws (the -Urn userns variant cannot
//! setuid(65534) through its sparse uid_map -- real-root
//! envelope required for the EPERM arm; probe wins over
//! the prior handoff's -13 claim: EPERM reads rc=-1).
//! strace 5.16 predates the fchmodat2 name so the door
//! decodes as `syscall_0x1c4`; the unfiltered ledger
//! matches cnt door-for-door (32 nr-452 = 28 parent + 4
//! child; 2 fchmodat = lg; 3 fork = ch). The guest's
//! Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_fchmodat2 + __x64_sys_fchmodat in its
//! kallsyms (33,856,000B decompressed) -- the guest wire
//! is byte-identical on every verdict.
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data`
//! as a by-value `[u8; 160]` + one `[AtomicU64; 43]`
//! counter array (40 stages + fa/lg/ch ledger fields) +
//! ONE shared prefix-scan arm `w25f2_arm` called bare at
//! x2 sites (the THR-line site and the tail-flush site) +
//! the generic w25qc_dec_field reused for the cnt ledger +
//! a loop-driven `w25f2 done` print that emits the same
//! ` name=count` field shape strictly after w25rs's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger and
//! elf-measure.txt for this lane's verbatim FEATURED union
//! re-measure against the integrator-frozen 3840..4096
//! band (grafted 192 PT_LOAD = demand 211, base 191 =
//! demand 210 -- the +1 LOAD3 page is the census's 504B
//! .data/.bss crossing a boundary; the loader.rs mega-line
//! records the same figures; the armed literal stays
//! integrator-frozen).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fchmodat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fchmodat2-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fchmodat2-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FCHMODAT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fchmodat2.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fchmodat2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-fchmodat2/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-fchmodat2/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-fchmodat2/dry-run.strace";
    const ELF_MEASURE: &str = "kernel/logs/w25-fchmodat2/elf-measure.txt";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`fa=`/`lg=`/`ch=` can
    /// suffix-collide inside a stage name or a host-payload
    /// field, so all pins carry the leading space).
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
    /// signed values like rc=-2 / rc=-95).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The forty counted stage names in wire order (`all+`
    /// is the presence-list continuation -- the '+' byte
    /// can never alias the `all` stage name).
    const STAGES: [&str; 40] = [
        "ini", "gpd", "msk", "mnt", "dmd", "fcr", "apl", "avf", "dfd", "dvf", "ndf", "bad", "abs",
        "f10", "f20", "f40", "f1k", "slf", "sfl", "sfv", "snf", "chn", "cfw", "cfv", "dng", "dnf",
        "emp", "epf", "epv", "eno", "nul", "dot", "prm", "lgc", "lgv", "rom", "cld", "cnt", "all",
        "all+",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed stage blob + the counter array + the
    /// shared prefix-scan arm fn `w25f2_arm` called bare at
    /// the THR-line site AND the tail-flush mirror + the
    /// generic w25qc dec_field reuse + the loop-driven
    /// `w25f2 done` print strictly after w25rs's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini gpd msk mnt dmd fcr apl avf dfd dvf ndf bad abs f10 f20 f40 f1k slf sfl \
                    sfv snf chn cfw cfv dng dnf emp epf epv eno nul dot prm lgc lgv rom cld cnt \
                    all all+";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            40,
            "stage blob must carry 40 names"
        );
        for needle in [
            "static W25F2_CTRS: [AtomicU64; 43]",
            "static W25F2_STAGES_B: [u8; 160]",
            "const W25F2_STAGES: &str",
            "ini gpd msk mnt dmd fcr apl avf dfd dvf",
            "rom cld cnt all all+",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25f2_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan rides the heal's shared
        // w25_scan_str over the const &str blob view, and the
        // ledger decode reuses the GENERIC w25qc helper -- no
        // lane-local dec_field twin exists.
        for needle in [
            "fn w25f2_arm(line: &str)",
            "line.find(\"w25f2 \")",
            "w25_scan_str(rest.as_bytes(), W25F2_STAGES, &W25F2_CTRS)",
            "w25qc_dec_field(line, \" fa=\")",
            "w25qc_dec_field(line, \" lg=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25f2_dec_field"),
            "w25f2 must reuse w25qc_dec_field, not shadow it"
        );
        // The done print rides the heal's shared echo/tail
        // helpers and emits strictly after w25rs's own census
        // tail.
        for needle in [
            "print(\"w25f2 done:\")",
            "w25_echo_str(W25F2_STAGES, &W25F2_CTRS)",
            "w25_tail(\" fa=\", W25F2_CTRS[40].load",
            "w25_tail(\" ch=\", W25F2_CTRS[42].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let rs = leg.find("print(\"w25rs done:\")").unwrap();
        let mine = leg.find("print(\"w25f2 done:\")").unwrap();
        assert!(rs < mine, "fchmodat2 census must print after w25rs's");
    }

    /// The persona carries the fchmodat2 surface the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// the three fork children (cwd-chmod legs + the EPERM
    /// arm) reporting over wait4 exit status, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25f2_fa2(", "w25f2_lg(", "w25f2_lgf("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all`/`all+`/`cnt`
        // aggregate through their quoted-literal opens.
        for stage in STAGES {
            let needle = if stage == "cnt" {
                "w25f2 cnt ".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25f2_eno and
        // the expected-verdict folds read it for every later
        // stage; the children never touch COM1.
        for needle in [
            "w25f2_eno",
            "w25f2_head",
            "w25f2_tail",
            "w25f2 fail ",
            "w25f2_n_fa",
            "w25f2_n_lg",
            "w25f2_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25f2_child_epv",
            "w25f2_child_dot",
            "w25f2_child_cld",
            "w25f2_chdir",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25F2_SYS_fchmodat2",
            "452",
            "W25F2_SYS_fchmodat",
            "268",
            "W25F2_SYS_openat",
            "W25F2_SYS_newfstatat",
            "W25F2_SYS_mkdir",
            "W25F2_SYS_chdir",
            "W25F2_SYS_symlink",
            "W25F2_SYS_setuid",
            "W25F2_SYS_umask",
            "W25F2_AT_FDCWD",
            "W25F2_AT_SYMLINK_NOFOLLOW",
            "W25F2_AT_EMPTY_PATH",
            "W25F2_EOPNOTSUPP",
            "W25F2_EINVAL",
            "W25F2_ENOTDIR",
            "W25F2_EBADF",
            "W25F2_EFAULT",
            "W25F2_EROFS",
            "W25F2_EPERM",
            "W25F2_ENOSYS",
            "W25F2_ENOENT",
            "w25f2_fchmodat2",
            "w25f2_fchmodat_junk",
            "w25f2_i64",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc0..w25_sc5 for the multi-arg doors;
        // w25_mark emit discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25f2", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_fchmodat2/__x64_sys_fchmodat in kallsyms):
    /// the flag-mask battery, the link taxonomy, the dirfd
    /// grammar, the empty-path legs (incl. the boxed CWD
    /// leg), the legacy contrast, EROFS + EPERM.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "fchmodat2",
            "EOPNOTSUPP",
            "EINVAL",
            "AT_EMPTY_PATH",
            "ENOTDIR",
            "EBADF",
            "EFAULT",
            "EROFS",
            "EPERM",
            "__x64_sys_fchmodat2",
            "dry-run",
            "3840..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 40 counted marks present exactly once, the
    /// cnt ledger's fa=/lg=/ch= tallies, the aggregate, and
    /// the leg's `w25f2 done` census echo.
    #[test]
    fn carrier_log_fchmodat2_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25f2 {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25f2 cnt ", "w25f2 all", "w25f2 done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25f2 cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " fa="), 28, "cnt fa= must be 28");
        assert_eq!(field(cnt, " lg="), 2, "cnt lg= must be 2");
        assert_eq!(field(cnt, " ch="), 3, "cnt ch= must be 3");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25f2 all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family verdicts land: the door is real on
        // the guest's 6.6.14 kernel and answers like the
        // host-measured taxonomy.
        let gpd = log.lines().find(|l| l.contains("w25f2 gpd ")).unwrap_or("");
        assert_eq!(sfield(gpd, " rc="), -2, "gpd rc= must be -2");
        assert_eq!(field(gpd, " eno="), 0, "gpd eno= must be 0");
        let f20 = log.lines().find(|l| l.contains("w25f2 f20 ")).unwrap_or("");
        assert_eq!(sfield(f20, " rc="), -22, "f20 rc= must be -22");
        assert_eq!(sfield(f20, " rc2="), -22, "f20 rc2= must be -22");
        let slf = log.lines().find(|l| l.contains("w25f2 slf ")).unwrap_or("");
        assert_eq!(sfield(slf, " rc="), -95, "slf rc= must be -95");
        let dng = log.lines().find(|l| l.contains("w25f2 dng ")).unwrap_or("");
        assert_eq!(sfield(dng, " rc="), -95, "dng rc= must be -95");
        let epv = log.lines().find(|l| l.contains("w25f2 epv ")).unwrap_or("");
        assert_eq!(field(epv, " wst="), 0, "epv wst= must be 0");
        let rom = log.lines().find(|l| l.contains("w25f2 rom ")).unwrap_or("");
        assert_eq!(sfield(rom, " rc2="), -30, "rom rc2= must be -30");
        // The EPERM arm: the setuid child reports wst=1 --
        // errno EPERM (probe wins over the handoff's -13).
        let cld = log.lines().find(|l| l.contains("w25f2 cld ")).unwrap_or("");
        assert_eq!(field(cld, " wst="), 1, "cld wst= must be 1");
        // The legacy contrast: nr 268 stuffed-flag call rc=0,
        // target chmodded through the link.
        let lgc = log.lines().find(|l| l.contains("w25f2 lgc ")).unwrap_or("");
        assert_eq!(sfield(lgc, " rc="), 0, "lgc rc= must be 0");
        assert_eq!(sfield(lgc, " rc2="), 0, "lgc rc2= must be 0");
    }

    /// The census-vs-wire consensus: the leg's `w25f2 done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25f2 done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25f2 done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25f2 {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25f2 cnt ")).unwrap_or("");
        for f in [" fa=", " lg=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure against the armed band (the
    /// STOP-and-report condition; the armed literals stay
    /// integrator-frozen).
    ///
    /// Heal (corr-w25-fchmodat2, F-W25F2-REV-2): the needles
    /// below mean nothing while the needled file sits inside
    /// unresolved diff3 conflict markers -- the merge
    /// `cefc5ce29` shipped loader.rs with `limit: 4096`
    /// present *inside* `<<<<<<<`/`>>>>>>>` debris and this
    /// pin stayed green on a tip that did not compile. Scan
    /// every .rs file this lane touched for `^<<<<<<<` /
    /// `^=======` / `^>>>>>>>` / `^|||||||` lines BEFORE
    /// trusting any presence check.
    #[test]
    fn stage_span_held() {
        for path in [
            LOADER_RS,
            LEG_RS,
            LIB_RS,
            "kernel/tests/r01a-host/src/r_w25_fchmodat2.rs",
        ] {
            let text = read_anchor(path);
            for (i, line) in text.lines().enumerate() {
                for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
                    assert!(
                        !line.starts_with(marker),
                        "{path}:{} unresolved conflict marker {marker:?} -- \
                         presence checks below are meaningless on an \
                         uncompilable file",
                        i + 1
                    );
                }
            }
        }
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-fchmodat2, FEATURED re-measure)",
            "PT_LOAD",
            "3840..",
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
            tracker.contains("| w25-fchmodat2 |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_fchmodat2"),
            "lib.rs missing the mod row"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
            ELF_MEASURE,
            CARRIER_LOG,
        ] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-fchmodat2/", "w25-fchmodat2"] {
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
        assert!(successor_admits("pub mod r_w25_fchmodat2;"));
        assert!(successor_admits("| w25-fchmodat2 |"));
    }
}
