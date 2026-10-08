//! Lane `w25-fcntl-lock`: host pins for the guest's POSIX
//! advisory record-locking path proven end to end for the
//! first time. Evidence carried verbatim in
//! `kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved filesystem membership (w25-mount-fs
//! read-only mount + readdir/read), file write + cross-reset
//! persistence (w25-fileio-persist), and filesystem-namespace
//! rendezvous through S_IFIFO nodes (w25-fifo-pipe). The
//! advisory record-locking machinery -- fcntl F_SETLK
//! conflict (-EAGAIN, not blocking), F_GETLK reporting the
//! conflicting owner, F_SETLKW sleeping inside the kernel's
//! lock wait queue until the holder's F_UNLCK wakes it, the
//! kernel's split/merge of held ranges, and the OFD
//! (open-file-description) lock flavor whose ownership is
//! per-description (conflicts across fds in the SAME
//! process) with the honest l_pid=-1 owner report -- was
//! never exercised. This lane's persona (one static binary
//! packed as a standalone initramfs, -nostdlib, no busybox)
//! mounts `/dev/vda1` (the byte-deterministic authored ext2
//! image riding as the `disk.img` cpio member, staged into
//! the virtio_blk model's private frames) RW on /tmp, opens
//! `/tmp/w25lkf`, takes F_WRLCK [0,8), forks: the child's
//! own-fd F_SETLK on the same range returns -EAGAIN (locks
//! are not inherited), its F_GETLK names the parent as the
//! owner (l_pid=1), its F_SETLKW parks it state-S in
//! /proc/<pid>/stat until the parent's F_UNLCK releases it;
//! the child then splits its acquired [0,8) by unlocking
//! [3,5) (parent's three-probe F_GETLK reads hole F_UNLCK,
//! edges F_WRLCK len 3 owned by the child), re-locks the
//! hole (merge probe reads one [0,8) lock), and exits 7.
//! The OFD leg rides two fresh opens in the parent: an
//! F_OFD_SETLK on fd2 conflicts an F_OFD_SETLK on fd3
//! anyway (-EAGAIN across descriptions), fd3's F_OFD_GETLK
//! reports WRLCK with l_pid=-1, fd2's own probe reads
//! F_UNLCK (a description never conflicts with itself),
//! the idempotent re-set and the release return 0. Every
//! stage field is a recorded event -- a stubbed leg changes
//! a printed field or drops its mark, which the census
//! counts. The leg's `w25lk done` census counts the
//! nineteen stage markers (thirteen `w25lk` parent + six
//! `w25lc` child; the `w25lz` hush marks are uncounted).
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census growth demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-flock-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-flock-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-flock-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FCNTL_LOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fcntl-lock.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-11).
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
    /// present at tip: the nineteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25lk done` census print
    /// naming every counter -- printing after w25-fifo-pipe's
    /// own `w25fp done: ini=` line.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25lk_ini",
            "let mut w25lk_pw",
            "let mut w25lk_mnt",
            "let mut w25lk_opn",
            "let mut w25lk_lk1",
            "let mut w25lk_frk",
            "let mut w25lk_chk",
            "let mut w25lk_unl",
            "let mut w25lk_spl",
            "let mut w25lk_mrg",
            "let mut w25lk_ofd",
            "let mut w25lk_rep",
            "let mut w25lk_all",
            "let mut w25lc_cnf",
            "let mut w25lc_own",
            "let mut w25lc_lkw",
            "let mut w25lc_wkw",
            "let mut w25lc_spx",
            "let mut w25lc_mgx",
            "contains(\"w25lk init \")",
            "contains(\"w25lk pw \")",
            "contains(\"w25lk mnt \")",
            "contains(\"w25lk opn \")",
            "contains(\"w25lk lk1 \")",
            "contains(\"w25lk frk \")",
            "contains(\"w25lk chk \")",
            "contains(\"w25lk unl \")",
            "contains(\"w25lk spl \")",
            "contains(\"w25lk mrg \")",
            "contains(\"w25lk ofd \")",
            "contains(\"w25lk rep \")",
            "contains(\"w25lk all \")",
            "contains(\"w25lc cnf \")",
            "contains(\"w25lc own \")",
            "contains(\"w25lc lkw\")",
            "contains(\"w25lc wkw \")",
            "contains(\"w25lc spx \")",
            "contains(\"w25lc mgx \")",
            "w25lk done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nineteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25lk_ini += 1",
            "w25lk_pw += 1",
            "w25lk_mnt += 1",
            "w25lk_opn += 1",
            "w25lk_lk1 += 1",
            "w25lk_frk += 1",
            "w25lk_chk += 1",
            "w25lk_unl += 1",
            "w25lk_spl += 1",
            "w25lk_mrg += 1",
            "w25lk_ofd += 1",
            "w25lk_rep += 1",
            "w25lk_all += 1",
            "w25lc_cnf += 1",
            "w25lc_own += 1",
            "w25lc_lkw += 1",
            "w25lc_wkw += 1",
            "w25lc_spx += 1",
            "w25lc_mgx += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `mnt fail`/`opn fail`
        // line can never count as its stage.
        for fail in ["pw fail", "mnt fail", "opn fail", "lk1 fail", "frk fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // This lane's census prints strictly after the
        // w25-fifo-pipe `w25fp done: ini=` line.
        let fifo = leg.find("w25fp done: ini=").unwrap();
        let mine = leg.find("w25lk done: ini=").unwrap();
        assert!(fifo < mine, "fcntl census must print after fifo's");
    }

    /// The persona carries the record-lock chain the evidence
    /// flows through: RW ext2 mount -> lock-file open ->
    /// parent F_WRLCK [0,8) -> fork -> child -EAGAIN conflict
    /// -> child F_GETLK owner report -> child F_SETLKW sleep
    /// (S-state sample) -> parent F_UNLCK wake -> child split
    /// of the woken lock -> three-probe witness -> child hole
    /// re-lock -> merge probe -> OFD two-description verdict
    /// -> wait4 exit-7 reap -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
            "w25_open(\"/tmp/w25lkf\", O_RDWR | W25_O_CREAT | W25_O_TRUNC,",
            "w25_fork()",
            "W25_F_SETLKW",
            "w25_fcntl((int)fd, W25_F_SETLK, &fl)",
            "w25_fcntl((int)fd, W25_F_SETLKW, &fl)",
            "w25_fcntl((int)fd2, W25_F_OFD_SETLK, &fl)",
            "w25_fcntl((int)fd3, W25_F_OFD_SETLK, &fl)",
            "lk_getlk((int)ofd, W25_F_GETLK, 0, 8",
            "lk_getlk((int)fd3, W25_F_OFD_GETLK, 16, 8",
            "rc == -W25_EAGAIN",
            "pid == 1",
            "s2 == -W25_EAGAIN",
            "gp == -1",
            "gv == W25_F_UNLCK",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(7)",
            "w25lk init pid=",
            "w25lk pw tries=",
            "w25lk mnt rc=",
            "w25lk opn fd=",
            "w25lk lk1 rc=",
            "w25lk frk rc=",
            "w25lk chk st=",
            "w25lk unl rc=",
            "w25lk spl mt=",
            "w25lk mrg typ=",
            "w25lk ofd s1=",
            "w25lk rep rc=",
            "w25lk all pw=",
            "w25lc cnf rc=",
            "w25lc own typ=",
            "w25lc lkw",
            "w25lc wkw rc=",
            "w25lc spx rc=",
            "w25lc mgx rc=",
        ] {
            assert!(init.contains(needle), "w25-flock-init.c missing {needle}");
        }
        // The pipe go/ack serializer gates every child
        // emission behind a parent block -- the byte-interleave
        // class the fifo lane's `w2r`-behind-`pol` lesson named;
        // this lane's `wkw` rides a go byte queued behind the
        // parent's `unl` emission for the same reason.
        for needle in ["w25_pipe(go)", "w25_pipe(ack)", "lk_proc_state"] {
            assert!(
                init.contains(needle),
                "serializer machinery missing {needle}"
            );
        }
        // The door carries the fcntl record-locking syscalls
        // verbatim: fcntl nr 72, the POSIX + OFD command codes,
        // the l_type constants, the 32-byte struct flock.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_fcntl 72",
            "W25_F_GETLK      5",
            "W25_F_SETLK      6",
            "W25_F_SETLKW     7",
            "W25_F_OFD_GETLK  36",
            "W25_F_OFD_SETLK  37",
            "W25_F_OFD_SETLKW 38",
            "W25_F_WRLCK 1",
            "W25_F_UNLCK 2",
            "W25_EAGAIN 11",
        ] {
            assert!(uart.contains(needle), "w25-flock-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-flock-init.c", "-nostdlib", "disk.img", "mke2fs"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: POSIX advisory record-locking e2e -- parent
    /// F_WRLCK [0,8) on a real ext2 file; the child's
    /// not-inherited F_SETLK on the same range returning
    /// -EAGAIN; the child's F_GETLK reporting the parent as
    /// owner (typ=WRLCK ls=0 ll=8 pid=1); the child's
    /// F_SETLKW sampled state-S inside the lock wait and
    /// woken by the parent's F_UNLCK; the kernel split of the
    /// child's [0,8) on F_UNLCK [3,5) (hole F_UNLCK, edges
    /// WRLCK len 3, owner = child pid) and the re-merge
    /// (one [0,8) WRLCK owner = child); the OFD verdict
    /// (cross-description -EAGAIN in the same process,
    /// l_pid=-1 owner report, self-probe F_UNLCK, idempotent
    /// re-set + release) -- then the exit-7 reap, the
    /// aggregate, and the census, with the wire order
    /// asserted.
    #[test]
    fn carrier_log_fcntl_lock_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25lk init pid=1 ppid=0",
            "w25lk pw tries=",
            "w25lk mnt rc=0 dev=vda1 fstype=ext4",
            "w25lk opn fd=",
            "w25lk lk1 rc=0",
            "w25lk frk rc=",
            "w25lc cnf rc=-11 ok=1",
            "w25lc own typ=1 ls=0 ll=8 pid=1 ok=1",
            "w25lc lkw",
            "w25lk chk st=S",
            "w25lk unl rc=0",
            "w25lc wkw rc=0 ok=1",
            "w25lc spx rc=0 ok=1",
            "w25lk spl mt=",
            "w25lc mgx rc=0 ok=1",
            "w25lk mrg typ=1 ls=0 ll=8",
            "w25lk ofd s1=0 s2=-11",
            "w25lk rep rc=",
            "w25lk all pw=",
            "w25lk done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The child's owner pid is the parent's (init's pid 1)
        // on `own`; on `spl`/`mrg` the owner fields name the
        // child (the pid the `frk` mark recorded).
        let frk = log
            .lines()
            .find(|l| l.contains("w25lk frk rc="))
            .unwrap_or("");
        let child = field(frk, "child=");
        assert!(child > 1, "frk mark has no child pid");
        let spl = log
            .lines()
            .find(|l| l.contains("w25lk spl mt="))
            .unwrap_or("");
        assert_eq!(sfield(spl, "mt="), 2, "split hole != F_UNLCK");
        assert_eq!(sfield(spl, "lt="), 1, "low edge != F_WRLCK");
        assert_eq!(sfield(spl, "ls="), 0, "low edge start != 0");
        assert_eq!(sfield(spl, "ll="), 3, "low edge len != 3");
        assert_eq!(field(spl, "lp="), child, "low edge owner != child");
        assert_eq!(sfield(spl, "ht="), 1, "high edge != F_WRLCK");
        assert_eq!(sfield(spl, "hs="), 5, "high edge start != 5");
        assert_eq!(sfield(spl, "hl="), 3, "high edge len != 3");
        assert_eq!(field(spl, "hp="), child, "high edge owner != child");
        assert_eq!(field(spl, "ok="), 1, "spl verdict != 1");
        let mrg = log
            .lines()
            .find(|l| l.contains("w25lk mrg typ="))
            .unwrap_or("");
        assert_eq!(sfield(mrg, "typ="), 1, "merged != F_WRLCK");
        assert_eq!(sfield(mrg, "ls="), 0, "merged start != 0");
        assert_eq!(sfield(mrg, "ll="), 8, "merged len != 8");
        assert_eq!(field(mrg, "pid="), child, "merged owner != child");
        let ofd = log
            .lines()
            .find(|l| l.contains("w25lk ofd s1="))
            .unwrap_or("");
        assert_eq!(sfield(ofd, "s1="), 0, "OFD set != 0");
        assert_eq!(sfield(ofd, "s2="), -11, "cross-description != -EAGAIN");
        assert_eq!(sfield(ofd, "gt="), 1, "OFD getlk typ != WRLCK");
        assert_eq!(sfield(ofd, "gp="), -1, "OFD owner != -1");
        assert_eq!(sfield(ofd, "gv="), 2, "self probe != F_UNLCK");
        assert_eq!(sfield(ofd, "s3="), 0, "OFD re-set != 0");
        assert_eq!(sfield(ofd, "ux="), 0, "OFD unlock != 0");
        assert_eq!(field(ofd, "ok="), 1, "ofd verdict != 1");
        let chk = log
            .lines()
            .find(|l| l.contains("w25lk chk st="))
            .unwrap_or("");
        assert!(chk.contains("st=S"), "child not S-blocked in F_SETLKW");
        let rep = log
            .lines()
            .find(|l| l.contains("w25lk rep rc="))
            .unwrap_or("");
        assert_eq!(field(rep, "xst="), 7, "child exit != 7");
        // Wire order IS the causal proof:
        // init < pw < mnt < opn < lk1 < frk < cnf < own < lkw <
        // chk < unl < wkw < spx < spl < mgx < mrg < ofd < rep <
        // all < census. (`wkw` rides a go byte queued behind
        // `unl` -- the child's wake report emits only after the
        // unlock mark flushed; `spl`/`mrg` probes follow the
        // child's `spx`/`mgx` marks whose acks release them.)
        let ini = log.find("w25lk init pid=").unwrap();
        let pw = log.find("w25lk pw tries=").unwrap();
        let mnt = log.find("w25lk mnt rc=").unwrap();
        let opn = log.find("w25lk opn fd=").unwrap();
        let lk1 = log.find("w25lk lk1 rc=").unwrap();
        let frkp = log.find("w25lk frk rc=").unwrap();
        let cnf = log.find("w25lc cnf rc=").unwrap();
        let own = log.find("w25lc own typ=").unwrap();
        let lkw = log.find("w25lc lkw").unwrap();
        let chkp = log.find("w25lk chk st=").unwrap();
        let unl = log.find("w25lk unl rc=").unwrap();
        let wkw = log.find("w25lc wkw rc=").unwrap();
        let spx = log.find("w25lc spx rc=").unwrap();
        let splp = log.find("w25lk spl mt=").unwrap();
        let mgx = log.find("w25lc mgx rc=").unwrap();
        let mrgp = log.find("w25lk mrg typ=").unwrap();
        let ofdp = log.find("w25lk ofd s1=").unwrap();
        let rep2 = log.find("w25lk rep rc=").unwrap();
        let all = log.find("w25lk all pw=").unwrap();
        let cen = log.find("w25lk done: ini=").unwrap();
        assert!(
            ini < pw
                && pw < mnt
                && mnt < opn
                && opn < lk1
                && lk1 < frkp
                && frkp < cnf
                && cnf < own
                && own < lkw
                && lkw < chkp
                && chkp < unl
                && unl < wkw
                && wkw < spx
                && spx < splp
                && splp < mgx
                && mgx < mrgp
                && mrgp < ofdp
                && ofdp < rep2
                && rep2 < all
                && all < cen,
            "fcntl-lock chain wire order wrong"
        );
    }

    /// The `w25lk done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on each side -- with the raw log's own marker
    /// counts agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25lk done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "pw=", "mnt=", "opn=", "lk1=", "frk=", "chk=", "unl=", "spl=", "mrg=", "ofd=",
            "rep=", "all=", "cnf=", "own=", "lkw=", "wkw=", "spx=", "mgx=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage per side.
        assert_eq!(find(&log, "w25lk init "), 1);
        assert_eq!(find(&log, "w25lk pw "), 1);
        assert_eq!(find(&log, "w25lk mnt "), 1);
        assert_eq!(find(&log, "w25lk opn "), 1);
        assert_eq!(find(&log, "w25lk lk1 "), 1);
        assert_eq!(find(&log, "w25lk frk "), 1);
        assert_eq!(find(&log, "w25lk chk "), 1);
        assert_eq!(find(&log, "w25lk unl "), 1);
        assert_eq!(find(&log, "w25lk spl "), 1);
        assert_eq!(find(&log, "w25lk mrg "), 1);
        assert_eq!(find(&log, "w25lk ofd "), 1);
        assert_eq!(find(&log, "w25lk rep "), 1);
        assert_eq!(find(&log, "w25lk all "), 1);
        assert_eq!(find(&log, "w25lc cnf "), 1);
        assert_eq!(find(&log, "w25lc own "), 1);
        assert_eq!(find(&log, "w25lc lkw"), 1);
        assert_eq!(find(&log, "w25lc wkw "), 1);
        assert_eq!(find(&log, "w25lc spx "), 1);
        assert_eq!(find(&log, "w25lc mgx "), 1);
    }

    /// The stage_span re-aim this lane's census growth
    /// demanded: re-measured on the FEATURED union ELF
    /// (readelf per-segment page-span + 16 stack + DDENV,
    /// feature w22-virtio-console on) -- the numbers live in
    /// the loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */
            "Re-aim (w25-fcntl-lock union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)", /* Re-aim (integrator): inotify union */
            "demand 153",                    /* Re-aim (integrator): inotify union */
            "3840..4096",                    /* Re-aim (integrator): inotify union */
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1666): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fcntl-lock",
            "F_SETLK",
            "F_SETLKW",
            "F_GETLK",
            "F_OFD_SETLK",
            "EAGAIN",
            "F_UNLCK",
            "w25lk all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fcntl-lock",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fcntl-lock |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fcntl_lock\"",
            "\"| w25-fcntl-lock |\"",
            "pub mod r_w25_fcntl_lock;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fcntl-lock/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fcntl_lock;"));
        assert!(successor_admits("| w25-fcntl-lock |"));
    }
}
