//! Lane `w25-handle-at`: host pins for the guest's
//! name_to_handle_at(2)/open_by_handle_at(2) file-handle
//! surface proven end to end as the measured object for the
//! first time -- TRACK-U checked: neither name_to_handle_at
//! nor open_by_handle_at appeared anywhere in the guest
//! corpus (nrs 303/304 were never called -- a corpus grep
//! finds only uClibc compile lines in build logs, and no
//! persona door ever carried the file_handle ABI or the
//! AT_ handle flags) -- inside the guest's own Linux kernel
//! under the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probe first (ini persona check), the fixture
//! (fix: the work dir gets its own tmpfs mount so the handle
//! verdicts name tmpfs' generic_fh encoding whatever rootfs
//! is + the 24-byte payload file + an inner dir + a symlink
//! + the second mount point + the ramfs point + the
//! long-lived mount/path/dir fds), then the mint doors (bsc
//! the basic mint with ht/hb/mnt/hx; rep the deterministic
//! repeat; dfd the dirfd scoping "../pp" + absolute-override
//! pair; emp the AT_EMPTY_PATH fd door; sln the nofollow
//! link's-own mint; slf the AT_SYMLINK_FOLLOW target mint;
//! fid the AT_HANDLE_FID accept; drh the directory handle
//! plus its obh re-open; dev the devtmpfs /dev/null mint),
//! then mnt the mount_id contrast across the second tmpfs,
//! then the re-open doors (obh same-inode + payload readback;
//! opf the O_PATH flavor; omf the mount_fd contract -- any
//! open fd on the same sb works, O_PATH refuses -EBADF), then
//! xsb the cross-superblock bound (-ESTALE), then epm the
//! CAP_DAC_READ_SEARCH gate (a setuid(65534) child's obh
//! answers -EPERM while its n2h still succeeds -- the cap
//! gates the re-open, not the mint), then the refusal
//! taxonomy verbatim (esz -EOVERFLOW size band with the
//! need= writeback and -EINVAL at 129; efl -EINVAL flags;
//! efa -EFAULT bad pointers x3; eno -ENOENT missing+empty;
//! ebd -EBADF bad dirfd + -ENOTDIR regfile dirfd; eop
//! -EOPNOTSUPP proc+sys+ramfs; est -ESTALE stale+truncated
//! plus the advisory-type finding -- a wrong handle_type on
//! valid bytes still opens; ein -EINVAL obh sizes + -EBADF
//! mount fd), then cls the teardown (13 rc==0 ops), the cnt
//! ledger (ha/ob/io/mt call counts), and the all aggregate.
//! Every mark emits AFTER its own rc check carrying the rc
//! verbatim. The leg's new `w25ha done` census counts the
//! twenty-eight stage markers plus the cnt mark's per-call
//! ledger fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-handle-at-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-handle-at-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-handle-at-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_HANDLE_AT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-handle-at.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `ha=`/`ob=`/`io=`/`mt=` are prefix/suffix-collidable
    /// inside the stage names and other fields.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-9 / rc=-116).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the twenty-eight per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25ha done` census
    /// print naming every counter -- printing strictly after
    /// w25-copy-file-range's own `w25cf done:` census (source
    /// order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ha_ini",
            "let mut w25ha_fix",
            "let mut w25ha_bsc",
            "let mut w25ha_rep",
            "let mut w25ha_dfd",
            "let mut w25ha_emp",
            "let mut w25ha_sln",
            "let mut w25ha_slf",
            "let mut w25ha_fid",
            "let mut w25ha_drh",
            "let mut w25ha_dev",
            "let mut w25ha_mnt",
            "let mut w25ha_obh",
            "let mut w25ha_opf",
            "let mut w25ha_omf",
            "let mut w25ha_xsb",
            "let mut w25ha_epm",
            "let mut w25ha_esz",
            "let mut w25ha_efl",
            "let mut w25ha_efa",
            "let mut w25ha_eno",
            "let mut w25ha_ebd",
            "let mut w25ha_eop",
            "let mut w25ha_est",
            "let mut w25ha_ein",
            "let mut w25ha_cls",
            "let mut w25ha_cnt",
            "let mut w25ha_all",
            "let mut w25ha_ha",
            "let mut w25ha_ob",
            "let mut w25ha_io",
            "let mut w25ha_mt",
            "contains(\"w25ha ini \")",
            "contains(\"w25ha fix \")",
            "contains(\"w25ha bsc \")",
            "contains(\"w25ha rep \")",
            "contains(\"w25ha dfd \")",
            "contains(\"w25ha emp \")",
            "contains(\"w25ha sln \")",
            "contains(\"w25ha slf \")",
            "contains(\"w25ha fid \")",
            "contains(\"w25ha drh \")",
            "contains(\"w25ha dev \")",
            "contains(\"w25ha mnt \")",
            "contains(\"w25ha obh \")",
            "contains(\"w25ha opf \")",
            "contains(\"w25ha omf \")",
            "contains(\"w25ha xsb \")",
            "contains(\"w25ha epm \")",
            "contains(\"w25ha esz \")",
            "contains(\"w25ha efl \")",
            "contains(\"w25ha efa \")",
            "contains(\"w25ha eno \")",
            "contains(\"w25ha ebd \")",
            "contains(\"w25ha eop \")",
            "contains(\"w25ha est \")",
            "contains(\"w25ha ein \")",
            "contains(\"w25ha cls \")",
            "contains(\"w25ha cnt \")",
            "contains(\"w25ha all \")",
            "w25ha done: ini=",
            "fn w25ha_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-eight scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ha_ini += 1",
            "w25ha_fix += 1",
            "w25ha_bsc += 1",
            "w25ha_rep += 1",
            "w25ha_dfd += 1",
            "w25ha_emp += 1",
            "w25ha_sln += 1",
            "w25ha_slf += 1",
            "w25ha_fid += 1",
            "w25ha_drh += 1",
            "w25ha_dev += 1",
            "w25ha_mnt += 1",
            "w25ha_obh += 1",
            "w25ha_opf += 1",
            "w25ha_omf += 1",
            "w25ha_xsb += 1",
            "w25ha_epm += 1",
            "w25ha_esz += 1",
            "w25ha_efl += 1",
            "w25ha_efa += 1",
            "w25ha_eno += 1",
            "w25ha_ebd += 1",
            "w25ha_eop += 1",
            "w25ha_est += 1",
            "w25ha_ein += 1",
            "w25ha_cls += 1",
            "w25ha_cnt += 1",
            "w25ha_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "fix", "bsc", "rep", "dfd", "emp", "sln", "slf", "fid", "drh", "dev", "mnt",
            "obh", "opf", "omf", "xsb", "epm", "esz", "efl", "efa", "eno", "ebd", "eop", "est",
            "ein", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25ha {stage} \") {{"))
                    .count(),
                2,
                "w25ha {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-copy-file-range's `w25cf done: ini=` line -- the
        // prior sibling census.
        let prior = leg.find("w25cf done: ini=").unwrap();
        let mine = leg.find("w25ha done: ini=").unwrap();
        assert!(prior < mine, "handle-at census must print after cfr's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `ha=`/`ob=`/
        // `io=`/`mt=` would suffix-collide with stage fields on
        // the cnt line itself.
        for needle in [
            "w25ha_dec_field(uart.line(n), \" ha=\")",
            "w25ha_dec_field(uart.line(n), \" ob=\")",
            "w25ha_dec_field(uart.line(n), \" io=\")",
            "w25ha_dec_field(uart.line(n), \" mt=\")",
            "w25ha_dec_field(uart.line(uart.pending()), \" ha=\")",
            "w25ha_dec_field(uart.line(uart.pending()), \" ob=\")",
            "w25ha_dec_field(uart.line(uart.pending()), \" io=\")",
            "w25ha_dec_field(uart.line(uart.pending()), \" mt=\")",
            "print(\" ha=\");",
            "print(\" ob=\");",
            "print(\" io=\");",
            "print(\" mt=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25ha_ha +=", "w25ha_ob +=", "w25ha_io +=", "w25ha_mt +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the handle surface the evidence
    /// flows through: the identity probe, the fixture, the
    /// mint doors, the dirfd trio, the symlink pair, the flag
    /// leg, the dir/devtmpfs mints, the mount_id contrast, the
    /// re-open doors, the cross-superblock bound, the CAP gate,
    /// the refusal taxonomy, the teardown, the ledger, the
    /// aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25ha ini pid=",
            "w25ha fix rc=",
            "w25ha bsc rc=",
            "w25ha rep rc=",
            "w25ha dfd rc=",
            "w25ha emp rc=",
            "w25ha sln rc=",
            "w25ha slf rc=",
            "w25ha fid rc=",
            "w25ha drh rc=",
            "w25ha dev rc=",
            "w25ha mnt mrc=",
            "w25ha obh rc=",
            "w25ha opf rc=",
            "w25ha omf rc=",
            "w25ha xsb rc=",
            "w25ha epm rc=",
            "w25ha esz rc=",
            "w25ha efl rc=",
            "w25ha efa rc=",
            "w25ha eno rc=",
            "w25ha ebd rc=",
            "w25ha eop rc=",
            "w25ha est rc=",
            "w25ha ein rc=",
            "w25ha cls u=",
            "w25ha cnt ha=",
            "w25ha all ini=",
            "w25ha fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-handle-at-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: twenty-five name_to_handle_at call
        // sites (twenty-four counted in the parent ledger plus
        // the epm child's uncounted leg) and fourteen
        // open_by_handle_at call sites (thirteen counted plus
        // the child's -EPERM door).
        assert_eq!(
            init.matches("w25ha_n2h(").count(),
            25,
            "expected 25 w25ha_n2h door call sites"
        );
        assert_eq!(
            init.matches("w25ha_obh(").count(),
            14,
            "expected 14 w25ha_obh door call sites"
        );
        assert_eq!(
            init.matches("w25ha_mount_fs(").count(),
            3,
            "expected 3 w25ha_mount_fs door call sites"
        );
        assert_eq!(
            init.matches("w25ha_umount2(").count(),
            3,
            "expected 3 w25ha_umount2 door call sites"
        );
        assert_eq!(
            init.matches("w25ha_setuid(").count(),
            1,
            "expected 1 w25ha_setuid door call site"
        );
        // The literals the wire records byte-exact: the errno
        // magnitudes, the AT_/O_ flags, the mount data, the
        // probe paths.
        for needle in [
            "W25HA_O_CREAT",
            "W25HA_O_DIRECTORY",
            "W25HA_O_PATH",
            "W25HA_AT_FDCWD",
            "W25HA_AT_SYMLINK_FOLLOW",
            "W25HA_AT_EMPTY_PATH",
            "W25HA_AT_HANDLE_FID",
            "W25HA_EPERM",
            "-W25HA_ENOENT",
            "-W25HA_EBADF",
            "-W25HA_EFAULT",
            "-W25HA_ENOTDIR",
            "-W25HA_EINVAL",
            "-W25HA_EOVERFLOW",
            "-W25HA_EOPNOTSUPP",
            "-W25HA_ESTALE",
            "size=4m",
            "/dev/null",
            "/proc/self/status",
            "/sys/kernel",
            "../pp",
            "w25ha-handle-payload24b!",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the syscall
        // numbers, the AT_/O_ literals, the errno magnitudes,
        // the file_handle shape, and the printers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25HA_SYS_fstat             5",
            "W25HA_SYS_mkdir             83",
            "W25HA_SYS_rmdir             84",
            "W25HA_SYS_unlink            87",
            "W25HA_SYS_symlink           88",
            "W25HA_SYS_setuid            105",
            "W25HA_SYS_umount2           166",
            "W25HA_SYS_name_to_handle_at 303",
            "W25HA_SYS_open_by_handle_at 304",
            "W25HA_O_CREAT      00000100",
            "W25HA_O_DIRECTORY  00200000",
            "W25HA_O_PATH       010000000",
            "W25HA_AT_FDCWD          (-100)",
            "W25HA_AT_SYMLINK_FOLLOW 0x400",
            "W25HA_AT_EMPTY_PATH     0x1000",
            "W25HA_AT_HANDLE_FID     0x200",
            "W25HA_EPERM       1",
            "W25HA_ENOENT      2",
            "W25HA_EBADF       9",
            "W25HA_EFAULT      14",
            "W25HA_ENOTDIR     20",
            "W25HA_EINVAL      22",
            "W25HA_EOVERFLOW   75",
            "W25HA_EOPNOTSUPP  95",
            "W25HA_ESTALE      116",
            "W25HA_MAX_HANDLE_SZ 128",
            "struct w25ha_fh",
            "struct w25ha_kstat",
            "w25ha_n2h",
            "w25ha_obh",
            "w25ha_i64",
            "w25ha_eq",
            "w25ha_h8",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-handle-at-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
            "W25_SYS_pipe       22",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-handle-at-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-handle-at-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated name_to_handle_at(2) /
    /// open_by_handle_at(2) surface -- the basic mint with the
    /// mount_id, the deterministic repeat, the dirfd scoping +
    /// AT_EMPTY_PATH + absolute-override doors, the symlink
    /// pair, the AT_HANDLE_FID leg, the dir/devtmpfs mints,
    /// the mount_id contrast, the re-open doors (plain /
    /// O_PATH / mount_fd contract), the cross-superblock
    /// bound, the CAP gate, the nine-refusal taxonomy, the
    /// teardown, the call ledger, the aggregate, the census,
    /// and the wire order asserted.
    #[test]
    fn carrier_log_handle_at_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ha ini pid=",
            "w25ha fix rc=",
            "w25ha bsc rc=",
            "w25ha rep rc=",
            "w25ha dfd rc=",
            "w25ha emp rc=",
            "w25ha sln rc=",
            "w25ha slf rc=",
            "w25ha fid rc=",
            "w25ha drh rc=",
            "w25ha dev rc=",
            "w25ha mnt mrc=",
            "w25ha obh rc=",
            "w25ha opf rc=",
            "w25ha omf rc=",
            "w25ha xsb rc=",
            "w25ha epm rc=",
            "w25ha esz rc=",
            "w25ha efl rc=",
            "w25ha efa rc=",
            "w25ha eno rc=",
            "w25ha ebd rc=",
            "w25ha eop rc=",
            "w25ha est rc=",
            "w25ha ein rc=",
            "w25ha cls u=",
            "w25ha cnt ha=",
            "w25ha all ini=",
            "w25ha done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25ha ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // fix: the fixture -- the mkdirs, the tmpfs mount, the
        // 24-byte payload write all land (fields recorded
        // verbatim as literals after their own fail-fast check).
        let fix = log
            .lines()
            .find(|l| l.contains("w25ha fix rc="))
            .unwrap_or("");
        assert_eq!(sfield(fix, "rc="), 0, "fix mkdir rc != 0");
        assert_eq!(sfield(fix, "mrc="), 0, "fix tmpfs mount rc != 0");
        assert_eq!(sfield(fix, " w="), 24, "fix write != 24 bytes");
        assert_eq!(field(fix, " ok="), 1, "fix stage verdict != 1");
        // bsc: THE MINT -- n2h on the tmpfs payload file
        // answers rc=0 with the generic_fh shape (type 1,
        // 12 bytes: 64-bit ino + 32-bit generation) and a
        // nonzero mount_id.
        let bsc = log
            .lines()
            .find(|l| l.contains("w25ha bsc rc="))
            .unwrap_or("");
        assert_eq!(sfield(bsc, "rc="), 0, "bsc n2h rc != 0");
        assert_eq!(sfield(bsc, " ht="), 1, "bsc handle_type != 1");
        assert_eq!(field(bsc, " hb="), 12, "bsc handle_bytes != 12");
        assert_ne!(sfield(bsc, " mnt="), 0, "bsc mount_id == 0");
        assert_eq!(field(bsc, " ok="), 1, "bsc stage verdict != 1");
        // rep: a second mint answers byte-identical handle
        // bytes -- tmpfs' generic_fh is ino+generation, stable
        // for a live inode.
        let rep = log
            .lines()
            .find(|l| l.contains("w25ha rep rc="))
            .unwrap_or("");
        assert_eq!(sfield(rep, "rc="), 0, "rep n2h rc != 0");
        assert_eq!(field(rep, " eq="), 1, "rep handle not equal");
        assert_eq!(field(rep, " ok="), 1, "rep stage verdict != 1");
        // dfd: dirfd scoping -- "../pp" under the dd dirfd AND
        // an absolute path over the same dirfd both mint bsc's
        // handle.
        let dfd = log
            .lines()
            .find(|l| l.contains("w25ha dfd rc="))
            .unwrap_or("");
        assert_eq!(sfield(dfd, "rc="), 0, "dfd dirfd rc != 0");
        assert_eq!(sfield(dfd, " rc2="), 0, "dfd abs-override rc != 0");
        assert_eq!(field(dfd, " eq="), 1, "dfd handles not equal");
        assert_eq!(field(dfd, " ok="), 1, "dfd stage verdict != 1");
        // emp: AT_EMPTY_PATH -- the empty string names dirfd's
        // own file, minting bsc's handle on the path fd.
        let emp = log
            .lines()
            .find(|l| l.contains("w25ha emp rc="))
            .unwrap_or("");
        assert_eq!(sfield(emp, "rc="), 0, "emp n2h rc != 0");
        assert_eq!(field(emp, " eq="), 1, "emp handle not equal");
        assert_eq!(field(emp, " ok="), 1, "emp stage verdict != 1");
        // sln: nofollow mints the LINK's own handle (neq=1).
        let sln = log
            .lines()
            .find(|l| l.contains("w25ha sln rc="))
            .unwrap_or("");
        assert_eq!(sfield(sln, "rc="), 0, "sln n2h rc != 0");
        assert_eq!(field(sln, " neq="), 1, "sln link handle equals target's");
        assert_eq!(field(sln, " ok="), 1, "sln stage verdict != 1");
        // slf: AT_SYMLINK_FOLLOW resolves the link and mints
        // the target's handle.
        let slf = log
            .lines()
            .find(|l| l.contains("w25ha slf rc="))
            .unwrap_or("");
        assert_eq!(sfield(slf, "rc="), 0, "slf n2h rc != 0");
        assert_eq!(field(slf, " eq="), 1, "slf follow handle != target's");
        assert_eq!(field(slf, " ok="), 1, "slf stage verdict != 1");
        // fid: AT_HANDLE_FID is accepted and mints bsc's bytes
        // on tmpfs' generic_fh.
        let fid = log
            .lines()
            .find(|l| l.contains("w25ha fid rc="))
            .unwrap_or("");
        assert_eq!(sfield(fid, "rc="), 0, "fid n2h rc != 0");
        assert_eq!(sfield(fid, " ht="), 1, "fid handle_type != 1");
        assert_eq!(field(fid, " hb="), 12, "fid handle_bytes != 12");
        assert_eq!(field(fid, " eq="), 1, "fid handle not equal");
        assert_eq!(field(fid, " ok="), 1, "fid stage verdict != 1");
        // drh: a directory mints a handle (same generic_fh
        // shape) and obh re-opens it -- same-inode via fstat.
        let drh = log
            .lines()
            .find(|l| l.contains("w25ha drh rc="))
            .unwrap_or("");
        assert_eq!(sfield(drh, "rc="), 0, "drh n2h rc != 0");
        assert_eq!(sfield(drh, " ht="), 1, "drh handle_type != 1");
        assert_eq!(field(drh, " hb="), 12, "drh handle_bytes != 12");
        assert!(sfield(drh, " orc=") >= 0, "drh obh dir refused");
        assert_eq!(sfield(drh, " ieq="), 1, "drh dir same-inode != 1");
        assert_eq!(field(drh, " ok="), 1, "drh stage verdict != 1");
        // dev: devtmpfs carries exportfs too -- /dev/null mints
        // a handle.
        let dev = log
            .lines()
            .find(|l| l.contains("w25ha dev rc="))
            .unwrap_or("");
        assert_eq!(sfield(dev, "rc="), 0, "dev n2h rc != 0");
        assert_eq!(sfield(dev, " ht="), 1, "dev handle_type != 1");
        assert_eq!(field(dev, " hb="), 12, "dev handle_bytes != 12");
        assert_eq!(field(dev, " ok="), 1, "dev stage verdict != 1");
        // mnt: mount_id is a per-mount-instance id -- a file on
        // the second tmpfs answers a different mnt_id than
        // bsc's.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25ha mnt mrc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "mrc="), 0, "mnt tmpfs mount rc != 0");
        assert_eq!(sfield(mnt, " rc="), 0, "mnt n2h rc != 0");
        assert_ne!(
            sfield(mnt, " m2="),
            sfield(mnt, " m1="),
            "mnt ids equal across mounts"
        );
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // obh: THE RE-OPEN -- bsc's handle via the mount fd
        // answers a real fd naming the same inode, and the
        // 24-byte payload reads back verbatim.
        let obh = log
            .lines()
            .find(|l| l.contains("w25ha obh rc="))
            .unwrap_or("");
        assert!(sfield(obh, "rc=") >= 0, "obh re-open refused");
        assert_eq!(sfield(obh, " ieq="), 1, "obh same-inode != 1");
        assert_eq!(field(obh, " eq="), 1, "obh payload readback != 1");
        assert_eq!(field(obh, " ok="), 1, "obh stage verdict != 1");
        // opf: the O_PATH flavor -- an O_PATH re-open still
        // fstats to the same inode.
        let opf = log
            .lines()
            .find(|l| l.contains("w25ha opf rc="))
            .unwrap_or("");
        assert!(sfield(opf, "rc=") >= 0, "opf O_PATH re-open refused");
        assert_eq!(sfield(opf, " ieq="), 1, "opf same-inode != 1");
        assert_eq!(field(opf, " ok="), 1, "opf stage verdict != 1");
        // omf: the mount_fd contract -- the path fd itself
        // re-opens the handle (any open fd on the same sb
        // works); an O_PATH fd refuses -EBADF.
        let omf = log
            .lines()
            .find(|l| l.contains("w25ha omf rc="))
            .unwrap_or("");
        assert!(sfield(omf, "rc=") >= 0, "omf file-fd re-open refused");
        assert_eq!(sfield(omf, " ieq="), 1, "omf same-inode != 1");
        assert_eq!(sfield(omf, " rc2="), -9, "omf O_PATH mfd != -EBADF");
        assert_eq!(field(omf, " ok="), 1, "omf stage verdict != 1");
        // xsb: THE SUPERBLOCK BOUND -- bsc's tmpfs-A handle via
        // tmpfs-B's mount fd answers -ESTALE (the decode runs
        // on the fd's own superblock; the foreign inode can
        // never be found).
        let xsb = log
            .lines()
            .find(|l| l.contains("w25ha xsb rc="))
            .unwrap_or("");
        assert_eq!(sfield(xsb, "rc="), -116, "xsb cross-sb != -ESTALE");
        assert_eq!(field(xsb, " ok="), 1, "xsb stage verdict != 1");
        // epm: THE CAP GATE -- the setuid(65534) child's obh
        // answers -EPERM verbatim (CAP_DAC_READ_SEARCH dropped)
        // while its n2h still succeeds (n2h needs no
        // capability): both errno bytes ride the pipe.
        let epm = log
            .lines()
            .find(|l| l.contains("w25ha epm rc="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "rc="), -1, "epm unpriv obh != -EPERM");
        assert_eq!(sfield(epm, " n2="), 0, "epm unpriv n2h != success");
        assert_eq!(field(epm, " xst="), 0, "epm child exit != 0");
        assert_eq!(field(epm, " ok="), 1, "epm stage verdict != 1");
        // esz: the size band -- handle_bytes=4 and =0 answer
        // -EOVERFLOW (with the needed size written back,
        // recorded verbatim as need=); 129 answers -EINVAL.
        let esz = log
            .lines()
            .find(|l| l.contains("w25ha esz rc="))
            .unwrap_or("");
        assert_eq!(sfield(esz, "rc="), -75, "esz hb=4 != -EOVERFLOW");
        assert_eq!(sfield(esz, " rc2="), -75, "esz hb=0 != -EOVERFLOW");
        assert_eq!(sfield(esz, " rc3="), -22, "esz hb=129 != -EINVAL");
        assert_eq!(field(esz, " need="), 12, "esz need != 12");
        assert_eq!(field(esz, " ok="), 1, "esz stage verdict != 1");
        // efl: a garbage flag bit refuses -EINVAL.
        let efl = log
            .lines()
            .find(|l| l.contains("w25ha efl rc="))
            .unwrap_or("");
        assert_eq!(sfield(efl, "rc="), -22, "efl door != -EINVAL");
        assert_eq!(field(efl, " ok="), 1, "efl stage verdict != 1");
        // efa: bad pointers -- n2h handle*, n2h mnt*, obh
        // handle* all answer -EFAULT.
        let efa = log
            .lines()
            .find(|l| l.contains("w25ha efa rc="))
            .unwrap_or("");
        assert_eq!(sfield(efa, "rc="), -14, "efa n2h fh* != -EFAULT");
        assert_eq!(sfield(efa, " rc2="), -14, "efa n2h mnt* != -EFAULT");
        assert_eq!(sfield(efa, " rc3="), -14, "efa obh fh* != -EFAULT");
        assert_eq!(field(efa, " ok="), 1, "efa stage verdict != 1");
        // eno: a missing path answers -ENOENT; a dirfd + empty
        // path without AT_EMPTY_PATH also answers -ENOENT.
        let eno = log
            .lines()
            .find(|l| l.contains("w25ha eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "eno missing != -ENOENT");
        assert_eq!(sfield(eno, " rc2="), -2, "eno empty != -ENOENT");
        assert_eq!(field(eno, " ok="), 1, "eno stage verdict != 1");
        // ebd: a relative path under a bad dirfd answers
        // -EBADF; a relative path under a regular-file dirfd
        // answers -ENOTDIR.
        let ebd = log
            .lines()
            .find(|l| l.contains("w25ha ebd rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebd, "rc="), -9, "ebd bad dirfd != -EBADF");
        assert_eq!(sfield(ebd, " rc2="), -20, "ebd regfile dirfd != -ENOTDIR");
        assert_eq!(field(ebd, " ok="), 1, "ebd stage verdict != 1");
        // eop: filesystems without exportfs refuse -EOPNOTSUPP:
        // procfs, sysfs, and a real ramfs mount.
        let eop = log
            .lines()
            .find(|l| l.contains("w25ha eop rc="))
            .unwrap_or("");
        assert_eq!(sfield(eop, "rc="), -95, "eop proc != -EOPNOTSUPP");
        assert_eq!(sfield(eop, " rc2="), -95, "eop sys != -EOPNOTSUPP");
        assert_eq!(sfield(eop, " rc3="), -95, "eop ramfs != -EOPNOTSUPP");
        assert_eq!(sfield(eop, " mrc="), 0, "eop ramfs mount rc != 0");
        assert_eq!(field(eop, " ok="), 1, "eop stage verdict != 1");
        // est: stale handles refuse -ESTALE (garbage bytes and
        // a truncated copy); a wrong handle_type on VALID bytes
        // still opens -- tmpfs' shmem_fh_to_dentry never
        // reads fh_type, the type field is opaque to the
        // decode (rc3 is the opened fd).
        let est = log
            .lines()
            .find(|l| l.contains("w25ha est rc="))
            .unwrap_or("");
        assert_eq!(sfield(est, "rc="), -116, "est garbage != -ESTALE");
        assert_eq!(sfield(est, " rc2="), -116, "est truncated != -ESTALE");
        assert!(sfield(est, " rc3=") >= 0, "est bad-type refused");
        assert_eq!(field(est, " ok="), 1, "est stage verdict != 1");
        // ein: the obh size/refusal band -- handle_bytes=0 and
        // =129 are malformed (-EINVAL); mount fd -1 answers
        // -EBADF.
        let ein = log
            .lines()
            .find(|l| l.contains("w25ha ein rc="))
            .unwrap_or("");
        assert_eq!(sfield(ein, "rc="), -22, "ein hb=0 != -EINVAL");
        assert_eq!(sfield(ein, " rc2="), -22, "ein hb=129 != -EINVAL");
        assert_eq!(sfield(ein, " rc3="), -9, "ein bad mfd != -EBADF");
        assert_eq!(field(ein, " ok="), 1, "ein stage verdict != 1");
        // cls: teardown -- close the four long-lived fds,
        // unlink the in-mount files, rmdir the inner dir,
        // umount both tmpfs, rmdir the three roots = 13 ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25ha cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 13, "teardown ops != 13");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 24 name_to_handle_at calls,
        // 13 open_by_handle_at calls (the epm child's doors are
        // uncounted by the parent's ledger: a forked copy
        // cannot bump it), 46 fd/namespace ops, 6
        // mount/umount2 calls.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25ha cnt ha="))
            .unwrap_or("");
        assert_eq!(field(cnt, "ha="), 24, "cnt ha ledger != 24");
        assert_eq!(field(cnt, "ob="), 13, "cnt ob ledger != 13");
        assert_eq!(field(cnt, "io="), 46, "cnt io ledger != 46");
        assert_eq!(field(cnt, "mt="), 6, "cnt mt ledger != 6");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25ha all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "fix=", "bsc=", "rep=", "dfd=", "emp=", "sln=", "slf=", "fid=", "drh=", "dev=",
            "mnt=", "obh=", "opf=", "omf=", "xsb=", "epm=", "esz=", "efl=", "efa=", "eno=", "ebd=",
            "eop=", "est=", "ein=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < fix < bsc < rep < dfd < emp < sln < slf < fid
        // < drh < dev < mnt < obh < opf < omf < xsb < epm < esz
        // < efl < efa < eno < ebd < eop < est < ein < cls <
        // cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25ha ini pid=",
            "w25ha fix rc=",
            "w25ha bsc rc=",
            "w25ha rep rc=",
            "w25ha dfd rc=",
            "w25ha emp rc=",
            "w25ha sln rc=",
            "w25ha slf rc=",
            "w25ha fid rc=",
            "w25ha drh rc=",
            "w25ha dev rc=",
            "w25ha mnt mrc=",
            "w25ha obh rc=",
            "w25ha opf rc=",
            "w25ha omf rc=",
            "w25ha xsb rc=",
            "w25ha epm rc=",
            "w25ha esz rc=",
            "w25ha efl rc=",
            "w25ha efa rc=",
            "w25ha eno rc=",
            "w25ha ebd rc=",
            "w25ha eop rc=",
            "w25ha est rc=",
            "w25ha ein rc=",
            "w25ha cls u=",
            "w25ha cnt ha=",
            "w25ha all ini=",
            "w25ha done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25ha done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ha done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "fix=", "bsc=", "rep=", "dfd=", "emp=", "sln=", "slf=", "fid=", "drh=", "dev=",
            "mnt=", "obh=", "opf=", "omf=", "xsb=", "epm=", "esz=", "efl=", "efa=", "eno=", "ebd=",
            "eop=", "est=", "ein=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 24 name_to_handle_at
        // calls, 13 open_by_handle_at calls, 46 fd/namespace
        // ops, 6 mount/umount2 calls. The needles ride a
        // leading space -- bare `ha=`/`io=`/`mt=` would
        // suffix-collide on this line.
        assert_eq!(field(line, " ha="), 24, "census ha != 24");
        assert_eq!(field(line, " ob="), 13, "census ob != 13");
        assert_eq!(field(line, " io="), 46, "census io != 46");
        assert_eq!(field(line, " mt="), 6, "census mt != 6");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25ha ini ",
            "w25ha fix ",
            "w25ha bsc ",
            "w25ha rep ",
            "w25ha dfd ",
            "w25ha emp ",
            "w25ha sln ",
            "w25ha slf ",
            "w25ha fid ",
            "w25ha drh ",
            "w25ha dev ",
            "w25ha mnt ",
            "w25ha obh ",
            "w25ha opf ",
            "w25ha omf ",
            "w25ha xsb ",
            "w25ha epm ",
            "w25ha esz ",
            "w25ha efl ",
            "w25ha efa ",
            "w25ha eno ",
            "w25ha ebd ",
            "w25ha eop ",
            "w25ha est ",
            "w25ha ein ",
            "w25ha cls ",
            "w25ha cnt ",
            "w25ha all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-eight w25ha arms + the ha/ob/io/mt ledger
    /// parses + `w25ha done` print grew the union ELF's first
    /// LOAD two pages; the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the union re-measure. Re-aim
    /// (w25-handle-at union): the merge onto the
    /// copy-file-range tip grew the LOADs two more pages --
    /// live armed cell is the union clause's 4085.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-handle-at"] {
            /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
 /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1673): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("180 PT_LOAD pages (152+17+11) = demand 197"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("ha census graft") || loader.contains("w25ha census"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-handle-at",
            "name_to_handle_at",
            "open_by_handle_at",
            "AT_EMPTY_PATH",
            "AT_HANDLE_FID",
            "CAP_DAC_READ_SEARCH",
            "EOVERFLOW",
            "EOPNOTSUPP",
            "ESTALE",
            "EINVAL",
            "EBADF",
            "EFAULT",
            "EPERM",
            "w25ha all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-handle-at",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-handle-at |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_handle_at\"",
            "\"| w25-handle-at |\"",
            "pub mod r_w25_handle_at;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-handle-at/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_handle_at.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_handle_at;"));
        assert!(successor_admits("| w25-handle-at |"));
    }
}
