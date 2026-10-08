//! Lane `w25-fd-notify`: host pins for the guest's
//! fd-notification family proven end to end for the first
//! time as a dedicated persona path. Evidence carried
//! verbatim in
//! `kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the raw signal path (w25-signal-delivery:
//! rt_sigaction + pending-delivery + rt_sigreturn) and
//! guest-time waits; the guest's fd-notification syscalls --
//! timerfd expiry delivered as fd readability (poll posts
//! POLLIN only when the guest kernel's timer wheel fires off
//! the real LAPIC tick; the expiry count read back as the
//! fd's 8-byte payload; a periodic re-arm accumulating
//! multiple expirations over a nanosleep), eventfd as both an
//! accumulating counter and an EFD_SEMAPHORE counting
//! semaphore, and signalfd carrying a blocked SIGUSR1's
//! signalfd_siginfo record via fd read -- were never
//! exercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox) runs
//! `timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC) ->
//! timerfd_settime 30ms one-shot -> a fresh 500ms one-shot
//! re-armed adjacent to poll(5000ms) on the fd (the 30ms arm
//! expired inside the emit gap between the marks; ela=2287
//! measured the 500ms arm) ->
//! read the expiry u64 -> timerfd_settime 20ms periodic +
//! nanosleep 55ms + read exp>=2 -> eventfd2(NONBLOCK) -> two
//! writes (5+7) -> one read returning 12 + a drained -EAGAIN
//! -> eventfd2(EFD_SEMAPHORE|NONBLOCK) -> write 3 -> three
//! reads returning 1 each + -EAGAIN -> rt_sigprocmask
//! SIG_BLOCK USR1 -> rt_sigaction SA_SIGINFO|SA_RESTORER (the
//! never-run handler pid 1's SIGNAL_UNKILLABLE drop of a
//! SIG_DFL signal demands for the signal to stay queueable)
//! -> signalfd4(NONBLOCK) over the mask -> kill(self, USR1)
//! -> one 128-byte signalfd_siginfo read (ssi_signo=10,
//! ssi_code=SI_USER, ssi_pid=self) -> second read -EAGAIN`.
//! Every stage field is a recorded event: the fds, the poll
//! rc/events/elapsed, the byte counts, the u64 counter
//! read-outs, the siginfo decode, the drain rcs, and the
//! handler's own delivery latch -- a stubbed leg changes a
//! printed field or drops its mark, which the census counts.
//! The leg's new `w25fd done` census counts the sixteen
//! stage markers (dlv is the handler emit, expected 0 -- the
//! fd, not a handler frame, carried the signal).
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
    const INIT_C: &str = "tools/linux-guest/src/w25-fd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FD_NOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fd-notify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the drain-rc fields are
    /// negative errno values like dr=-11).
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
    /// present at tip: the sixteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25fd done` census print
    /// naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fd_tcr",
            "let mut w25fd_tst",
            "let mut w25fd_pol",
            "let mut w25fd_twt",
            "let mut w25fd_tpr",
            "let mut w25fd_efd",
            "let mut w25fd_acc",
            "let mut w25fd_sem",
            "let mut w25fd_sct",
            "let mut w25fd_sbk",
            "let mut w25fd_ins",
            "let mut w25fd_sfd",
            "let mut w25fd_kil",
            "let mut w25fd_srd",
            "let mut w25fd_sdr",
            "let mut w25fd_dlv",
            "contains(\"w25fd tcr \")",
            "contains(\"w25fd tst \")",
            "contains(\"w25fd pol \")",
            "contains(\"w25fd twt \")",
            "contains(\"w25fd tpr \")",
            "contains(\"w25fd efd \")",
            "contains(\"w25fd acc \")",
            "contains(\"w25fd sem \")",
            "contains(\"w25fd sct \")",
            "contains(\"w25fd sbk \")",
            "contains(\"w25fd ins \")",
            "contains(\"w25fd sfd \")",
            "contains(\"w25fd kil \")",
            "contains(\"w25fd srd \")",
            "contains(\"w25fd sdr \")",
            "contains(\"w25fd dlv \")",
            "w25fd done: tcr=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fd_tcr += 1",
            "w25fd_tst += 1",
            "w25fd_pol += 1",
            "w25fd_twt += 1",
            "w25fd_tpr += 1",
            "w25fd_efd += 1",
            "w25fd_acc += 1",
            "w25fd_sem += 1",
            "w25fd_sct += 1",
            "w25fd_sbk += 1",
            "w25fd_ins += 1",
            "w25fd_sfd += 1",
            "w25fd_kil += 1",
            "w25fd_srd += 1",
            "w25fd_sdr += 1",
            "w25fd_dlv += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `tcr fail`/`kil fail`
        // line can never count as its stage.
        for fail in [
            "tcr fail", "tst fail", "efd fail", "sem fail", "sbk fail", "ins fail", "sfd fail",
            "kil fail",
        ] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the fd-notification chain the
    /// evidence flows through: timerfd_create + arm + poll +
    /// expiry read + periodic re-arm; eventfd accumulate +
    /// semaphore; sigprocmask block + real handler install +
    /// signalfd + kill + siginfo read + drain.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_timerfd_create(W25_CLOCK_MONOTONIC",
            "W25_TFD_NONBLOCK | W25_TFD_CLOEXEC",
            "w25_timerfd_settime((int)tfd",
            "w25_poll(&pfd, 1, 5000)",
            "w25_clock_gettime(W25_CLOCK_MONOTONIC",
            "w25_read((int)tfd, (char *)u8b, 8)",
            "w25_nanosleep(0, 55000000)",
            "w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC)",
            "w25_eventfd2(0, W25_EFD_SEMAPHORE | W25_EFD_NONBLOCK",
            "w25_write((int)efd, (const char *)&u64v, 8)",
            "w25_rt_sigprocmask(W25_SIG_BLOCK, &mask",
            "w25_rt_sigaction(W25_SIGUSR1, act,",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25fd_restorer",
            "w25_signalfd4(-1, &mask",
            "w25_kill(w25_getpid(), W25_SIGUSR1)",
            "w25_read((int)sfd, (char *)sbuf, sizeof(sbuf))",
            "w25fd tcr fd=",
            "w25fd tst rc=",
            "w25fd pol rc=",
            "w25fd twt n=",
            "w25fd tpr exp=",
            "w25fd efd fd=",
            "w25fd acc v=",
            "w25fd sem fd=",
            "w25fd sct r1=",
            "w25fd sbk rc=",
            "w25fd ins rc=",
            "w25fd sfd fd=",
            "w25fd kil rc=",
            "w25fd srd n=",
            "w25fd sdr rc=",
            "w25fd all tcr=",
        ] {
            assert!(init.contains(needle), "w25-fd-init.c missing {needle}");
        }
        // The siginfo decode reads the kernel-written record
        // in-context: ssi_signo @0, ssi_code @8, ssi_pid @12 of
        // the 128-byte signalfd_siginfo.
        for needle in ["si32[0]", "si32[2]", "si32[3]", "n == 128"] {
            assert!(init.contains(needle), "siginfo decode missing {needle}");
        }
        // The handler installs but must never run: pid 1 is
        // SIGNAL_UNKILLABLE so a SIG_DFL signal is dropped at
        // send; the install keeps USR1 queueable, the block
        // keeps it pending, and the fd-side dequeue removes it
        // -- the dlv latch stays 0.
        for needle in ["w25fd_handler", "w25fd_dlv_hit"] {
            assert!(init.contains(needle), "handler machinery missing {needle}");
        }
        // The door carries the fd-notification syscalls
        // verbatim: the timerfd trio, eventfd2, signalfd4,
        // poll, the rt_* signal calls, kill, clock_gettime.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_poll             7",
            "W25_SYS_rt_sigaction     13",
            "W25_SYS_rt_sigprocmask   14",
            "W25_SYS_kill             62",
            "W25_SYS_clock_gettime    228",
            "W25_SYS_timerfd_create   283",
            "W25_SYS_timerfd_settime  286",
            "W25_SYS_timerfd_gettime  287",
            "W25_SYS_signalfd4        289",
            "W25_SYS_eventfd2         290",
            "W25_CLOCK_MONOTONIC 1",
            "W25_POLLIN          0x0001",
            "W25_EFD_SEMAPHORE 1",
            "W25_EAGAIN 11",
            "W25_SIG_BLOCK 0",
            "W25_SIGUSR1   10",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
        ] {
            assert!(uart.contains(needle), "w25-fd-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-fd-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: timerfd expiry delivered as fd readability
    /// off the real guest tick (poll POLLIN + elapsed + the
    /// u64 expiry count read back; the periodic re-arm
    /// accumulating >= 2 over a guest-time sleep), the
    /// eventfd counter in both modes (5+7 -> 12 -> -EAGAIN;
    /// semaphore three reads of 1 -> -EAGAIN), and signalfd
    /// carrying blocked SIGUSR1's siginfo on the fd (128-byte
    /// record, signo 10, SI_USER, sender pid) with the drain
    /// -EAGAIN -- the handler's dlv mark never emitted --
    /// the aggregate and the census, with the wire order
    /// asserted (poll precedes the expiry read, block precedes
    /// signalfd precedes kill precedes the siginfo read).
    #[test]
    fn carrier_log_fd_notify_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fd init pid=1 ppid=0",
            "w25fd tcr fd=",
            "w25fd tst rc=1",
            "w25fd pol rc=1 ev=1 ela=",
            "w25fd twt n=8 exp=",
            "w25fd tpr exp=",
            "w25fd efd fd=",
            "w25fd acc v=12 dr=-11 ok=1",
            "w25fd sem fd=",
            "w25fd sct r1=1 r2=1 r3=1 dr=-11 ok=1",
            "w25fd sbk rc=1",
            "w25fd ins rc=1",
            "w25fd sfd fd=",
            "w25fd kil rc=1",
            "w25fd srd n=128 sig=10 pid=1 code=0 ok=1",
            "w25fd sdr rc=-11 ok=1",
            "w25fd all tcr=1 tst=1 pol=1 twt=1 tpr=1 efd=1 acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 srd=1 sdr=1 dlv=0 ok=1",
            "w25fd done: tcr=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The timerfd leg is guest-time-honest: poll posted
        // POLLIN with a real elapsed wait (>= 1ms on
        // CLOCK_MONOTONIC around the call -- the guest's own
        // timer wheel, not a fabricated readable), and the
        // read returned the 8-byte expiry count >= 1.
        let pol = log
            .lines()
            .find(|l| l.contains("w25fd pol rc="))
            .unwrap_or("");
        assert_eq!(field(pol, "rc="), 1, "poll rc != 1");
        assert_eq!(field(pol, "ev="), 1, "poll revents lacks POLLIN");
        assert!(field(pol, "ela=") >= 1, "poll elapsed 0ms");
        assert!(pol.contains(" ok=1"), "pol verdict not ok");
        let twt = log
            .lines()
            .find(|l| l.contains("w25fd twt n="))
            .unwrap_or("");
        assert_eq!(field(twt, "n="), 8, "expiry read != 8 bytes");
        assert!(field(twt, "exp=") >= 1, "expiry count 0");
        let tpr = log
            .lines()
            .find(|l| l.contains("w25fd tpr exp="))
            .unwrap_or("");
        assert!(field(tpr, "exp=") >= 2, "periodic count < 2");
        // The signalfd record is kernel-written data flow, not
        // claim: 128 bytes, ssi_signo=SIGUSR1, ssi_code=SI_USER
        // (a kill syscall origin, not SI_KERNEL/queue/timer),
        // ssi_pid=the persona's own pid (self-kill).
        let srd = log
            .lines()
            .find(|l| l.contains("w25fd srd n="))
            .unwrap_or("");
        assert_eq!(field(srd, "n="), 128, "siginfo read != 128");
        assert_eq!(field(srd, "sig="), 10, "ssi_signo != SIGUSR1");
        assert_eq!(field(srd, "code="), 0, "ssi_code != SI_USER");
        assert_eq!(field(srd, "pid="), 1, "ssi_pid != sender");
        // The eventfd drain rcs are the real -EAGAIN errno.
        let acc = log
            .lines()
            .find(|l| l.contains("w25fd acc v="))
            .unwrap_or("");
        assert_eq!(field(acc, "v="), 12, "accumulated counter != 12");
        assert_eq!(sfield(acc, "dr="), -11, "drained read != -EAGAIN");
        let sct = log
            .lines()
            .find(|l| l.contains("w25fd sct r1="))
            .unwrap_or("");
        assert_eq!(field(sct, "r1="), 1, "semaphore read1 != 1");
        assert_eq!(field(sct, "r2="), 1, "semaphore read2 != 1");
        assert_eq!(field(sct, "r3="), 1, "semaphore read3 != 1");
        assert_eq!(sfield(sct, "dr="), -11, "semaphore drain != -EAGAIN");
        let sdr = log
            .lines()
            .find(|l| l.contains("w25fd sdr rc="))
            .unwrap_or("");
        assert_eq!(sfield(sdr, "rc="), -11, "signalfd drain != -EAGAIN");
        // The fd-side dequeue carried the signal: the handler's
        // own `w25fd dlv` emit is ABSENT from the raw log --
        // a delivered-to-handler signal would have printed it.
        assert_eq!(find(&log, "w25fd dlv "), 0, "handler ran");
        // Wire order IS the causal proof:
        // init < tcr < tst < pol < twt < tpr < efd < acc < sem <
        // sct < sbk < ins < sfd < kil < srd < sdr < all < census.
        let init = log.find("w25fd init pid=").unwrap();
        let tcr = log.find("w25fd tcr fd=").unwrap();
        let tst = log.find("w25fd tst rc=").unwrap();
        let polp = log.find("w25fd pol rc=").unwrap();
        let twtp = log.find("w25fd twt n=").unwrap();
        let tprp = log.find("w25fd tpr exp=").unwrap();
        let efd = log.find("w25fd efd fd=").unwrap();
        let accp = log.find("w25fd acc v=").unwrap();
        let sem = log.find("w25fd sem fd=").unwrap();
        let sctp = log.find("w25fd sct r1=").unwrap();
        let sbk = log.find("w25fd sbk rc=").unwrap();
        let ins = log.find("w25fd ins rc=").unwrap();
        let sfd = log.find("w25fd sfd fd=").unwrap();
        let kil = log.find("w25fd kil rc=").unwrap();
        let srdp = log.find("w25fd srd n=").unwrap();
        let sdrp = log.find("w25fd sdr rc=").unwrap();
        let all = log.find("w25fd all tcr=").unwrap();
        let cen = log.find("w25fd done: tcr=").unwrap();
        assert!(
            init < tcr
                && tcr < tst
                && tst < polp
                && polp < twtp
                && twtp < tprp
                && tprp < efd
                && efd < accp
                && accp < sem
                && sem < sctp
                && sctp < sbk
                && sbk < ins
                && ins < sfd
                && sfd < kil
                && kil < srdp
                && srdp < sdrp
                && sdrp < all
                && all < cen,
            "fd-notify chain wire order wrong"
        );
    }

    /// The `w25fd done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark, zero handler emits -- with the raw log's
    /// own marker counts agreeing. A stubbed leg would zero
    /// its field; a delivered-to-handler signal would print
    /// `dlv` nonzero.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fd done: tcr="))
            .unwrap_or("");
        assert_eq!(field(line, "tcr="), 1);
        assert_eq!(field(line, "tst="), 1);
        assert_eq!(field(line, "pol="), 1);
        assert_eq!(field(line, "twt="), 1);
        assert_eq!(field(line, "tpr="), 1);
        assert_eq!(field(line, "efd="), 1);
        assert_eq!(field(line, "acc="), 1);
        assert_eq!(field(line, "sem="), 1);
        assert_eq!(field(line, "sct="), 1);
        assert_eq!(field(line, "sbk="), 1);
        assert_eq!(field(line, "ins="), 1);
        assert_eq!(field(line, "sfd="), 1);
        assert_eq!(field(line, "kil="), 1);
        assert_eq!(field(line, "srd="), 1);
        assert_eq!(field(line, "sdr="), 1);
        assert_eq!(field(line, "dlv="), 0);
        // The persona's own accounting agrees: one line per
        // stage, no handler emit.
        assert_eq!(find(&log, "w25fd tcr "), 1);
        assert_eq!(find(&log, "w25fd tst "), 1);
        assert_eq!(find(&log, "w25fd pol "), 1);
        assert_eq!(find(&log, "w25fd twt "), 1);
        assert_eq!(find(&log, "w25fd tpr "), 1);
        assert_eq!(find(&log, "w25fd efd "), 1);
        assert_eq!(find(&log, "w25fd acc "), 1);
        assert_eq!(find(&log, "w25fd sem "), 1);
        assert_eq!(find(&log, "w25fd sct "), 1);
        assert_eq!(find(&log, "w25fd sbk "), 1);
        assert_eq!(find(&log, "w25fd ins "), 1);
        assert_eq!(find(&log, "w25fd sfd "), 1);
        assert_eq!(find(&log, "w25fd kil "), 1);
        assert_eq!(find(&log, "w25fd srd "), 1);
        assert_eq!(find(&log, "w25fd sdr "), 1);
        assert_eq!(find(&log, "w25fd dlv "), 0);
    }

    /// The stage_span re-aim this lane's census page
    /// demanded, at the merged (healed) literals: the sixteen
    /// w25fd census arms + `w25fd done` print grew the
    /// FEATURED union ELF one PT_LOAD page over the
    /// predecessor union -- the integrator's FEATURED union
    /// re-measure on this tree (agent.ld-linked, readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on) is 125 PT_LOAD pages
    /// (101+13+11), demand 142, band re-aimed 3888..4030
    /// inside the same fence headroom (the lane's own
    /// on-branch measure -- still recorded in its loader
    /// provenance block -- was 124 PT_LOAD pages
    /// (100+13+11), demand 141, band 3888..4029).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union demand 145 -> band 4033 */
            "Re-aim (w25-fd-notify)",
            "131 PT_LOAD", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union */
            "demand 153", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union */
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1667): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fd-notify",
            "timerfd",
            "eventfd",
            "signalfd",
            "EFD_SEMAPHORE",
            "SIGUSR1",
            "POLLIN",
            "signalfd_siginfo",
            "w25fd all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fd-notify",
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
        assert!(tracker.contains("| w25-fd-notify |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fd_notify\"",
            "\"| w25-fd-notify |\"",
            "pub mod r_w25_fd_notify;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fd-notify/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fd_notify.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fd_notify;"));
        assert!(successor_admits("| w25-fd-notify |"));
    }
}
