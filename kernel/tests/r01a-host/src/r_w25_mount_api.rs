//! Lane `w25-mount-api`: host pins for the guest's first
//! new-mount-API chain -- fsopen(2)/fsconfig/fsmount/
//! move_mount/open_tree, the fs-context door introduced in
//! linux 5.2 -- proven end to end as the measured object for
//! the first time. Evidence carried verbatim in
//! `kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log`.
//!
//! Every landed mount in the tree used classic mount(2); no
//! fsopen/fsconfig/fsmount/move_mount/open_tree mark existed
//! anywhere. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the
//! w25 family pack shape) mints an fs_context on "tmpfs",
//! configures size=4m, creates the superblock, records the
//! wrong-stage -EBUSY pair verbatim, fsmounts the detached
//! mount, move_mounts it onto a prepared dir (write+stat+
//! read + statfs TMPFS_MAGIC/f_blocks=1024 proof), clones
//! the rootfs tree via open_tree, attaches the clone as a
//! bind-mount equivalent, then tears down (minted fds closed
//! FIRST -- a held mount fd pins the tree and umount2 then
//! answers -EBUSY; the post-umount -ENOENT stat is the
//! negative leg). The `w25ma bnd` mark is the honest refusal
//! door (-ENOSYS/-EPERM/-ENODEV at the mints) that parks the
//! persona. Every mark emits AFTER its own rc check carrying
//! the rc verbatim -- zero fail marks by construction. The
//! leg's new `w25ma done` census counts the fifteen stage
//! markers plus the bound door.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-api-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mount-api-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-api-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_API.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-api.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like rc=-16).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (the f_type hex
    /// readout is not a u64 decimal).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the sixteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25ma done` census print naming every counter --
    /// printing strictly after w25-netlink-route's own
    /// `w25nl done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ma_ini",
            "let mut w25ma_dir",
            "let mut w25ma_fso",
            "let mut w25ma_fsb",
            "let mut w25ma_cfg",
            "let mut w25ma_cre",
            "let mut w25ma_seq",
            "let mut w25ma_fsm",
            "let mut w25ma_mov",
            "let mut w25ma_rw",
            "let mut w25ma_otr",
            "let mut w25ma_cln",
            "let mut w25ma_um2",
            "let mut w25ma_cnt",
            "let mut w25ma_all",
            "let mut w25ma_bnd",
            "contains(\"w25ma ini \")",
            "contains(\"w25ma dir \")",
            "contains(\"w25ma fso \")",
            "contains(\"w25ma fsb \")",
            "contains(\"w25ma cfg \")",
            "contains(\"w25ma cre \")",
            "contains(\"w25ma seq \")",
            "contains(\"w25ma fsm \")",
            "contains(\"w25ma mov \")",
            "contains(\"w25ma rw \")",
            "contains(\"w25ma otr \")",
            "contains(\"w25ma cln \")",
            "contains(\"w25ma um2 \")",
            "contains(\"w25ma cnt \")",
            "contains(\"w25ma bnd \")",
            "contains(\"w25ma all \")",
            "w25ma done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ma_ini += 1",
            "w25ma_dir += 1",
            "w25ma_fso += 1",
            "w25ma_fsb += 1",
            "w25ma_cfg += 1",
            "w25ma_cre += 1",
            "w25ma_seq += 1",
            "w25ma_fsm += 1",
            "w25ma_mov += 1",
            "w25ma_rw += 1",
            "w25ma_otr += 1",
            "w25ma_cln += 1",
            "w25ma_um2 += 1",
            "w25ma_cnt += 1",
            "w25ma_bnd += 1",
            "w25ma_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its
        // own rc check, so every arm is unguarded: the arm
        // closes `) {` on the needle line itself at both
        // sites.
        for stage in [
            "ini", "dir", "fso", "fsb", "cfg", "cre", "seq", "fsm", "mov", "rw", "otr", "cln",
            "um2", "cnt", "bnd", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25ma {stage} \") {{"))
                    .count(),
                2,
                "w25ma {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-netlink-route's `w25nl done: ini=` line.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let mine = leg.find("w25ma done: ini=").unwrap();
        assert!(nl < mine, "mount-api census must print after netlink's");
        // The dispatch's attach/detach ledgers: the decimal
        // field parser fed from the `w25ma cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25nl_dec_field",
            "w25ma_mounts +=\n                                                w25nl_dec_field(uart.line(n), \"mounts=\")",
            "w25ma_mounts +=\n                w25nl_dec_field(uart.line(uart.pending()), \"mounts=\")",
            "print(\" mounts=\");",
            "print(\" umounts=\");",
            "print(\" files=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25ma_mounts +=", "w25ma_umounts +=", "w25ma_files +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the new-mount-API chain the
    /// evidence flows through: mkdir fixture -> fsopen ->
    /// bogus-name bound -> fsconfig SET_STRING + CMD_CREATE ->
    /// wrong-stage pair -> fsmount -> move_mount attach ->
    /// mounted-fs proof -> open_tree clone -> clone attach ->
    /// teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25ma_fsopen(\"tmpfs\", W25MA_FSOPEN_CLOEXEC)",
            "w25ma_fsopen(\"w25ma-nosuch\", 0)",
            "w25ma_fsconfig(fsfd, W25MA_FSCONFIG_SET_STRING,",
            "\"size\", \"4m\", 0)",
            "w25ma_fsconfig(fsfd, W25MA_FSCONFIG_CMD_CREATE,",
            "w25ma_fsmount(fsfd, W25MA_FSMOUNT_CLOEXEC, 0)",
            "w25ma_move_mount(mfd, \"\", W25MA_AT_FDCWD,",
            "\"/w25ma-tgt\"",
            "W25MA_MOVE_MOUNT_F_EMPTY_PATH",
            "w25ma_open_tree(W25MA_AT_FDCWD, \"/\",",
            "w25ma_open_tree(W25MA_AT_FDCWD, \"/w25ma-src\",",
            "W25MA_OPEN_TREE_CLONE",
            "w25ma_move_mount(trf, \"\", W25MA_AT_FDCWD,",
            "\"/w25ma-cln\"",
            "w25ma_umount2(\"/w25ma-cln\", 0)",
            "w25ma_umount2(\"/w25ma-tgt\", 0)",
            "w25ma_mkdir(\"/w25ma-tgt\", 0755)",
            "w25ma_mkdir(\"/w25ma-cln\", 0755)",
            "w25ma_mkdir(\"/w25ma-src\", 0755)",
            "w25ma_statfs(\"/w25ma-tgt\", &sfs)",
            "w25ma_stat(\"/w25ma-tgt/probe.txt\", &st)",
            "w25_open(\"/w25ma-src/tag.txt\"",
            "\"/w25ma-cln/init\"",
            "\"/w25ma-cln/tag.txt\"",
            "W25MA_TMPFS_MAGIC",
            "w25ma_is_bound",
            "bnd_and_park",
            "w25ma ini pid=",
            "w25ma dir t=",
            "w25ma fso fd=",
            "w25ma fsb rc=",
            "w25ma cfg rc=",
            "w25ma cre rc=",
            "w25ma seq c2=",
            "w25ma fsm fd=",
            "w25ma mov rc=",
            "w25ma rw wr=",
            "w25ma otr rc=",
            "w25ma cln rc=",
            "w25ma um2 u1=",
            "w25ma cnt mounts=",
            "w25ma all ini=",
            "w25ma bnd rc=",
        ] {
            assert!(
                init.contains(needle),
                "w25-mount-api-init.c missing {needle}"
            );
        }
        // The minted-fd teardown ordering is load-bearing:
        // close(fsfd/mfd/trf) must precede umount2 -- a held
        // mount fd answers umount2 -EBUSY (host-verified).
        let closes = init.find("c1 = fsfd >= 0 ? w25_close").unwrap();
        let u1 = init.find("u1 = w25ma_umount2").unwrap();
        assert!(closes < u1, "minted-fd closes must precede the umount2 leg");
        // The door header carries the five new-API syscalls +
        // the fixture doors, the flag constants, the errno
        // literals, and the stat/statfs structs.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MA_SYS_fsopen",
            "W25MA_SYS_fsconfig",
            "W25MA_SYS_fsmount",
            "W25MA_SYS_move_mount",
            "W25MA_SYS_open_tree",
            "W25MA_SYS_umount2",
            "W25MA_SYS_mkdir",
            "W25MA_SYS_newstat",
            "W25MA_SYS_statfs",
            "W25MA_SYS_clock_gettime",
            "W25MA_FSOPEN_CLOEXEC",
            "W25MA_FSCONFIG_SET_STRING",
            "W25MA_FSCONFIG_CMD_CREATE",
            "W25MA_FSCONFIG_CMD_RECONFIGURE",
            "W25MA_FSMOUNT_CLOEXEC",
            "W25MA_MOVE_MOUNT_F_EMPTY_PATH",
            "W25MA_MOVE_MOUNT__MASK",
            "W25MA_OPEN_TREE_CLONE",
            "W25MA_OPEN_TREE_CLOEXEC",
            "W25MA_AT_FDCWD",
            "W25MA_TMPFS_MAGIC",
            "W25MA_ENOSYS",
            "W25MA_EPERM",
            "W25MA_ENODEV",
            "W25MA_EBUSY",
            "W25MA_ENOENT",
            "W25MA_EINVAL",
            "struct w25ma_stat {",
            "struct w25ma_statfs {",
            "w25ma_fsopen",
            "w25ma_fsconfig",
            "w25ma_fsmount",
            "w25ma_move_mount",
            "w25ma_open_tree",
            "w25ma_umount2",
            "ma_ln_long",
        ] {
            assert!(
                uart.contains(needle),
                "w25-mount-api-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_getpid     39",
            "W25_SYS_pause      34",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-mount-api-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated new-mount-API surface --
    /// fsopen mint + bogus-name bound + fsconfig SET_STRING/
    /// CMD_CREATE + the wrong-stage pair + fsmount +
    /// move_mount attach + the mounted-fs write/stat/read +
    /// statfs proof + open_tree clone + clone attach +
    /// teardown -- with the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_mount_api_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ma ini pid=",
            "w25ma dir t=",
            "w25ma fso fd=",
            "w25ma fsb rc=",
            "w25ma cfg rc=",
            "w25ma cre rc=",
            "w25ma seq c2=",
            "w25ma fsm fd=",
            "w25ma mov rc=",
            "w25ma rw wr=",
            "w25ma otr rc=",
            "w25ma cln rc=",
            "w25ma um2 u1=",
            "w25ma cnt mounts=",
            "w25ma all ini=",
            "w25ma done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0 / CLOCK_MONOTONIC read rc 0.
        let ini = log
            .lines()
            .find(|l| l.contains("w25ma ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(sfield(ini, "clk="), 0, "clock_gettime rc != 0");
        // dir: the three mount targets + the seeded tag file.
        let dir = log
            .lines()
            .find(|l| l.contains("w25ma dir t="))
            .unwrap_or("");
        assert_eq!(sfield(dir, "t="), 0, "mkdir /w25ma-tgt rc != 0");
        assert_eq!(sfield(dir, "c="), 0, "mkdir /w25ma-cln rc != 0");
        assert_eq!(sfield(dir, "s="), 0, "mkdir /w25ma-src rc != 0");
        assert_eq!(sfield(dir, "tg="), 2, "tag.txt write != 2");
        assert_eq!(field(dir, " ok="), 1, "dir stage verdict != 1");
        // fso: fsopen("tmpfs") minted a real fs_context fd.
        let fso = log
            .lines()
            .find(|l| l.contains("w25ma fso fd="))
            .unwrap_or("");
        assert!(sfield(fso, "fd=") >= 3, "fsopen tmpfs failed");
        assert_eq!(field(fso, " ok="), 1, "fso stage verdict != 1");
        // fsb: the unregistered fs name refused -ENODEV or
        // -ENOENT verbatim.
        let fsb = log
            .lines()
            .find(|l| l.contains("w25ma fsb rc="))
            .unwrap_or("");
        let fsb_rc = sfield(fsb, "rc=");
        assert!(
            fsb_rc == -19 || fsb_rc == -2,
            "bogus-fs rc {fsb_rc} neither -ENODEV nor -ENOENT"
        );
        assert_eq!(field(fsb, " ok="), 1, "fsb stage verdict != 1");
        // cfg: SET_STRING size=4m landed on the context.
        let cfg = log
            .lines()
            .find(|l| l.contains("w25ma cfg rc="))
            .unwrap_or("");
        assert_eq!(sfield(cfg, "rc="), 0, "fsconfig SET_STRING rc != 0");
        assert_eq!(field(cfg, " ok="), 1, "cfg stage verdict != 1");
        // cre: CMD_CREATE created the superblock.
        let cre = log
            .lines()
            .find(|l| l.contains("w25ma cre rc="))
            .unwrap_or("");
        assert_eq!(sfield(cre, "rc="), 0, "CMD_CREATE rc != 0");
        assert_eq!(field(cre, " ok="), 1, "cre stage verdict != 1");
        // seq: the wrong-stage pair -- second CMD_CREATE and
        // SET_STRING-after-create both refuse -EBUSY/-EINVAL
        // verbatim.
        let seq = log
            .lines()
            .find(|l| l.contains("w25ma seq c2="))
            .unwrap_or("");
        let c2 = sfield(seq, "c2=");
        let s2 = sfield(seq, "s2=");
        assert!(
            c2 == -16 || c2 == -22,
            "second CMD_CREATE rc {c2} neither -EBUSY nor -EINVAL"
        );
        assert!(
            s2 == -16 || s2 == -22,
            "post-create SET_STRING rc {s2} neither -EBUSY nor -EINVAL"
        );
        assert_eq!(field(seq, " ok="), 1, "seq stage verdict != 1");
        // fsm: fsmount minted the detached-mount fd.
        let fsm = log
            .lines()
            .find(|l| l.contains("w25ma fsm fd="))
            .unwrap_or("");
        assert!(sfield(fsm, "fd=") >= 3, "fsmount failed");
        assert_eq!(field(fsm, " ok="), 1, "fsm stage verdict != 1");
        // mov: move_mount attached the detached mount.
        let mov = log
            .lines()
            .find(|l| l.contains("w25ma mov rc="))
            .unwrap_or("");
        assert_eq!(sfield(mov, "rc="), 0, "move_mount attach rc != 0");
        assert_eq!(field(mov, " ok="), 1, "mov stage verdict != 1");
        // rw: the mounted tmpfs is real -- 2-byte write,
        // statfs TMPFS_MAGIC + f_blocks=1024 (size=4m
        // verbatim), stat size 2, read byte-exact.
        let rw = log
            .lines()
            .find(|l| l.contains("w25ma rw wr="))
            .unwrap_or("");
        assert_eq!(sfield(rw, "wr="), 2, "probe write != 2");
        assert_eq!(vfield(rw, "typ="), "01021994", "f_type not TMPFS_MAGIC");
        assert_eq!(field(rw, "blk="), 1024, "f_blocks != 1024");
        assert_eq!(sfield(rw, "sz="), 2, "probe stat size != 2");
        assert_eq!(sfield(rw, "n="), 2, "probe read != 2");
        assert_eq!(field(rw, " ok="), 1, "rw stage verdict != 1");
        // otr: open_tree CLONE minted a detached tree fd --
        // "/" on the full-caps guest, else the seeded
        // /w25ma-src fallback; fd is real either way.
        let otr = log
            .lines()
            .find(|l| l.contains("w25ma otr rc="))
            .unwrap_or("");
        assert!(sfield(otr, "fd=") >= 3, "open_tree minted no fd");
        assert_eq!(field(otr, " ok="), 1, "otr stage verdict != 1");
        // cln: the detached clone attached at /w25ma-cln and a
        // real inode stats through it (the persona's own
        // /init or the seeded tag.txt).
        let cln = log
            .lines()
            .find(|l| l.contains("w25ma cln rc="))
            .unwrap_or("");
        assert_eq!(sfield(cln, "rc="), 0, "clone move_mount rc != 0");
        assert_eq!(sfield(cln, "st="), 0, "clone witness stat != 0");
        assert!(sfield(cln, "ino=") > 0, "witness inode missing");
        assert!(sfield(cln, "sz=") > 0, "witness size zero");
        assert_eq!(field(cln, " ok="), 1, "cln stage verdict != 1");
        // um2: both umounts clean, the post-umount stat of
        // probe.txt -ENOENT, the three minted fds closed.
        let um2 = log
            .lines()
            .find(|l| l.contains("w25ma um2 u1="))
            .unwrap_or("");
        assert_eq!(sfield(um2, "u1="), 0, "umount /w25ma-cln rc != 0");
        assert_eq!(sfield(um2, "u2="), 0, "umount /w25ma-tgt rc != 0");
        assert_eq!(sfield(um2, "neg="), -2, "post-umount stat not -ENOENT");
        assert_eq!(sfield(um2, "cl="), 0, "minted-fd closes nonzero");
        assert_eq!(field(um2, " ok="), 1, "um2 stage verdict != 1");
        // cnt: the persona's own ledger -- two new-API
        // attaches, two umounts, one file on the tmpfs.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25ma cnt mounts="))
            .unwrap_or("");
        assert_eq!(sfield(cnt, "mounts="), 2, "mounts ledger != 2");
        assert_eq!(sfield(cnt, "umounts="), 2, "umounts ledger != 2");
        assert_eq!(sfield(cnt, "files="), 1, "files ledger != 1");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25ma all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "dir=", "fso=", "fsb=", "cfg=", "cre=", "seq=", "fsm=", "mov=", "rw=", "otr=",
            "cln=", "um2=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < dir < fso < fsb < cfg < cre < seq < fsm < mov
        // < rw < otr < cln < um2 < cnt < all < census.
        let inip = log.find("w25ma ini pid=").unwrap();
        let dirp = log.find("w25ma dir t=").unwrap();
        let fsop = log.find("w25ma fso fd=").unwrap();
        let fsbp = log.find("w25ma fsb rc=").unwrap();
        let cfgp = log.find("w25ma cfg rc=").unwrap();
        let crep = log.find("w25ma cre rc=").unwrap();
        let seqp = log.find("w25ma seq c2=").unwrap();
        let fsmp = log.find("w25ma fsm fd=").unwrap();
        let movp = log.find("w25ma mov rc=").unwrap();
        let rwp = log.find("w25ma rw wr=").unwrap();
        let otrp = log.find("w25ma otr rc=").unwrap();
        let clnp = log.find("w25ma cln rc=").unwrap();
        let um2p = log.find("w25ma um2 u1=").unwrap();
        let cntp = log.find("w25ma cnt mounts=").unwrap();
        let al = log.find("w25ma all ini=").unwrap();
        let cen = log.find("w25ma done: ini=").unwrap();
        assert!(
            inip < dirp
                && dirp < fsop
                && fsop < fsbp
                && fsbp < cfgp
                && cfgp < crep
                && crep < seqp
                && seqp < fsmp
                && fsmp < movp
                && movp < rwp
                && rwp < otrp
                && otrp < clnp
                && clnp < um2p
                && um2p < cntp
                && cntp < al
                && al < cen,
            "mount-api chain wire order wrong"
        );
        // The refusal door stayed silent: zero `w25ma bnd `
        // marks on the wire (asserted via the census bnd=0).
        assert_eq!(find(&log, "w25ma bnd "), 0, "a refusal mark fired");
    }

    /// The `w25ma done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire, zero bound marks. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ma done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "dir=", "fso=", "fsb=", "cfg=", "cre=", "seq=", "fsm=", "mov=", "rw=", "otr=",
            "cln=", "um2=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        assert_eq!(field(line, "bnd="), 0, "census bnd != 0");
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: two new-API attaches
        // (the tmpfs + the open_tree clone), two umounts, one
        // probe file.
        assert_eq!(field(line, "mounts="), 2, "census mounts != 2");
        assert_eq!(field(line, "umounts="), 2, "census umounts != 2");
        assert_eq!(field(line, "files="), 1, "census files != 1");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25ma ini ",
            "w25ma dir ",
            "w25ma fso ",
            "w25ma fsb ",
            "w25ma cfg ",
            "w25ma cre ",
            "w25ma seq ",
            "w25ma fsm ",
            "w25ma mov ",
            "w25ma rw ",
            "w25ma otr ",
            "w25ma cln ",
            "w25ma um2 ",
            "w25ma cnt ",
            "w25ma all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the sixteen
    /// w25ma arms + `w25ma done` print grew the first LOAD
    /// two pages (126 -> 128); the lane's provenance entry
    /// records the measure verbatim in the loader's own
    /// chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4062 -> 4076 -- pins the live armed cell; the lane-era literal keeps its clause provenance in the chain */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-mount-api",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1683): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mount-api",
            "fsopen",
            "fsconfig",
            "fsmount",
            "move_mount",
            "open_tree",
            "FSCONFIG_SET_STRING",
            "FSCONFIG_CMD_CREATE",
            "MOVE_MOUNT_F_EMPTY_PATH",
            "OPEN_TREE_CLONE",
            "TMPFS_MAGIC",
            "EBUSY",
            "ENODEV",
            "umount2",
            "w25ma all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-mount-api",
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
        assert!(tracker.contains("| w25-mount-api |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mount_api\"",
            "\"| w25-mount-api |\"",
            "pub mod r_w25_mount_api;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-mount-api/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_mount_api.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mount_api;"));
        assert!(successor_admits("| w25-mount-api |"));
    }
}
