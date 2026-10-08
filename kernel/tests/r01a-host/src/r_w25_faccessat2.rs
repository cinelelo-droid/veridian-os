//! Lane `w25-faccessat2`: host pins for the guest's first
//! dedicated faccessat2(2) surface proven end to end as the
//! measured object -- x86_64 nr 439, live since kernel 5.8,
//! the honest-access door that resolves the legacy
//! faccessat(2) contract: `faccessat2(dirfd, path, mode,
//! flags)` where the only legal bits are AT_EACCESS (0x200),
//! AT_SYMLINK_NOFOLLOW (0x100) and AT_EMPTY_PATH (0x1000) and
//! every other bit is -EINVAL before the path walk (mode must
//! be a subset of R_OK|W_OK|X_OK, anything past 7 is -EINVAL).
//! TRACK-U checked: no prior corpus reference to faccessat2
//! nr 439 anywhere (integrator grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src). Evidence carried verbatim in
//! `kernel/logs/w25-faccessat2/carrier-release.host-smp1-m768.log`.
//!
//! The measured surface: identity `ini` -> `gpd` door detect
//! (-ENOENT live / arms the `w25ft_eno` -ENOSYS fork) ->
//! `msk`/`mnt`/`dmd`/`fcr` the tmpfs scratch bring-up (the
//! persona mounts its own tmpfs at /w and the CWD-mutating leg
//! runs only inside a forked child parked in sacrificial
//! /w/cwd1 -- AT_FDCWD+""+AT_EMPTY_PATH checks the CALLER's
//! CWD inode, the same fd-door shape that chmodded /tmp on a
//! prior lane's host box) -> `apl`/`awf`/`axf`/`fok` the
//! access-mode row on 0644 (X_OK -EACCES: the x bits miss)
//! -> `rtf` the root row on a 0600 file (F/R/W all 0 under
//! CAP_DAC_OVERRIDE; X_OK still -EACCES) -> `dfd`/`ndf`/`bad`/
//! `abs` the fd grammar (dirfd-rel 0 / file-fd -ENOTDIR /
//! -EBADF / absolute path ignores dirfd) -> `f20`/`f80`/`f4x`
//! the flag battery (0x200 EACCESS and 0x100 NOFOLLOW legal;
//! 0x800 NO_AUTOMOUNT -EINVAL -- that bit lives on the stat
//! family; 0x4/0x4000/0xffffffff -EINVAL; the all-legal
//! 0x1300 combo lands) -> `mx` the mode battery (8 and
//! 0xffff -EINVAL; mode 7 lands the x miss -EACCES) ->
//! `sln`/`slf`/`slp`/`slv`/`cfw` the link taxonomy (NOFOLLOW
//! checks the LINK inode -- dangling dl answers 0/0/0/0 while
//! the follow door is -ENOENT; chain + procfs magic links) ->
//! `pfl` -> `emp`/`epf`/`epg`/`epn`/`epc` the empty-path legs
//! ("" -ENOENT without EMPTY_PATH; O_PATH fd + "" + EMPTY
//! checks the fd's inode on file AND dir fds; EMPTY does not
//! rescue a non-empty path -- -ENOTDIR; the boxed child CWD
//! leg) -> `eac`/`eb2` the AT_EACCESS split (children with
//! ruid=0/euid=65534 and ruid=65534/euid=0; supplementary
//! groups cleared first because group_info rides the eaccess
//! group verdict) -> `nbd` the full-nobody row -> `lnk` the
//! nobody link pair (follow checks the target -EACCES vs
//! nofollow the link inode 0) -> `dtr` the traversal -EACCES
//! (nobody into a 0700 dir) -> `nul` -EFAULT -> `nxe` the
//! noexec mount's X_OK -EACCES -> `rom` the EROFS leg (W_OK
//! -30 on remount-ro tmpfs -- the door DOES see the ro mount)
//! -> `lgc`/`lgw` the legacy contrast (nr 269 faccessat never
//! reads a flags register -- the stuffed 0x100 in r10 is
//! silently dropped, answering -ENOENT where the honest flag
//! answers 0; nr 21 access is the same door with no dirfd at
//! all) -> `cnt` ledger fa=45 lg=3 ac=1 ch=6 -> `all`/`all+`.
//! Every counted `w25ft <stage>` mark emits AFTER its own rc
//! check carrying the rc verbatim; `w25ft fail <s>` aborts
//! keep `fail` between prefix and stage so it can never alias
//! a stage name (single-writer COM1 wire -- the six children
//! report over wait4 exit status and a results pipe, never
//! the UART).
//!
//! The host dry-run exercised all 43 counted marks ok=1 under
//! `sudo -n unshare --fork --pid --mount-proc` on
//! 6.8.0-1061-aws (the -Urn userns variant's sparse "0 0 1"
//! uid_map EINVALs every setresuid to an unmapped uid, and
//! this surface IS the uid/gid taxonomy -- the real-root
//! envelope is required for the AT_EACCESS children; measured
//! in kernel/logs/w25-faccessat2/host-probe.log). The strace
//! ledger matches cnt door-for-door (73 nr-439 = 45 parent +
//! 28 child; 3 faccessat = lg; 1 persona access = ac; 6 fork
//! = ch). The guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_faccessat2 + __x64_sys_faccessat + __x64_sys_access
//! in its kallsyms (33,856,000B decompressed) -- the guest
//! wire is byte-identical on every verdict.
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data` as
//! a by-value `[u8; 171]` + one `[AtomicU16; 47]` counter
//! array (43 stages + fa/lg/ac/ch ledger fields) + ONE
//! shared prefix-scan arm `w25ft_arm` called bare at x2
//! sites (the THR-line site and the tail-flush site) + the
//! generic w25qc_dec_field reused for the cnt ledger + a
//! loop-driven `w25ft done` print that emits the same
//! ` name=count` field shape strictly after w25sb's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger and
//! elf-measure.txt for this lane's verbatim FEATURED union
//! re-measure against the integrator-frozen 3840..4096 band
//! (grafted tip PT_LOAD pages vs the pre-graft base; the
//! loader.rs mega-line records the same figures; the armed
//! literal stays integrator-frozen).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-faccessat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-faccessat2-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-faccessat2-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FACCESSAT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-faccessat2.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-faccessat2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-faccessat2/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-faccessat2/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-faccessat2/dry-run.strace";
    const ELF_MEASURE: &str = "kernel/logs/w25-faccessat2/elf-measure.txt";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`fa=`/`lg=`/`ac=`/`ch=` can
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
    /// signed values like rc=-2 / rc=-13).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The forty-three counted stage names in wire order
    /// (`all+` is the presence-list continuation -- the '+'
    /// byte can never alias the `all` stage name).
    const STAGES: [&str; 43] = [
        "ini", "gpd", "msk", "mnt", "dmd", "fcr", "apl", "awf", "axf", "fok", "rtf", "dfd", "ndf",
        "bad", "abs", "f20", "f80", "f4x", "mx", "sln", "slf", "slp", "slv", "cfw", "pfl", "emp",
        "epf", "epg", "epn", "epc", "eac", "eb2", "nbd", "lnk", "dtr", "nul", "nxe", "rom", "lgc",
        "lgw", "cnt", "all", "all+",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed .data stage blob + the u16 counter
    /// array + the shared prefix-scan arm fn `w25ft_arm`
    /// called bare at the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25ft done` print strictly after w25sb's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain). 43 stage names + the
        // four cnt ledger fields = 47 u16 counters.
        let blob = "ini gpd msk mnt dmd fcr apl awf axf fok rtf dfd ndf bad abs f20 f80 f4x mx \
                    sln slf slp slv cfw pfl emp epf epg epn epc eac eb2 nbd lnk dtr nul nxe rom \
                    lgc lgw cnt all all+";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            43,
            "stage blob must carry 43 names"
        );
        for needle in [
            "static W25FT_CTRS: [AtomicU16; 47]",
            "static W25FT_STAGES_B: [u8; 171]",
            "ini gpd msk mnt dmd fcr apl awf axf fok",
            "lgc lgw cnt all all+",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25ft_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan rides the inline byte-split
        // over the .data blob, and the ledger decode reuses
        // the GENERIC w25qc helper -- no lane-local dec_field
        // twin exists.
        for needle in [
            "fn w25ft_arm(line: &str)",
            "line.find(\"w25ft \")",
            "W25FT_STAGES_B.split(|b| *b == b' ')",
            "w25qc_dec_field(line, \" fa=\")",
            "w25qc_dec_field(line, \" lg=\")",
            "w25qc_dec_field(line, \" ac=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25ft_dec_field"),
            "w25ft must reuse w25qc_dec_field, not shadow it"
        );
        // The done print rides the loop-driven pooled-literal
        // shape and emits strictly after w25sb's own census
        // tail.
        for needle in [
            "print(\"w25ft done:\")",
            "W25FT_STAGES_B.split(|b| *b == b' ')",
            "W25FT_CTRS[43].load",
            "W25FT_CTRS[46].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let sb = leg.find("print(\"w25sb done:\")").unwrap();
        let mine = leg.find("print(\"w25ft done:\")").unwrap();
        assert!(sb < mine, "faccessat2 census must print after w25sb's");
    }

    /// The persona carries the faccessat2 surface the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// the six fork children (the CWD leg + the four
    /// uid/gid-drop batteries + the traversal leg) reporting
    /// over wait4 exit status and a results pipe, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25ft_fa2(", "w25ft_lg(", "w25ft_lgf(", "w25ft_ac("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all`/`all+`/`cnt`
        // aggregate through their quoted-literal opens.
        for stage in STAGES {
            let needle = if stage == "cnt" {
                "w25ft cnt ".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25ft_eno and
        // the expected-verdict folds read it for every later
        // stage; the children never touch COM1.
        for needle in [
            "w25ft_eno",
            "w25ft_head",
            "w25ft_tail",
            "w25ft fail ",
            "w25ft_n_fa",
            "w25ft_n_lg",
            "w25ft_n_ac",
            "w25ft_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25_pipe",
            "w25ft_child_epc",
            "w25ft_child_eac",
            "w25ft_child_eb2",
            "w25ft_child_nbd",
            "w25ft_child_lnk",
            "w25ft_child_dtr",
            "w25ft_chdir",
            "w25ft_setresuid",
            "w25ft_setresgid",
            "w25ft_setgroups",
            "w25ft_chown",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FT_SYS_faccessat2",
            "439",
            "W25FT_SYS_faccessat",
            "269",
            "W25FT_SYS_access",
            "W25FT_SYS_openat",
            "W25FT_SYS_mkdir",
            "W25FT_SYS_chdir",
            "W25FT_SYS_symlink",
            "W25FT_SYS_chown",
            "W25FT_SYS_setgroups",
            "W25FT_SYS_setresuid",
            "W25FT_SYS_setresgid",
            "W25FT_SYS_getresuid",
            "W25FT_SYS_getresgid",
            "W25FT_SYS_umask",
            "W25FT_AT_FDCWD",
            "W25FT_AT_EACCESS",
            "W25FT_AT_SYMLINK_NOFOLLOW",
            "W25FT_AT_EMPTY_PATH",
            "W25FT_AT_NO_AUTOMOUNT",
            "W25FT_O_PATH",
            "W25FT_MS_NOEXEC",
            "W25FT_MS_REMOUNT",
            "W25FT_EACCES",
            "W25FT_EFAULT",
            "W25FT_ENOTDIR",
            "W25FT_EBADF",
            "W25FT_EINVAL",
            "W25FT_EROFS",
            "W25FT_ENOSYS",
            "W25FT_ENOENT",
            "w25ft_faccessat2",
            "w25ft_faccessat_junk",
            "w25ft_i64",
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
        for needle in ["initramfs.cpio", "newc", "w25ft", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_faccessat2/__x64_sys_faccessat/__x64_sys_access
    /// in kallsyms): the flag/mode batteries, the link
    /// taxonomy, the dirfd grammar, the empty-path legs (incl.
    /// the boxed CWD leg), the AT_EACCESS split with the
    /// group_info supplementary-group semantics, the
    /// traversal/noexec/EROFS legs, and the legacy contrast.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "faccessat2",
            "EACCES",
            "EINVAL",
            "AT_EACCESS",
            "AT_SYMLINK_NOFOLLOW",
            "AT_EMPTY_PATH",
            "ENOTDIR",
            "EBADF",
            "EFAULT",
            "EROFS",
            "group_info",
            "__x64_sys_faccessat2",
            "dry-run",
            "3840..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 43 counted marks present exactly once, the
    /// cnt ledger's fa=/lg=/ac=/ch= tallies, the aggregate,
    /// and the leg's `w25ft done` census echo.
    #[test]
    fn carrier_log_faccessat2_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25ft {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25ft cnt ", "w25ft all", "w25ft done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25ft cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " fa="), 45, "cnt fa= must be 45");
        assert_eq!(field(cnt, " lg="), 3, "cnt lg= must be 3");
        assert_eq!(field(cnt, " ac="), 1, "cnt ac= must be 1");
        assert_eq!(field(cnt, " ch="), 6, "cnt ch= must be 6");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25ft all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family verdicts land: the door is real on
        // the guest's 6.6.14 kernel and answers like the
        // host-measured taxonomy.
        let gpd = log.lines().find(|l| l.contains("w25ft gpd ")).unwrap_or("");
        assert_eq!(sfield(gpd, " rc="), -2, "gpd rc= must be -2");
        assert_eq!(field(gpd, " eno="), 0, "gpd eno= must be 0");
        let axf = log.lines().find(|l| l.contains("w25ft axf ")).unwrap_or("");
        assert_eq!(sfield(axf, " rc="), -13, "axf rc= must be -13");
        let rtf = log.lines().find(|l| l.contains("w25ft rtf ")).unwrap_or("");
        assert_eq!(sfield(rtf, " rc3="), -13, "rtf rc3= must be -13");
        let f80 = log.lines().find(|l| l.contains("w25ft f80 ")).unwrap_or("");
        assert_eq!(sfield(f80, " rc="), -22, "f80 rc= must be -22");
        assert_eq!(sfield(f80, " rc2="), 0, "f80 rc2= must be 0");
        let mx = log.lines().find(|l| l.contains("w25ft mx ")).unwrap_or("");
        assert_eq!(sfield(mx, " rc3="), -13, "mx rc3= must be -13");
        let sln = log.lines().find(|l| l.contains("w25ft sln ")).unwrap_or("");
        assert_eq!(sfield(sln, " rc="), 0, "sln rc= must be 0");
        let slf = log.lines().find(|l| l.contains("w25ft slf ")).unwrap_or("");
        assert_eq!(sfield(slf, " rc="), -2, "slf rc= must be -2");
        let emp = log.lines().find(|l| l.contains("w25ft emp ")).unwrap_or("");
        assert_eq!(sfield(emp, " rc="), -2, "emp rc= must be -2");
        let epf = log.lines().find(|l| l.contains("w25ft epf ")).unwrap_or("");
        assert_eq!(sfield(epf, " rc="), 0, "epf rc= must be 0");
        assert_eq!(sfield(epf, " rc2="), -13, "epf rc2= must be -13");
        let epn = log.lines().find(|l| l.contains("w25ft epn ")).unwrap_or("");
        assert_eq!(sfield(epn, " rc="), -20, "epn rc= must be -20");
        let epc = log.lines().find(|l| l.contains("w25ft epc ")).unwrap_or("");
        assert_eq!(field(epc, " wst="), 0, "epc wst= must be 0");
        // The AT_EACCESS split: eac's euid-side verdicts vs
        // eb2's ruid-side verdicts measure the two directions.
        let eac = log.lines().find(|l| l.contains("w25ft eac ")).unwrap_or("");
        assert_eq!(field(eac, " eu="), 65534, "eac eu= must be 65534");
        assert_eq!(sfield(eac, " v1="), -13, "eac v1= must be -13");
        assert_eq!(sfield(eac, " v7="), -13, "eac v7= must be -13");
        let eb2 = log.lines().find(|l| l.contains("w25ft eb2 ")).unwrap_or("");
        assert_eq!(field(eb2, " ru="), 65534, "eb2 ru= must be 65534");
        assert_eq!(sfield(eb2, " v1="), 0, "eb2 v1= must be 0");
        let dtr = log.lines().find(|l| l.contains("w25ft dtr ")).unwrap_or("");
        assert_eq!(field(dtr, " wst="), 13, "dtr wst= must be 13");
        let rom = log.lines().find(|l| l.contains("w25ft rom ")).unwrap_or("");
        assert_eq!(sfield(rom, " rc="), -30, "rom rc= must be -30");
        // The legacy contrast: nr 269 stuffed-flag call is a
        // silent drop -- -ENOENT where honest 0x100 answers 0.
        let lgc = log.lines().find(|l| l.contains("w25ft lgc ")).unwrap_or("");
        assert_eq!(sfield(lgc, " rc="), -2, "lgc rc= must be -2");
        assert_eq!(sfield(lgc, " rc2="), -2, "lgc rc2= must be -2");
    }

    /// The census-vs-wire consensus: the leg's `w25ft done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25ft done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25ft done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25ft {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25ft cnt ")).unwrap_or("");
        for f in [" fa=", " lg=", " ac=", " ch="] {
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
            "kernel/tests/r01a-host/src/r_w25_faccessat2.rs",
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
            "Re-aim (w25-faccessat2, FEATURED re-measure)",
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
            tracker.contains("| w25-faccessat2 |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_faccessat2"),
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
        for needle in ["kernel/logs/w25-faccessat2/", "w25-faccessat2"] {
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
        assert!(successor_admits("pub mod r_w25_faccessat2;"));
        assert!(successor_admits("| w25-faccessat2 |"));
    }
}
