//! Lane `w25-xattr`: host pins for the guest's extended-
//! attributes path (setxattr/lsetxattr/fsetxattr/getxattr/
//! lgetxattr/fgetxattr/listxattr/llistxattr/flistxattr/
//! removexattr/lremovexattr/fremovexattr -- all twelve) proven
//! end to end as the measured object for the first time.
//! Evidence carried verbatim in
//! `kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen an xattr mark
//! anywhere in the tree -- the namespaced attribute write, the
//! getxattr size probe, the list walk, the flags-word bounds,
//! the symlink link-vs-target split, and the fd doors were
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) mounts a tmpfs at /t (tmpfs's wildcard
//! xattr handler attaches user.* AND trusted.* tables to every
//! inode kind -- the host-verified route), seeds /t/f +
//! symlinks /t/l -> f, then drives the chain: setxattr
//! user.w25xa -> rc 0; getxattr size probe (NULL value, size 0
//! -> returns len) + real read byte-exact; the same-name re-set
//! (update-in-place) + re-read verify; listxattr -> the name in
//! the list; setxattr on the absent file -> -ENOENT verbatim;
//! getxattr the absent name -> -ENODATA; XATTR_CREATE on the
//! live name -> -EEXIST + XATTR_REPLACE on a name the live file
//! lacks -> -ENODATA (the honest bounds pair); lsetxattr user.*
//! on the symlink -> the VFS gate's -EPERM bound verbatim;
//! trusted.* on the link: lsetxattr writes the link's own table
//! while the FOLLOWING getxattr sees the target's -> -ENODATA
//! and lgetxattr reads the link's bytes back -- the
//! link-not-target proof; fsetxattr/fgetxattr/flistxattr via
//! the open fd; removexattr + lremovexattr + fremovexattr each
//! followed by the -ENODATA verify; umount2 teardown. Every
//! mark emits AFTER its own rc check carrying the rc verbatim;
//! `w25xa bnd` counts the -ENOSYS/-EPERM refusal doors. The
//! leg's new `w25xa done` census counts the twenty stage
//! markers plus the cnt mark's sx/gx/lx/rx per-family
//! call-ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-xattr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-xattr-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-xattr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_XATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-xattr.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-61).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (names and bytes
    /// are not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the twenty per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25xa done` census print naming every counter --
    /// printing strictly after w25-cap-prctl's own `w25cp
    /// done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25xa_ini",
            "let mut w25xa_mnt",
            "let mut w25xa_sd",
            "let mut w25xa_set",
            "let mut w25xa_get",
            "let mut w25xa_up2",
            "let mut w25xa_lst",
            "let mut w25xa_eno",
            "let mut w25xa_ndt",
            "let mut w25xa_crp",
            "let mut w25xa_lsu",
            "let mut w25xa_lnk",
            "let mut w25xa_fds",
            "let mut w25xa_rmv",
            "let mut w25xa_lrm",
            "let mut w25xa_frm",
            "let mut w25xa_bnd",
            "let mut w25xa_cls",
            "let mut w25xa_cnt",
            "let mut w25xa_all",
            "let mut w25xa_sx",
            "let mut w25xa_gx",
            "let mut w25xa_lx",
            "let mut w25xa_rx",
            "contains(\"w25xa ini \")",
            "contains(\"w25xa mnt \")",
            "contains(\"w25xa sd \")",
            "contains(\"w25xa set \")",
            "contains(\"w25xa get \")",
            "contains(\"w25xa up2 \")",
            "contains(\"w25xa lst \")",
            "contains(\"w25xa eno \")",
            "contains(\"w25xa ndt \")",
            "contains(\"w25xa crp \")",
            "contains(\"w25xa lsu \")",
            "contains(\"w25xa lnk \")",
            "contains(\"w25xa fds \")",
            "contains(\"w25xa rmv \")",
            "contains(\"w25xa lrm \")",
            "contains(\"w25xa frm \")",
            "contains(\"w25xa bnd \")",
            "contains(\"w25xa cls \")",
            "contains(\"w25xa cnt \")",
            "contains(\"w25xa all \")",
            "w25xa done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25xa_ini += 1",
            "w25xa_mnt += 1",
            "w25xa_sd += 1",
            "w25xa_set += 1",
            "w25xa_get += 1",
            "w25xa_up2 += 1",
            "w25xa_lst += 1",
            "w25xa_eno += 1",
            "w25xa_ndt += 1",
            "w25xa_crp += 1",
            "w25xa_lsu += 1",
            "w25xa_lnk += 1",
            "w25xa_fds += 1",
            "w25xa_rmv += 1",
            "w25xa_lrm += 1",
            "w25xa_frm += 1",
            "w25xa_bnd += 1",
            "w25xa_cls += 1",
            "w25xa_cnt += 1",
            "w25xa_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "mnt", "sd", "set", "get", "up2", "lst", "eno", "ndt", "crp", "lsu", "lnk",
            "fds", "rmv", "lrm", "frm", "bnd", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25xa {stage} \") {{"))
                    .count(),
                2,
                "w25xa {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-cap-prctl's `w25cp done: ini=` line.
        let cp = leg.find("w25cp done: ini=").unwrap();
        let mine = leg.find("w25xa done: ini=").unwrap();
        assert!(cp < mine, "xattr census must print after cap-prctl's");
        // The dispatch's per-family call ledgers: a decimal
        // field parser fed from the `w25xa cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25xa_dec_field",
            "w25xa_dec_field(uart.line(n), \"sx=\")",
            "w25xa_dec_field(uart.line(uart.pending()), \"sx=\")",
            "print(\" sx=\");",
            "print(\" gx=\");",
            "print(\" lx=\");",
            "print(\" rx=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25xa_sx +=", "w25xa_gx +=", "w25xa_lx +=", "w25xa_rx +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the xattr chain the evidence flows
    /// through: tmpfs mount -> seed + symlink -> setxattr ->
    /// getxattr size probe + byte-exact read -> update-in-place
    /// -> listxattr hit -> absent-file -ENOENT -> absent-name
    /// -ENODATA -> CREATE/-EEXIST + REPLACE/-ENODATA ->
    /// user.*-on-symlink bound -> trusted.* link-not-target
    /// trio -> the fd doors -> remove + lremove + fremove each
    /// with the -ENODATA verify -> umount teardown -> ledger ->
    /// aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "W25XA_NAME_U",
            "W25XA_NAME_T",
            "W25XA_NAME_FD",
            "W25XA_NAME_BAD",
            "W25XA_PATH_GONE",
            "W25XA_XATTR_CREATE",
            "W25XA_XATTR_REPLACE",
            "w25xa_setxattr(W25XA_PATH_F",
            "w25xa_setxattr(W25XA_PATH_GONE",
            "w25xa_lsetxattr(W25XA_PATH_L",
            "w25xa_fsetxattr((int)fd",
            "w25xa_getxattr(W25XA_PATH_F",
            "w25xa_getxattr(W25XA_PATH_L",
            "w25xa_lgetxattr(W25XA_PATH_L",
            "w25xa_fgetxattr((int)fd",
            "w25xa_listxattr(W25XA_PATH_F",
            "w25xa_llistxattr(W25XA_PATH_L",
            "w25xa_flistxattr((int)fd",
            "w25xa_removexattr(W25XA_PATH_F",
            "w25xa_lremovexattr(W25XA_PATH_L",
            "w25xa_fremovexattr((int)fd",
            "w25xa_symlink(\"f\", W25XA_PATH_L)",
            "w25xa_umount2(\"/t\", 0)",
            "w25_mount(\"tmpfs\", \"/t\", \"tmpfs\", 0)",
            "w25xa ini pid=",
            "w25xa mnt rc=",
            "w25xa sd fd=",
            "w25xa set rc=",
            "w25xa get sz=",
            "w25xa up2 src=",
            "w25xa lst rc=",
            "w25xa eno rc=",
            "w25xa ndt rc=",
            "w25xa crp cr=",
            "w25xa lsu rc=",
            "w25xa lnk src=",
            "w25xa fds fd=",
            "w25xa rmv rc=",
            "w25xa lrm rc=",
            "w25xa frm rc=",
            "w25xa cls rc=",
            "w25xa cnt sx=",
            "w25xa all ini=",
            "w25xa_refused",
            "bound_and_park",
        ] {
            assert!(init.contains(needle), "w25-xattr-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: 8 set-family legs (set, up2, eno,
        // the two crp legs, the two lset legs, fset), 10
        // get-family legs (probe, read, verify, bogus, follow,
        // lget, fget, three post-remove), 3 list-family, 3
        // remove-family -- the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25xa_setxattr(").count(),
            5,
            "expected 5 setxattr legs (set, up2, eno, crp x2)"
        );
        assert_eq!(
            init.matches("w25xa_lsetxattr(").count(),
            2,
            "expected 2 lsetxattr legs (lsu, lnk)"
        );
        assert_eq!(
            init.matches("w25xa_fsetxattr(").count(),
            1,
            "expected 1 fsetxattr leg"
        );
        assert_eq!(
            init.matches("w25xa_getxattr(").count(),
            6,
            "expected 6 getxattr legs (probe, read, verify, bogus, follow, rmv-verify)"
        );
        assert_eq!(
            init.matches("w25xa_lgetxattr(").count(),
            2,
            "expected 2 lgetxattr legs (lnk, lrm-verify)"
        );
        assert_eq!(
            init.matches("w25xa_fgetxattr(").count(),
            2,
            "expected 2 fgetxattr legs (fds, frm-verify)"
        );
        assert_eq!(
            init.matches("w25xa_listxattr(").count(),
            1,
            "expected 1 listxattr leg"
        );
        assert_eq!(
            init.matches("w25xa_llistxattr(").count(),
            1,
            "expected 1 llistxattr leg"
        );
        assert_eq!(
            init.matches("w25xa_flistxattr(").count(),
            1,
            "expected 1 flistxattr leg"
        );
        assert_eq!(
            init.matches("w25xa_removexattr(").count(),
            1,
            "expected 1 removexattr leg"
        );
        assert_eq!(
            init.matches("w25xa_lremovexattr(").count(),
            1,
            "expected 1 lremovexattr leg"
        );
        assert_eq!(
            init.matches("w25xa_fremovexattr(").count(),
            1,
            "expected 1 fremovexattr leg"
        );
        // The literals the wire records byte-exact.
        for needle in [
            "\"hello\"",
            "\"w25xa2\"",
            "\"lnk\"",
            "\"fd\"",
            "\"seed\\n\"",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the fourteen syscall numbers,
        // the flags bits, and the errno values the bound legs
        // ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25XA_SYS_setxattr",
            "188",
            "W25XA_SYS_lsetxattr",
            "189",
            "W25XA_SYS_fsetxattr",
            "190",
            "W25XA_SYS_getxattr",
            "191",
            "W25XA_SYS_lgetxattr",
            "192",
            "W25XA_SYS_fgetxattr",
            "193",
            "W25XA_SYS_listxattr",
            "194",
            "W25XA_SYS_llistxattr",
            "195",
            "W25XA_SYS_flistxattr",
            "196",
            "W25XA_SYS_removexattr",
            "197",
            "W25XA_SYS_lremovexattr",
            "198",
            "W25XA_SYS_fremovexattr",
            "199",
            "W25XA_SYS_symlink",
            "88",
            "W25XA_SYS_umount2",
            "166",
            "W25XA_XATTR_CREATE",
            "W25XA_XATTR_REPLACE",
            "W25XA_EPERM",
            "W25XA_ENOENT",
            "W25XA_EEXIST",
            "W25XA_ENODATA",
            "W25XA_EOPNOTSUPP",
            "W25XA_ENOSYS",
            "w25xa_setxattr",
            "w25xa_lsetxattr",
            "w25xa_fsetxattr",
            "w25xa_getxattr",
            "w25xa_lgetxattr",
            "w25xa_fgetxattr",
            "w25xa_listxattr",
            "w25xa_llistxattr",
            "w25xa_flistxattr",
            "w25xa_removexattr",
            "w25xa_lremovexattr",
            "w25xa_fremovexattr",
        ] {
            assert!(uart.contains(needle), "w25-xattr-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-xattr-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "\"t\"",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated xattr surface -- setxattr on the
    /// seeded tmpfs file + the getxattr size probe + byte-exact
    /// read + update-in-place + listxattr hit + the -ENOENT /
    /// -ENODATA / -EEXIST honest bounds + the symlink bound and
    /// the link-not-target proof + the fd doors + the three
    /// remove legs each -ENODATA-verified + the umount teardown
    /// -- with the aggregate, the census, and the wire order
    /// asserted.
    #[test]
    fn carrier_log_xattr_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25xa ini pid=",
            "w25xa mnt rc=",
            "w25xa sd fd=",
            "w25xa set rc=",
            "w25xa get sz=",
            "w25xa up2 src=",
            "w25xa lst rc=",
            "w25xa eno rc=",
            "w25xa ndt rc=",
            "w25xa crp cr=",
            "w25xa lsu rc=",
            "w25xa lnk src=",
            "w25xa fds fd=",
            "w25xa rmv rc=",
            "w25xa lrm rc=",
            "w25xa frm rc=",
            "w25xa cls rc=",
            "w25xa cnt sx=",
            "w25xa all ini=",
            "w25xa done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25xa ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // mnt: the tmpfs attach returned rc 0.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25xa mnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "rc="), 0, "tmpfs mount rc != 0");
        assert_eq!(field(mnt, " ok="), 1, "mnt stage verdict != 1");
        // sd: the seed file opened (fd>=0), wrote 5 bytes,
        // closed rc 0, symlink rc 0.
        let sd = log
            .lines()
            .find(|l| l.contains("w25xa sd fd="))
            .unwrap_or("");
        assert!(sfield(sd, "fd=") >= 3, "seed fd < 3");
        assert_eq!(sfield(sd, "wr="), 5, "seed write != 5 bytes");
        assert_eq!(sfield(sd, "cl="), 0, "seed close rc != 0");
        assert_eq!(sfield(sd, "ln="), 0, "symlink rc != 0");
        assert_eq!(field(sd, " ok="), 1, "sd stage verdict != 1");
        // set: user.w25xa = "hello" landed rc 0.
        let set = log
            .lines()
            .find(|l| l.contains("w25xa set rc="))
            .unwrap_or("");
        assert_eq!(sfield(set, "rc="), 0, "setxattr rc != 0");
        assert_eq!(field(set, " ok="), 1, "set stage verdict != 1");
        // get: the size probe returned 5, the real read returned
        // 5 and "hello" byte-identical (eq=1; txt= prints the
        // observed bytes verbatim).
        let get = log
            .lines()
            .find(|l| l.contains("w25xa get sz="))
            .unwrap_or("");
        assert_eq!(sfield(get, "sz="), 5, "size probe != 5");
        assert_eq!(sfield(get, "rc="), 5, "real read != 5");
        assert_eq!(field(get, "eq="), 1, "read not byte-identical");
        assert_eq!(vfield(get, "txt="), "hello", "value verbatim wrong");
        assert_eq!(field(get, " ok="), 1, "get stage verdict != 1");
        // up2: the same-name re-set rc 0 and the verify read
        // returns the NEW 6 bytes (vrc=6, eq=1) -- the entry
        // replaced in place, never stacked.
        let up2 = log
            .lines()
            .find(|l| l.contains("w25xa up2 src="))
            .unwrap_or("");
        assert_eq!(sfield(up2, "src="), 0, "update-in-place rc != 0");
        assert_eq!(sfield(up2, "vrc="), 6, "verify read != 6");
        assert_eq!(field(up2, "eq="), 1, "verify not byte-identical");
        assert_eq!(field(up2, " ok="), 1, "up2 stage verdict != 1");
        // lst: listxattr returned the name list containing
        // user.w25xa (hit=1; rc is the list byte count verbatim).
        let lst = log
            .lines()
            .find(|l| l.contains("w25xa lst rc="))
            .unwrap_or("");
        assert!(sfield(lst, "rc=") > 0, "listxattr rc <= 0");
        assert_eq!(field(lst, "hit="), 1, "user.w25xa absent from list");
        assert_eq!(field(lst, " ok="), 1, "lst stage verdict != 1");
        // eno: the absent-file door earns -ENOENT verbatim.
        let eno = log
            .lines()
            .find(|l| l.contains("w25xa eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "absent file != -ENOENT");
        assert_eq!(field(eno, " ok="), 1, "eno stage verdict != 1");
        // ndt: the absent-name door earns -ENODATA verbatim.
        let ndt = log
            .lines()
            .find(|l| l.contains("w25xa ndt rc="))
            .unwrap_or("");
        assert_eq!(sfield(ndt, "rc="), -61, "absent name != -ENODATA");
        assert_eq!(field(ndt, " ok="), 1, "ndt stage verdict != 1");
        // crp: the flags pair verbatim -- XATTR_CREATE on the
        // live name -EEXIST, XATTR_REPLACE on a name the live
        // file lacks -ENODATA.
        let crp = log
            .lines()
            .find(|l| l.contains("w25xa crp cr="))
            .unwrap_or("");
        assert_eq!(sfield(crp, "cr="), -17, "CREATE-on-live != -EEXIST");
        assert_eq!(sfield(crp, "rp="), -61, "REPLACE-on-absent != -ENODATA");
        assert_eq!(field(crp, " ok="), 1, "crp stage verdict != 1");
        // lsu: user.* on the symlink -- the VFS gate's bound
        // verdict verbatim (-EPERM or -EOPNOTSUPP; a 0 means the
        // fs permitted it -- recorded either way).
        let lsu = log
            .lines()
            .find(|l| l.contains("w25xa lsu rc="))
            .unwrap_or("");
        let lsu_rc = sfield(lsu, "rc=");
        assert!(
            lsu_rc == -1 || lsu_rc == -95 || lsu_rc == 0,
            "lsu rc {lsu_rc} outside the bound class"
        );
        assert_eq!(field(lsu, " ok="), 1, "lsu stage verdict != 1");
        // lnk: the link-not-target proof -- either the full
        // trusted.* trio (src=0, the FOLLOWING getxattr earns
        // -ENODATA on the target's table, lgetxattr reads the
        // link's "lnk" byte-identical, llistxattr hits) or the
        // fs's -EPERM/-EOPNOTSUPP bound carried in src=.
        let lnk = log
            .lines()
            .find(|l| l.contains("w25xa lnk src="))
            .unwrap_or("");
        let lnk_src = sfield(lnk, "src=");
        if lnk_src == 0 {
            assert_eq!(sfield(lnk, "fol="), -61, "follow-read != -ENODATA");
            assert_eq!(sfield(lnk, "v="), 3, "lgetxattr != 3");
            assert_eq!(field(lnk, "eq="), 1, "link value not byte-identical");
            assert_eq!(field(lnk, "hit="), 1, "trusted.w25xa absent from llist");
        } else {
            assert!(
                lnk_src == -1 || lnk_src == -95,
                "lnk bound src={lnk_src} outside the bound class"
            );
        }
        assert_eq!(field(lnk, " ok="), 1, "lnk stage verdict != 1");
        // fds: the fd doors -- fsetxattr rc 0, fgetxattr 2 bytes
        // "fd" byte-identical, flistxattr hits.
        let fds = log
            .lines()
            .find(|l| l.contains("w25xa fds fd="))
            .unwrap_or("");
        assert!(sfield(fds, "fd=") >= 3, "fd < 3");
        assert_eq!(sfield(fds, "src="), 0, "fsetxattr rc != 0");
        assert_eq!(sfield(fds, "grc="), 2, "fgetxattr != 2");
        assert_eq!(field(fds, "eq="), 1, "fd value not byte-identical");
        assert_eq!(field(fds, "hit="), 1, "user.w25fd absent from flist");
        assert_eq!(field(fds, " ok="), 1, "fds stage verdict != 1");
        // rmv: removexattr rc 0 + the follow-up getxattr
        // -ENODATA -- gone, not hidden.
        let rmv = log
            .lines()
            .find(|l| l.contains("w25xa rmv rc="))
            .unwrap_or("");
        assert_eq!(sfield(rmv, "rc="), 0, "removexattr rc != 0");
        assert_eq!(sfield(rmv, "vrc="), -61, "post-remove read != -ENODATA");
        assert_eq!(field(rmv, " ok="), 1, "rmv stage verdict != 1");
        // lrm: lremovexattr + the -ENODATA verify.
        let lrm = log
            .lines()
            .find(|l| l.contains("w25xa lrm rc="))
            .unwrap_or("");
        assert_eq!(sfield(lrm, "vrc="), -61, "post-lremove read != -ENODATA");
        assert_eq!(field(lrm, " ok="), 1, "lrm stage verdict != 1");
        // frm: fremovexattr rc 0 + fgetxattr -ENODATA + close 0.
        let frm = log
            .lines()
            .find(|l| l.contains("w25xa frm rc="))
            .unwrap_or("");
        assert_eq!(sfield(frm, "rc="), 0, "fremovexattr rc != 0");
        assert_eq!(sfield(frm, "vrc="), -61, "post-fremove read != -ENODATA");
        assert_eq!(sfield(frm, "cl="), 0, "fd close rc != 0");
        assert_eq!(field(frm, " ok="), 1, "frm stage verdict != 1");
        // cls: the umount teardown rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25xa cls rc="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "rc="), 0, "umount2 rc != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 8 set-family doors (set, up2,
        // eno, crp x2, lsu, lnk, fds), 10 get-family doors
        // (probe, read, verify, bogus, follow, lget, fget, the
        // three post-remove verifies), 3 list-family, 3
        // remove-family.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25xa cnt sx="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sx="), 8, "cnt sx ledger != 8");
        assert_eq!(field(cnt, "gx="), 10, "cnt gx ledger != 10");
        assert_eq!(field(cnt, "lx="), 3, "cnt lx ledger != 3");
        assert_eq!(field(cnt, "rx="), 3, "cnt rx ledger != 3");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25xa all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mnt=", "sd=", "set=", "get=", "up2=", "lst=", "eno=", "ndt=", "crp=", "lsu=",
            "lnk=", "fds=", "rmv=", "lrm=", "frm=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < mnt < sd < set < get < up2 < lst < eno < ndt
        // < crp < lsu < lnk < fds < rmv < lrm < frm < cls < cnt
        // < all < census.
        let ini = log.find("w25xa ini pid=").unwrap();
        let mntp = log.find("w25xa mnt rc=").unwrap();
        let sdp = log.find("w25xa sd fd=").unwrap();
        let setp = log.find("w25xa set rc=").unwrap();
        let getp = log.find("w25xa get sz=").unwrap();
        let up2p = log.find("w25xa up2 src=").unwrap();
        let lstp = log.find("w25xa lst rc=").unwrap();
        let enop = log.find("w25xa eno rc=").unwrap();
        let ndtp = log.find("w25xa ndt rc=").unwrap();
        let crpp = log.find("w25xa crp cr=").unwrap();
        let lsup = log.find("w25xa lsu rc=").unwrap();
        let lnkp = log.find("w25xa lnk src=").unwrap();
        let fdsp = log.find("w25xa fds fd=").unwrap();
        let rmvp = log.find("w25xa rmv rc=").unwrap();
        let lrmp = log.find("w25xa lrm rc=").unwrap();
        let frmp = log.find("w25xa frm rc=").unwrap();
        let clsp = log.find("w25xa cls rc=").unwrap();
        let cntp = log.find("w25xa cnt sx=").unwrap();
        let al = log.find("w25xa all ini=").unwrap();
        let cen = log.find("w25xa done: ini=").unwrap();
        assert!(
            ini < mntp
                && mntp < sdp
                && sdp < setp
                && setp < getp
                && getp < up2p
                && up2p < lstp
                && lstp < enop
                && enop < ndtp
                && ndtp < crpp
                && crpp < lsup
                && lsup < lnkp
                && lnkp < fdsp
                && fdsp < rmvp
                && rmvp < lrmp
                && lrmp < frmp
                && frmp < clsp
                && clsp < cntp
                && cntp < al
                && al < cen,
            "xattr chain wire order wrong"
        );
    }

    /// The `w25xa done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire, zero refusal doors fired. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25xa done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mnt=", "sd=", "set=", "get=", "up2=", "lst=", "eno=", "ndt=", "crp=", "lsu=",
            "lnk=", "fds=", "rmv=", "lrm=", "frm=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // bnd is the -ENOSYS/-EPERM refusal-door count: zero
        // on a healthy run -- the honest bound doors were all
        // answered, none refused.
        assert_eq!(field(line, "bnd="), 0, "census bnd != 0");
        // The sx/gx/lx/rx ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 8 set-family
        // doors, 10 get-family, 3 list-family, 3 remove-family.
        assert_eq!(field(line, "sx="), 8, "census sx != 8");
        assert_eq!(field(line, "gx="), 10, "census gx != 10");
        assert_eq!(field(line, "lx="), 3, "census lx != 3");
        assert_eq!(field(line, "rx="), 3, "census rx != 3");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25xa ini ",
            "w25xa mnt ",
            "w25xa sd ",
            "w25xa set ",
            "w25xa get ",
            "w25xa up2 ",
            "w25xa lst ",
            "w25xa eno ",
            "w25xa ndt ",
            "w25xa crp ",
            "w25xa lsu ",
            "w25xa lnk ",
            "w25xa fds ",
            "w25xa rmv ",
            "w25xa lrm ",
            "w25xa frm ",
            "w25xa cls ",
            "w25xa cnt ",
            "w25xa all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the twenty
    /// w25xa arms + the sx/gx/lx/rx ledger parses + `w25xa
    /// done` print grew the first LOAD one page over the
    /// merged cap-prctl union tip; the lane's provenance entry
    /// records the measure verbatim in the loader's own chain.
    /// The armed literal binds the union re-measure on top of
    /// the w25-cap-prctl union tip: the w25xa arms grew the
    /// first LOAD one more page (131 -> 132), demand 175, band
    /// 3888..4063.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-xattr"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1723): limit: 4064->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("158 PT_LOAD pages (132+15+11) = demand 175"),
            "union re-measure clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-xattr",
            "setxattr",
            "getxattr",
            "listxattr",
            "removexattr",
            "lsetxattr",
            "fsetxattr",
            "ENODATA",
            "EEXIST",
            "XATTR_CREATE",
            "XATTR_REPLACE",
            "trusted",
            "w25xa all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-xattr", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-xattr |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_xattr\"",
            "\"| w25-xattr |\"",
            "pub mod r_w25_xattr;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-xattr/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_xattr.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_xattr;"));
        assert!(successor_admits("| w25-xattr |"));
    }
}
