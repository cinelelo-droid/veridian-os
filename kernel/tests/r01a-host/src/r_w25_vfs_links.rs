//! Lane `w25-vfs-links`: host pins for the guest's
//! link(2)/symlink(2)/readlink(2)/rename(2)/unlink(2) surface
//! proven end to end as the measured object for the first time
//! -- the namei link graph itself: a hardlink's shared inode
//! and nlink count, the symlink's verbatim target bytes and the
//! stat-vs-lstat follow distinguish, rename's name swap with
//! the inode's identity kept, unlink's dirent removal and nlink
//! decay, and the refusal doors (-EEXIST/-EXDEV/-ENOENT)
//! verbatim. TRACK-U checked: `link`/`symlink`/`rename`/`unlink`
//! appeared mostly incidentally inside other lanes' personas
//! -- the "never the measured object" headline is corrected
//! by the w25-fsync-dir precedent: rename(2) and unlink(2)
//! were already dedicated measured objects there (counted
//! `w25fsd rnm`/`unl` marks binding the ops' own rcs plus
//! dirent readbacks, census rnm=1/unl=1, ledger rn=1),
//! readlink(2) outputs are w25-unshare's measured `w25un
//! nsp`/`dif` fields, and symlink(2) rcs are w25-openat2's
//! `w25o2 set` l1/l2 fields; the link(2) door and the
//! inode-ops graph semantics remain this lane's true firsts
//! -- inside the guest's own Linux kernel under the
//! carrier. Evidence carried verbatim in
//! `kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape, plus an authored disk.img carrying an
//! EMPTY ext2 the guest mounts rw -- every name the leg
//! touches is created in-guest) drives the chain
//! deterministically: mount /dev/vda1 ext4 rw -> create +
//! pattern write -> link(2) -> stat-twin shared-inode/nlink
//! proof -> symlink(2) -> readlink(2) byte-exact round-trip +
//! the follow-vs-nofollow distinguish -> -EEXIST link refusal
//! -> same-dir rename(2) -> -EXDEV cross-fs refusal ->
//! unlink(2) + nlink decay + the getdents64 dirent-cleared
//! pair -> pread64 EOF door + byte-exact readback -> -ENOENT
//! refusal pair -> close -> umount + post-detach -ENOENT ->
//! the lk/sy/rl/rn/un/st/gd call ledger -> aggregate. Every
//! mark emits AFTER its own rc check carrying the rc
//! verbatim. The leg's new `w25vl done` census counts the
//! seventeen stage markers plus the cnt mark's per-syscall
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
    const INIT_C: &str = "tools/linux-guest/src/w25-vfs-links-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-vfs-links-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-vfs-links-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VFS_LINKS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vfs-links.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: ledger needles ride a leading space -- bare `un=`
    /// would prefix-collide inside `unl=`/`umn=` on the done
    /// line.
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
    /// signed values like rc=-17 / rc=-18 / rc=-2).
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
    /// ledger parses, and the `w25vl done` census print naming
    /// every counter -- printing strictly after w25-syncfs's own
    /// `w25fs done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25vl_ini",
            "let mut w25vl_mnt",
            "let mut w25vl_crt",
            "let mut w25vl_lnk",
            "let mut w25vl_hst",
            "let mut w25vl_sym",
            "let mut w25vl_rlk",
            "let mut w25vl_eex",
            "let mut w25vl_rnm",
            "let mut w25vl_exd",
            "let mut w25vl_unl",
            "let mut w25vl_eof",
            "let mut w25vl_eno",
            "let mut w25vl_cls",
            "let mut w25vl_umn",
            "let mut w25vl_cnt",
            "let mut w25vl_all",
            "let mut w25vl_lk",
            "let mut w25vl_sy",
            "let mut w25vl_rl",
            "let mut w25vl_rn",
            "let mut w25vl_un",
            "let mut w25vl_st",
            "let mut w25vl_gd",
            "contains(\"w25vl ini \")",
            "contains(\"w25vl mnt \")",
            "contains(\"w25vl crt \")",
            "contains(\"w25vl lnk \")",
            "contains(\"w25vl hst \")",
            "contains(\"w25vl sym \")",
            "contains(\"w25vl rlk \")",
            "contains(\"w25vl eex \")",
            "contains(\"w25vl rnm \")",
            "contains(\"w25vl exd \")",
            "contains(\"w25vl unl \")",
            "contains(\"w25vl eof \")",
            "contains(\"w25vl eno \")",
            "contains(\"w25vl cls \")",
            "contains(\"w25vl umn \")",
            "contains(\"w25vl cnt \")",
            "contains(\"w25vl all \")",
            "w25vl done: ini=",
            "fn w25vl_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same seventeen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25vl_ini += 1",
            "w25vl_mnt += 1",
            "w25vl_crt += 1",
            "w25vl_lnk += 1",
            "w25vl_hst += 1",
            "w25vl_sym += 1",
            "w25vl_rlk += 1",
            "w25vl_eex += 1",
            "w25vl_rnm += 1",
            "w25vl_exd += 1",
            "w25vl_unl += 1",
            "w25vl_eof += 1",
            "w25vl_eno += 1",
            "w25vl_cls += 1",
            "w25vl_umn += 1",
            "w25vl_cnt += 1",
            "w25vl_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "mnt", "crt", "lnk", "hst", "sym", "rlk", "eex", "rnm", "exd", "unl", "eof",
            "eno", "cls", "umn", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25vl {stage} \") {{"))
                    .count(),
                2,
                "w25vl {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-syncfs's
        // `w25fs done: ini=` line.
        let fs = leg.find("w25fs done: ini=").unwrap();
        let mine = leg.find("w25vl done: ini=").unwrap();
        assert!(fs < mine, "vfs-links census must print after syncfs's");
        // The cnt mark's per-syscall ledger fields dec_field'd
        // at BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `un=`/`rn=` would
        // prefix-collide with `unl=`/`rnm=` on this line.
        for needle in [
            "w25vl_dec_field(uart.line(n), \" lk=\")",
            "w25vl_dec_field(uart.line(n), \" sy=\")",
            "w25vl_dec_field(uart.line(n), \" rl=\")",
            "w25vl_dec_field(uart.line(n), \" rn=\")",
            "w25vl_dec_field(uart.line(n), \" un=\")",
            "w25vl_dec_field(uart.line(n), \" st=\")",
            "w25vl_dec_field(uart.line(n), \" gd=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" lk=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" sy=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" rl=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" rn=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" un=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" st=\")",
            "w25vl_dec_field(uart.line(uart.pending()), \" gd=\")",
            "print(\" lk=\");",
            "print(\" sy=\");",
            "print(\" rl=\");",
            "print(\" rn=\");",
            "print(\" un=\");",
            "print(\" st=\");",
            "print(\" gd=\");",
            "print(\" img=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25vl_lk +=",
            "w25vl_sy +=",
            "w25vl_rl +=",
            "w25vl_rn +=",
            "w25vl_un +=",
            "w25vl_st +=",
            "w25vl_gd +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the link-graph chain the evidence
    /// flows through: mount -> create+write -> link -> stat
    /// twin -> symlink -> readlink round-trip + follow-vs-
    /// nofollow -> -EEXIST -> same-dir rename -> -EXDEV ->
    /// unlink + nlink decay + dirent-cleared -> EOF door ->
    /// -ENOENT pair -> close -> umount -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25vl_link(W25VL_A, W25VL_B)",
            "w25vl_link(W25VL_A, W25VL_S)",
            "w25vl_link(W25VL_GONE, W25VL_D)",
            "w25vl_symlink(W25VL_A, W25VL_S)",
            "w25vl_readlink(W25VL_S",
            "w25vl_rename(W25VL_B, W25VL_C)",
            "w25vl_rename(W25VL_C, W25VL_X)",
            "w25vl_unlink(W25VL_C)",
            "w25vl_pread64(wfd",
            "w25vl_getdents64(",
            "w25vl_stat(W25VL_A",
            "w25vl_stat(W25VL_B",
            "w25vl_stat(W25VL_C",
            "w25vl_stat(W25VL_S",
            "w25vl_lstat(W25VL_S",
            "w25_mount(\"/dev/vda1\", \"/mnt\", \"ext4\", 0)",
            "w25vl_umount2(\"/mnt\", 0)",
            "vl_dirent_present(",
            "w25vl ini pid=",
            "w25vl mnt rc=",
            "w25vl crt fd=",
            "w25vl lnk rc=",
            "w25vl hst ino=",
            "w25vl sym rc=",
            "w25vl rlk n=",
            "w25vl eex rc=",
            "w25vl rnm rc=",
            "w25vl exd rc=",
            "w25vl unl rc=",
            "w25vl eof rc=",
            "w25vl eno rc=",
            "w25vl cls u=",
            "w25vl umn rc=",
            "w25vl cnt lk=",
            "w25vl all ini=",
            "w25vl fail ",
        ] {
            assert!(
                init.contains(needle),
                "w25-vfs-links-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: three link doors (lnk, eex, eno),
        // two rename doors (rnm, exd), one symlink, one
        // readlink, one unlink -- the persona's own ledger
        // counts them.
        assert_eq!(
            init.matches("w25vl_link(").count(),
            3,
            "expected 3 link door call sites"
        );
        assert_eq!(
            init.matches("w25vl_rename(").count(),
            2,
            "expected 2 rename door call sites"
        );
        assert_eq!(
            init.matches("w25vl_symlink(").count(),
            1,
            "expected 1 symlink door call site"
        );
        assert_eq!(
            init.matches("w25vl_readlink(").count(),
            1,
            "expected 1 readlink door call site"
        );
        assert_eq!(
            init.matches("w25vl_unlink(").count(),
            1,
            "expected 1 unlink door call site"
        );
        assert_eq!(
            init.matches("w25vl_stat(").count(),
            6,
            "expected 6 stat door call sites"
        );
        assert_eq!(
            init.matches("w25vl_lstat(").count(),
            1,
            "expected 1 lstat door call site"
        );
        // The literals the wire records byte-exact: the
        // refusal-door errnos.
        for needle in [
            "-W25VL_EEXIST",
            "-W25VL_EXDEV",
            "-W25VL_ENOENT",
            "W25VL_A",
            "W25VL_S",
            "W25VL_X",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the link-graph syscall
        // numbers, the stat field offsets, the mode flavors,
        // the dirent64 record shape, and the errnos the
        // refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25VL_SYS_stat",
            "W25VL_SYS_lstat",
            "W25VL_SYS_pread64",
            "W25VL_SYS_rename",
            "W25VL_SYS_link",
            "W25VL_SYS_unlink",
            "W25VL_SYS_symlink",
            "W25VL_SYS_readlink",
            "W25VL_SYS_umount2",
            "W25VL_SYS_getdents64",
            "W25VL_ST_INO",
            "W25VL_ST_NLINK",
            "W25VL_ST_MODE",
            "W25VL_ST_SIZE",
            "W25VL_S_IFMT",
            "W25VL_S_IFREG",
            "W25VL_S_IFLNK",
            "W25VL_D_RECLEN",
            "W25VL_D_NAME",
            "W25VL_ENOENT 2",
            "W25VL_EEXIST 17",
            "W25VL_EXDEV  18",
            "w25_sc2",
            "w25_sc3",
            "w25_sc4",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-vfs-links-uart.h missing {needle}"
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
            "w25-vfs-links-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "disk.img",
            "mke2fs",
            "hash_seed",
            "w25-vfs-links-uart.h",
            "VERIDIAN-W25VL-IMG",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated link/symlink/readlink/rename/
    /// unlink surface -- the hardlink shared-inode/nlink proof,
    /// the symlink round-trip + follow-vs-nofollow distinguish,
    /// the refusal doors (-EEXIST/-EXDEV/-ENOENT), the same-dir
    /// rename keeping the inode's identity, the unlink's dirent
    /// removal + nlink decay, the EOF door, the close + umount
    /// teardown, the ledger, the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_links_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25vl ini pid=",
            "w25vl mnt rc=",
            "w25vl crt fd=",
            "w25vl lnk rc=",
            "w25vl hst ino=",
            "w25vl sym rc=",
            "w25vl rlk n=",
            "w25vl eex rc=",
            "w25vl rnm rc=",
            "w25vl exd rc=",
            "w25vl unl rc=",
            "w25vl eof rc=",
            "w25vl eno rc=",
            "w25vl cls u=",
            "w25vl umn rc=",
            "w25vl cnt lk=",
            "w25vl all ini=",
            "w25vl done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25vl ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // mnt: the ext4 rw mount of the partitioned vda1 --
        // measured /proc/mounts fields, dev vda1, rw flag.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25vl mnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "rc="), 0, "ext4 mount rc != 0");
        assert!(mnt.contains("dev=vda1"), "mount dev != vda1");
        assert!(mnt.contains("fstype=ext4"), "mount fstype != ext4");
        assert_eq!(field(mnt, "rw="), 1, "mount not rw");
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // crt: the create + write returned the full 48 bytes;
        // the fresh inode latches S_IFREG + nlink=1.
        let crt = log
            .lines()
            .find(|l| l.contains("w25vl crt fd="))
            .unwrap_or("");
        assert_eq!(sfield(crt, " w="), 48, "pattern write != 48");
        assert_eq!(field(crt, " nl="), 1, "fresh inode nlink != 1");
        assert_eq!(field(crt, " ok="), 1, "crt stage verdict != 1");
        let ino_a = field(crt, " ino=");
        assert!(ino_a != 0, "create returned no st_ino");
        // lnk: link() accepted -- rc 0.
        let lnk = log
            .lines()
            .find(|l| l.contains("w25vl lnk rc="))
            .unwrap_or("");
        assert_eq!(sfield(lnk, "rc="), 0, "link rc != 0");
        assert_eq!(field(lnk, " ok="), 1, "lnk stage verdict != 1");
        // hst: the hardlink's shared-inode proof -- stat(b)'s
        // st_ino equals crt's latch AND nlink 2 on both.
        let hst = log
            .lines()
            .find(|l| l.contains("w25vl hst ino="))
            .unwrap_or("");
        assert_eq!(field(hst, " ino="), ino_a, "hardlink inode != source's");
        assert_eq!(field(hst, " nl="), 2, "shared inode nlink != 2");
        assert_eq!(field(hst, "eq="), 1, "st_ino mismatch across names");
        assert_eq!(field(hst, " ok="), 1, "hst stage verdict != 1");
        // sym: symlink() accepted -- rc 0.
        let sym = log
            .lines()
            .find(|l| l.contains("w25vl sym rc="))
            .unwrap_or("");
        assert_eq!(sfield(sym, "rc="), 0, "symlink rc != 0");
        assert_eq!(field(sym, " ok="), 1, "sym stage verdict != 1");
        // rlk: readlink returned the verbatim 16-byte target,
        // stat(s) followed to the target's inode, lstat(s)
        // reported the link's own S_IFLNK inode.
        let rlk = log
            .lines()
            .find(|l| l.contains("w25vl rlk n="))
            .unwrap_or("");
        assert_eq!(sfield(rlk, " n="), 16, "readlink len != 16");
        assert_eq!(field(rlk, "eq="), 1, "readlink bytes differ");
        assert_eq!(field(rlk, "fo="), 1, "stat did not follow the link");
        assert_eq!(field(rlk, "li="), 1, "lstat did not see S_IFLNK");
        assert_eq!(field(rlk, " ok="), 1, "rlk stage verdict != 1");
        // eex: -EEXIST verbatim on the name-exists link door.
        let eex = log
            .lines()
            .find(|l| l.contains("w25vl eex rc="))
            .unwrap_or("");
        assert_eq!(sfield(eex, "rc="), -17, "eex door != -EEXIST");
        assert_eq!(field(eex, " ok="), 1, "eex stage verdict != 1");
        // rnm: the same-dir rename kept the inode's identity --
        // stat(c).st_ino == crt's latch, nlink still 2, the old
        // name answers -ENOENT.
        let rnm = log
            .lines()
            .find(|l| l.contains("w25vl rnm rc="))
            .unwrap_or("");
        assert_eq!(sfield(rnm, "rc="), 0, "rename rc != 0");
        assert_eq!(field(rnm, " ino="), ino_a, "rename changed the inode");
        assert_eq!(field(rnm, " nl="), 2, "post-rename nlink != 2");
        assert_eq!(field(rnm, " en="), 2, "old-name open != ENOENT");
        assert_eq!(field(rnm, " ok="), 1, "rnm stage verdict != 1");
        // exd: -EXDEV verbatim on the cross-fs rename door.
        let exd = log
            .lines()
            .find(|l| l.contains("w25vl exd rc="))
            .unwrap_or("");
        assert_eq!(sfield(exd, "rc="), -18, "exd door != -EXDEV");
        assert_eq!(field(exd, " ok="), 1, "exd stage verdict != 1");
        // unl: the unlink cleared the dirent and decayed nlink
        // -- getdents listed the c-name before and never after,
        // the a-name stayed listed, stat(a) nlink == 1.
        let unl = log
            .lines()
            .find(|l| l.contains("w25vl unl rc="))
            .unwrap_or("");
        assert_eq!(sfield(unl, "rc="), 0, "unlink rc != 0");
        assert_eq!(field(unl, " nl="), 1, "nlink did not decay to 1");
        assert_eq!(field(unl, "pre="), 1, "c-name absent pre-unlink");
        assert_eq!(field(unl, "post="), 0, "dirent survives unlink");
        assert_eq!(field(unl, "keep="), 1, "a-name lost post-unlink");
        assert_eq!(field(unl, " ok="), 1, "unl stage verdict != 1");
        // eof: the pread64 at st_size answered 0 bytes; the
        // full-range pread64 re-read the pattern byte-exact.
        let eof = log
            .lines()
            .find(|l| l.contains("w25vl eof rc="))
            .unwrap_or("");
        assert_eq!(sfield(eof, "rc="), 0, "eof pread != 0 at size");
        assert_eq!(sfield(eof, " n="), 48, "eof readback != 48");
        assert_eq!(field(eof, "eq="), 1, "eof bytes differ");
        assert_eq!(field(eof, " ok="), 1, "eof stage verdict != 1");
        // eno: -ENOENT verbatim on the unlinked-name open AND
        // the missing-source link.
        let eno = log
            .lines()
            .find(|l| l.contains("w25vl eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "eno open != -ENOENT");
        assert_eq!(sfield(eno, "rc2="), -2, "eno link != -ENOENT");
        assert_eq!(field(eno, " ok="), 1, "eno stage verdict != 1");
        // cls: the teardown close returned rc 0 (u=1).
        let cls = log
            .lines()
            .find(|l| l.contains("w25vl cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 1, "teardown count != 1");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // umn: the umount detached and the post-detach open
        // refused -ENOENT.
        let umn = log
            .lines()
            .find(|l| l.contains("w25vl umn rc="))
            .unwrap_or("");
        assert_eq!(sfield(umn, "rc="), 0, "umount2 rc != 0");
        assert_eq!(field(umn, "post="), 2, "post-detach != ENOENT");
        assert_eq!(field(umn, " ok="), 1, "umn stage verdict != 1");
        // cnt: the leg ledger -- 3 link doors, 1 symlink door,
        // 1 readlink door, 2 rename doors, 1 unlink door, 7
        // stat/lstat calls, 3 getdents64 listing passes.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25vl cnt lk="))
            .unwrap_or("");
        assert_eq!(field(cnt, "lk="), 3, "cnt lk ledger != 3");
        assert_eq!(field(cnt, "sy="), 1, "cnt sy ledger != 1");
        assert_eq!(field(cnt, "rl="), 1, "cnt rl ledger != 1");
        assert_eq!(field(cnt, "rn="), 2, "cnt rn ledger != 2");
        assert_eq!(field(cnt, "un="), 1, "cnt un ledger != 1");
        assert_eq!(field(cnt, "st="), 7, "cnt st ledger != 7");
        assert_eq!(field(cnt, "gd="), 3, "cnt gd ledger != 3");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25vl all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mnt=", "crt=", "lnk=", "hst=", "sym=", "rlk=", "eex=", "rnm=", "exd=", "unl=",
            "eof=", "eno=", "cls=", "umn=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < mnt < crt < lnk < hst < sym < rlk < eex < rnm
        // < exd < unl < eof < eno < cls < umn < cnt < all
        // < census.
        let mut prev = 0usize;
        for needle in [
            "w25vl ini pid=",
            "w25vl mnt rc=",
            "w25vl crt fd=",
            "w25vl lnk rc=",
            "w25vl hst ino=",
            "w25vl sym rc=",
            "w25vl rlk n=",
            "w25vl eex rc=",
            "w25vl rnm rc=",
            "w25vl exd rc=",
            "w25vl unl rc=",
            "w25vl eof rc=",
            "w25vl eno rc=",
            "w25vl cls u=",
            "w25vl umn rc=",
            "w25vl cnt lk=",
            "w25vl all ini=",
            "w25vl done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25vl done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25vl done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mnt=", "crt=", "lnk=", "hst=", "sym=", "rlk=", "eex=", "rnm=", "exd=", "unl=",
            "eof=", "eno=", "cls=", "umn=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The lk/sy/rl/rn/un/st/gd ledgers the done line binds
        // are the persona's verbatim cnt-mark fields: 3 link
        // doors, 1 symlink, 1 readlink, 2 renames, 1 unlink,
        // 7 stat/lstat calls, 3 getdents64 listing passes.
        assert_eq!(field(line, " lk="), 3, "census lk != 3");
        assert_eq!(field(line, " sy="), 1, "census sy != 1");
        assert_eq!(field(line, " rl="), 1, "census rl != 1");
        assert_eq!(field(line, " rn="), 2, "census rn != 2");
        assert_eq!(field(line, " un="), 1, "census un != 1");
        assert_eq!(field(line, " st="), 7, "census st != 7");
        assert_eq!(field(line, " gd="), 3, "census gd != 3");
        // The disk leg: the initramfs staged its disk.img
        // (img=1).
        assert_eq!(field(line, " img="), 1, "disk.img not staged");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25vl ini ",
            "w25vl mnt ",
            "w25vl crt ",
            "w25vl lnk ",
            "w25vl hst ",
            "w25vl sym ",
            "w25vl rlk ",
            "w25vl eex ",
            "w25vl rnm ",
            "w25vl exd ",
            "w25vl unl ",
            "w25vl eof ",
            "w25vl eno ",
            "w25vl cls ",
            "w25vl umn ",
            "w25vl cnt ",
            "w25vl all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) on the MERGED
    /// tree -- w25-futex + rev-w25-fsync-dir landed between
    /// dispatch and landing, so the seventeen w25vl arms + the
    /// seven ledger parses + the `w25vl done` print graft onto
    /// the futex-union chain: 171 PT_LOAD pages (144+16+11) =
    /// demand 188, so the armed literal re-aims 4075 -> 4076.
    /// The lane's provenance entry records the measure verbatim
    /// in the loader's own chain; w25-futex's clause + sha stay
    /// verbatim upstream in the same line.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-vfs-links",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1722): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("171 PT_LOAD pages (144+16+11) = demand 188"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-vfs-links",
            "link(2)",
            "symlink(2)",
            "readlink(2)",
            "rename(2)",
            "unlink(2)",
            "EEXIST",
            "EXDEV",
            "ENOENT",
            "ext4",
            "w25vl all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-vfs-links",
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
        assert!(tracker.contains("| w25-vfs-links |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_vfs_links\"",
            "\"| w25-vfs-links |\"",
            "pub mod r_w25_vfs_links;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-vfs-links/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_vfs_links.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_vfs_links;"));
        assert!(successor_admits("| w25-vfs-links |"));
    }
}
