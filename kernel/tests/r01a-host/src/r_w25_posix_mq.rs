//! Lane `w25-posix-mq`: host pins for the guest's POSIX
//! message-queue path proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved kernel-object fd notification
//! (w25-fd-notify: timerfd/eventfd/signalfd) and the raw signal
//! path (w25-signal-delivery) -- no IPC namespace with named,
//! sized, PRIORITIZED messages was ever exercised. This lane's
//! persona (one static binary packed as a standalone initramfs,
//! -nostdlib, no busybox, NO disk.img -- mqueue is a pure IPC
//! namespace) opens `w25mq` O_RDWR|O_CREAT|O_EXCL|O_NONBLOCK
//! (maxmsg=4, msgsize=64), opens the SAME name again as the
//! blocking description, reads the attrs back with
//! mq_getsetattr, takes the empty-queue -EAGAIN, sends at prios
//! 5/30/0, fills 4/4 at prio 7 and takes the full-queue -EAGAIN
//! on the fifth send, drains in PRIORITY order 30,7,5,0, arms
//! mq_notify's one-shot SIGEV_SIGNAL on SIGUSR1 (si_signo=10,
//! si_code=SI_MESGQ=-3; the second send does NOT refire -- the
//! registration is consumed -- and a re-arm fires again),
//! blocks on a real ~300ms absolute CLOCK_REALTIME deadline for
//! -ETIMEDOUT measured on CLOCK_MONOTONIC, forks (the child
//! receives the pre-fork message on the inherited nonblock mqd
//! and replies on the inherited blocking mqd -- mqd inheritance
//! both directions), reaps exit 7, and unlinks the name under
//! live descriptors (a no-create mq_open after -> -ENOENT).
//! Every stage field is a recorded event -- a stubbed leg
//! changes a printed field or drops its mark, which the census
//! counts. The leg's new `w25mq done` census counts the twelve
//! stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census page demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mq-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mq-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_MQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-mq.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-11 / rc=-110 / nx=-2).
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
    /// present at tip: the twelve per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, the `opn fail`
    /// exclusion on the only abort-capable stage riding both
    /// sites, and the `w25mq done` census print naming every
    /// counter -- printing strictly after w25-inotify's own
    /// `w25in done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mq_ini",
            "let mut w25mq_opn",
            "let mut w25mq_att",
            "let mut w25mq_ega",
            "let mut w25mq_snd",
            "let mut w25mq_ful",
            "let mut w25mq_rcv",
            "let mut w25mq_nfy",
            "let mut w25mq_tmo",
            "let mut w25mq_inh",
            "let mut w25mq_unl",
            "let mut w25mq_all",
            "contains(\"w25mq init \")",
            "contains(\"w25mq opn \")",
            "contains(\"w25mq att \")",
            "contains(\"w25mq ega \")",
            "contains(\"w25mq snd \")",
            "contains(\"w25mq ful \")",
            "contains(\"w25mq rcv \")",
            "contains(\"w25mq nfy \")",
            "contains(\"w25mq tmo \")",
            "contains(\"w25mq inh \")",
            "contains(\"w25mq unl \")",
            "contains(\"w25mq all \")",
            "w25mq done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twelve scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25mq_ini += 1",
            "w25mq_opn += 1",
            "w25mq_att += 1",
            "w25mq_ega += 1",
            "w25mq_snd += 1",
            "w25mq_ful += 1",
            "w25mq_rcv += 1",
            "w25mq_nfy += 1",
            "w25mq_tmo += 1",
            "w25mq_inh += 1",
            "w25mq_unl += 1",
            "w25mq_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The `opn fail` exclusion rides both counting arms --
        // an abort mark can never count as its stage.
        assert!(
            leg.matches("contains(\"opn fail\")").count() >= 2,
            "opn fail exclusion missing a site"
        );
        // This lane's census prints strictly after
        // w25-inotify's `w25in done: ini=` line.
        let ino = leg.find("w25in done: ini=").unwrap();
        let mine = leg.find("w25mq done: ini=").unwrap();
        assert!(ino < mine, "posix-mq census must print after inotify's");
    }

    /// The persona carries the mq chain the evidence flows
    /// through: O_EXCL open + the blocking second description ->
    /// getattr read-back -> empty -EAGAIN -> three sends -> the
    /// fill + the full -EAGAIN -> the priority-order drain ->
    /// notify once/consumed/re-arm -> the real timeout -> fork
    /// inheritance -> unlink -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mq_unlink(\"w25mq\")",
            "w25_mq_open(\"w25mq\",",
            "O_RDWR | W25_O_CREAT | W25_O_EXCL | O_NONBLOCK",
            "w25_mq_open(\"w25mq\", O_RDWR, 0, 0)",
            "attr.mq_maxmsg = 4",
            "attr.mq_msgsize = 64",
            "w25_mq_getsetattr((int)mqd1, 0, &oattr)",
            "r == -W25_EAGAIN",
            "w25_mq_timedsend((int)mqd1, \"a\", 1, 5, 0)",
            "w25_mq_timedsend((int)mqd1, \"b\", 1, 30, 0)",
            "w25_mq_timedsend((int)mqd1, \"c\", 1, 0, 0)",
            "w25_mq_timedsend((int)mqd1, \"d\", 1, 7, 0)",
            "w25_mq_timedsend((int)mqd1, \"e\", 1, 9, 0)",
            "s5 == -W25_EAGAIN",
            "ok_rcv = p0 == 30 && p1 == 7 && p2 == 5 && p3 == 0",
            "w25_rt_sigaction(W25_SIGUSR1, act, 0)",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25_mq_notify((int)mqd1, &sev)",
            "f1 == 1 && f2 == 1 && f3 == 2",
            "w25mq_sig_code == W25_SI_MESGQ",
            "w25_clock_gettime(W25_CLOCK_REALTIME, &tmo)",
            "w25_mq_timedreceive((int)mqd2, rb, sizeof(rb), &prio, &tmo)",
            "r == -W25_ETIMEDOUT",
            "pid = w25_fork()",
            "w25_wait4(pid, &ws, 0)",
            "w25_exit_group(7)",
            "nx == -W25_ENOENT",
            "w25mq init pid=",
            "w25mq opn a=",
            "w25mq att rc=",
            "w25mq ega rc=",
            "w25mq snd r0=",
            "w25mq ful s4=",
            "w25mq rcv p0=",
            "w25mq nfy rc=",
            "w25mq tmo rc=",
            "w25mq inh frk=",
            "w25mq unl u=",
            "w25mq all opn=",
        ] {
            assert!(init.contains(needle), "w25-mq-init.c missing {needle}");
        }
        // The door carries the mq syscalls verbatim:
        // open/unlink/timedsend/timedreceive/notify/getsetattr
        // plus clock_gettime + rt_sigaction, the O_CREAT/O_EXCL
        // bits, the errno set, SIGEV_SIGNAL + SI_MESGQ, and the
        // packed attr/sigevent layouts.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigreturn   15",
            "W25_SYS_clock_gettime  228",
            "W25_SYS_mq_open        240",
            "W25_SYS_mq_unlink      241",
            "W25_SYS_mq_timedsend   242",
            "W25_SYS_mq_timedreceive 243",
            "W25_SYS_mq_notify      244",
            "W25_SYS_mq_getsetattr  245",
            "W25_O_CREAT      00000100",
            "W25_O_EXCL       00000200",
            "W25_EAGAIN       11",
            "W25_ENOENT       2",
            "W25_ETIMEDOUT    110",
            "W25_CLOCK_REALTIME  0",
            "W25_CLOCK_MONOTONIC 1",
            "W25_SIGEV_SIGNAL 0",
            "W25_SIGUSR1      10",
            "W25_SI_MESGQ     (-3)",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "struct w25_mq_attr {",
            "struct w25_sigevent {",
        ] {
            assert!(uart.contains(needle), "w25-mq-uart.h missing {needle}");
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
        for needle in ["w25-mq-init.c", "-nostdlib", "newc"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: posix-mq e2e -- the O_EXCL queue mint + the
    /// second (blocking) description on the same name, the
    /// getattr read-back, both -EAGAIN edges, the priority-order
    /// drain, mq_notify once/consumed/re-arm, the real
    /// -ETIMEDOUT window, mqd inheritance across fork, unlink +
    /// -ENOENT, the aggregate, the census, and the wire order.
    #[test]
    fn carrier_log_posix_mq_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mq init pid=1 ppid=0",
            "w25mq opn a=",
            " mx=4 ms=64",
            "w25mq att rc=0",
            " cur=0 ok=1",
            "w25mq ega rc=-11 ok=1",
            "w25mq snd r0=0 r1=0 r2=0 ok=1",
            "w25mq ful s4=0 s5=-11 ok=1",
            "w25mq rcv p0=30 p1=7 p2=5 p3=0 ok=1",
            "w25mq nfy rc=0 sg=10 cd=-3 f1=1 f2=1 f3=2 ok=1",
            "w25mq tmo rc=-110",
            "w25mq inh frk=",
            " xst=7 rp=9 cp=K7 ok=1",
            "w25mq unl u=0 nx=-2 ok=1",
            "w25mq all opn=1 att=1 ega=1 snd=1 ful=1 rcv=1 nfy=1 tmo=1 inh=1 unl=1 ok=1",
            "w25mq done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The field read-outs: both descriptions bound (a/b
        // nonnegative mqds), attrs report the creation shape,
        // the timeout's measured window lands inside its
        // [150,5000)ms bound, the fork child reaped 7 and its
        // reply carried prio 9.
        let opn = log
            .lines()
            .find(|l| l.contains("w25mq opn a="))
            .unwrap_or("");
        assert!(sfield(opn, "a=") >= 0, "mqd1 negative");
        assert!(sfield(opn, " b=") >= 0, "mqd2 negative");
        let tmo = log
            .lines()
            .find(|l| l.contains("w25mq tmo rc="))
            .unwrap_or("");
        assert_eq!(sfield(tmo, "rc="), -110, "timedreceive != -ETIMEDOUT");
        let ms = field(tmo, "ms=");
        assert!(ms >= 150 && ms < 5000, "timeout window {ms} out of bounds");
        let all = log
            .lines()
            .find(|l| l.contains("w25mq all opn="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "aggregate verdict != 1");
        // Wire order IS the causal proof -- single-process
        // persona (the fork child emits nothing), every mark
        // emitted in call order:
        // init < opn < att < ega < snd < ful < rcv < nfy
        //   < tmo < inh < unl < all < census.
        let ini = log.find("w25mq init pid=").unwrap();
        let op = log.find("w25mq opn a=").unwrap();
        let att = log.find("w25mq att rc=").unwrap();
        let ega = log.find("w25mq ega rc=").unwrap();
        let snd = log.find("w25mq snd r0=").unwrap();
        let ful = log.find("w25mq ful s4=").unwrap();
        let rcv = log.find("w25mq rcv p0=").unwrap();
        let nfy = log.find("w25mq nfy rc=").unwrap();
        let tmo2 = log.find("w25mq tmo rc=").unwrap();
        let inh = log.find("w25mq inh frk=").unwrap();
        let unl = log.find("w25mq unl u=").unwrap();
        let allp = log.find("w25mq all opn=").unwrap();
        let cen = log.find("w25mq done: ini=").unwrap();
        assert!(
            ini < op
                && op < att
                && att < ega
                && ega < snd
                && snd < ful
                && ful < rcv
                && rcv < nfy
                && nfy < tmo2
                && tmo2 < inh
                && inh < unl
                && unl < allp
                && allp < cen,
            "posix-mq chain wire order wrong"
        );
    }

    /// The `w25mq done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mq done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "opn=", "att=", "ega=", "snd=", "ful=", "rcv=", "nfy=", "tmo=", "inh=", "unl=",
            "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25mq init "), 1);
        assert_eq!(find(&log, "w25mq opn "), 1);
        assert_eq!(find(&log, "w25mq att "), 1);
        assert_eq!(find(&log, "w25mq ega "), 1);
        assert_eq!(find(&log, "w25mq snd "), 1);
        assert_eq!(find(&log, "w25mq ful "), 1);
        assert_eq!(find(&log, "w25mq rcv "), 1);
        assert_eq!(find(&log, "w25mq nfy "), 1);
        assert_eq!(find(&log, "w25mq tmo "), 1);
        assert_eq!(find(&log, "w25mq inh "), 1);
        assert_eq!(find(&log, "w25mq unl "), 1);
        assert_eq!(find(&log, "w25mq all "), 1);
    }

    /// The stage_span re-aim this lane's census page demanded:
    /// re-measured on the FEATURED union ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on) -- the numbers live in the
    /// loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-posix-mq union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1689): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-posix-mq",
            "mq_open",
            "mq_timedsend",
            "mq_timedreceive",
            "mq_notify",
            "mq_getsetattr",
            "mq_unlink",
            "EAGAIN",
            "ETIMEDOUT",
            "SI_MESGQ",
            "w25mq all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-posix-mq",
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
        let ledger = read_anchor(TRACKER);
        assert!(ledger.contains("| w25-posix-mq |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_posix_mq\"",
            "\"| w25-posix-mq |\"",
            "pub mod r_w25_posix_mq;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-posix-mq/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_posix_mq.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_posix_mq;"));
        assert!(successor_admits("| w25-posix-mq |"));
    }
}
