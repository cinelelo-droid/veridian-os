//! Lane `w25-statfs`: host pins for the guest's
//! statfs(2)/fstatfs(2) filesystem-geometry query surface
//! proven end to end as the measured object for the first
//! time -- TRACK-U checked: statfs appeared only as
//! w25-mount-api's `w25ma rw` witness (an implementation
//! detail of the mount probe, never the measured object),
//! and fstatfs(138) was never called anywhere -- inside the
//! guest's own Linux kernel under the carrier. Evidence
//! carried verbatim in
//! `kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probes first (ini persona check -> "/"
//! rootfs TMPFS_MAGIC with bs 4096/nl 255 (the initramfs
//! rootfs is an internal tmpfs instance under CONFIG_TMPFS
//! -- the guest's own wire verdict corrected the lane's
//! first ramfs guess) -> "/proc" PROC -> "/sys" SYSFS ->
//! "/dev" devtmpfs-reports-TMPFS), then the
//! door-equivalence proofs (statfs-vs-fstatfs field-equal on
//! the "/" dirfd incl. fsid, fstatfs on an O_PATH fd, the
//! mounted dirfd, and the regular file fd vs its own path),
//! then the geometry legs (the pre-mount record, the
//! size=4m tmpfs readback f_blocks=1024, the live-write
//! delta f_bfree -2 on an 8192-byte write, the cutover
//! pre=tmpfs/post=ramfs/blk=0), then the
//! pipe end's PIPEFS fstatfs, then the three refusals
//! (-ENOENT path, -EBADF closed fd, -EFAULT bad pointer on
//! BOTH doors), then the namespace teardown, the
//! sf/ff/dr/mt call ledger, and the aggregate. Every mark
//! emits AFTER its own rc check carrying the rc verbatim.
//! The leg's new `w25st done` census counts the twenty
//! stage markers plus the cnt mark's per-call ledger
//! fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-statfs-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-statfs-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statfs-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_STATFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-statfs.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `sf=`/`mt=` are prefix/suffix-collidable inside the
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
    /// present at tip: the twenty per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25st done` census
    /// print naming every counter -- printing strictly after
    /// w25-futex's own `w25fu done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25st_ini",
            "let mut w25st_roo",
            "let mut w25st_prc",
            "let mut w25st_syf",
            "let mut w25st_dev",
            "let mut w25st_fdr",
            "let mut w25st_opf",
            "let mut w25st_mkd",
            "let mut w25st_mnt",
            "let mut w25st_fmn",
            "let mut w25st_gwr",
            "let mut w25st_ffi",
            "let mut w25st_cut",
            "let mut w25st_pip",
            "let mut w25st_eno",
            "let mut w25st_ebf",
            "let mut w25st_eft",
            "let mut w25st_cls",
            "let mut w25st_cnt",
            "let mut w25st_all",
            "let mut w25st_sf",
            "let mut w25st_ff",
            "let mut w25st_dr",
            "let mut w25st_mt",
            "contains(\"w25st ini \")",
            "contains(\"w25st roo \")",
            "contains(\"w25st prc \")",
            "contains(\"w25st syf \")",
            "contains(\"w25st dev \")",
            "contains(\"w25st fdr \")",
            "contains(\"w25st opf \")",
            "contains(\"w25st mkd \")",
            "contains(\"w25st mnt \")",
            "contains(\"w25st fmn \")",
            "contains(\"w25st gwr \")",
            "contains(\"w25st ffi \")",
            "contains(\"w25st cut \")",
            "contains(\"w25st pip \")",
            "contains(\"w25st eno \")",
            "contains(\"w25st ebf \")",
            "contains(\"w25st eft \")",
            "contains(\"w25st cls \")",
            "contains(\"w25st cnt \")",
            "contains(\"w25st all \")",
            "w25st done: ini=",
            "fn w25st_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25st_ini += 1",
            "w25st_roo += 1",
            "w25st_prc += 1",
            "w25st_syf += 1",
            "w25st_dev += 1",
            "w25st_fdr += 1",
            "w25st_opf += 1",
            "w25st_mkd += 1",
            "w25st_mnt += 1",
            "w25st_fmn += 1",
            "w25st_gwr += 1",
            "w25st_ffi += 1",
            "w25st_cut += 1",
            "w25st_pip += 1",
            "w25st_eno += 1",
            "w25st_ebf += 1",
            "w25st_eft += 1",
            "w25st_cls += 1",
            "w25st_cnt += 1",
            "w25st_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "roo", "prc", "syf", "dev", "fdr", "opf", "mkd", "mnt", "fmn", "gwr", "ffi",
            "cut", "pip", "eno", "ebf", "eft", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25st {stage} \") {{"))
                    .count(),
                2,
                "w25st {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-futex's
        // `w25fu done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25fu done: ini=").unwrap();
        let mine = leg.find("w25st done: ini=").unwrap();
        assert!(prior < mine, "statfs census must print after futex's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `sf=`/`ff=`/
        // `dr=`/`mt=` would suffix-collide with stage fields on
        // the cnt line itself.
        for needle in [
            "w25st_dec_field(uart.line(n), \" sf=\")",
            "w25st_dec_field(uart.line(n), \" ff=\")",
            "w25st_dec_field(uart.line(n), \" dr=\")",
            "w25st_dec_field(uart.line(n), \" mt=\")",
            "w25st_dec_field(uart.line(uart.pending()), \" sf=\")",
            "w25st_dec_field(uart.line(uart.pending()), \" ff=\")",
            "w25st_dec_field(uart.line(uart.pending()), \" dr=\")",
            "w25st_dec_field(uart.line(uart.pending()), \" mt=\")",
            "print(\" sf=\");",
            "print(\" ff=\");",
            "print(\" dr=\");",
            "print(\" mt=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25st_sf +=", "w25st_ff +=", "w25st_dr +=", "w25st_mt +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the statfs/fstatfs chain the
    /// evidence flows through: the identity probes, the
    /// equivalence doors, the mount geometry legs, the pipe
    /// door, the three refusals, the teardown, the ledger,
    /// the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25st ini pid=",
            "w25st roo rc=",
            "w25st prc rc=",
            "w25st syf rc=",
            "w25st dev rc=",
            "w25st fdr fd=",
            "w25st opf fd=",
            "w25st mkd rc=",
            "w25st mnt mrc=",
            "w25st fmn fd=",
            "w25st gwr fd=",
            "w25st ffi fd=",
            "w25st cut mrc=",
            "w25st pip rc=",
            "w25st eno rc=",
            "w25st ebf rc=",
            "w25st eft sfr=",
            "w25st cls u=",
            "w25st cnt sf=",
            "w25st all ini=",
            "w25st fail ",
            "w25sz printk-mute rc=",
            "w25sz echo-off",
            "w25sz mounts=",
        ] {
            assert!(init.contains(needle), "w25-statfs-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: fourteen w25st_statfs call sites
        // and seven w25st_fstatfs call sites.
        assert_eq!(
            init.matches("w25st_statfs(").count(),
            14,
            "expected 14 w25st_statfs door call sites"
        );
        assert_eq!(
            init.matches("w25st_fstatfs(").count(),
            7,
            "expected 7 w25st_fstatfs door call sites"
        );
        assert_eq!(
            init.matches("w25st_mount_tmpfs(").count(),
            1,
            "expected 1 w25st_mount_tmpfs door call site"
        );
        assert_eq!(
            init.matches("w25st_mount_ramfs(").count(),
            1,
            "expected 1 w25st_mount_ramfs door call site"
        );
        // The literals the wire records byte-exact: the magic
        // words, the O_PATH/O_DIRECTORY octals, the errno
        // magnitudes, the write length.
        for needle in [
            "W25ST_RAMFS_MAGIC",
            "W25ST_TMPFS_MAGIC",
            "W25ST_PROC_MAGIC",
            "W25ST_SYSFS_MAGIC",
            "W25ST_PIPEFS_MAGIC",
            "W25ST_O_PATH",
            "W25ST_O_DIRECTORY",
            "-W25ST_ENOENT",
            "-W25ST_EBADF",
            "-W25ST_EFAULT",
            "W25ST_WR_LEN",
            "size=4m",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the syscall
        // numbers, the uapi-exact struct, the magic words,
        // the errno magnitudes, and the signed printer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25ST_SYS_mkdir    83",
            "W25ST_SYS_rmdir    84",
            "W25ST_SYS_unlink   87",
            "W25ST_SYS_statfs   137",
            "W25ST_SYS_fstatfs  138",
            "W25ST_SYS_umount2  166",
            "W25ST_O_DIRECTORY 00200000",
            "W25ST_O_PATH      010000000",
            "W25ST_ENOENT 2",
            "W25ST_EBADF  9",
            "W25ST_EFAULT 14",
            "W25ST_RAMFS_MAGIC    0x858458f6UL",
            "W25ST_TMPFS_MAGIC    0x01021994UL",
            "W25ST_PROC_MAGIC     0x9fa0UL",
            "W25ST_SYSFS_MAGIC    0x62656572UL",
            "W25ST_PIPEFS_MAGIC   0x50495045UL",
            "w25st_statfs",
            "w25st_fstatfs",
            "w25st_i64",
            "w25st_eq",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-statfs-uart.h missing {needle}");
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
            "w25-statfs-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-statfs-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated statfs(2)/fstatfs(2) surface --
    /// the identity probes across the guest's live mounts, the
    /// statfs-vs-fstatfs equivalences (dirfd + O_PATH +
    /// mounted dirfd + file-fd-vs-path), the size=-configured
    /// geometry readbacks, the live-write f_bfree delta, the
    /// mount cutover, the pipe door, the three refusals, the
    /// call ledger, the aggregate, the census, and the wire
    /// order asserted.
    #[test]
    fn carrier_log_statfs_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25st ini pid=",
            "w25st roo rc=",
            "w25st prc rc=",
            "w25st syf rc=",
            "w25st dev rc=",
            "w25st fdr fd=",
            "w25st opf fd=",
            "w25st mkd rc=",
            "w25st mnt mrc=",
            "w25st fmn fd=",
            "w25st gwr fd=",
            "w25st ffi fd=",
            "w25st cut mrc=",
            "w25st pip rc=",
            "w25st eno rc=",
            "w25st ebf rc=",
            "w25st eft sfr=",
            "w25st cls u=",
            "w25st cnt sf=",
            "w25st all ini=",
            "w25st done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25st ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // roo: "/" is the initramfs rootfs -- an internal
        // tmpfs instance under CONFIG_TMPFS: TMPFS_MAGIC, bs
        // 4096, nl 255 verbatim.
        let roo = log
            .lines()
            .find(|l| l.contains("w25st roo rc="))
            .unwrap_or("");
        assert_eq!(sfield(roo, "rc="), 0, "roo rc != 0");
        assert!(roo.contains("typ=01021994"), "rootfs not TMPFS_MAGIC");
        assert_eq!(sfield(roo, " bs="), 4096, "roo bsize != 4096");
        assert_eq!(sfield(roo, " nl="), 255, "roo namelen != 255");
        assert_eq!(field(roo, " ok="), 1, "roo stage verdict != 1");
        // prc: proc's own magic word.
        let prc = log
            .lines()
            .find(|l| l.contains("w25st prc rc="))
            .unwrap_or("");
        assert_eq!(sfield(prc, "rc="), 0, "prc rc != 0");
        assert!(prc.contains("typ=00009fa0"), "proc not PROC_MAGIC");
        assert_eq!(field(prc, " ok="), 1, "prc stage verdict != 1");
        // syf: sysfs's magic word.
        let syf = log
            .lines()
            .find(|l| l.contains("w25st syf rc="))
            .unwrap_or("");
        assert_eq!(sfield(syf, "rc="), 0, "syf rc != 0");
        assert!(syf.contains("typ=62656572"), "sysfs not SYSFS_MAGIC");
        assert_eq!(field(syf, " ok="), 1, "syf stage verdict != 1");
        // dev: devtmpfs is shmem-backed -- TMPFS_MAGIC.
        let dev = log
            .lines()
            .find(|l| l.contains("w25st dev rc="))
            .unwrap_or("");
        assert_eq!(sfield(dev, "rc="), 0, "dev rc != 0");
        assert!(dev.contains("typ=01021994"), "devtmpfs not TMPFS_MAGIC");
        assert_eq!(field(dev, " ok="), 1, "dev stage verdict != 1");
        // fdr: THE identity door -- statfs("/") and
        // fstatfs(dirfd) field-equal (fsid included), eq=1.
        let fdr = log
            .lines()
            .find(|l| l.contains("w25st fdr fd="))
            .unwrap_or("");
        assert_eq!(sfield(fdr, "rc="), 0, "fdr fstatfs rc != 0");
        assert_eq!(field(fdr, " eq="), 1, "statfs/fstatfs not field-equal");
        assert_eq!(field(fdr, " ok="), 1, "fdr stage verdict != 1");
        // opf: fstatfs answers on an O_PATH fd -- the handle
        // names a superblock (TMPFS rootfs verbatim).
        let opf = log
            .lines()
            .find(|l| l.contains("w25st opf fd="))
            .unwrap_or("");
        assert_eq!(sfield(opf, "rc="), 0, "O_PATH fstatfs rc != 0");
        assert!(opf.contains("typ=01021994"), "O_PATH fd not on tmpfs");
        assert_eq!(field(opf, " ok="), 1, "opf stage verdict != 1");
        // mkd: the fixture dirs made, the pre-mount record
        // shows the path's rootfs-tmpfs superblock before
        // the swap.
        let mkd = log
            .lines()
            .find(|l| l.contains("w25st mkd rc="))
            .unwrap_or("");
        assert_eq!(sfield(mkd, "rc="), 0, "mkd rc != 0");
        assert_eq!(sfield(mkd, " rc2="), 0, "mkd rc2 != 0");
        assert!(mkd.contains("pre=01021994"), "pre-mount not TMPFS");
        assert_eq!(field(mkd, " ok="), 1, "mkd stage verdict != 1");
        // mnt: the size=4m tmpfs readback -- TMPFS_MAGIC,
        // f_blocks 1024 pages verbatim.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25st mnt mrc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "mrc="), 0, "mnt mount rc != 0");
        assert!(mnt.contains("typ=01021994"), "mount not TMPFS_MAGIC");
        assert_eq!(field(mnt, " blk="), 1024, "size=4m f_blocks != 1024");
        assert_eq!(sfield(mnt, " bs="), 4096, "mnt bsize != 4096");
        assert_eq!(sfield(mnt, " nl="), 255, "mnt namelen != 255");
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // fmn: the dirfd into the mounted tmpfs field-matches
        // its path's statfs (same superblock, eq=1).
        let fmn = log
            .lines()
            .find(|l| l.contains("w25st fmn fd="))
            .unwrap_or("");
        assert_eq!(sfield(fmn, "rc="), 0, "fmn fstatfs rc != 0");
        assert_eq!(field(fmn, " eq="), 1, "mounted dirfd not field-equal");
        assert_eq!(field(fmn, " ok="), 1, "fmn stage verdict != 1");
        // gwr: the live-geometry door -- an 8192-byte write
        // dropped f_bfree exactly 2 4 KiB pages.
        let gwr = log
            .lines()
            .find(|l| l.contains("w25st gwr fd="))
            .unwrap_or("");
        assert_eq!(sfield(gwr, " w="), 8192, "write != 8192 bytes");
        assert_eq!(field(gwr, " dfb="), 2, "f_bfree delta != 2 pages");
        assert_eq!(field(gwr, " ok="), 1, "gwr stage verdict != 1");
        // ffi: the regular file fd's fstatfs field-equals the
        // file's own path statfs on TMPFS.
        let ffi = log
            .lines()
            .find(|l| l.contains("w25st ffi fd="))
            .unwrap_or("");
        assert_eq!(sfield(ffi, "rc="), 0, "ffi fstatfs rc != 0");
        assert!(ffi.contains("typ=01021994"), "file fd not on tmpfs");
        assert_eq!(field(ffi, " eq="), 1, "file fd not field-equal");
        assert_eq!(field(ffi, " ok="), 1, "ffi stage verdict != 1");
        // cut: the cutover -- the same path that recorded
        // pre=01021994 at mkd now reads RAMFS with ramfs's
        // zero-block geometry (blk=0).
        let cut = log
            .lines()
            .find(|l| l.contains("w25st cut mrc="))
            .unwrap_or("");
        assert_eq!(sfield(cut, "mrc="), 0, "cut mount rc != 0");
        assert!(cut.contains("pre=01021994"), "cutover pre != TMPFS");
        assert!(cut.contains("post=858458f6"), "cutover post != RAMFS");
        assert_eq!(field(cut, " blk="), 0, "ramfs f_blocks != 0");
        assert_eq!(field(cut, " ok="), 1, "cut stage verdict != 1");
        // pip: a pipe end answers fstatfs -- PIPEFS_MAGIC.
        let pip = log
            .lines()
            .find(|l| l.contains("w25st pip rc="))
            .unwrap_or("");
        assert_eq!(sfield(pip, "rc="), 0, "pip fstatfs rc != 0");
        assert!(pip.contains("typ=50495045"), "pipe end not PIPEFS_MAGIC");
        assert_eq!(field(pip, " ok="), 1, "pip stage verdict != 1");
        // eno: the missing-path refusal, -ENOENT verbatim.
        let eno = log
            .lines()
            .find(|l| l.contains("w25st eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "eno door != -ENOENT");
        assert_eq!(field(eno, " ok="), 1, "eno stage verdict != 1");
        // ebf: a closed fd names no superblock, -EBADF.
        let ebf = log
            .lines()
            .find(|l| l.contains("w25st ebf rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebf, "rc="), -9, "ebf door != -EBADF");
        assert_eq!(field(ebf, " ok="), 1, "ebf stage verdict != 1");
        // eft: -EFAULT verbatim on BOTH doors (bad buf).
        let eft = log
            .lines()
            .find(|l| l.contains("w25st eft sfr="))
            .unwrap_or("");
        assert_eq!(sfield(eft, "sfr="), -14, "eft statfs != -EFAULT");
        assert_eq!(sfield(eft, " ffr="), -14, "eft fstatfs != -EFAULT");
        assert_eq!(field(eft, " ok="), 1, "eft stage verdict != 1");
        // cls: the namespace teardown -- unlink-inside-mount +
        // fd closes + umount x2 + rmdir x2 = 7 done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25st cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 7, "teardown ops != 7");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 14 statfs calls (roo prc syf
        // dev fdr-ref mkd-pre mnt fmn-ref gwr x2 ffi-ref cut
        // eno eft), 7 fstatfs calls (fdr opf fmn ffi pip ebf
        // eft), 13 namespace ops (the pre-wire predicted 15
        // counted cls's ffd/tfd closes, which ride u_ok, not
        // the dr ledger), 4 mount/umount2 calls.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25st cnt sf="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sf="), 14, "cnt sf ledger != 14");
        assert_eq!(field(cnt, "ff="), 7, "cnt ff ledger != 7");
        assert_eq!(field(cnt, "dr="), 13, "cnt dr ledger != 13");
        assert_eq!(field(cnt, "mt="), 4, "cnt mt ledger != 4");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25st all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "roo=", "prc=", "syf=", "dev=", "fdr=", "opf=", "mkd=", "mnt=", "fmn=", "gwr=",
            "ffi=", "cut=", "pip=", "eno=", "ebf=", "eft=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < roo < prc < syf < dev < fdr < opf < mkd < mnt
        // < fmn < gwr < ffi < cut < pip < eno < ebf < eft < cls
        // < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25st ini pid=",
            "w25st roo rc=",
            "w25st prc rc=",
            "w25st syf rc=",
            "w25st dev rc=",
            "w25st fdr fd=",
            "w25st opf fd=",
            "w25st mkd rc=",
            "w25st mnt mrc=",
            "w25st fmn fd=",
            "w25st gwr fd=",
            "w25st ffi fd=",
            "w25st cut mrc=",
            "w25st pip rc=",
            "w25st eno rc=",
            "w25st ebf rc=",
            "w25st eft sfr=",
            "w25st cls u=",
            "w25st cnt sf=",
            "w25st all ini=",
            "w25st done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25st done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25st done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "roo=", "prc=", "syf=", "dev=", "fdr=", "opf=", "mkd=", "mnt=", "fmn=", "gwr=",
            "ffi=", "cut=", "pip=", "eno=", "ebf=", "eft=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 14 statfs calls, 7
        // fstatfs calls, 13 namespace ops, 4 mount/umount2
        // calls. The needles ride a leading space -- bare
        // `sf=`/`mt=` would suffix-collide on this line.
        assert_eq!(field(line, " sf="), 14, "census sf != 14");
        assert_eq!(field(line, " ff="), 7, "census ff != 7");
        assert_eq!(field(line, " dr="), 13, "census dr != 13");
        assert_eq!(field(line, " mt="), 4, "census mt != 4");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25st ini ",
            "w25st roo ",
            "w25st prc ",
            "w25st syf ",
            "w25st dev ",
            "w25st fdr ",
            "w25st opf ",
            "w25st mkd ",
            "w25st mnt ",
            "w25st fmn ",
            "w25st gwr ",
            "w25st ffi ",
            "w25st cut ",
            "w25st pip ",
            "w25st eno ",
            "w25st ebf ",
            "w25st eft ",
            "w25st cls ",
            "w25st cnt ",
            "w25st all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty w25st arms + the sf/ff/dr/mt ledger parses
    /// + `w25st done` print grew the union ELF one page; the
    /// lane's provenance entry records the measure verbatim
    /// in the loader's own chain. The armed literal binds the
    /// union re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-statfs",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1708): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("171 PT_LOAD pages (144+16+11) = demand 188"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25st census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-statfs",
            "statfs",
            "fstatfs",
            "RAMFS_MAGIC",
            "TMPFS_MAGIC",
            "PIPEFS_MAGIC",
            "O_PATH",
            "ENOENT",
            "EBADF",
            "EFAULT",
            "w25st all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-statfs",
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
        assert!(tracker.contains("| w25-statfs |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_statfs\"",
            "\"| w25-statfs |\"",
            "pub mod r_w25_statfs;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-statfs/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_statfs.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_statfs;"));
        assert!(successor_admits("| w25-statfs |"));
    }
}
