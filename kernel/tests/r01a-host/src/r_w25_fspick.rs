//! Lane `w25-fspick`: host pins for the guest's first
//! dedicated fspick(2) surface proven end to end as the
//! measured object -- x86_64 nr 433, live since kernel 5.8,
//! the detached-mount door of the new mount API:
//! `fspick(dirfd, path, flags)` returns a "pick" -- an
//! fscontext fd whose purpose is RECONFIGURE
//! (fscontext_for_reconfigure) -- on an existing mount
//! object, which fsconfig(2) then reconfigures
//! (FSCONFIG_SET_FLAG remount semantics). TRACK-U checked:
//! no prior corpus reference to fspick nr 433 anywhere
//! (integrator grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src). Evidence carried verbatim in
//! `kernel/logs/w25-fspick/carrier-release.host-smp1-m768.log`.
//!
//! WIRE-TAG DISCLOSURE: the dispatch specified `w25fp`, but
//! that pair is taken by the w25-fifo lane (its `w25fp `
//! marks + `w25fp done:` ledger are committed at tip). This
//! lane wires `w25pi` (grep-verified free across tools/,
//! vmm_smoke/, kernel/tests/, init/src/, docs/tracku/); the
//! disclosure rides the sidecar + lane doc + this header.
//!
//! The measured surface: identity `ini` (pid 1, ppid 0) ->
//! `dir` the two mountpoint dirs on the cpio rootfs ->
//! `mnt` the tmpfs fixtures + the inside-the-mount tree
//! (sub / probe.txt / dangling lnk / lnk2->/proc -- created
//! AFTER the mounts land: the dry-run caught the wrong order
//! real-time, a rootfs-ghosted path answers -ENOENT, the
//! wrong taxonomy) -> `pic` the pick mints an
//! anon_inode:[fscontext] fd -> `rln` readlink proves the
//! identity verbatim (rl=22) -> `vrb` the picked-fd verb
//! table (CMD_CREATE -EBUSY, bogus key -EINVAL, cmd 99
//! -EOPNOTSUPP, fsmount -EBUSY, unstaged RECONFIGURE no-op 0)
//! -> `nos`/`ndv`/`nxe` the MNT-flag verbs refuse -EINVAL at
//! parse (tmpfs's param table carries no MNT flags -- the
//! honest measurement of what a picked-fd reconfigure honors
//! on THIS fs) -> `ro`/`rwb` the rw<->ro round trip
//! (mounts shows ro, a post-ro write goes -EROFS, rw back
//! restores write) -> `sz8` the fs-native verb
//! (size=8m flips statfs f_blocks 1024->2048) -> `flg` the
//! unknown-bit battery (0x10/0x1000/~0 -> -EINVAL) -> `clx`
//! CLOEXEC arms FD_CLOEXEC vs flag-0's clear -> `nam`
//! NO_AUTOMOUNT mints -> `sbd`/`rgf`/`ddt`/`lkf`/`lkn` the
//! mount-ROOT-only grammar (subdir -EINVAL, regfile -EINVAL,
//! `sub/..` back to the root mints, dangling-link follow
//! -ENOENT, NOFOLLOW link -EINVAL -- the link's own object is
//! never a mount root) -> `epf`/`epg`/`epn`/`epc` the
//! empty-path legs (O_PATH fd + "" + EMPTY picks the fd's
//! root; "" without the flag -ENOENT; O_PATH on a subdir
//! -EINVAL; AT_FDCWD+""+EMPTY picks the caller's CWD -- the
//! persona chdirs to "/" first so the leg is pinned at the
//! rootfs mount root, no fork needed) -> `dfd` the dirfd
//! grammar (dirfd-rel mints, "." mints, "sub" -EINVAL,
//! file-fd -ENOTDIR, dead fd -EBADF, dead-fd+abs ignores
//! dirfd) -> `neo`/`ntd`/`nul` the path edges (-ENOENT,
//! -ENOTDIR, -EFAULT) -> `rfs` the rootfs rw reconfigure
//! (pid-1's own mountns owns it -- lands 0) -> `ebs` the
//! pinned-mount -EBUSY teardown -> `um2` close-all then
//! umount2 0/0 + post-umount -ENOENT -> `cnt` ledger
//! pk/cf/fm/mt/um -> `all`/`all+`. Every counted `w25pi
//! <stage>` mark emits AFTER its own rc check carrying the
//! rc verbatim; `w25pi fail <s>` aborts keep `fail` between
//! prefix and stage so it can never alias a stage name
//! (single-writer COM1 wire, one process, no children).
//!
//! The host dry-run exercised all 34 counted marks ok=1
//! under `sudo -n unshare --fork --pid --mount-proc` on
//! 6.8.0-1061-aws (real-root pid+mount ns mirroring guest
//! pid-1's full caps; the probe additionally re-verified the
//! foreign-sb legs under the -Urn userns wrapper: rootfs
//! reconf -EPERM there vs ours 0 -- measured in
//! kernel/logs/w25-fspick/host-probe.log). The strace ledger
//! matches cnt door-for-door (52 fspick|fsconfig|fsmount
//! hits). The guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_fspick + sys_enter_fspick + sys_exit_fspick in
//! its kallsyms (33,856,000B decompressed, fsopen/fsconfig/
//! fsmount/move_mount/open_tree all present) -- the guest
//! wire is byte-identical on every verdict.
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data` as
//! a by-value `[u8; 135]` + one `[AtomicU16; 39]` counter
//! array (34 stages + pk/cf/fm/mt/um ledger fields) + ONE
//! shared prefix-scan arm `w25pi_arm` called bare at x2
//! sites (the THR-line site and the tail-flush site) + the
//! generic w25qc_dec_field reused for the cnt ledger + a
//! loop-driven `w25pi done` print that emits the same
//! ` name=count` field shape strictly after w25ft's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger and
//! elf-measure.txt for this lane's verbatim FEATURED union
//! re-measure against the integrator-frozen 3840..4096 band
//! (grafted tip 193 PT_LOAD pages demand 212 vs the
//! pre-graft base's identical 212 -- LOAD1's 163rd page
//! absorbed the arm code; +24B LOAD2 +208B LOAD3 in-page;
//! the loader.rs mega-line records the same figures; the
//! armed literal stays integrator-frozen).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fspick-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fspick-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fspick-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FSPICK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fspick.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fspick/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-fspick/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-fspick/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-fspick/dry-run.strace";
    const ELF_MEASURE: &str = "kernel/logs/w25-fspick/elf-measure.txt";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`pk=`/`cf=`/`fm=`/`mt=`/`um=`
    /// can suffix-collide inside a stage name or a
    /// host-payload field, so all pins carry the leading
    /// space).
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
    /// signed values like rc=-22 / fd=4).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-four counted stage names in wire order
    /// (`all+` is the presence-list continuation -- the '+'
    /// byte can never alias the `all` stage name).
    const STAGES: [&str; 34] = [
        "ini", "dir", "mnt", "pic", "rln", "vrb", "nos", "ndv", "nxe", "ro", "rwb", "sz8", "flg",
        "clx", "nam", "sbd", "rgf", "ddt", "lkf", "lkn", "epf", "epg", "epn", "epc", "dfd", "neo",
        "ntd", "nul", "rfs", "ebs", "um2", "cnt", "all", "all+",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed .data stage blob + the u16 counter
    /// array + the shared prefix-scan arm fn `w25pi_arm`
    /// called bare at the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25pi done` print strictly after w25ft's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape.
        // 34 stage names + the five cnt ledger fields = 39 u16
        // counters.
        let blob =
            "ini dir mnt pic rln vrb nos ndv nxe ro rwb sz8 flg clx nam sbd rgf ddt lkf lkn \
                    epf epg epn epc dfd neo ntd nul rfs ebs um2 cnt all all+";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            34,
            "stage blob must carry 34 names"
        );
        for needle in [
            "static W25PI_CTRS: [AtomicU16; 39]",
            "static W25PI_STAGES_B: [u8; 135]",
            "ini dir mnt pic rln vrb nos ndv nxe ro rwb sz8",
            "rfs ebs um2 cnt all all+",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25pi_arm({site});");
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
            "fn w25pi_arm(line: &str)",
            "line.find(\"w25pi \")",
            "W25PI_STAGES_B.split(|b| *b == b' ')",
            "w25qc_dec_field(line, \" pk=\")",
            "w25qc_dec_field(line, \" cf=\")",
            "w25qc_dec_field(line, \" fm=\")",
            "w25qc_dec_field(line, \" mt=\")",
            "w25qc_dec_field(line, \" um=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25pi_dec_field"),
            "w25pi must reuse w25qc_dec_field, not shadow it"
        );
        // The done print rides the loop-driven pooled-literal
        // shape and emits strictly after w25ft's own census
        // tail.
        for needle in [
            "print(\"w25pi done:\")",
            "W25PI_STAGES_B.split(|b| *b == b' ')",
            "W25PI_CTRS[34].load",
            "W25PI_CTRS[38].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let ft = leg.find("print(\"w25ft done:\")").unwrap();
        let mine = leg.find("print(\"w25pi done:\")").unwrap();
        assert!(ft < mine, "fspick census must print after w25ft's");
    }

    /// The persona carries the fspick surface the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// bounce bound, the emit-after-check discipline, the
    /// call ledger, the mount/teardown helpers, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in [
            "w25pi_pick(",
            "w25pi_cfg(",
            "w25pi_fsm(",
            "w25pi_mnt(",
            "w25pi_umt(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all`/`all+`/`cnt`
        // aggregate through their quoted-literal opens.
        for stage in STAGES {
            let needle = format!("\"{stage}\"");
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS bounce bound + emit-after-check helpers +
        // the door tally fields + the mounts-token scanner +
        // the CWD pin + the tail park.
        for needle in [
            "w25pi_bnd",
            "w25pi_head",
            "w25pi_tail",
            "w25pi fail ",
            "w25pi_n_pk",
            "w25pi_n_cf",
            "w25pi_n_fm",
            "w25pi_n_mt",
            "w25pi_n_um",
            "w25pi_mount_opt",
            "w25pi_chdir",
            "w25pi_statfs",
            "w25pi_readlink",
            "w25pi_fcntl",
            "w25pi_symlink",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PI_SYS_fspick",
            "433",
            "W25PI_SYS_fsconfig",
            "431",
            "W25PI_SYS_fsmount",
            "432",
            "W25PI_SYS_mount",
            "W25PI_SYS_umount2",
            "W25PI_SYS_readlink",
            "W25PI_SYS_statfs",
            "W25PI_SYS_fcntl",
            "W25PI_SYS_chdir",
            "W25PI_SYS_symlink",
            "W25PI_SYS_mkdir",
            "W25PI_SYS_newstat",
            "W25PI_SYS_clock_gettime",
            "W25PI_AT_FDCWD",
            "W25PI_FSPICK_CLOEXEC",
            "W25PI_FSPICK_SYMLINK_NOFOLLOW",
            "W25PI_FSPICK_NO_AUTOMOUNT",
            "W25PI_FSPICK_EMPTY_PATH",
            "W25PI_FSCONFIG_SET_FLAG",
            "W25PI_FSCONFIG_SET_STRING",
            "W25PI_FSCONFIG_CMD_CREATE",
            "W25PI_FSCONFIG_CMD_RECONFIGURE",
            "W25PI_O_PATH",
            "W25PI_O_DIRECTORY",
            "W25PI_F_GETFD",
            "W25PI_FD_CLOEXEC",
            "W25PI_EPERM",
            "W25PI_ENOENT",
            "W25PI_EBADF",
            "W25PI_EFAULT",
            "W25PI_EBUSY",
            "W25PI_ENOTDIR",
            "W25PI_EINVAL",
            "W25PI_EROFS",
            "W25PI_ENOSYS",
            "W25PI_EOPNOTSUPP",
            "w25pi_fspick",
            "w25pi_fsconfig",
            "w25pi_fsmount",
            "w25pi_statfs",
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
        for needle in ["initramfs.cpio", "newc", "w25pi", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_fspick + the enter/exit frame symbols in
    /// kallsyms): the flag battery, the mount-root-only
    /// grammar, the dirfd grammar, the empty-path legs (incl.
    /// the pinned-CWD leg), the picked-fd verb table, the
    /// tmpfs MNT-flag refusals, the rw<->ro round trip, the
    /// fs-native size verb, and the -EBUSY pinned teardown.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "fspick",
            "fsconfig",
            "fsmount",
            "anon_inode:[fscontext]",
            "FSPICK_CLOEXEC",
            "FSPICK_SYMLINK_NOFOLLOW",
            "FSPICK_NO_AUTOMOUNT",
            "FSPICK_EMPTY_PATH",
            "CMD_RECONFIGURE",
            "EINVAL",
            "ENOENT",
            "ENOTDIR",
            "EBADF",
            "EFAULT",
            "EBUSY",
            "EROFS",
            "EOPNOTSUPP",
            "__x64_sys_fspick",
            "dry-run",
            "3840..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 34 counted marks present exactly once, the
    /// cnt ledger's pk=/cf=/fm=/mt=/um= tallies, the
    /// aggregate, and the leg's `w25pi done` census echo.
    #[test]
    fn carrier_log_fspick_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25pi {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25pi cnt ", "w25pi all", "w25pi done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25pi cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " pk="), 33, "cnt pk= must be 33");
        assert_eq!(field(cnt, " cf="), 18, "cnt cf= must be 18");
        assert_eq!(field(cnt, " fm="), 1, "cnt fm= must be 1");
        assert_eq!(field(cnt, " mt="), 2, "cnt mt= must be 2");
        assert_eq!(field(cnt, " um="), 3, "cnt um= must be 3");
        // The all mark aggregates the per-stage presence list.
        let all = log.lines().find(|l| l.contains("w25pi all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family verdicts land: the door is real on
        // the guest's 6.6.14 kernel and answers like the
        // host-measured taxonomy.
        let pic = log.lines().find(|l| l.contains("w25pi pic ")).unwrap_or("");
        assert!(sfield(pic, " fd=") >= 0, "pic fd= must mint");
        let rln = log.lines().find(|l| l.contains("w25pi rln ")).unwrap_or("");
        assert_eq!(sfield(rln, " rl="), 22, "rln rl= must be 22");
        assert_eq!(field(rln, " tag="), 1, "rln tag= must be 1");
        let vrb = log.lines().find(|l| l.contains("w25pi vrb ")).unwrap_or("");
        assert_eq!(sfield(vrb, " cre="), -16, "vrb cre= must be -16");
        assert_eq!(sfield(vrb, " bog="), -22, "vrb bog= must be -22");
        assert_eq!(sfield(vrb, " c99="), -95, "vrb c99= must be -95");
        assert_eq!(sfield(vrb, " fsm="), -16, "vrb fsm= must be -16");
        let nos = log.lines().find(|l| l.contains("w25pi nos ")).unwrap_or("");
        assert_eq!(sfield(nos, " set="), -22, "nos set= must be -22");
        let ro = log.lines().find(|l| l.contains("w25pi ro ")).unwrap_or("");
        assert_eq!(sfield(ro, " set="), 0, "ro set= must be 0");
        assert_eq!(field(ro, " mro="), 1, "ro mro= must be 1");
        assert_eq!(sfield(ro, " wr="), -30, "ro wr= must be -30");
        let rwb = log.lines().find(|l| l.contains("w25pi rwb ")).unwrap_or("");
        assert_eq!(sfield(rwb, " wr="), 1, "rwb wr= must be 1");
        let sz8 = log.lines().find(|l| l.contains("w25pi sz8 ")).unwrap_or("");
        assert_eq!(field(sz8, " blk="), 2048, "sz8 blk= must be 2048");
        let flg = log.lines().find(|l| l.contains("w25pi flg ")).unwrap_or("");
        assert_eq!(sfield(flg, " a="), -22, "flg a= must be -22");
        assert_eq!(sfield(flg, " b="), -22, "flg b= must be -22");
        assert_eq!(sfield(flg, " c="), -22, "flg c= must be -22");
        let clx = log.lines().find(|l| l.contains("w25pi clx ")).unwrap_or("");
        assert_eq!(field(clx, " clo="), 1, "clx clo= must be 1");
        assert_eq!(field(clx, " clo2="), 0, "clx clo2= must be 0");
        let sbd = log.lines().find(|l| l.contains("w25pi sbd ")).unwrap_or("");
        assert_eq!(sfield(sbd, " rc="), -22, "sbd rc= must be -22");
        let ddt = log.lines().find(|l| l.contains("w25pi ddt ")).unwrap_or("");
        assert!(sfield(ddt, " fd=") >= 0, "ddt fd= must mint");
        let lkf = log.lines().find(|l| l.contains("w25pi lkf ")).unwrap_or("");
        assert_eq!(sfield(lkf, " rc="), -2, "lkf rc= must be -2");
        let lkn = log.lines().find(|l| l.contains("w25pi lkn ")).unwrap_or("");
        assert_eq!(sfield(lkn, " rc="), -22, "lkn rc= must be -22");
        let epg = log.lines().find(|l| l.contains("w25pi epg ")).unwrap_or("");
        assert_eq!(sfield(epg, " rc="), -2, "epg rc= must be -2");
        let epn = log.lines().find(|l| l.contains("w25pi epn ")).unwrap_or("");
        assert_eq!(sfield(epn, " rc="), -22, "epn rc= must be -22");
        let epc = log.lines().find(|l| l.contains("w25pi epc ")).unwrap_or("");
        assert!(sfield(epc, " fd=") >= 0, "epc fd= must mint");
        let dfd = log.lines().find(|l| l.contains("w25pi dfd ")).unwrap_or("");
        assert!(sfield(dfd, " a=") >= 0, "dfd a= must mint");
        assert_eq!(sfield(dfd, " c="), -22, "dfd c= must be -22");
        assert_eq!(sfield(dfd, " d="), -20, "dfd d= must be -20");
        assert_eq!(sfield(dfd, " e="), -9, "dfd e= must be -9");
        assert!(sfield(dfd, " f=") >= 0, "dfd f= must mint");
        let neo = log.lines().find(|l| l.contains("w25pi neo ")).unwrap_or("");
        assert_eq!(sfield(neo, " rc="), -2, "neo rc= must be -2");
        let ntd = log.lines().find(|l| l.contains("w25pi ntd ")).unwrap_or("");
        assert_eq!(sfield(ntd, " rc="), -20, "ntd rc= must be -20");
        let nul = log.lines().find(|l| l.contains("w25pi nul ")).unwrap_or("");
        assert_eq!(sfield(nul, " rc="), -14, "nul rc= must be -14");
        let ebs = log.lines().find(|l| l.contains("w25pi ebs ")).unwrap_or("");
        assert_eq!(sfield(ebs, " rc="), -16, "ebs rc= must be -16");
        let um2 = log.lines().find(|l| l.contains("w25pi um2 ")).unwrap_or("");
        assert_eq!(sfield(um2, " u1="), 0, "um2 u1= must be 0");
        assert_eq!(sfield(um2, " u2="), 0, "um2 u2= must be 0");
        assert_eq!(sfield(um2, " neg="), -2, "um2 neg= must be -2");
    }

    /// The census-vs-wire consensus: the leg's `w25pi done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25pi done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25pi done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25pi {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25pi cnt ")).unwrap_or("");
        for f in [" pk=", " cf=", " fm=", " mt=", " um="] {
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
    /// present *inside* `<<<<<<<`/`>>>>>>>` debris and that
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
            "kernel/tests/r01a-host/src/r_w25_fspick.rs",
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
            "Re-aim (w25-fspick, FEATURED re-measure)",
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
            tracker.contains("| w25-fspick |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("r_w25_fspick"), "lib.rs missing the mod row");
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
        for needle in ["kernel/logs/w25-fspick/", "w25-fspick"] {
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
        assert!(successor_admits("pub mod r_w25_fspick;"));
        assert!(successor_admits("| w25-fspick |"));
    }
}
