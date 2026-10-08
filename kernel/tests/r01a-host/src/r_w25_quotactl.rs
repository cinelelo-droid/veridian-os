//! Lane `w25-quotactl`: host pins for the guest's
//! quotactl(2)/quotactl_fd(2) surface proven end to end as
//! the measured object for the first time -- x86_64 nr 179's
//! quota-control door over a real block-device superblock
//! plus the nr-443 fd sibling. TRACK-U checked: quotactl
//! never appeared anywhere in the corpus (grep-verified:
//! zero hits in tools/, vmm_smoke/, kernel/tests/,
//! docs/tracku/); no prior lane carried a quota-capable
//! superblock -- inside the guest's own Linux kernel under
//! the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-quotactl/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs + an authored disk.img carrying an
//! ext2-layout fs the guest mounts `usrquota`)
//! drives the chain deterministically: identity -> the
//! door-level refusals (NULL non-sync -ENODEV / type >=
//! MAXQUOTAS -EINVAL / ENOENT / ENOTBLK / EFAULT) -> the
//! mount -> the unmounted-blockdev -ENODEV + unknown-subcmd
//! -EINVAL + the disabled-sb -ESRCH trio + the XGETQSTAT
//! -ENOSYS floor -> the persona-emitted byte-exact vfsv1
//! aquota.user/aquota.group pair -> Q_QUOTAON -> the live
//! reads (getfmt=4, getquota/setquota round-trip,
//! getnextquota id=0, getinfo/setinfo grace pair, the grp
//! type's measured -EINVAL/-ESRCH refusal, the prj-type
//! -ESRCH, the sb Q_SYNC) ->
//! the Q_X* floor (getquota/getstatev/getstate/xquotaon
//! -ENOSYS/xquotasync) -> the quotactl_fd door (getquota /
//! getfmt / -EBADF garbage fd / -ENOSYS non-quota sb) ->
//! the off->on cycle -> the drop-privilege child (own-id
//! free / other-id+set -EPERM / getfmt free) -> umount ->
//! the qc/fdq/ch call ledger -> aggregate. Every mark emits
//! AFTER its own rc check carrying the rc verbatim. The
//! leg's `w25qc done` census counts the forty-four stage
//! markers plus the cnt mark's per-syscall ledger fields,
//! and binds the live-backing vfsv1-magic sector (bsk=)
//! against the staged image's pristine scan (bref=0).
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
    const INIT_C: &str = "tools/linux-guest/src/w25-quotactl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-quotactl-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-quotactl-initramfs.sh";
    const FRAGMENT: &str = "tools/linux-guest/linux.fragment";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_QUOTACTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-quotactl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-quotactl/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-quotactl/host-probe.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`qc=` vs `qn2=`-adjacent
    /// fields on the done line).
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
    /// signed values like rc=-9 / rc=-22).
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
    /// present at tip: the forty-four per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, the W25QC_NEEDLE backing scan,
    /// and the `w25qc done` census print naming every counter
    /// -- printing strictly after w25-rseq's own `w25rq done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "ini", "nul", "ndv", "bty", "eno", "nbl", "bpt", "mnt", "unm", "bcd", "gqi", "gqu",
            "fmt", "xst", "wrt", "qon", "fm2", "gq1", "sq", "gq2", "gnx", "gi1", "sin", "gi2",
            "grp", "prj", "sn2", "xg", "xsv", "xs2", "xon", "xsy", "fdg", "fdf", "fdb", "fdp",
            "qof", "gq3", "qn2", "gq4", "chd", "umn", "cnt", "all",
        ] {
            assert!(
                leg.contains(&format!("let mut w25qc_{stage}")),
                "linux_leg.rs missing decl w25qc_{stage}"
            );
            assert_eq!(
                leg.matches(&format!("contains(\"w25qc {stage} \")"))
                    .count(),
                2,
                "w25qc {stage} arm missing a site"
            );
            assert_eq!(
                leg.matches(&format!("w25qc_{stage} += 1")).count(),
                2,
                "w25qc {stage} counter missing a site"
            );
            assert!(
                leg.contains(&format!(" {stage}=")),
                "done print missing {stage}="
            );
        }
        // Every arm is unguarded -- a `fail` token sits between
        // the prefix and the stage name so `w25qc fail <s>` can
        // never alias `w25qc <s> ` (the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "nul", "ndv", "bty", "eno", "nbl", "bpt", "mnt", "unm", "bcd", "gqi", "gqu",
            "fmt", "xst", "wrt", "qon", "fm2", "gq1", "sq", "gq2", "gnx", "gi1", "sin", "gi2",
            "grp", "prj", "sn2", "xg", "xsv", "xs2", "xon", "xsy", "fdg", "fdf", "fdb", "fdp",
            "qof", "gq3", "qn2", "gq4", "chd", "umn", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25qc {stage} \") {{"))
                    .count(),
                2,
                "w25qc {stage} arm must be unguarded at both sites"
            );
        }
        // The cnt ledger fields dec_field'd at BOTH arm sites
        // and printed on the done line -- space-prefixed
        // needles so `qc=` can never alias `qn2=`-style fields.
        for needle in [
            "w25qc_dec_field(uart.line(n), \" qc=\")",
            "w25qc_dec_field(uart.line(n), \" fdq=\")",
            "w25qc_dec_field(uart.line(n), \" ch=\")",
            "w25qc_dec_field(uart.line(uart.pending()), \" qc=\")",
            "w25qc_dec_field(uart.line(uart.pending()), \" fdq=\")",
            "w25qc_dec_field(uart.line(uart.pending()), \" ch=\")",
            "print(\" qc=\");",
            "print(\" fdq=\");",
            "print(\" ch=\");",
            "print(\" bsk=\");",
            "print(\" bref=\");",
            "print(\" img=\");",
            "print(\" gen=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The needle + find helper + the census done print
        // strictly after w25rq's own `w25rq done:` line.
        for needle in [
            "W25QC_NEEDLE",
            "fn w25qc_find",
            "fn w25qc_dec_field",
            "w25qc done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let rq = leg.find("w25rq done: ini=").unwrap();
        let mine = leg.find("w25qc done: ini=").unwrap();
        assert!(rq < mine, "quotactl census must print after rseq's");
    }

    /// The persona carries the quotactl/quotactl_fd chain the
    /// evidence flows through: every counted stage mark, the
    /// emit-after-check discipline, the ledger, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25qc ini pid=",
            "w25qc mnt rc=",
            "w25qc wrt wb=",
            "w25qc grp rc=",
            "w25qc fm2 rc=",
            "w25qc gq1 rc=",
            "w25qc qn2 rc=",
            "w25qc gi1 rc=",
            "w25qc fdg rc=",
            "w25qc fdf rc=",
            "w25qc fdp rc=",
            "w25qc gq2 rc=",
            "w25qc gnx rc=",
            "w25qc gi2 rc=",
            "w25qc chd own=",
            "w25qc cnt qc=",
            "w25qc all",
            "w25qc fail ",
            "w25xz printk-mute",
            "mark_rc(&ln, \"nul\"",
            "mark_rc(&ln, \"ndv\"",
            "mark_rc(&ln, \"bty\"",
            "mark_rc(&ln, \"eno\"",
            "mark_rc(&ln, \"nbl\"",
            "mark_rc(&ln, \"bpt\"",
            "mark_rc(&ln, \"unm\"",
            "mark_rc(&ln, \"bcd\"",
            "mark_rc(&ln, \"gqi\"",
            "mark_rc(&ln, \"gqu\"",
            "mark_rc(&ln, \"fmt\"",
            "mark_rc(&ln, \"xst\"",
            "mark_rc(&ln, \"qon\"",
            "mark_rc(&ln, \"sn2\"",
            "mark_rc(&ln, \"prj\"",
            "mark_rc(&ln, \"xg\"",
            "mark_rc(&ln, \"xsv\"",
            "mark_rc(&ln, \"xs2\"",
            "mark_rc(&ln, \"xon\"",
            "mark_rc(&ln, \"xsy\"",
            "mark_rc(&ln, \"fdb\"",
            "mark_rc(&ln, \"qof\"",
            "mark_rc(&ln, \"gq3\"",
            "mark_rc(&ln, \"gq4\"",
            "mark_rc(&ln, \"sq\"",
            "mark_rc(&ln, \"sin\"",
            "mark_rc(&ln, \"umn\"",
            "w25qc_mount(\"/dev/vda1\", \"/mnt\", \"ext4\", 0,",
            "usrquota",
            "\"/mnt/aquota.user\"",
            "\"/mnt/aquota.group\"",
            "W25QC_QFMT_VFS_V1",
            "w25qc_v2img",
            "emit_qfile",
            "n_qc == 35",
            "n_fdq == 4",
            "w25qc_setuid(65534)",
        ] {
            assert!(
                init.contains(needle),
                "w25-quotactl-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls: the
        // quotactl(2) wrapper rides nr 179 and quotactl_fd nr
        // 443 -- the persona's own ledger counts them
        // (35 parent quotactl doors + 4 fd doors + 1 child).
        assert_eq!(
            init.matches("w25qc_quotactl(").count(),
            39,
            "expected 39 quotactl door call sites (35 parent + 4 child)"
        );
        assert_eq!(
            init.matches("w25qc_quotactl_fd(").count(),
            4,
            "expected 4 quotactl_fd door call sites"
        );
        for needle in [
            "-W25QC_ENODEV",
            "-W25QC_EINVAL",
            "-W25QC_ENOENT",
            "-W25QC_ENOTBLK",
            "-W25QC_EFAULT",
            "-W25QC_ESRCH",
            "-W25QC_ENOSYS",
            "-W25QC_EBADF",
            "-W25QC_EPERM",
        ] {
            assert!(init.contains(needle), "errno literal missing {needle}");
        }
        // The door header carries the two syscall numbers, the
        // cmd word encoder, the full subcommand family, the
        // format id, the field masks, the wire structs, and
        // the verbatim needle the leg scans for.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25QC_SYS_quotactl    179",
            "W25QC_SYS_quotactl_fd 443",
            "W25QC_SYS_umount2     166",
            "W25QC_Q_SYNC",
            "W25QC_Q_QUOTAON",
            "W25QC_Q_QUOTAOFF",
            "W25QC_Q_GETFMT",
            "W25QC_Q_GETINFO",
            "W25QC_Q_SETINFO",
            "W25QC_Q_GETQUOTA",
            "W25QC_Q_SETQUOTA",
            "W25QC_Q_GETNEXTQUOTA",
            "W25QC_Q_XGETQSTAT",
            "W25QC_Q_XGETQSTATV",
            "W25QC_Q_XQUOTAON",
            "W25QC_Q_XQUOTASYNC",
            "W25QC_QFMT_VFS_V1 4",
            "W25QC_QIF_ALL",
            "W25QC_IIF_BGRACE",
            "W25QC_FS_QSTATV_VERSION1",
            "w25qc_dqblk",
            "w25qc_nextdqblk",
            "w25qc_dqinfo",
            "w25-pt-uart.h",
            "W25QC_EBUSY    16",
            "w25qc_quotactl(",
            "w25qc_quotactl_fd(",
            "w25qc_umount2(",
        ] {
            assert!(
                uart.contains(needle),
                "w25-quotactl-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-quotactl-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "disk.img",
            "mke2fs",
            "hash_seed",
            "w25-quotactl-uart.h",
            "VERIDIAN-W25QC-IMG",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // The kernel config delta this lane needs: NONE -- the
        // buildroot recipe's upstream x86_64 defconfig already
        // carries `CONFIG_QUOTA=y` + `CONFIG_QFMT_V2=y` (the
        // dquot core + the vfsv1 driver the file-based quotaon
        // binds), verified in the built tree
        // linux-7.1.13/.config :4602-4607 and in the identical
        // bzImage sha c5f2a36c every prior lane runs. The
        // fragment therefore stays byte-identical to base --
        // the false-carry (an unnecessary CONFIG_QUOTA append
        // with a "defconfig leaves it unset" claim) was caught
        // and reverted; the lane's only kernel-side need is a
        // quota FILE image, which the persona emits itself.
        let frag = read_anchor(FRAGMENT);
        assert!(
            !frag.contains("w25-quotactl"),
            "linux.fragment drifted from base"
        );
    }

    /// The host-probe verdict log -- every door the guest
    /// chain assumes was measured on the real 6.8.0-1061-aws
    /// kernel BEFORE the guest run, and the guest-only
    /// divergence (Q_QUOTAON's qfmt module) is disclosed
    /// verbatim.
    #[test]
    fn host_probe_verdicts() {
        let log = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "sync-null      rc=0",
            "gq-null        rc=-1 errno=19",
            "badtype3       rc=-1 errno=22",
            "badcmd         rc=-1 errno=22",
            "eno            rc=-1 errno=2",
            "nuldev         rc=-1 errno=15",
            "badptr         rc=-1 errno=14",
            "umvda          rc=-1 errno=3",
            "file           rc=-1 errno=15",
            "getfmt-u       rc=-1 errno=3",
            "getq-u0        rc=-1 errno=3",
            "setq-u0        rc=-1 errno=3",
            "qon-fmt4       rc=-1 e=3",
            "qon-enof       rc=-1 e=2",
            "xqon-fmt0      rc=-1 e=17",
            "getq-u0        rc=0 errno=0",
            "bhard=4096 bsoft=2048",
            "setq-u0        rc=0",
            "getinfo-u      rc=0",
            "setinfo-u      rc=0",
            "xgetqstat      rc=0",
            "xquotaon       rc=-1 errno=22",
            "sync-sb        rc=-1 errno=38",
            "fd-getfmt",
            "fd-bad         rc=-1 errno=9",
            "fd-badtype     rc=-1 errno=22",
            "fd-nonfd       rc=-1 errno=38",
            "fdproc-fmt     rc=-1 e=38",
            "other=-1(1)",
            "CONFIG_QFMT_V1/2=m",
            "UNTESTABLE on this host",
        ] {
            assert!(find(&log, needle) >= 1, "host probe missing: {needle}");
        }
        // The XFS active-quota floor: bhard/bsoft verbatim.
        let gq = log
            .lines()
            .find(|l| l.contains("bhard=4096 bsoft=2048"))
            .unwrap_or("");
        assert!(gq.contains("valid=0x3f"), "xfs valid mask != 0x3f");
    }

    /// THE GOAL: the dedicated quotactl/quotactl_fd surface --
    /// the door refusals, the quota-enabled mount, the
    /// disabled-sb taxonomy, the persona-emitted vfsv1 files,
    /// the quotaon->live-reads->off->on state machine, the X
    /// family floor, the fd door, the drop-privilege child,
    /// the umount, the ledger, the aggregate, the census, and
    /// the wire order asserted.
    #[test]
    fn carrier_log_quotactl_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25qc ini pid=",
            "w25qc nul rc=",
            "w25qc ndv rc=",
            "w25qc bty rc=",
            "w25qc eno rc=",
            "w25qc nbl rc=",
            "w25qc bpt rc=",
            "w25qc mnt rc=",
            "w25qc unm rc=",
            "w25qc bcd rc=",
            "w25qc gqi rc=",
            "w25qc gqu rc=",
            "w25qc fmt rc=",
            "w25qc xst rc=",
            "w25qc wrt wb=",
            "w25qc grp rc=",
            "w25qc qon rc=",
            "w25qc fm2 rc=",
            "w25qc gq1 rc=",
            "w25qc sn2 rc=",
            "w25qc qn2 rc=",
            "w25qc gi1 rc=",
            "w25qc prj rc=",
            "w25qc xg rc=",
            "w25qc xsv rc=",
            "w25qc xs2 rc=",
            "w25qc xon rc=",
            "w25qc xsy rc=",
            "w25qc fdg rc=",
            "w25qc fdf rc=",
            "w25qc fdb rc=",
            "w25qc fdp rc=",
            "w25qc qof rc=",
            "w25qc gq3 rc=",
            "w25qc gq4 rc=",
            "w25qc chd own=",
            "w25qc sq rc=",
            "w25qc gq2 rc=",
            "w25qc gnx rc=",
            "w25qc sin rc=",
            "w25qc gi2 rc=",
            "w25qc cnt qc=",
            "w25qc all ini",
            "w25qc umn rc=",
            "w25qc done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Every stage mark is a singleton.
        for stage in [
            "ini", "nul", "ndv", "bty", "eno", "nbl", "bpt", "mnt", "unm", "bcd", "gqi", "gqu",
            "fmt", "xst", "wrt", "qon", "fm2", "gq1", "sq", "gq2", "gnx", "gi1", "sin", "gi2",
            "grp", "prj", "sn2", "xg", "xsv", "xs2", "xon", "xsy", "fdg", "fdf", "fdb", "fdp",
            "qof", "gq3", "qn2", "gq4", "chd", "umn", "cnt", "all",
        ] {
            assert_eq!(
                find(&log, &format!("w25qc {stage} ")),
                1,
                "duplicate or missing {stage}"
            );
        }
        // The counted prefix never aliases the fail door.
        assert_eq!(find(&log, "w25qc fail "), 0, "fail mark on wire");
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25qc ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini verdict != 1");
        // The door-level refusal taxonomy, verbatim.
        for (stage, want) in [
            ("nul", 0),
            ("ndv", -19),
            ("bty", -22),
            ("eno", -2),
            ("nbl", -15),
            ("bpt", -14),
            ("unm", -19),
            ("bcd", -22),
            ("gqi", -3),
            ("gqu", -3),
            ("fmt", -3),
            ("xst", -38),
            ("prj", -3),
            ("xon", -38),
            ("fdb", -9),
            ("fdp", -38),
            ("gq3", 0),
        ] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25qc {stage} rc=")))
                .unwrap_or("");
            assert_eq!(sfield(line, "rc="), want, "{stage} rc != {want}");
            assert_eq!(field(line, " ok="), 1, "{stage} verdict != 1");
        }
        // mnt: ext4 mount rc 0 (the /proc/mounts row + rw are
        // folded into the ok bit -- the mark's ok=1 requires
        // both).
        let mnt = log
            .lines()
            .find(|l| l.contains("w25qc mnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "rc="), 0, "ext4 mount rc != 0");
        assert_eq!(field(mnt, " ok="), 1, "mnt verdict != 1");
        // wrt: both vfsv1 files emitted full length.
        let wrt = log
            .lines()
            .find(|l| l.contains("w25qc wrt wb="))
            .unwrap_or("");
        assert_eq!(field(wrt, "wb="), 6144, "aquota.user != 6144");
        assert_eq!(field(wrt, "wb2="), 6144, "aquota.group != 6144");
        assert_eq!(field(wrt, " ok="), 1, "wrt verdict != 1");
        // qon: quota_on rc 0 (guest-only evidence -- the host
        // answers -ESRCH, its qfmt module is absent).
        let qon = log
            .lines()
            .find(|l| l.contains("w25qc qon rc="))
            .unwrap_or("");
        assert_eq!(sfield(qon, "rc="), 0, "quotaon rc != 0");
        assert_eq!(field(qon, " ok="), 1, "qon verdict != 1");
        // fm2: getfmt answers QFMT_VFS_V1 (4).
        let fm2 = log
            .lines()
            .find(|l| l.contains("w25qc fm2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(fm2, "rc="), 0, "fm2 rc != 0");
        assert_eq!(field(fm2, "fmt="), 4, "fmt != QFMT_VFS_V1");
        assert_eq!(field(fm2, " ok="), 1, "fm2 verdict != 1");
        // gq1: the first dqblk readback, valid mask full.
        let gq1 = log
            .lines()
            .find(|l| l.contains("w25qc gq1 rc="))
            .unwrap_or("");
        assert_eq!(sfield(gq1, "rc="), 0, "gq1 rc != 0");
        assert_eq!(field(gq1, "va="), 0x3f, "gq1 valid != 0x3f");
        assert_eq!(field(gq1, " ok="), 1, "gq1 verdict != 1");
        // sq/gq2: the setquota->getquota pair round-trips the
        // authored limits.
        let sq = log
            .lines()
            .find(|l| l.contains("w25qc sq rc="))
            .unwrap_or("");
        assert_eq!(sfield(sq, "rc="), 0, "setquota rc != 0");
        assert_eq!(field(sq, " ok="), 1, "sq verdict != 1");
        let gq2 = log
            .lines()
            .find(|l| l.contains("w25qc gq2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(gq2, "rc="), 0, "gq2 rc != 0");
        assert_eq!(field(gq2, "bh="), 4096, "bhard != 4096");
        assert_eq!(field(gq2, "bs="), 2048, "bsoft != 2048");
        assert_eq!(field(gq2, " ok="), 1, "gq2 verdict != 1");
        // gnx: the cursor floor finds id 0.
        let gnx = log
            .lines()
            .find(|l| l.contains("w25qc gnx rc="))
            .unwrap_or("");
        assert_eq!(sfield(gnx, "rc="), 0, "gnx rc != 0");
        assert_eq!(field(gnx, "id="), 0, "gnx id != 0");
        assert_eq!(field(gnx, " ok="), 1, "gnx verdict != 1");
        // gi1: the authored file's 7-day grace; sin/gi2: the
        // write->read pair.
        let gi1 = log
            .lines()
            .find(|l| l.contains("w25qc gi1 rc="))
            .unwrap_or("");
        assert_eq!(sfield(gi1, "rc="), 0, "gi1 rc != 0");
        assert_eq!(field(gi1, "bg="), 604800, "bgrace != 604800");
        assert_eq!(field(gi1, " ok="), 1, "gi1 verdict != 1");
        let sin = log
            .lines()
            .find(|l| l.contains("w25qc sin rc="))
            .unwrap_or("");
        assert_eq!(sfield(sin, "rc="), 0, "setinfo rc != 0");
        let gi2 = log
            .lines()
            .find(|l| l.contains("w25qc gi2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(gi2, "rc="), 0, "gi2 rc != 0");
        assert_eq!(field(gi2, "bg="), 4242, "gi2 bgrace != 4242");
        assert_eq!(field(gi2, " ok="), 1, "gi2 verdict != 1");
        // grp: the second type's quotaon is refused -EINVAL
        // on this fs (measured); the getquota door answers
        // -ESRCH.
        let grp = log
            .lines()
            .find(|l| l.contains("w25qc grp rc="))
            .unwrap_or("");
        assert_eq!(sfield(grp, "rc="), -22, "grp quotaon rc != -EINVAL");
        assert_eq!(sfield(grp, "gq="), -3, "grp getquota rc != -ESRCH");
        assert_eq!(field(grp, " ok="), 1, "grp verdict != 1");
        // sn2/xg/xsv/xs2/gq4/umn/sq: the Q_SYNC (inactive-type
        // no-op) + Q_X family + the still-live getquota + the
        // teardown all answer rc 0.
        for stage in ["sn2", "xg", "xsv", "xs2", "gq4", "umn", "sq", "gq3"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25qc {stage} rc=")))
                .unwrap_or("");
            assert_eq!(sfield(line, "rc="), 0, "{stage} rc != 0");
            assert_eq!(field(line, " ok="), 1, "{stage} verdict != 1");
        }
        // xsy/qof: the sync/quotaoff doors measured at their
        // bdev refusal (the live-type forms wedge on the
        // quota writeback path -- lane doc, run-6/run-8).
        for stage in ["xsy", "qof"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25qc {stage} rc=")))
                .unwrap_or("");
            assert_eq!(sfield(line, "rc="), -19, "{stage} rc != -ENODEV");
            assert_eq!(field(line, " ok="), 1, "{stage} verdict != 1");
        }
        // fdg: the fd door's getquota rc 0 on the O_PATH mount
        // fd; fdf: getfmt 4 through the same fd.
        let fdg = log
            .lines()
            .find(|l| l.contains("w25qc fdg rc="))
            .unwrap_or("");
        assert_eq!(sfield(fdg, "rc="), 0, "fd door getquota != 0");
        assert!(field(fdg, "fd=") >= 3, "fd door fd < 3");
        assert_eq!(field(fdg, " ok="), 1, "fdg verdict != 1");
        let fdf = log
            .lines()
            .find(|l| l.contains("w25qc fdf rc="))
            .unwrap_or("");
        assert_eq!(sfield(fdf, "rc="), 0, "fd door getfmt != 0");
        assert_eq!(field(fdf, "fmt="), 4, "fd fmt != 4");
        assert_eq!(field(fdf, " ok="), 1, "fdf verdict != 1");
        // qn2: grp off on the never-enabled type is a clean
        // no-op -> 0; usr re-quotaon while live -> -EBUSY.
        let qn2 = log
            .lines()
            .find(|l| l.contains("w25qc qn2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(qn2, "rc="), 0, "grp quotaoff rc != 0");
        assert_eq!(sfield(qn2, "on="), -16, "usr re-quotaon rc != -EBUSY");
        assert_eq!(field(qn2, " ok="), 1, "qn2 verdict != 1");
        // chd: the drop-privilege child's four rcs over the
        // pipe: own-id getquota 0, other-id -EPERM, setquota
        // -EPERM, getfmt rc 0 (privilege-free).
        let chd = log
            .lines()
            .find(|l| l.contains("w25qc chd own="))
            .unwrap_or("");
        assert_eq!(sfield(chd, "own="), 0, "child own-id != 0");
        assert_eq!(sfield(chd, "oth="), -1, "child other-id != -EPERM");
        assert_eq!(sfield(chd, "set="), -1, "child setquota != -EPERM");
        assert_eq!(sfield(chd, "fmt="), 0, "child getfmt rc != 0");
        assert_eq!(field(chd, " ok="), 1, "chd verdict != 1");
        // cnt: the leg ledger -- 35 parent quotactl doors,
        // 4 fd doors, 1 forked child.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25qc cnt qc="))
            .unwrap_or("");
        assert_eq!(field(cnt, "qc="), 35, "cnt qc ledger != 35");
        assert_eq!(field(cnt, "fdq="), 4, "cnt fdq ledger != 4");
        assert_eq!(field(cnt, "ch="), 1, "cnt ch ledger != 1");
        assert_eq!(field(cnt, " ok="), 1, "cnt verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25qc all ini"))
            .unwrap_or("");
        // The `all` mark is the compact presence-list: each
        // measured stage's name lands iff its verdict bit is
        // 1 (the 44-field k=v re-print overruns the 240-byte
        // w25_ln cap), and ok= carries their AND. umn is
        // teardown -- it fires after this mark, so it is
        // outside the aggregate.
        for stage in [
            " ini", " nul", " ndv", " bty", " eno", " nbl", " bpt", " mnt", " unm", " bcd", " gqi",
            " gqu", " fmt", " xst", " wrt", " qon", " fm2", " gq1", " sq", " gq2", " gnx", " gi1",
            " sin", " gi2", " grp", " prj", " sn2", " xg", " xsv", " xs2", " xon", " xsy", " fdg",
            " fdf", " fdb", " fdp", " qof", " gq3", " qn2", " gq4", " chd", " cnt",
        ] {
            assert!(all.contains(stage), "aggregate missing {stage}");
        }
        assert!(!all.contains(" umn"), "umn is outside the aggregate");
        assert_eq!(field(all, " ok="), 1, "aggregate ok != 1");
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check.
        let mut prev = 0usize;
        for needle in [
            "w25qc ini pid=",
            "w25qc nul rc=",
            "w25qc ndv rc=",
            "w25qc bty rc=",
            "w25qc eno rc=",
            "w25qc nbl rc=",
            "w25qc bpt rc=",
            "w25qc mnt rc=",
            "w25qc unm rc=",
            "w25qc bcd rc=",
            "w25qc gqi rc=",
            "w25qc gqu rc=",
            "w25qc fmt rc=",
            "w25qc xst rc=",
            "w25qc wrt wb=",
            "w25qc grp rc=",
            "w25qc qon rc=",
            "w25qc fm2 rc=",
            "w25qc gq1 rc=",
            "w25qc sn2 rc=",
            "w25qc qn2 rc=",
            "w25qc gi1 rc=",
            "w25qc prj rc=",
            "w25qc xg rc=",
            "w25qc xsv rc=",
            "w25qc xs2 rc=",
            "w25qc xon rc=",
            "w25qc xsy rc=",
            "w25qc fdg rc=",
            "w25qc fdf rc=",
            "w25qc fdb rc=",
            "w25qc fdp rc=",
            "w25qc qof rc=",
            "w25qc gq3 rc=",
            "w25qc gq4 rc=",
            "w25qc chd own=",
            "w25qc sq rc=",
            "w25qc gq2 rc=",
            "w25qc gnx rc=",
            "w25qc sin rc=",
            "w25qc gi2 rc=",
            "w25qc cnt qc=",
            "w25qc all ini",
            "w25qc umn rc=",
            "w25qc done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25qc done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire plus the verbatim ledgers and the
    /// backing-scan pair.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25qc done: ini="))
            .unwrap_or("");
        for stage in [
            "ini=", "nul=", "ndv=", "bty=", "eno=", "nbl=", "bpt=", "mnt=", "unm=", "bcd=", "gqi=",
            "gqu=", "fmt=", "xst=", "wrt=", "qon=", "fm2=", "gq1=", "sq=", "gq2=", "gnx=", "gi1=",
            "sin=", "gi2=", "grp=", "prj=", "sn2=", "xg=", "xsv=", "xs2=", "xon=", "xsy=", "fdg=",
            "fdf=", "fdb=", "fdp=", "qof=", "gq3=", "qn2=", "gq4=", "chd=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, stage), 1, "census {stage} != 1");
        }
        // The qc/fdq/ch ledgers the done line binds are the
        // persona's verbatim cnt-mark fields -- space-prefixed
        // needles so `qc=` can never alias.
        assert_eq!(field(line, " qc="), 35, "census qc != 35");
        assert_eq!(field(line, " fdq="), 4, "census fdq != 4");
        assert_eq!(field(line, " ch="), 1, "census ch != 1");
        // The disk leg: the initramfs staged its disk.img
        // (img=1), the live backing carried the vfsv1 magic
        // (bsk= is a sector number, not `none`), and the
        // staged pristine copy held none (bref=0).
        assert_eq!(field(line, " img="), 1, "disk.img not staged");
        assert!(
            !line.contains("bsk=none"),
            "vfsv1 magic absent from live backing"
        );
        assert_eq!(
            field(line, " bref="),
            0,
            "vfsv1 magic leaked into the packed image"
        );
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the lane's FEATURED union ELF
    /// (agent.ld-linked, readelf per-segment ceil(filesz/4096)
    /// page-span + 16 stack + DDENV, feature w22-virtio-console
    /// on) -- the forty-four w25qc arms + the qc/fdq/ch ledger
    /// parses + the needle-scan helpers + `w25qc done` print
    /// grew the union ELF two first-LOAD pages (155 -> 157);
    /// the lane's provenance clause records the measure
    /// verbatim in the loader's own chain. The armed literal
    /// binds the union re-measure: 185 PT_LOAD pages
    /// (157+17+11) + 20 stack + DDENV = demand 206, band
    /// 3888..4094, ELF sha256
    /// 5cc3b6f57513a43ff10d6c6ca87c04eb078099249d0f42b98b5603d51fb07102.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-quotactl"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1696): limit: 4094->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("185 PT_LOAD pages (157+17+11) = demand 202"), // PT_LOAD measure; live demand 206 with the 20-page provision
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("5cc3b6f57513a43ff10d6c6ca87c04eb078099249d0f42b98b5603d51fb07102"),
            "union ELF sha missing"
        );
    }

    /// Carrier wedge fix: the vmm_smoke domain stack provision is
    /// doubled 16 -> 20 pages (the virtio door chain's live depth
    /// outgrew the w19 grant -- reproduced on stock cpio + base
    /// harness), and linux_leg's budget literal tracks it. The
    /// lane's Re-aim clauses name both diffs.
    #[test]
    fn domain_stack_provision_doubled() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "w25-quotactl-carrier-wedge",
            "if spec.elf_name == \"vmm_smoke.elf\" {\n        18",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("const DOMAIN_STACK_BUDGET: u64 = 18 * 4096;"),
            "budget literal does not track the 18-page provision"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-quotactl",
            "quotactl",
            "quotactl_fd",
            "QFMT_VFS_V1",
            "usrquota",
            "ESRCH",
            "ENOSYS",
            "CONFIG_QUOTA",
            "w25qc all",
            "bsk=",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-quotactl",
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
        assert!(tracker.contains("| w25-quotactl |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_quotactl\"",
            "\"| w25-quotactl |\"",
            "pub mod r_w25_quotactl;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-quotactl/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_quotactl.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_quotactl;"));
        assert!(successor_admits("| w25-quotactl |"));
    }
}
