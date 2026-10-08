//! Lane `w25-statx`: host pins for the guest's statx(2)
//! extended file-metadata surface proven end to end as the
//! measured object for the first time -- TRACK-U checked:
//! statx appeared nowhere in the guest corpus (the w25
//! family's metadata reads rode stat(2)-class paths only;
//! nr 332 was never called anywhere) -- inside the guest's
//! own Linux kernel under the carrier. Evidence carried
//! verbatim in
//! `kernel/logs/w25-statx/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probes first (ini persona check -> "/" rootfs
//! STATX_ALL decode `msk=1fff` incl. BTIME + the whole named
//! field set, tmpfs btime honest -> "/proc" + "/sys" the
//! no-btime capability masks `msk=17ff` -> "/dev" devtmpfs
//! `msk=1fff`), then the fixture (mkd dir + file + symlink +
//! the pre-mount mask record `pre=1fff`), the file decode
//! (reg), the AT_SYMLINK_NOFOLLOW-vs-follow contrast
//! (sln: link self `120777` ino 15 vs target `100600` ino 14,
//! follow==target-path field-equal), the dirfd doors
//! (dfr the scoped `"f"` read field-equal to its path, emp
//! AT_EMPTY_PATH naming the dirfd itself `mod=040700`, opf
//! the O_PATH fd), then the btime-honesty bound (bth
//! advertised-iff-filled on tmpfs, nrm the request-narrowed
//! mask `req=0001 -> msk=17ff` -- BTIME dropped, the BASIC
//! floor + MNT_ID granted, adv=1 -- nbk the cannot-conjure
//! read `req=0800 -> msk=17ff bt=0` on /proc), then the
//! mount legs (mnt tmpfs size=4m `msk=1fff mid=24 neq=1` --
//! same mask, new mount id -- cut the ramfs cutover
//! `pre=1fff post=17ff` -- the capability swap, nb=1),
//! then the device decode (chr /dev/console S_IFCHR rdev
//! 5:1), the pipe end's EMPTY_PATH door (pip S_IFIFO
//! `mod=010600` `msk=17ff`), then the SIX refusals
//! (-ENOENT missing path, -ENOENT empty path without the
//! flag, -EBADF closed dirfd, -ENOTDIR file-as-dirfd,
//! -EINVAL bad flag 0x80000 AND contradictory
//! FORCE_SYNC|DONT_SYNC, -EFAULT bad buffer), then the
//! namespace teardown (cls u=8), the sx/dr/mt call ledger,
//! and the aggregate. Every mark emits AFTER its own rc
//! check carrying the rc verbatim. The leg's new `w25tx
//! done` census counts the twenty-seven stage markers plus
//! the cnt mark's per-call ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-statx-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-statx-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statx-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_STATX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-statx.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-statx/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `sx=`/`mt=` are prefix/suffix-collidable inside the
    /// stage names and other fields.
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
    /// signed values like rc=-2 / rc=-14).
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
    /// present at tip: the twenty-seven per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25tx done` census
    /// print naming every counter -- printing strictly after
    /// w25-statfs's own `w25st done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25tx_ini",
            "let mut w25tx_roo",
            "let mut w25tx_prc",
            "let mut w25tx_syf",
            "let mut w25tx_dev",
            "let mut w25tx_mkd",
            "let mut w25tx_reg",
            "let mut w25tx_sln",
            "let mut w25tx_dfr",
            "let mut w25tx_emp",
            "let mut w25tx_opf",
            "let mut w25tx_bth",
            "let mut w25tx_nrm",
            "let mut w25tx_nbk",
            "let mut w25tx_mnt",
            "let mut w25tx_cut",
            "let mut w25tx_chr",
            "let mut w25tx_pip",
            "let mut w25tx_eno",
            "let mut w25tx_enp",
            "let mut w25tx_ebd",
            "let mut w25tx_ent",
            "let mut w25tx_ein",
            "let mut w25tx_eft",
            "let mut w25tx_cls",
            "let mut w25tx_cnt",
            "let mut w25tx_all",
            "let mut w25tx_sx",
            "let mut w25tx_dr",
            "let mut w25tx_mt",
            "contains(\"w25tx ini \")",
            "contains(\"w25tx roo \")",
            "contains(\"w25tx prc \")",
            "contains(\"w25tx syf \")",
            "contains(\"w25tx dev \")",
            "contains(\"w25tx mkd \")",
            "contains(\"w25tx reg \")",
            "contains(\"w25tx sln \")",
            "contains(\"w25tx dfr \")",
            "contains(\"w25tx emp \")",
            "contains(\"w25tx opf \")",
            "contains(\"w25tx bth \")",
            "contains(\"w25tx nrm \")",
            "contains(\"w25tx nbk \")",
            "contains(\"w25tx mnt \")",
            "contains(\"w25tx cut \")",
            "contains(\"w25tx chr \")",
            "contains(\"w25tx pip \")",
            "contains(\"w25tx eno \")",
            "contains(\"w25tx enp \")",
            "contains(\"w25tx ebd \")",
            "contains(\"w25tx ent \")",
            "contains(\"w25tx ein \")",
            "contains(\"w25tx eft \")",
            "contains(\"w25tx cls \")",
            "contains(\"w25tx cnt \")",
            "contains(\"w25tx all \")",
            "w25tx done: ini=",
            "fn w25tx_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-seven scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25tx_ini += 1",
            "w25tx_roo += 1",
            "w25tx_prc += 1",
            "w25tx_syf += 1",
            "w25tx_dev += 1",
            "w25tx_mkd += 1",
            "w25tx_reg += 1",
            "w25tx_sln += 1",
            "w25tx_dfr += 1",
            "w25tx_emp += 1",
            "w25tx_opf += 1",
            "w25tx_bth += 1",
            "w25tx_nrm += 1",
            "w25tx_nbk += 1",
            "w25tx_mnt += 1",
            "w25tx_cut += 1",
            "w25tx_chr += 1",
            "w25tx_pip += 1",
            "w25tx_eno += 1",
            "w25tx_enp += 1",
            "w25tx_ebd += 1",
            "w25tx_ent += 1",
            "w25tx_ein += 1",
            "w25tx_eft += 1",
            "w25tx_cls += 1",
            "w25tx_cnt += 1",
            "w25tx_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "roo", "prc", "syf", "dev", "mkd", "reg", "sln", "dfr", "emp", "opf", "bth",
            "nrm", "nbk", "mnt", "cut", "chr", "pip", "eno", "enp", "ebd", "ent", "ein", "eft",
            "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25tx {stage} \") {{"))
                    .count(),
                2,
                "w25tx {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-statfs's
        // `w25st done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25st done: ini=").unwrap();
        let mine = leg.find("w25tx done: ini=").unwrap();
        assert!(prior < mine, "statx census must print after statfs's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `sx=`/`dr=`/
        // `mt=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25tx_dec_field(uart.line(n), \" sx=\")",
            "w25tx_dec_field(uart.line(n), \" dr=\")",
            "w25tx_dec_field(uart.line(n), \" mt=\")",
            "w25tx_dec_field(uart.line(uart.pending()), \" sx=\")",
            "w25tx_dec_field(uart.line(uart.pending()), \" dr=\")",
            "w25tx_dec_field(uart.line(uart.pending()), \" mt=\")",
            "print(\" sx=\");",
            "print(\" dr=\");",
            "print(\" mt=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25tx_sx +=", "w25tx_dr +=", "w25tx_mt +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the statx(2) chain the evidence
    /// flows through: the identity probes, the fixture, the
    /// NOFOLLOW/follow contrast, the dirfd doors, the btime
    /// bound, the mount legs, the device + pipe decodes, the
    /// six refusals, the teardown, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25tx ini pid=",
            "w25tx roo rc=",
            "w25tx prc rc=",
            "w25tx syf rc=",
            "w25tx dev rc=",
            "w25tx mkd rc=",
            "w25tx reg rc=",
            "w25tx sln nfm=",
            "w25tx dfr fd=",
            "w25tx emp rc=",
            "w25tx opf fd=",
            "w25tx bth mb=",
            "w25tx nrm req=",
            "w25tx nbk req=",
            "w25tx mnt mrc=",
            "w25tx cut mrc=",
            "w25tx chr rc=",
            "w25tx pip rc=",
            "w25tx eno rc=",
            "w25tx enp rc=",
            "w25tx ebd rc=",
            "w25tx ent rc=",
            "w25tx ein rc=",
            "w25tx eft rc=",
            "w25tx cls u=",
            "w25tx cnt sx=",
            "w25tx all ini=",
            "w25tx fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(init.contains(needle), "w25-statx-init.c missing {needle}");
        }
        // The measured door fires the real syscall the
        // evidence claims: twenty-seven w25tx_statx call
        // sites.
        assert_eq!(
            init.matches("w25tx_statx(").count(),
            27,
            "expected 27 w25tx_statx door call sites"
        );
        assert_eq!(
            init.matches("w25tx_mount_tmpfs(").count(),
            1,
            "expected 1 w25tx_mount_tmpfs door call site"
        );
        assert_eq!(
            init.matches("w25tx_mount_ramfs(").count(),
            1,
            "expected 1 w25tx_mount_ramfs door call site"
        );
        // The literals the wire records byte-exact: the AT
        // flags, the STATX mask bits, the S_IF nibbles, the
        // errno magnitudes, the O_* octals, the mount data.
        for needle in [
            "W25TX_AT_FDCWD",
            "W25TX_AT_SYMLINK_NOFOLLOW",
            "W25TX_AT_EMPTY_PATH",
            "W25TX_AT_STATX_FORCE_SYNC",
            "W25TX_AT_STATX_DONT_SYNC",
            "W25TX_STATX_TYPE",
            "W25TX_STATX_BTIME",
            "W25TX_STATX_ALL",
            "W25TX_O_PATH",
            "W25TX_O_DIRECTORY",
            "-W25TX_ENOENT",
            "-W25TX_EBADF",
            "-W25TX_ENOTDIR",
            "-W25TX_EINVAL",
            "-W25TX_EFAULT",
            "size=4m",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the syscall
        // number, the uapi-exact struct, the AT flags, the
        // mask bits, the S_IF nibbles, the errno magnitudes,
        // and the printers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25TX_SYS_statx    332",
            "W25TX_SYS_mkdir    83",
            "W25TX_SYS_rmdir    84",
            "W25TX_SYS_unlink   87",
            "W25TX_SYS_symlink  88",
            "W25TX_SYS_umount2  166",
            "W25TX_AT_FDCWD            (-100)",
            "W25TX_AT_SYMLINK_NOFOLLOW 0x100",
            "W25TX_AT_EMPTY_PATH       0x1000",
            "W25TX_AT_STATX_FORCE_SYNC 0x2000",
            "W25TX_AT_STATX_DONT_SYNC  0x4000",
            "W25TX_STATX_TYPE        0x0001U",
            "W25TX_STATX_BTIME       0x0800U",
            "W25TX_STATX_ALL         0x0fffU",
            "W25TX_S_IFMT   0170000",
            "W25TX_S_IFIFO  0010000",
            "W25TX_S_IFCHR  0020000",
            "W25TX_S_IFDIR  0040000",
            "W25TX_S_IFREG  0100000",
            "W25TX_S_IFLNK  0120000",
            "W25TX_ENOENT  2",
            "W25TX_EBADF   9",
            "W25TX_EFAULT  14",
            "W25TX_ENOTDIR 20",
            "W25TX_EINVAL  22",
            "w25tx_statx",
            "w25tx_i64",
            "w25tx_hex4",
            "w25tx_eq",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-statx-uart.h missing {needle}");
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
            "w25-statx-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-statx-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated statx(2) surface -- the
    /// STATX_ALL identity decodes across the guest's live
    /// mounts, the mask-narrowing rule, the dirfd doors
    /// (scoped + AT_EMPTY_PATH + O_PATH), the
    /// NOFOLLOW-vs-follow contrast, the btime-honesty bound,
    /// the mount-legs capability swap, the device and pipe
    /// decodes, the six-refusal taxonomy, the call ledger,
    /// the aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_statx_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25tx ini pid=",
            "w25tx roo rc=",
            "w25tx prc rc=",
            "w25tx syf rc=",
            "w25tx dev rc=",
            "w25tx mkd rc=",
            "w25tx reg rc=",
            "w25tx sln nfm=",
            "w25tx dfr fd=",
            "w25tx emp rc=",
            "w25tx opf fd=",
            "w25tx bth mb=",
            "w25tx nrm req=",
            "w25tx nbk req=",
            "w25tx mnt mrc=",
            "w25tx cut mrc=",
            "w25tx chr rc=",
            "w25tx pip rc=",
            "w25tx eno rc=",
            "w25tx enp rc=",
            "w25tx ebd rc=",
            "w25tx ent rc=",
            "w25tx ein rc=",
            "w25tx eft rc=",
            "w25tx cls u=",
            "w25tx cnt sx=",
            "w25tx all ini=",
            "w25tx done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25tx ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // roo: "/" is the initramfs rootfs -- an internal
        // tmpfs instance under CONFIG_TMPFS: the FULL
        // capability mask 1fff (BASIC_STATS|BTIME|MNT_ID)
        // verbatim, S_IFDIR mode, bs 4096, ino 1, root-owned,
        // and a REAL filled btime.
        let roo = log
            .lines()
            .find(|l| l.contains("w25tx roo rc="))
            .unwrap_or("");
        assert_eq!(sfield(roo, "rc="), 0, "roo rc != 0");
        assert!(roo.contains("msk=1fff"), "rootfs mask != 1fff");
        assert!(roo.contains("mod=04"), "rootfs not S_IFDIR");
        assert_eq!(sfield(roo, " bs="), 4096, "roo blksize != 4096");
        assert_eq!(field(roo, " ino="), 1, "roo ino != 1");
        assert_eq!(field(roo, " ui="), 0, "roo uid != 0");
        assert_eq!(field(roo, " gi="), 0, "roo gid != 0");
        assert!(
            sfield(roo, " bt=") > 0,
            "rootfs btime empty under advertised 1fff"
        );
        assert!(sfield(roo, " mid=") > 0, "roo mnt_id zero");
        assert_eq!(field(roo, " ok="), 1, "roo stage verdict != 1");
        // prc: proc's no-btime capability mask verbatim.
        let prc = log
            .lines()
            .find(|l| l.contains("w25tx prc rc="))
            .unwrap_or("");
        assert_eq!(sfield(prc, "rc="), 0, "prc rc != 0");
        assert!(prc.contains("msk=17ff"), "proc mask != 17ff");
        assert!(prc.contains("mod=040555"), "proc mode != 040555");
        assert_eq!(sfield(prc, " bt="), 0, "proc btime not empty");
        assert_eq!(field(prc, " ok="), 1, "prc stage verdict != 1");
        // syf: sysfs's no-btime capability mask verbatim.
        let syf = log
            .lines()
            .find(|l| l.contains("w25tx syf rc="))
            .unwrap_or("");
        assert_eq!(sfield(syf, "rc="), 0, "syf rc != 0");
        assert!(syf.contains("msk=17ff"), "sysfs mask != 17ff");
        assert!(syf.contains("mod=040555"), "sysfs mode != 040555");
        assert_eq!(field(syf, " ok="), 1, "syf stage verdict != 1");
        // dev: devtmpfs answers the FULL mask incl. BTIME.
        let dev = log
            .lines()
            .find(|l| l.contains("w25tx dev rc="))
            .unwrap_or("");
        assert_eq!(sfield(dev, "rc="), 0, "dev rc != 0");
        assert!(dev.contains("msk=1fff"), "devtmpfs mask != 1fff");
        assert!(dev.contains("mod=040755"), "devtmpfs mode != 040755");
        assert_eq!(field(dev, " ok="), 1, "dev stage verdict != 1");
        // mkd: the fixture -- dir + file + symlink made, the
        // pre-mount record shows the rootfs capability mask
        // at the swap path.
        let mkd = log
            .lines()
            .find(|l| l.contains("w25tx mkd rc="))
            .unwrap_or("");
        assert_eq!(sfield(mkd, "rc="), 0, "mkd mkdir rc != 0");
        assert_eq!(sfield(mkd, " rc2="), 0, "mkd mkdir2 rc != 0");
        assert_eq!(sfield(mkd, " rc3="), 0, "mkd mkdir3 rc != 0");
        assert_eq!(field(mkd, " w="), 10, "mkd write != 10 bytes");
        assert_eq!(sfield(mkd, " lr="), 0, "mkd symlink rc != 0");
        assert!(mkd.contains("pre=1fff"), "pre-mount mask != 1fff");
        assert_eq!(field(mkd, " ok="), 1, "mkd stage verdict != 1");
        // reg: the regular file's STATX_ALL decode -- the
        // full mask, S_IFREG|0600, 10 bytes in 8 blocks,
        // nlink 1, btime filled.
        let reg = log
            .lines()
            .find(|l| l.contains("w25tx reg rc="))
            .unwrap_or("");
        assert_eq!(sfield(reg, "rc="), 0, "reg rc != 0");
        assert!(reg.contains("msk=1fff"), "reg mask != 1fff");
        assert!(reg.contains("mod=100600"), "reg mode != S_IFREG|0600");
        assert_eq!(sfield(reg, " sz="), 10, "reg size != 10");
        assert_eq!(field(reg, " blk="), 8, "reg blocks != 8");
        assert_eq!(field(reg, " nl="), 1, "reg nlink != 1");
        assert!(
            sfield(reg, " bt=") > 0,
            "reg btime empty under advertised 1fff"
        );
        assert_eq!(field(reg, " ok="), 1, "reg stage verdict != 1");
        // sln: THE NOFOLLOW door -- the link reads S_IFLNK
        // self (120777, its own ino), the follow read lands
        // the target (S_IFREG 100600 ino 14) field-equal to
        // the target's own path statx.
        let sln = log
            .lines()
            .find(|l| l.contains("w25tx sln nfm="))
            .unwrap_or("");
        assert!(sln.contains("nfm=120777"), "NOFOLLOW mode != S_IFLNK|0777");
        assert!(sln.contains("fom=100600"), "follow mode != S_IFREG|0600");
        assert_eq!(field(sln, " eq="), 1, "follow != target-path statx");
        assert_eq!(field(sln, " ok="), 1, "sln stage verdict != 1");
        // dfr: the dirfd door -- statx(dirfd,"f") field-equals
        // the path statx (eq=1).
        let dfr = log
            .lines()
            .find(|l| l.contains("w25tx dfr fd="))
            .unwrap_or("");
        assert_eq!(sfield(dfr, "rc="), 0, "dfr dirfd statx rc != 0");
        assert_eq!(field(dfr, " eq="), 1, "dirfd statx not field-equal");
        assert_eq!(field(dfr, " ok="), 1, "dfr stage verdict != 1");
        // emp: AT_EMPTY_PATH names the dirfd ITSELF -- the
        // dir's own S_IFDIR|0700 ino, field-equal to the
        // dir's path statx.
        let emp = log
            .lines()
            .find(|l| l.contains("w25tx emp rc="))
            .unwrap_or("");
        assert_eq!(sfield(emp, "rc="), 0, "emp EMPTY_PATH rc != 0");
        assert!(emp.contains("mod=040700"), "emp mode != S_IFDIR|0700");
        assert_eq!(field(emp, " eq="), 1, "EMPTY_PATH not field-equal");
        assert_eq!(field(emp, " ok="), 1, "emp stage verdict != 1");
        // opf: statx answers on an O_PATH fd's EMPTY_PATH --
        // the file's S_IFREG mode + ino verbatim.
        let opf = log
            .lines()
            .find(|l| l.contains("w25tx opf fd="))
            .unwrap_or("");
        assert_eq!(sfield(opf, "rc="), 0, "O_PATH statx rc != 0");
        assert!(opf.contains("mod=100600"), "O_PATH fd mode != S_IFREG|0600");
        assert!(opf.contains("ino=14"), "O_PATH fd not on the file's ino");
        assert_eq!(field(opf, " ok="), 1, "opf stage verdict != 1");
        // bth: the btime-honesty bound leg 1 -- tmpfs
        // advertises BTIME (mb=1) AND fills it.
        let bth = log
            .lines()
            .find(|l| l.contains("w25tx bth mb="))
            .unwrap_or("");
        assert_eq!(field(bth, "mb="), 1, "btime not mask-advertised on tmpfs");
        assert!(sfield(bth, " bt=") > 0, "btime empty under advertised mask");
        assert_eq!(field(bth, " ok="), 1, "bth stage verdict != 1");
        // nrm: the request-narrowing -- asking STATX_TYPE
        // alone narrows the result to the BASIC floor + MNT_ID
        // WITHOUT BTIME (capability 1fff & ~0800 = 17ff),
        // adv=1 (granted strictly more than asked).
        let nrm = log
            .lines()
            .find(|l| l.contains("w25tx nrm req="))
            .unwrap_or("");
        assert!(nrm.contains("req=0001"), "nrm request mask != 0001");
        assert!(nrm.contains("msk=17ff"), "narrowed mask != 17ff");
        assert_eq!(field(nrm, " adv="), 1, "nrm not granted-more-than-asked");
        assert_eq!(field(nrm, " ok="), 1, "nrm stage verdict != 1");
        // nbk: the cannot-conjure leg -- asking BTIME alone
        // on /proc (no-btime capability) returns the floor
        // 17ff with btime EMPTY: honest zero, not a conjured
        // field.
        let nbk = log
            .lines()
            .find(|l| l.contains("w25tx nbk req="))
            .unwrap_or("");
        assert!(nbk.contains("req=0800"), "nbk request mask != 0800");
        assert!(nbk.contains("msk=17ff"), "nbk mask != 17ff");
        assert_eq!(sfield(nbk, " bt="), 0, "nbk conjured a btime");
        assert_eq!(field(nbk, " ok="), 1, "nbk stage verdict != 1");
        // mnt: the mounted tmpfs -- same capability mask
        // 1fff, NEW mnt_id (neq=1 vs rootfs's mid).
        let mnt = log
            .lines()
            .find(|l| l.contains("w25tx mnt mrc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "mrc="), 0, "mnt mount rc != 0");
        assert!(mnt.contains("msk=1fff"), "mounted tmpfs mask != 1fff");
        assert_eq!(field(mnt, " neq="), 1, "mnt_id not distinct from rootfs");
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // cut: the capability cutover -- the same pathname
        // that recorded pre=1fff now reads ramfs's 17ff
        // (BTIME dropped), and a fresh BTIME ask on ramfs
        // cannot conjure it (nb=1).
        let cut = log
            .lines()
            .find(|l| l.contains("w25tx cut mrc="))
            .unwrap_or("");
        assert_eq!(sfield(cut, "mrc="), 0, "cut mount rc != 0");
        assert!(cut.contains("pre=1fff"), "cutover pre != 1fff");
        assert!(cut.contains("post=17ff"), "cutover post != 17ff");
        assert_eq!(field(cut, " nb="), 1, "ramfs conjured a btime");
        assert_eq!(field(cut, " ok="), 1, "cut stage verdict != 1");
        // chr: /dev/console decodes S_IFCHR with rdev 5:1
        // verbatim.
        let chr = log
            .lines()
            .find(|l| l.contains("w25tx chr rc="))
            .unwrap_or("");
        assert_eq!(sfield(chr, "rc="), 0, "chr rc != 0");
        assert!(chr.contains("mod=020600"), "console mode != S_IFCHR|0600");
        assert_eq!(field(chr, " rma="), 5, "console rdev major != 5");
        assert_eq!(field(chr, " rmi="), 1, "console rdev minor != 1");
        assert_eq!(field(chr, " ok="), 1, "chr stage verdict != 1");
        // pip: a pipe end answers EMPTY_PATH statx --
        // S_IFIFO|0600 on pipefs's no-btime mask.
        let pip = log
            .lines()
            .find(|l| l.contains("w25tx pip rc="))
            .unwrap_or("");
        assert_eq!(sfield(pip, "rc="), 0, "pip statx rc != 0");
        assert!(pip.contains("mod=010600"), "pipe end mode != S_IFIFO|0600");
        assert!(pip.contains("msk=17ff"), "pipefs mask != 17ff");
        assert_eq!(field(pip, " ok="), 1, "pip stage verdict != 1");
        // eno: the missing-path refusal, -ENOENT verbatim.
        let eno = log
            .lines()
            .find(|l| l.contains("w25tx eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "eno door != -ENOENT");
        assert_eq!(field(eno, " ok="), 1, "eno stage verdict != 1");
        // enp: dirfd + "" WITHOUT AT_EMPTY_PATH refuses
        // -ENOENT verbatim (the flag gate).
        let enp = log
            .lines()
            .find(|l| l.contains("w25tx enp rc="))
            .unwrap_or("");
        assert_eq!(sfield(enp, "rc="), -2, "enp door != -ENOENT");
        assert_eq!(field(enp, " ok="), 1, "enp stage verdict != 1");
        // ebd: a closed dirfd refuses -EBADF.
        let ebd = log
            .lines()
            .find(|l| l.contains("w25tx ebd rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebd, "rc="), -9, "ebd door != -EBADF");
        assert_eq!(field(ebd, " ok="), 1, "ebd stage verdict != 1");
        // ent: a regular-file fd as dirfd refuses -ENOTDIR.
        let ent = log
            .lines()
            .find(|l| l.contains("w25tx ent rc="))
            .unwrap_or("");
        assert_eq!(sfield(ent, "rc="), -20, "ent door != -ENOTDIR");
        assert_eq!(field(ent, " ok="), 1, "ent stage verdict != 1");
        // ein: -EINVAL verbatim on BOTH bad-flag doors (the
        // invented 0x80000 bit AND FORCE_SYNC|DONT_SYNC).
        let ein = log
            .lines()
            .find(|l| l.contains("w25tx ein rc="))
            .unwrap_or("");
        assert_eq!(sfield(ein, "rc="), -22, "ein bad-flag door != -EINVAL");
        assert_eq!(
            sfield(ein, " rc2="),
            -22,
            "ein contradictory-sync door != -EINVAL"
        );
        assert_eq!(field(ein, " ok="), 1, "ein stage verdict != 1");
        // eft: -EFAULT verbatim on the bad-buffer door.
        let eft = log
            .lines()
            .find(|l| l.contains("w25tx eft rc="))
            .unwrap_or("");
        assert_eq!(sfield(eft, "rc="), -14, "eft door != -EFAULT");
        assert_eq!(field(eft, " ok="), 1, "eft stage verdict != 1");
        // cls: the namespace teardown -- unlink file +
        // unlink link + fd closes + umount x2 + rmdir = 8
        // done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25tx cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 8, "teardown ops != 8");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 27 statx calls, 18 fd/dir
        // ops, 4 mount/umount2 calls.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25tx cnt sx="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sx="), 27, "cnt sx ledger != 27");
        assert_eq!(field(cnt, "dr="), 18, "cnt dr ledger != 18");
        assert_eq!(field(cnt, "mt="), 4, "cnt mt ledger != 4");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25tx all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "roo=", "prc=", "syf=", "dev=", "mkd=", "reg=", "sln=", "dfr=", "emp=", "opf=",
            "bth=", "nrm=", "nbk=", "mnt=", "cut=", "chr=", "pip=", "eno=", "enp=", "ebd=", "ent=",
            "ein=", "eft=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < roo < prc < syf < dev < mkd < reg < sln < dfr
        // < emp < opf < bth < nrm < nbk < mnt < cut < chr < pip
        // < eno < enp < ebd < ent < ein < eft < cls < cnt < all
        // < census.
        let mut prev = 0usize;
        for needle in [
            "w25tx ini pid=",
            "w25tx roo rc=",
            "w25tx prc rc=",
            "w25tx syf rc=",
            "w25tx dev rc=",
            "w25tx mkd rc=",
            "w25tx reg rc=",
            "w25tx sln nfm=",
            "w25tx dfr fd=",
            "w25tx emp rc=",
            "w25tx opf fd=",
            "w25tx bth mb=",
            "w25tx nrm req=",
            "w25tx nbk req=",
            "w25tx mnt mrc=",
            "w25tx cut mrc=",
            "w25tx chr rc=",
            "w25tx pip rc=",
            "w25tx eno rc=",
            "w25tx enp rc=",
            "w25tx ebd rc=",
            "w25tx ent rc=",
            "w25tx ein rc=",
            "w25tx eft rc=",
            "w25tx cls u=",
            "w25tx cnt sx=",
            "w25tx all ini=",
            "w25tx done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25tx done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25tx done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "roo=", "prc=", "syf=", "dev=", "mkd=", "reg=", "sln=", "dfr=", "emp=", "opf=",
            "bth=", "nrm=", "nbk=", "mnt=", "cut=", "chr=", "pip=", "eno=", "enp=", "ebd=", "ent=",
            "ein=", "eft=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 27 statx calls, 18 fd/dir
        // ops, 4 mount/umount2 calls. The needles ride a
        // leading space -- bare `sx=`/`mt=` would
        // suffix-collide on this line.
        assert_eq!(field(line, " sx="), 27, "census sx != 27");
        assert_eq!(field(line, " dr="), 18, "census dr != 18");
        assert_eq!(field(line, " mt="), 4, "census mt != 4");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25tx ini ",
            "w25tx roo ",
            "w25tx prc ",
            "w25tx syf ",
            "w25tx dev ",
            "w25tx mkd ",
            "w25tx reg ",
            "w25tx sln ",
            "w25tx dfr ",
            "w25tx emp ",
            "w25tx opf ",
            "w25tx bth ",
            "w25tx nrm ",
            "w25tx nbk ",
            "w25tx mnt ",
            "w25tx cut ",
            "w25tx chr ",
            "w25tx pip ",
            "w25tx eno ",
            "w25tx enp ",
            "w25tx ebd ",
            "w25tx ent ",
            "w25tx ein ",
            "w25tx eft ",
            "w25tx cls ",
            "w25tx cnt ",
            "w25tx all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-seven w25tx arms + the sx/dr/mt ledger parses
    /// + `w25tx done` print grew the union ELF's first LOAD
    /// two pages; the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the union re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-statx",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1709): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("174 PT_LOAD pages (147+16+11) = demand 191"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25tx census arms") || loader.contains("statx census"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-statx",
            "statx",
            "STATX_ALL",
            "AT_EMPTY_PATH",
            "AT_SYMLINK_NOFOLLOW",
            "btime",
            "S_IFLNK",
            "S_IFCHR",
            "S_IFIFO",
            "ENOENT",
            "EBADF",
            "ENOTDIR",
            "EINVAL",
            "EFAULT",
            "mnt_id",
            "w25tx all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-statx", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-statx |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_statx\"",
            "\"| w25-statx |\"",
            "pub mod r_w25_statx;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-statx/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_statx.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_statx;"));
        assert!(successor_admits("| w25-statx |"));
    }
}
