//! Lane `w25-fsync-dir`: host pins for the guest's
//! fsync(2)/fdatasync(2) surface on DIRECTORY fds proven end
//! to end as the measured object for the first time -- fsync
//! appeared in the tree only as a file-scoped stage inside
//! w24-fileio-persist (`w dsy` flushed a regular fd after a
//! write; the dirent-inode flush rode unmeasured). This lane's
//! chain: mkdir + O_RDONLY|O_DIRECTORY dirfd + an O_CREAT file
//! inside -> fsync on the DIRECTORY fd rc 0 -> a fresh
//! getdents64 readback carrying the create's dirent byte-exact
//! (the dirent inode flushed, not just file data) -> rename
//! inside the dir + fdatasync(dirfd) rc 0 + readback -> the
//! unlink mutation + dirfd fsync + gone/kept readback -> the
//! regular-file fsync baseline rc 0 -> the refusal doors
//! (-EBADF closed dirfd, -EINVAL pipe end -- host-verified
//! 6.8: the pipe f_op carries no fsync door; -ESPIPE is the
//! seek-class refusal, not this one) -> the -EROFS ro-mount
//! door recorded verbatim -> close/unlink/rmdir teardown. All
//! verified inside the guest's own Linux kernel under the
//! carrier. Evidence carried verbatim in
//! `kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs, -nostdlib, no busybox -- the w25 family pack
//! shape) drives the chain deterministically in pid 1: no
//! fork, no execve, no signal handlers -- a single COM1
//! writer emitting every mark AFTER its own rc check with
//! the rc verbatim. The leg's new `w25fsd done` census counts
//! the fifteen stage markers plus the cnt mark's
//! fs/fd/dr/rn per-syscall ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-fsync-dir-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fsync-dir-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fsync-dir-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FSYNC_DIR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fsync-dir.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-9).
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
    /// present at tip: the fifteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25fsd done` census print naming every counter --
    /// printing strictly after w25-fadvise's own `w25fa done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fsd_ini =",
            "let mut w25fsd_mkd =",
            "let mut w25fsd_dfd =",
            "let mut w25fsd_crt =",
            "let mut w25fsd_fsy =",
            "let mut w25fsd_rnm =",
            "let mut w25fsd_fda =",
            "let mut w25fsd_unl =",
            "let mut w25fsd_fil =",
            "let mut w25fsd_ebf =",
            "let mut w25fsd_eiv =",
            "let mut w25fsd_ero =",
            "let mut w25fsd_cls =",
            "let mut w25fsd_cnt =",
            "let mut w25fsd_all =",
            "let mut w25fsd_fs =",
            "let mut w25fsd_fd =",
            "let mut w25fsd_dr =",
            "let mut w25fsd_rn =",
            "contains(\"w25fsd ini \")",
            "contains(\"w25fsd mkd \")",
            "contains(\"w25fsd dfd \")",
            "contains(\"w25fsd crt \")",
            "contains(\"w25fsd fsy \")",
            "contains(\"w25fsd rnm \")",
            "contains(\"w25fsd fda \")",
            "contains(\"w25fsd unl \")",
            "contains(\"w25fsd fil \")",
            "contains(\"w25fsd ebf \")",
            "contains(\"w25fsd eiv \")",
            "contains(\"w25fsd ero \")",
            "contains(\"w25fsd cls \")",
            "contains(\"w25fsd cnt \")",
            "contains(\"w25fsd all \")",
            "w25fsd done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fifteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fsd_ini += 1",
            "w25fsd_mkd += 1",
            "w25fsd_dfd += 1",
            "w25fsd_crt += 1",
            "w25fsd_fsy += 1",
            "w25fsd_rnm += 1",
            "w25fsd_fda += 1",
            "w25fsd_unl += 1",
            "w25fsd_fil += 1",
            "w25fsd_ebf += 1",
            "w25fsd_eiv += 1",
            "w25fsd_ero += 1",
            "w25fsd_cls += 1",
            "w25fsd_cnt += 1",
            "w25fsd_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites.
        for stage in [
            "ini", "mkd", "dfd", "crt", "fsy", "rnm", "fda", "unl", "fil", "ebf", "eiv", "ero",
            "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25fsd {stage} \") {{"))
                    .count(),
                2,
                "w25fsd {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-fadvise's `w25fa done: ini=` line.
        let fa = leg.find("w25fa done: ini=").unwrap();
        let mine = leg.find("w25fsd done: ini=").unwrap();
        assert!(fa < mine, "fsync-dir census must print after fadvise's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25fsd cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25fsd_dec_field",
            "w25fsd_dec_field(uart.line(n), \" fs=\")",
            "w25fsd_dec_field(uart.line(uart.pending()), \" fs=\")",
            "print(\" fs=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25fsd_fs +=",
            "w25fsd_fd +=",
            "w25fsd_dr +=",
            "w25fsd_rn +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the dirfd-flush chain the evidence
    /// flows through: mkdir + dirfd open + in-dir create ->
    /// dirfd fsync + dirent readback -> rename + fdatasync ->
    /// unlink + dirfd fsync + gone/kept readback -> the
    /// regular-fd baseline -> the refusal trio -> teardown ->
    /// ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25fsd_fsync(dfd)",
            "w25fsd_fdatasync(dfd)",
            "w25fsd_fsync(ffd)",
            "w25fsd_fsync(zfd)",
            "w25fsd_fsync(pf[0])",
            "w25fsd_fsync(rofd)",
            "w25fsd_fdatasync(rofd)",
            "w25fsd_mkdir(\"/w25fsd.d\", 0700)",
            "w25fsd_mkdir(\"/w25fsd.ro\", 0700)",
            "w25fsd_rename(\"/w25fsd.d/fsd.t1\", \"/w25fsd.d/fsd.rn\")",
            "w25fsd_unlink(\"/w25fsd.d/fsd.t2\")",
            "w25fsd_unlink(\"/w25fsd.d/fsd.rn\")",
            "w25fsd_rmdir(\"/w25fsd.d\")",
            "w25fsd_rmdir(\"/w25fsd.ro\")",
            "w25fsd_umount2(\"/w25fsd.ro\", 0)",
            "w25fsd_getdents64",
            "w25fsd_dirent_has",
            "w25fsd_fill",
            "w25fsd_i64",
            "w25fsd_streq",
            "fsd.t1",
            "fsd.rn",
            "fsd.t2",
            "W25FSD_O_DIRECTORY",
            "W25FSD_O_CREAT",
            "W25FSD_MS_RDONLY",
            "w25_pipe",
            "w25fsd ini pid=",
            "w25fsd mkd rc=",
            "w25fsd dfd fd=",
            "w25fsd crt fd=",
            "w25fsd fsy rc=",
            "w25fsd rnm rc=",
            "w25fsd fda rc=",
            "w25fsd unl rc=",
            "w25fsd fil rc=",
            "w25fsd ebf rc=",
            "w25fsd eiv rc=",
            "w25fsd ero mrc=",
            "w25fsd cls u=",
            "w25fsd cnt fs=",
            "w25fsd all ini=",
            "w25fsd fail ",
        ] {
            assert!(
                init.contains(needle),
                "w25-fsync-dir-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: six fsync legs (dirfd post-create,
        // dirfd post-unlink, regular fd, closed dirfd, pipe
        // end, ro dirfd), two fdatasync legs (dirfd post-
        // rename, ro dirfd) -- the persona's own ledger
        // counts them.
        assert_eq!(
            init.matches("w25fsd_fsync(").count(),
            6,
            "expected 6 fsync legs (dirfd post-create + dirfd post-unlink + regular fd + closed dirfd + pipe end + ro dirfd)"
        );
        assert_eq!(
            init.matches("w25fsd_fdatasync(").count(),
            2,
            "expected 2 fdatasync legs (dirfd post-rename + ro dirfd)"
        );
        // The literals the wire records byte-exact.
        for needle in [
            "W25FSD_PAT_LEN 4096UL",
            "W25FSD_DT_REG",
            "-W25FSD_EBADF",
            "-W25FSD_EINVAL",
            "-W25FSD_EROFS",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the flush/dirent syscall
        // numbers, the O_DIRECTORY/O_CREAT/MS_RDONLY words,
        // and the errnos the refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FSD_SYS_fsync      74",
            "W25FSD_SYS_fdatasync  75",
            "W25FSD_SYS_rename     82",
            "W25FSD_SYS_mkdir      83",
            "W25FSD_SYS_rmdir      84",
            "W25FSD_SYS_unlink     87",
            "W25FSD_SYS_umount2    166",
            "W25FSD_SYS_getdents64 217",
            "W25FSD_O_DIRECTORY 00200000",
            "W25FSD_MS_RDONLY   1",
            "W25FSD_EBADF  9",
            "W25FSD_EINVAL 22",
            "W25FSD_EROFS  30",
            "w25fsd_fsync",
            "w25fsd_fdatasync",
            "w25fsd_getdents64",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-fsync-dir-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
            "W25_SYS_pipe       22",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-fsync-dir-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/null",
            "w25-fsync-dir-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated dirfd-flush surface -- fsync +
    /// fdatasync on a DIRECTORY fd draining the dirent inode
    /// of a create / rename / unlink (getdents64 readback
    /// byte-exact at every step), the regular-fd baseline, the
    /// -EBADF / -EINVAL / -EROFS refusal doors -- with the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_fsync_dir_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fsd ini pid=",
            "w25fsd mkd rc=",
            "w25fsd dfd fd=",
            "w25fsd crt fd=",
            "w25fsd fsy rc=",
            "w25fsd rnm rc=",
            "w25fsd fda rc=",
            "w25fsd unl rc=",
            "w25fsd fil rc=",
            "w25fsd ebf rc=",
            "w25fsd eiv rc=",
            "w25fsd ero mrc=",
            "w25fsd cls u=",
            "w25fsd cnt fs=",
            "w25fsd all ini=",
            "w25fsd done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25fsd ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // mkd/dfd/crt: the watched dir minted, the dirfd open,
        // the 4 KiB pattern written in full.
        let mkd = log
            .lines()
            .find(|l| l.contains("w25fsd mkd rc="))
            .unwrap_or("");
        assert_eq!(sfield(mkd, "rc="), 0, "mkd rc != 0");
        assert_eq!(field(mkd, " ok="), 1, "mkd stage verdict != 1");
        let dfd = log
            .lines()
            .find(|l| l.contains("w25fsd dfd fd="))
            .unwrap_or("");
        assert!(sfield(dfd, "fd=") >= 3, "dfd door fd < 3");
        assert_eq!(field(dfd, " ok="), 1, "dfd stage verdict != 1");
        let crt = log
            .lines()
            .find(|l| l.contains("w25fsd crt fd="))
            .unwrap_or("");
        assert_eq!(sfield(crt, "w="), 4096, "crt write != 4096");
        assert_eq!(field(crt, " ok="), 1, "crt stage verdict != 1");
        // fsy: THE measured door -- fsync(dirfd) rc 0 and the
        // create's dirent read back byte-exact (de=1).
        let fsy = log
            .lines()
            .find(|l| l.contains("w25fsd fsy rc="))
            .unwrap_or("");
        assert_eq!(sfield(fsy, "rc="), 0, "fsy dirfd fsync rc != 0");
        assert_eq!(field(fsy, "de="), 1, "fsy dirent not byte-exact");
        assert_eq!(field(fsy, " ok="), 1, "fsy stage verdict != 1");
        // rnm: the rename landed (rc 0), the new dirent
        // byte-exact (ne=1), the old name absent (og=1).
        let rnm = log
            .lines()
            .find(|l| l.contains("w25fsd rnm rc="))
            .unwrap_or("");
        assert_eq!(sfield(rnm, "rc="), 0, "rnm rc != 0");
        assert_eq!(field(rnm, "ne="), 1, "rnm new dirent absent");
        assert_eq!(field(rnm, "og="), 1, "rnm old dirent still present");
        assert_eq!(field(rnm, " ok="), 1, "rnm stage verdict != 1");
        // fda: fdatasync(dirfd) rc 0, the renamed dirent still
        // byte-exact.
        let fda = log
            .lines()
            .find(|l| l.contains("w25fsd fda rc="))
            .unwrap_or("");
        assert_eq!(sfield(fda, "rc="), 0, "fda dirfd fdatasync rc != 0");
        assert_eq!(field(fda, "de="), 1, "fda dirent not byte-exact");
        assert_eq!(field(fda, " ok="), 1, "fda stage verdict != 1");
        // unl: the unlink+dirfd-fsync drained -- fsd.t2 gone
        // (ug=1), fsd.rn kept (kp=1).
        let unl = log
            .lines()
            .find(|l| l.contains("w25fsd unl rc="))
            .unwrap_or("");
        assert_eq!(sfield(unl, "rc="), 0, "unl rc != 0");
        assert_eq!(field(unl, "ug="), 1, "unl gone-check failed");
        assert_eq!(field(unl, "kp="), 1, "unl kept-check failed");
        assert_eq!(field(unl, " ok="), 1, "unl stage verdict != 1");
        // fil: the regular-file fsync baseline rc 0.
        let fil = log
            .lines()
            .find(|l| l.contains("w25fsd fil rc="))
            .unwrap_or("");
        assert_eq!(sfield(fil, "rc="), 0, "fil rc != 0");
        assert_eq!(field(fil, " ok="), 1, "fil stage verdict != 1");
        // ebf: fsync on the closed dirfd earns -EBADF verbatim.
        let ebf = log
            .lines()
            .find(|l| l.contains("w25fsd ebf rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebf, "rc="), -9, "ebf door != -EBADF");
        assert_eq!(field(ebf, " ok="), 1, "ebf stage verdict != 1");
        // eiv: the pipe end carries no fsync f_op -- -EINVAL
        // (host-verified: -ESPIPE is the seek-class refusal).
        let eiv = log
            .lines()
            .find(|l| l.contains("w25fsd eiv rc="))
            .unwrap_or("");
        assert_eq!(sfield(eiv, "rc="), -22, "eiv door != -EINVAL");
        assert_eq!(field(eiv, " ok="), 1, "eiv stage verdict != 1");
        // ero: the ro-mount door ran -- mount rc 0 and the
        // flush verdicts in the honest {0, -EROFS} set.
        let ero = log
            .lines()
            .find(|l| l.contains("w25fsd ero mrc="))
            .unwrap_or("");
        assert_eq!(field(ero, " ok="), 1, "ero stage verdict != 1");
        // cls: the teardown ops all returned rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25fsd cls u="))
            .unwrap_or("");
        assert!(field(cls, "u=") >= 4, "teardown count < 4");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- fsync/fdatasync/dir-op/rename
        // counts recorded verbatim (the ro door's tally lands
        // when its mount allowed).
        let cnt = log
            .lines()
            .find(|l| l.contains("w25fsd cnt fs="))
            .unwrap_or("");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        assert_eq!(field(cnt, "rn="), 1, "cnt rn ledger != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25fsd all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mkd=", "dfd=", "crt=", "fsy=", "rnm=", "fda=", "unl=", "fil=", "ebf=", "eiv=",
            "ero=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < mkd < dfd < crt < fsy < rnm < fda < unl < fil
        // < ebf < eiv < ero < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25fsd ini pid=",
            "w25fsd mkd rc=",
            "w25fsd dfd fd=",
            "w25fsd crt fd=",
            "w25fsd fsy rc=",
            "w25fsd rnm rc=",
            "w25fsd fda rc=",
            "w25fsd unl rc=",
            "w25fsd fil rc=",
            "w25fsd ebf rc=",
            "w25fsd eiv rc=",
            "w25fsd ero mrc=",
            "w25fsd cls u=",
            "w25fsd cnt fs=",
            "w25fsd all ini=",
            "w25fsd done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25fsd done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fsd done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "mkd=", "dfd=", "crt=", "fsy=", "rnm=", "fda=", "unl=", "fil=", "ebf=", "eiv=",
            "ero=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The fs/fd/dr/rn ledgers the done line binds are the
        // persona's verbatim cnt-mark fields. The ledger
        // needles ride a leading space so "fd=" can never
        // alias the "fda="/"dfd=" stage fields.
        assert_eq!(field(line, " fs="), 6, "census fs != 6");
        assert_eq!(field(line, " fd="), 2, "census fd != 2");
        assert_eq!(field(line, " dr="), 23, "census dr != 23");
        assert_eq!(field(line, " rn="), 1, "census rn != 1");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25fsd ini ",
            "w25fsd mkd ",
            "w25fsd dfd ",
            "w25fsd crt ",
            "w25fsd fsy ",
            "w25fsd rnm ",
            "w25fsd fda ",
            "w25fsd unl ",
            "w25fsd fil ",
            "w25fsd ebf ",
            "w25fsd eiv ",
            "w25fsd ero ",
            "w25fsd cls ",
            "w25fsd cnt ",
            "w25fsd all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the fifteen w25fsd arms + the fs/fd/dr/rn ledger
    /// parses + `w25fsd done` print unioned on top of the
    /// w25-fadvise union tip grew the union ELF two pages
    /// (first LOAD 139 -> 141). The armed literal binds the
    /// union re-measure: 168 PT_LOAD pages (141+16+11) =
    /// demand 185, band 3888..4073, ELF sha256 970c9dc8..f8b.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-fsync-dir",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1670): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("168 PT_LOAD pages (141+16+11) = demand 185"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fsync-dir",
            "fsync",
            "fdatasync",
            "O_DIRECTORY",
            "getdents64",
            "dirent",
            "EINVAL",
            "EBADF",
            "EROFS",
            "w25fsd all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fsync-dir",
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
        assert!(tracker.contains("| w25-fsync-dir |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fsync_dir\"",
            "\"| w25-fsync-dir |\"",
            "pub mod r_w25_fsync_dir;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fsync-dir/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fsync_dir.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fsync_dir;"));
        assert!(successor_admits("| w25-fsync-dir |"));
    }
}
