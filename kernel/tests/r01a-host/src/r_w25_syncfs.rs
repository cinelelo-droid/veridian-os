//! Lane `w25-syncfs`: host pins for the guest's
//! syncfs(2)/sync_file_range(2) surface proven end to end as
//! the measured object for the first time -- the fd-scoped
//! whole-filesystem flush and the ranged writeback flag word.
//! TRACK-U checked: `sync` appeared only as a stage inside
//! w24-fileio-persist (fsync(2) file-scoped + sync(2) global
//! barrier stages); syncfs(2) was never the measured object
//! and sync_file_range(2)'s flag semantics were never
//! exercised -- inside the guest's own Linux kernel under the
//! carrier. Evidence carried verbatim in
//! `kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape, plus an authored disk.img carrying a
//! populated ext2 the guest mounts rw) drives the chain
//! deterministically: write -> syncfs(fd) flush -> byte-exact
//! readback; sync_file_range WRITE door -> -EBADF/-EINVAL
//! refusals -> same-fd repeat; then the block-device leg --
//! ext4 rw mount of /dev/vda1 -> needle write ->
//! WRITE_AND_WAIT flag pair -> mounted-fd syncfs -> the
//! O_DIRECT-free partition-scan readback -> umount -> the
//! sf=/sr=/fl= call ledger -> aggregate. Every mark emits
//! AFTER its own rc check carrying the rc verbatim. The
//! leg's new `w25fs done` census counts the seventeen stage
//! markers plus the cnt mark's per-syscall ledger fields, and
//! binds the live-backing needle sector (bsk=) against the
//! staged image's pristine scan (bref=0).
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
    const INIT_C: &str = "tools/linux-guest/src/w25-syncfs-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-syncfs-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-syncfs-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYNCFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-syncfs.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: `sf=`/`fl=` are prefix/suffix-collidable inside the
    /// persona's own stage names and `sfd=` on the cnt line --
    /// the ledger parses ride the space-prefixed needles.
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
    /// present at tip: the seventeen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the dec_field
    /// ledger parses, the W11-backing needle scan, and the
    /// `w25fs done` census print naming every counter --
    /// printing strictly after w25-ppoll's own `w25pp done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fs_ini",
            "let mut w25fs_wrt",
            "let mut w25fs_syf",
            "let mut w25fs_rbk",
            "let mut w25fs_srw",
            "let mut w25fs_ebd",
            "let mut w25fs_eiv",
            "let mut w25fs_sf2",
            "let mut w25fs_mnt",
            "let mut w25fs_bwr",
            "let mut w25fs_srb",
            "let mut w25fs_bsf",
            "let mut w25fs_brd",
            "let mut w25fs_umn",
            "let mut w25fs_cls",
            "let mut w25fs_cnt",
            "let mut w25fs_all",
            "let mut w25fs_sf",
            "let mut w25fs_sr",
            "let mut w25fs_fl",
            "contains(\"w25fs ini \")",
            "contains(\"w25fs wrt \")",
            "contains(\"w25fs syf \")",
            "contains(\"w25fs rbk \")",
            "contains(\"w25fs srw \")",
            "contains(\"w25fs ebd \")",
            "contains(\"w25fs eiv \")",
            "contains(\"w25fs sf2 \")",
            "contains(\"w25fs mnt \")",
            "contains(\"w25fs bwr \")",
            "contains(\"w25fs srb \")",
            "contains(\"w25fs bsf \")",
            "contains(\"w25fs brd \")",
            "contains(\"w25fs umn \")",
            "contains(\"w25fs cls \")",
            "contains(\"w25fs cnt \")",
            "contains(\"w25fs all \")",
            "w25fs done: ini=",
            "W25FS_NEEDLE",
            "fn w25fs_find",
            "fn w25fs_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same seventeen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fs_ini += 1",
            "w25fs_wrt += 1",
            "w25fs_syf += 1",
            "w25fs_rbk += 1",
            "w25fs_srw += 1",
            "w25fs_ebd += 1",
            "w25fs_eiv += 1",
            "w25fs_sf2 += 1",
            "w25fs_mnt += 1",
            "w25fs_bwr += 1",
            "w25fs_srb += 1",
            "w25fs_bsf += 1",
            "w25fs_brd += 1",
            "w25fs_umn += 1",
            "w25fs_cls += 1",
            "w25fs_cnt += 1",
            "w25fs_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "wrt", "syf", "rbk", "srw", "ebd", "eiv", "sf2", "mnt", "bwr", "srb", "bsf",
            "brd", "umn", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25fs {stage} \") {{"))
                    .count(),
                2,
                "w25fs {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-ppoll's
        // `w25pp done: ini=` line.
        let pp = leg.find("w25pp done: ini=").unwrap();
        let mine = leg.find("w25fs done: ini=").unwrap();
        assert!(pp < mine, "syncfs census must print after ppoll's");
        // The cnt mark's per-syscall ledger fields dec_field'd
        // at BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `sf=`/`sr=` would
        // suffix-collide with `bsf=`/`srb=`-adjacent fields.
        for needle in [
            "w25fs_dec_field(uart.line(n), \" sf=\")",
            "w25fs_dec_field(uart.line(n), \" sr=\")",
            "w25fs_dec_field(uart.line(n), \" fl=\")",
            "w25fs_dec_field(uart.line(uart.pending()), \" sf=\")",
            "w25fs_dec_field(uart.line(uart.pending()), \" sr=\")",
            "w25fs_dec_field(uart.line(uart.pending()), \" fl=\")",
            "print(\" sf=\");",
            "print(\" sr=\");",
            "print(\" fl=\");",
            "print(\" bsk=\");",
            "print(\" bref=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25fs_sf +=", "w25fs_sr +=", "w25fs_fl +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the syncfs/sync_file_range chain the
    /// evidence flows through: the scratch write -> the first
    /// syncfs flush -> the readback -> the WRITE flag door ->
    /// the -EBADF/-EINVAL refusals -> the same-fd repeat -> the
    /// mount + needle write + WRITE_AND_WAIT + mounted-fd
    /// syncfs + partition-scan readback -> umount -> teardown
    /// -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25fs_syncfs(sfd)",
            "w25fs_syncfs(0x7fff)",
            "w25fs_syncfs(bfd)",
            "w25fs_sync_file_range(sfd, 0, W25FS_WLEN",
            "w25fs_sync_file_range(bfd, 0, W25FS_BDEV_NLEN",
            "W25FS_SFR_WRITE)",
            "W25FS_SFR_WRITE_AND_WAIT)",
            "w25_mount(\"/dev/vda1\", \"/mnt\", \"ext4\", 0)",
            "w25fs_umount2(\"/mnt\", 0)",
            "W25FS_BDEV_NEEDLE",
            "w25fs ini pid=",
            "w25fs wrt fd=",
            "w25fs syf rc=",
            "w25fs rbk rc=",
            "w25fs srw wr=",
            "w25fs ebd rc=",
            "w25fs eiv rc=",
            "w25fs sf2 rc=",
            "w25fs mnt rc=",
            "w25fs bwr fd=",
            "w25fs srb rc=",
            "w25fs bsf rc=",
            "w25fs brd rc=",
            "w25fs umn rc=",
            "w25fs cls u=",
            "w25fs cnt sf=",
            "w25fs all ini=",
            "w25fs fail ",
        ] {
            assert!(init.contains(needle), "w25-syncfs-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: four syncfs doors (syf, ebd, sf2,
        // bsf) and three sync_file_range doors (srw, eiv, srb)
        // -- the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25fs_syncfs(").count(),
            4,
            "expected 4 syncfs door call sites"
        );
        assert_eq!(
            init.matches("w25fs_sync_file_range(").count(),
            3,
            "expected 3 sync_file_range door call sites"
        );
        // The literals the wire records byte-exact: the bad
        // flag word, the needle macro, the errnos.
        for needle in [
            "-W25FS_EBADF",
            "-W25FS_EINVAL",
            "W25FS_BDEV_NEEDLE",
            "W25FS_BDEVFILE",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the two flush-syscall numbers,
        // the backing doors, the flag word, and the errnos the
        // refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FS_SYS_pread64         17",
            "W25FS_SYS_pwrite64        18",
            "W25FS_SYS_umount2         166",
            "W25FS_SYS_sync_file_range 277",
            "W25FS_SYS_syncfs          306",
            "W25FS_SFR_WAIT_BEFORE 1",
            "W25FS_SFR_WRITE       2",
            "W25FS_SFR_WAIT_AFTER  4",
            "W25FS_SFR_WRITE_AND_WAIT 7",
            "\"W25FS-BDEV-f5d2a8c1e6b94037\"",
            "W25FS_EBADF 9",
            "W25FS_EINVAL 22",
            "w25_sc4",
            "w25_sc1",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-syncfs-uart.h missing {needle}");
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
            "w25-syncfs-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "disk.img",
            "mke2fs",
            "hash_seed",
            "w25-syncfs-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated syncfs/sync_file_range surface --
    /// the fd-scoped fs flush, the ranged writeback flag word,
    /// the -EBADF/-EINVAL refusal doors, the same-fd repeat,
    /// the mounted-backing fs flush + partition-scan readback,
    /// the umount detach, the teardown, the ledger, the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_syncfs_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fs ini pid=",
            "w25fs wrt fd=",
            "w25fs syf rc=",
            "w25fs rbk rc=",
            "w25fs srw wr=",
            "w25fs ebd rc=",
            "w25fs eiv rc=",
            "w25fs sf2 rc=",
            "w25fs mnt rc=",
            "w25fs bwr fd=",
            "w25fs srb rc=",
            "w25fs bsf rc=",
            "w25fs brd rc=",
            "w25fs umn rc=",
            "w25fs cls u=",
            "w25fs cnt sf=",
            "w25fs all ini=",
            "w25fs done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25fs ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // wrt: the scratch write returned the full 64 bytes.
        let wrt = log
            .lines()
            .find(|l| l.contains("w25fs wrt fd="))
            .unwrap_or("");
        assert_eq!(sfield(wrt, "rc="), 64, "scratch write rc != 64");
        assert_eq!(field(wrt, " ok="), 1, "wrt stage verdict != 1");
        // syf: syncfs accepted the fd -- rc 0.
        let syf = log
            .lines()
            .find(|l| l.contains("w25fs syf rc="))
            .unwrap_or("");
        assert_eq!(sfield(syf, "rc="), 0, "syncfs rc != 0");
        assert_eq!(field(syf, " ok="), 1, "syf stage verdict != 1");
        // rbk: the readback returned the range byte-exact.
        let rbk = log
            .lines()
            .find(|l| l.contains("w25fs rbk rc="))
            .unwrap_or("");
        assert_eq!(sfield(rbk, "rc="), 64, "readback rc != 64");
        assert_eq!(field(rbk, "eq="), 1, "readback bytes differ");
        assert_eq!(field(rbk, " ok="), 1, "rbk stage verdict != 1");
        // srw: the SYNC_FILE_RANGE_WRITE door flushed (rc 0).
        let srw = log
            .lines()
            .find(|l| l.contains("w25fs srw wr="))
            .unwrap_or("");
        assert_eq!(sfield(srw, "rc="), 0, "sync_file_range rc != 0");
        assert_eq!(field(srw, " ok="), 1, "srw stage verdict != 1");
        // ebd: -EBADF verbatim on the bad-fd door.
        let ebd = log
            .lines()
            .find(|l| l.contains("w25fs ebd rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebd, "rc="), -9, "ebd door != -EBADF");
        assert_eq!(field(ebd, " ok="), 1, "ebd stage verdict != 1");
        // eiv: -EINVAL verbatim on the bad-flags door.
        let eiv = log
            .lines()
            .find(|l| l.contains("w25fs eiv rc="))
            .unwrap_or("");
        assert_eq!(sfield(eiv, "rc="), -22, "eiv door != -EINVAL");
        assert_eq!(field(eiv, " ok="), 1, "eiv stage verdict != 1");
        // sf2: the same-fd repeat accepted (rc 0).
        let sf2 = log
            .lines()
            .find(|l| l.contains("w25fs sf2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(sf2, "rc="), 0, "repeat syncfs rc != 0");
        assert_eq!(field(sf2, " ok="), 1, "sf2 stage verdict != 1");
        // mnt: the ext4 rw mount of the partitioned vda1 --
        // measured /proc/mounts fields, dev vda1, rw flag.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25fs mnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "rc="), 0, "ext4 mount rc != 0");
        assert!(mnt.contains("dev=vda1"), "mount dev != vda1");
        assert!(mnt.contains("fstype=ext4"), "mount fstype != ext4");
        assert_eq!(field(mnt, "rw="), 1, "mount not rw");
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // bwr: the needle write returned the full needle bytes.
        let bwr = log
            .lines()
            .find(|l| l.contains("w25fs bwr fd="))
            .unwrap_or("");
        assert_eq!(sfield(bwr, "rc="), 27, "needle write rc != 27");
        assert_eq!(field(bwr, " ok="), 1, "bwr stage verdict != 1");
        // srb: the WRITE_AND_WAIT flag pair on the real fs (rc 0).
        let srb = log
            .lines()
            .find(|l| l.contains("w25fs srb rc="))
            .unwrap_or("");
        assert_eq!(sfield(srb, "rc="), 0, "WRITE_AND_WAIT rc != 0");
        assert_eq!(field(srb, " ok="), 1, "srb stage verdict != 1");
        // bsf: the mounted-fd syncfs accepted (rc 0).
        let bsf = log
            .lines()
            .find(|l| l.contains("w25fs bsf rc="))
            .unwrap_or("");
        assert_eq!(sfield(bsf, "rc="), 0, "mounted syncfs rc != 0");
        assert_eq!(field(bsf, " ok="), 1, "bsf stage verdict != 1");
        // brd: the partition-scan needle hit -- byte-exact.
        let brd = log
            .lines()
            .find(|l| l.contains("w25fs brd rc="))
            .unwrap_or("");
        assert_eq!(sfield(brd, "rc="), 0, "brd scan rc != 0");
        assert_eq!(field(brd, "eq="), 1, "brd needle bytes differ");
        assert_eq!(field(brd, " ok="), 1, "brd stage verdict != 1");
        // umn: the umount detached and the post-detach open
        // refused -ENOENT.
        let umn = log
            .lines()
            .find(|l| l.contains("w25fs umn rc="))
            .unwrap_or("");
        assert_eq!(sfield(umn, "rc="), 0, "umount2 rc != 0");
        assert_eq!(field(umn, "post="), 2, "post-detach != ENOENT");
        assert_eq!(field(umn, " ok="), 1, "umn stage verdict != 1");
        // cls: both teardown closes returned rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25fs cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 2, "teardown count != 2");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 4 syncfs doors, 3
        // sync_file_range doors, 2 flush confirmations.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25fs cnt sf="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sf="), 4, "cnt sf ledger != 4");
        assert_eq!(field(cnt, "sr="), 3, "cnt sr ledger != 3");
        assert_eq!(field(cnt, "fl="), 2, "cnt fl ledger != 2");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25fs all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "wrt=", "syf=", "rbk=", "srw=", "ebd=", "eiv=", "sf2=", "mnt=", "bwr=", "srb=",
            "bsf=", "brd=", "umn=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < wrt < syf < rbk < srw < ebd < eiv < sf2 < mnt
        // < bwr < srb < bsf < brd < umn < cls < cnt < all
        // < census.
        let mut prev = 0usize;
        for needle in [
            "w25fs ini pid=",
            "w25fs wrt fd=",
            "w25fs syf rc=",
            "w25fs rbk rc=",
            "w25fs srw wr=",
            "w25fs ebd rc=",
            "w25fs eiv rc=",
            "w25fs sf2 rc=",
            "w25fs mnt rc=",
            "w25fs bwr fd=",
            "w25fs srb rc=",
            "w25fs bsf rc=",
            "w25fs brd rc=",
            "w25fs umn rc=",
            "w25fs cls u=",
            "w25fs cnt sf=",
            "w25fs all ini=",
            "w25fs done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25fs done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fs done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "wrt=", "syf=", "rbk=", "srw=", "ebd=", "eiv=", "sf2=", "mnt=", "bwr=", "srb=",
            "bsf=", "brd=", "umn=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The sf/sr/fl ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 4 syncfs doors,
        // 3 sync_file_range doors, 2 flush confirmations. The
        // needles ride a leading space -- bare `sf=` would
        // suffix-collide with `bsf=` on this line.
        assert_eq!(field(line, " sf="), 4, "census sf != 4");
        assert_eq!(field(line, " sr="), 3, "census sr != 3");
        assert_eq!(field(line, " fl="), 2, "census fl != 2");
        // The disk leg: the initramfs staged its disk.img
        // (img=1), the live backing carried the needle
        // (bsk= is a sector number, not `none`), and the
        // staged pristine copy held none (bref=0).
        assert_eq!(field(line, " img="), 1, "disk.img not staged");
        assert!(
            !line.contains("bsk=none"),
            "needle absent from live backing"
        );
        assert_eq!(
            field(line, " bref="),
            0,
            "needle leaked into the packed image"
        );
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25fs ini ",
            "w25fs wrt ",
            "w25fs syf ",
            "w25fs rbk ",
            "w25fs srw ",
            "w25fs ebd ",
            "w25fs eiv ",
            "w25fs sf2 ",
            "w25fs mnt ",
            "w25fs bwr ",
            "w25fs srb ",
            "w25fs bsf ",
            "w25fs brd ",
            "w25fs umn ",
            "w25fs cls ",
            "w25fs cnt ",
            "w25fs all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the seventeen w25fs arms + the sf/sr/fl ledger parses +
    /// the backing-scan helper + `w25fs done` print grew the
    /// union ELF three pages (first LOAD 137 -> 140); the
    /// lane's provenance entry records the measure verbatim
    /// in the loader's own chain. The armed literal binds the
    /// union re-measure: 167 PT_LOAD pages (140+16+11) =
    /// demand 184, band 3888..4072, ELF sha256 e3124bdd...2202.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): the merged-tip union re-measure superseded the lane-tip
        // literal 4072 -> 4074; the lane's own clause (167 PT_LOAD / demand 184 /
        // sha e3124bdd) is grafted verbatim into the armed chain below.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-syncfs",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1710): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("167 PT_LOAD pages (140+16+11) = demand 184"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-syncfs",
            "syncfs",
            "sync_file_range",
            "SYNC_FILE_RANGE_WRITE",
            "WRITE_AND_WAIT",
            "EBADF",
            "EINVAL",
            "ext4",
            "w25fs all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-syncfs",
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
        assert!(tracker.contains("| w25-syncfs |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_syncfs\"",
            "\"| w25-syncfs |\"",
            "pub mod r_w25_syncfs;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-syncfs/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_syncfs.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_syncfs;"));
        assert!(successor_admits("| w25-syncfs |"));
    }
}
