//! Lane `w25-epoll`: host pins for the guest's epoll
//! event-multiplexing family proven end to end for the first
//! time as a dedicated persona path. Evidence carried
//! verbatim in
//! `kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the raw signal path (w25-signal-delivery:
//! rt_sigaction + pending-delivery + rt_sigreturn), the
//! fd-notification families (w25-fd-notify: timerfd/eventfd/
//! signalfd readiness on a dedicated poll), and AF_UNIX
//! transport (w25-unix-socket: socketpair bytes both
//! directions through select + poll); the guest's own
//! multiplexer -- epoll_create1 minting an interest list,
//! EPOLL_CTL ADD/MOD/DEL managing it, epoll_wait level-
//! triggered re-reports over a timerfd expiry and an eventfd
//! counter, and EPOLLET edge semantics on a socketpair (fire
//! on transition, silence on a partial drain, re-fire on the
//! next write) -- were never exercised. This lane's persona
//! (one static binary packed as a standalone initramfs,
//! -nostdlib, no busybox) runs `epoll_create1(CLOEXEC) ->
//! timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC) ->
//! epoll_ctl(ADD, EPOLLIN, data.fd=tfd) -> timerfd_settime
//! 500ms one-shot adjacent to the wait -> epoll_wait(5000)
//! returning the EPOLLIN event with the fd cookie after a
//! real elapsed wait off the guest timer wheel ->
//! epoll_wait AGAIN with no read in between, re-reporting
//! the still-ready fd (level-triggered proof) -> read(tfd)
//! draining the u64 expiry count then a bounded wait
//! reporting nothing -> epoll_ctl(MOD, data.fd=487) +
//! re-arm + wait returning the rewritten cookie ->
//! eventfd2(NONBLOCK) -> epoll_ctl(ADD) -> write 1 -> two
//! level re-reports -> drain -> epoll_ctl(DEL) -> write 5 ->
//! a bounded wait reporting nothing though the fd itself is
//! readable -> socketpair(AF_UNIX, SOCK_STREAM|NONBLOCK) ->
//! epoll_ctl(ADD, EPOLLIN|EPOLLET) -> write "ab" -> edge
//! wait fires -> read ONE byte -> bounded wait silent while
//! 'b' sits pending (the edge proof) -> write "c" -> edge
//! re-fires -> drain to -EAGAIN collects 2 bytes`. Every
//! stage field is a recorded event: the fd rcs, the wait
//! counts/events/cookies/elapsed, the byte and counter
//! read-outs, and the bounded no-report waits -- a stubbed
//! leg changes a printed field or drops its mark, which the
//! census counts. The leg's new `w25ep done` census counts
//! the seventeen stage markers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-epoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-epoll-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-epoll-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (drain/rc fields can carry
    /// negative errno values like n=-1 on a fault path).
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
    /// the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25ep done` census print
    /// naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ep_epc",
            "let mut w25ep_tfd",
            "let mut w25ep_add",
            "let mut w25ep_arm",
            "let mut w25ep_wt1",
            "let mut w25ep_lvl",
            "let mut w25ep_trd",
            "let mut w25ep_mod",
            "let mut w25ep_efd",
            "let mut w25ep_ead",
            "let mut w25ep_evl",
            "let mut w25ep_del",
            "let mut w25ep_sp",
            "let mut w25ep_eta",
            "let mut w25ep_et1",
            "let mut w25ep_et2",
            "let mut w25ep_et3",
            "contains(\"w25ep epc \")",
            "contains(\"w25ep tfd \")",
            "contains(\"w25ep add \")",
            "contains(\"w25ep arm \")",
            "contains(\"w25ep wt1 \")",
            "contains(\"w25ep lvl \")",
            "contains(\"w25ep trd \")",
            "contains(\"w25ep mod \")",
            "contains(\"w25ep efd \")",
            "contains(\"w25ep ead \")",
            "contains(\"w25ep evl \")",
            "contains(\"w25ep del \")",
            "contains(\"w25ep sp \")",
            "contains(\"w25ep eta \")",
            "contains(\"w25ep et1 \")",
            "contains(\"w25ep et2 \")",
            "contains(\"w25ep et3 \")",
            "w25ep done: epc=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same seventeen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ep_epc += 1",
            "w25ep_tfd += 1",
            "w25ep_add += 1",
            "w25ep_arm += 1",
            "w25ep_wt1 += 1",
            "w25ep_lvl += 1",
            "w25ep_trd += 1",
            "w25ep_mod += 1",
            "w25ep_efd += 1",
            "w25ep_ead += 1",
            "w25ep_evl += 1",
            "w25ep_del += 1",
            "w25ep_sp += 1",
            "w25ep_eta += 1",
            "w25ep_et1 += 1",
            "w25ep_et2 += 1",
            "w25ep_et3 += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- an `epc fail`/`eta fail`
        // line can never count as its stage.
        for fail in [
            "epc fail", "tfd fail", "add fail", "arm fail", "mod fail", "efd fail", "ead fail",
            "del fail", "sp fail", "eta fail",
        ] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the epoll chain the evidence flows
    /// through: epoll_create1 + ADD timerfd + one-shot arm +
    /// the blocked wait + the level re-report + the drain +
    /// MOD cookie rewrite + eventfd level legs + DEL silence +
    /// the socketpair EPOLLET edge legs.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_epoll_create1(W25_EPOLL_CLOEXEC)",
            "w25_timerfd_create(W25_CLOCK_MONOTONIC",
            "W25_TFD_NONBLOCK | W25_TFD_CLOEXEC",
            "w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, (int)tfd",
            "ev.events = W25_EPOLLIN;",
            "ev.data = (unsigned long)tfd;",
            "ep_arm_ms((int)tfd, 500)",
            "w25_epoll_wait((int)epfd, evs, 1, 5000)",
            "w25_clock_gettime(W25_CLOCK_MONOTONIC",
            "w25_epoll_wait((int)epfd, evs, 1, 250)",
            "w25_read((int)tfd, (char *)u8b, 8)",
            "w25_epoll_wait((int)epfd, evs, 1, 150)",
            "w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_MOD, (int)tfd",
            "ev.data = 487;",
            "ep_arm_ms((int)tfd, 400)",
            "ep_arm_ms((int)tfd, 0)",
            "w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC)",
            "w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, (int)efd",
            "w25_epoll_wait((int)epfd, evs, 1, 2000)",
            "w25_read((int)efd, (char *)u8b, 8)",
            "w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_DEL, (int)efd",
            "w25_socketpair(W25_AF_UNIX",
            "W25_SOCK_STREAM | W25_SOCK_NONBLOCK |",
            "W25_EPOLLIN | W25_EPOLLET",
            "w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, sv[0]",
            "w25_write(sv[1], \"ab\", 2)",
            "w25_epoll_wait((int)epfd, evs, 4, 3000)",
            "w25_read(sv[0], (char *)sbuf, 1)",
            "w25_epoll_wait((int)epfd, evs, 4, 200)",
            "w25_write(sv[1], \"c\", 1)",
            "w25ep epc fd=",
            "w25ep tfd fd=",
            "w25ep add rc=",
            "w25ep arm rc=",
            "w25ep wt1 n=",
            "w25ep lvl n=",
            "w25ep trd n=",
            "w25ep mod rc=",
            "w25ep efd fd=",
            "w25ep ead rc=",
            "w25ep evl n1=",
            "w25ep del rc=1 n=",
            "w25ep sp a=",
            "w25ep eta rc=",
            "w25ep et1 n=",
            "w25ep et2 rb=",
            "w25ep et3 n=",
            "w25ep all epc=",
        ] {
            assert!(init.contains(needle), "w25-epoll-init.c missing {needle}");
        }
        // The edge-semantics leg is really edge-armed: the ADD
        // registers EPOLLET, the partial drain reads exactly
        // one byte, and the silent wait carries the 200ms
        // bound.
        for needle in [
            "W25_EPOLLIN | W25_EPOLLET",
            "w25_read(sv[0], (char *)sbuf, 1)",
            "w25_epoll_wait((int)epfd, evs, 4, 200)",
        ] {
            assert!(init.contains(needle), "edge leg missing {needle}");
        }
        // The door carries the epoll + evented-fd syscalls
        // verbatim: the epoll trio, timerfd pair, eventfd2,
        // socketpair, clock_gettime.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_socketpair       53",
            // Re-aim (corr-w25-epoll): F-1 fix -- the door now
            // binds the named syscall nr 291 (was 213 =
            // epoll_create, the ignored-size legacy call).
            "W25_SYS_epoll_create1    291",
            "W25_SYS_clock_gettime    228",
            "W25_SYS_epoll_wait       232",
            "W25_SYS_epoll_ctl        233",
            "W25_SYS_timerfd_create   283",
            "W25_SYS_timerfd_settime  286",
            "W25_SYS_eventfd2         290",
            "W25_CLOCK_MONOTONIC 1",
            "W25_EPOLLIN   0x00000001u",
            "W25_EPOLLET   0x80000000u",
            "W25_EPOLL_CTL_ADD 1",
            "W25_EPOLL_CTL_DEL 2",
            "W25_EPOLL_CTL_MOD 3",
            "W25_AF_UNIX      1",
            "W25_EAGAIN 11",
            "__attribute__((packed))",
        ] {
            assert!(uart.contains(needle), "w25-epoll-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_getpid     39",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-epoll-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the guest kernel's epoll multiplexer driven
    /// end to end -- the instance minted, the timerfd ADD'd
    /// and armed, the blocked epoll_wait returning EPOLLIN
    /// with the registered cookie after a real elapsed wait,
    /// the level-triggered re-report on the unread expiry,
    /// the drain that silences it, the MOD'd cookie carried
    /// on the next report, the eventfd's double level report
    /// and its deleted-interest silence, and the EPOLLET
    /// socketpair leg's fire / partial-drain silence /
    /// new-write re-fire -- the aggregate and the census,
    /// with the wire order asserted.
    #[test]
    fn carrier_log_epoll_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ep init pid=1 ppid=0",
            "w25ep epc fd=",
            "w25ep tfd fd=",
            "w25ep add rc=1",
            "w25ep arm rc=1",
            "w25ep wt1 n=1 ev=1",
            "w25ep lvl n=1 ev=1 ok=1",
            "w25ep trd n=8 exp=",
            "w25ep mod rc=1 n=1 dfd=487 ok=1",
            "w25ep efd fd=",
            "w25ep ead rc=1",
            "w25ep evl n1=1 n2=1 v=1 ok=1",
            "w25ep del rc=1 n=0 ok=1",
            "w25ep sp a=",
            "w25ep eta rc=1",
            "w25ep et1 n=1 ev=1",
            "w25ep et2 rb=1 n=0 ok=1",
            "w25ep et3 n=1 rb=2 ok=1",
            "w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1 ok=1",
            "w25ep done: epc=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The timerfd wait is guest-time-honest: epoll_wait
        // posted the EPOLLIN event carrying the registered
        // data.fd cookie after a real elapsed wait (>= 1ms on
        // CLOCK_MONOTONIC around the call -- the guest's own
        // timer wheel, not a fabricated readable).
        let wt1 = log
            .lines()
            .find(|l| l.contains("w25ep wt1 n="))
            .unwrap_or("");
        assert_eq!(field(wt1, "n="), 1, "wait count != 1");
        assert_eq!(field(wt1, "ev="), 1, "event lacks EPOLLIN");
        assert!(field(wt1, "ela=") >= 1, "wait elapsed 0ms");
        let tfdl = log
            .lines()
            .find(|l| l.contains("w25ep tfd fd="))
            .unwrap_or("");
        assert_eq!(
            field(wt1, "dfd="),
            field(tfdl, "fd="),
            "event cookie != registered tfd"
        );
        assert!(wt1.contains(" ok=1"), "wt1 verdict not ok");
        // The unread expiry keeps the fd ready: the level leg
        // re-reports it on a fresh wait with no read between.
        let lvl = log
            .lines()
            .find(|l| l.contains("w25ep lvl n="))
            .unwrap_or("");
        assert_eq!(field(lvl, "n="), 1, "level re-report absent");
        assert_eq!(field(lvl, "ev="), 1, "level event lacks EPOLLIN");
        // Drained, the same interest goes silent: the trd
        // line's bounded re-wait reports 0.
        let trd = log
            .lines()
            .find(|l| l.contains("w25ep trd n="))
            .unwrap_or("");
        assert_eq!(field(trd, "n="), 8, "expiry read != 8 bytes");
        assert!(field(trd, "exp=") >= 1, "expiry count 0");
        assert_eq!(sfield(trd, "w0="), 0, "post-drain wait fired");
        // MOD rewrote the interest: the next report carries
        // the 0x1e7 magic cookie, not the fd.
        let modl = log
            .lines()
            .find(|l| l.contains("w25ep mod rc="))
            .unwrap_or("");
        assert_eq!(field(modl, "rc="), 1, "MOD rc != 0");
        assert_eq!(field(modl, "dfd="), 487, "MOD cookie missing");
        // The eventfd counter keeps reporting while nonzero:
        // two waits fired on one write, the drain read 1.
        let evl = log
            .lines()
            .find(|l| l.contains("w25ep evl n1="))
            .unwrap_or("");
        assert_eq!(field(evl, "n1="), 1, "eventfd first wait absent");
        assert_eq!(field(evl, "n2="), 1, "eventfd re-report absent");
        assert_eq!(field(evl, "v="), 1, "eventfd counter != 1");
        // DEL removed the interest: a readable fd the epfd no
        // longer watches reports nothing.
        let del = log
            .lines()
            .find(|l| l.contains("w25ep del rc="))
            .unwrap_or("");
        assert_eq!(sfield(del, "n="), 0, "deleted fd reported");
        // The EPOLLET legs prove edge semantics: the first
        // write fired once, a one-byte partial drain did NOT
        // re-fire while 'b' sat pending, and the next write
        // fired again with the 2-byte drain following.
        let spl = log
            .lines()
            .find(|l| l.contains("w25ep sp a="))
            .unwrap_or("");
        let et1 = log
            .lines()
            .find(|l| l.contains("w25ep et1 n="))
            .unwrap_or("");
        assert_eq!(
            field(et1, "dfd="),
            field(spl, "a="),
            "edge event cookie != sv[0]"
        );
        let et2 = log
            .lines()
            .find(|l| l.contains("w25ep et2 rb="))
            .unwrap_or("");
        assert_eq!(field(et2, "rb="), 1, "partial drain != 1 byte");
        assert_eq!(sfield(et2, "n="), 0, "edge re-fired on partial drain");
        let et3 = log
            .lines()
            .find(|l| l.contains("w25ep et3 n="))
            .unwrap_or("");
        assert_eq!(field(et3, "n="), 1, "new-write edge absent");
        assert_eq!(field(et3, "rb="), 2, "drain != 2 bytes");
        // No abort mark ever printed.
        assert_eq!(find(&log, "w25ep epc fail"), 0, "epc aborted");
        assert_eq!(find(&log, "w25ep tfd fail"), 0, "tfd aborted");
        assert_eq!(find(&log, "w25ep add fail"), 0, "add aborted");
        assert_eq!(find(&log, "w25ep arm fail"), 0, "arm aborted");
        assert_eq!(find(&log, "w25ep mod fail"), 0, "mod aborted");
        assert_eq!(find(&log, "w25ep efd fail"), 0, "efd aborted");
        assert_eq!(find(&log, "w25ep ead fail"), 0, "ead aborted");
        assert_eq!(find(&log, "w25ep del fail"), 0, "del aborted");
        assert_eq!(find(&log, "w25ep sp fail"), 0, "sp aborted");
        assert_eq!(find(&log, "w25ep eta fail"), 0, "eta aborted");
        // Wire order IS the causal proof:
        // init < epc < tfd < add < arm < wt1 < lvl < trd < mod <
        // efd < ead < evl < del < sp < eta < et1 < et2 < et3 <
        // all < census.
        let init = log.find("w25ep init pid=").unwrap();
        let epc = log.find("w25ep epc fd=").unwrap();
        let tfd = log.find("w25ep tfd fd=").unwrap();
        let add = log.find("w25ep add rc=").unwrap();
        let arm = log.find("w25ep arm rc=").unwrap();
        let wt1p = log.find("w25ep wt1 n=").unwrap();
        let lvlp = log.find("w25ep lvl n=").unwrap();
        let trdp = log.find("w25ep trd n=").unwrap();
        let modp = log.find("w25ep mod rc=").unwrap();
        let efd = log.find("w25ep efd fd=").unwrap();
        let ead = log.find("w25ep ead rc=").unwrap();
        let evlp = log.find("w25ep evl n1=").unwrap();
        let delp = log.find("w25ep del rc=").unwrap();
        let sp = log.find("w25ep sp a=").unwrap();
        let eta = log.find("w25ep eta rc=").unwrap();
        let et1 = log.find("w25ep et1 n=").unwrap();
        let et2p = log.find("w25ep et2 rb=").unwrap();
        let et3p = log.find("w25ep et3 n=").unwrap();
        let all = log.find("w25ep all epc=").unwrap();
        let cen = log.find("w25ep done: epc=").unwrap();
        assert!(
            init < epc
                && epc < tfd
                && tfd < add
                && add < arm
                && arm < wt1p
                && wt1p < lvlp
                && lvlp < trdp
                && trdp < modp
                && modp < efd
                && efd < ead
                && ead < evlp
                && evlp < delp
                && delp < sp
                && sp < eta
                && eta < et1
                && et1 < et2p
                && et2p < et3p
                && et3p < all
                && all < cen,
            "epoll chain wire order wrong"
        );
    }

    /// The `w25ep done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ep done: epc="))
            .unwrap_or("");
        assert_eq!(field(line, "epc="), 1);
        assert_eq!(field(line, "tfd="), 1);
        assert_eq!(field(line, "add="), 1);
        assert_eq!(field(line, "arm="), 1);
        assert_eq!(field(line, "wt1="), 1);
        assert_eq!(field(line, "lvl="), 1);
        assert_eq!(field(line, "trd="), 1);
        assert_eq!(field(line, "mod="), 1);
        assert_eq!(field(line, "efd="), 1);
        assert_eq!(field(line, "ead="), 1);
        assert_eq!(field(line, "evl="), 1);
        assert_eq!(field(line, "del="), 1);
        assert_eq!(field(line, "sp="), 1);
        assert_eq!(field(line, "eta="), 1);
        assert_eq!(field(line, "et1="), 1);
        assert_eq!(field(line, "et2="), 1);
        assert_eq!(field(line, "et3="), 1);
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        assert_eq!(find(&log, "w25ep epc "), 1);
        assert_eq!(find(&log, "w25ep tfd "), 1);
        assert_eq!(find(&log, "w25ep add "), 1);
        assert_eq!(find(&log, "w25ep arm "), 1);
        assert_eq!(find(&log, "w25ep wt1 "), 1);
        assert_eq!(find(&log, "w25ep lvl "), 1);
        assert_eq!(find(&log, "w25ep trd "), 1);
        assert_eq!(find(&log, "w25ep mod "), 1);
        assert_eq!(find(&log, "w25ep efd "), 1);
        assert_eq!(find(&log, "w25ep ead "), 1);
        assert_eq!(find(&log, "w25ep evl "), 1);
        assert_eq!(find(&log, "w25ep del "), 1);
        assert_eq!(find(&log, "w25ep sp "), 1);
        assert_eq!(find(&log, "w25ep eta "), 1);
        assert_eq!(find(&log, "w25ep et1 "), 1);
        assert_eq!(find(&log, "w25ep et2 "), 1);
        assert_eq!(find(&log, "w25ep et3 "), 1);
    }

    /// The stage_span re-aim this lane's census page
    /// demanded: the seventeen w25ep census arms + `w25ep done`
    /// print grew the FEATURED union ELF one PT_LOAD page --
    /// re-measured on the built ELF (readelf per-segment
    /// page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on): 126 PT_LOAD pages (102+13+11),
    /// demand 143, band re-aimed 3888..4031 inside the same
    /// fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union demand 145 -> band 4033 */
            "Re-aim (w25-epoll)",
            "131 PT_LOAD", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union */
            "demand 153", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): fifo-pipe union */
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1661): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-epoll",
            "epoll_create1",
            "epoll_ctl",
            "epoll_wait",
            "EPOLL_CTL_ADD",
            "EPOLL_CTL_MOD",
            "EPOLL_CTL_DEL",
            "EPOLLIN",
            "EPOLLET",
            "timerfd",
            "eventfd",
            "socketpair",
            "w25ep all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-epoll", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-epoll |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_epoll\"",
            "\"| w25-epoll |\"",
            "pub mod r_w25_epoll;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-epoll/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_epoll;"));
        assert!(successor_admits("| w25-epoll |"));
    }
}
