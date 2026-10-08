//! Lane `w25-timerfd`: host pins for the guest's timerfd(2)
//! file-descriptor timer family proven end to end as the
//! measured object for the first time. Evidence carried
//! verbatim in
//! `kernel/logs/w25-timerfd/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs rode the fd-variant timer only as plumbing:
//! w25-epoll armed a timerfd to feed epoll_wait, w25-fd-notify
//! sampled one through poll, and w25-eventfd ran a basic
//! create/arm/read pair as stages inside its own eventfd
//! evidence; w25-posix-timer covered the SIGEV_SIGNAL
//! timer_create family (timer_settime_gettime_overrun), never
//! the fd variant. The trio's OWN dedicated surface -- the
//! TFD_NONBLOCK|TFD_CLOEXEC mint, the one-shot poll->read
//! expiration count, the periodic accumulation bound,
//! gettime on an ARMED timer returning nonzero remaining,
//! TFD_TIMER_ABSTIME's past-deadline-immediate-fire, the
//! it_value=0 disarm, and the -EINVAL refusal bounds on a
//! non-timer fd and a bad clockid -- was never the measured
//! object end to end. This lane's persona (one static binary
//! packed as a standalone initramfs, -nostdlib, no busybox,
//! no disk.img -- anon-inode objects need no mounted fs, the
//! w25-epoll pack shape) mints
//! `timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|TFD_CLOEXEC)`,
//! arms a 50ms one-shot (poll POLLIN -> read exp=1 -> drain
//! -EAGAIN), arms a 10ms/20ms periodic (~50ms sleep -> read
//! exp>=2 recorded verbatim, coalescing semantics real ->
//! disarm -> -EAGAIN), arms 60s and reads gettime on the
//! ADJACENT syscall (nonzero remaining; the racing guest
//! clock cannot lapse the arm with no emit between), reads
//! CLOCK_MONOTONIC and arms TFD_TIMER_ABSTIME at now-1s (a
//! past absolute deadline is a valid arm that fires
//! immediately; poll(0) POLLIN -> read exp=1), disarms via
//! it_value=0 (read -EAGAIN, bounded poll silent), then
//! refuses both bounds verbatim: settime on a /dev/null fd
//! -> -EINVAL, timerfd_create on clockid 999 -> -EINVAL.
//! Every `all` field derives from a recorded event. The
//! leg's new `w25tf done` census counts the nine stage
//! markers.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due (union re-measure on
//! this merged tree: the w25tf arms grew the first LOAD
//! one page (120 -> 121) -- 147 PT_LOAD 121+15+11 = demand
//! 164, band 3888..4052 -- provenance recorded verbatim,
//! the superseded `limit: 4051` armed-literal asserts in
//! sibling pins classified expected-red).
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-timerfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-timerfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-timerfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_TIMERFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-timerfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-timerfd/carrier-release.host-smp1-m768.log";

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
    /// present at tip: the nine per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, the one
    /// abort-capable stage carrying its fail-mark exclusion at
    /// both sites, and the `w25tf done` census print naming
    /// every counter -- printing strictly after w25-sched's
    /// own `w25sd done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25tf_ini",
            "let mut w25tf_tcr",
            "let mut w25tf_one",
            "let mut w25tf_per",
            "let mut w25tf_gtm",
            "let mut w25tf_abs",
            "let mut w25tf_dis",
            "let mut w25tf_inv",
            "let mut w25tf_all",
            "contains(\"w25tf init \")",
            "contains(\"w25tf tcr \")",
            "contains(\"w25tf one \")",
            "contains(\"w25tf per \")",
            "contains(\"w25tf gtm \")",
            "contains(\"w25tf abs \")",
            "contains(\"w25tf dis \")",
            "contains(\"w25tf inv \")",
            "contains(\"w25tf all \")",
            "w25tf done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nine scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25tf_ini += 1",
            "w25tf_tcr += 1",
            "w25tf_one += 1",
            "w25tf_per += 1",
            "w25tf_gtm += 1",
            "w25tf_abs += 1",
            "w25tf_dis += 1",
            "w25tf_inv += 1",
            "w25tf_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusion rides both counting arms on
        // exactly the one abort-capable stage -- a `tcr fail`
        // line can never count as its stage. One real fail
        // mark exists in the persona, one guard here -- no
        // dead guards (the rev-w25-inotify (n) exclusion-drift
        // class). The check is windowed to the `w25tf tcr`
        // needle's own arm: sibling lanes use the same `tcr
        // fail` text (w25-fd-notify), so a bare substring
        // count could be satisfied entirely by them.
        let needle = "contains(\"w25tf tcr \")";
        let mut rest = leg.as_str();
        let mut sites = 0;
        while let Some(at) = rest.find(needle) {
            let end = (at + needle.len() + 200).min(rest.len());
            assert!(
                rest[at..end].contains("tcr fail"),
                "w25tf tcr arm missing `tcr fail` exclusion"
            );
            sites += 1;
            rest = &rest[at + needle.len()..];
        }
        assert_eq!(sites, 2, "w25tf tcr arm != 2 sites");
        // Stages with no fail mark carry no dead guard: the
        // unguarded arm closes `) {` on the needle line itself
        // at both sites.
        for stage in ["init", "one", "per", "gtm", "abs", "dis", "inv", "all"] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25tf {stage} \") {{"))
                    .count(),
                2,
                "w25tf {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-sched's `w25sd done: ini=` line.
        let sched = leg.find("w25sd done: ini=").unwrap();
        let mine = leg.find("w25tf done: ini=").unwrap();
        assert!(sched < mine, "timerfd census must print after sched's");
    }

    /// The persona carries the timerfd chain the evidence
    /// flows through: NONBLOCK|CLOEXEC mint -> 50ms one-shot
    /// arm -> poll -> 8-byte expiration-count read + drain ->
    /// 10/20ms periodic accumulation + disarm + drain -> 60s
    /// armed gettime -> ABSTIME past-deadline fire -> disarm
    /// -> the two -EINVAL refusal bounds -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_timerfd_create(W25_CLOCK_MONOTONIC,",
            "W25_TFD_NONBLOCK | W25_TFD_CLOEXEC)",
            "tf_arm_ms((int)tfd, 50, 0)",
            "tf_arm_ms((int)tfd, 10, 20)",
            "tf_arm_ms((int)tfd, 60000, 0)",
            "w25_timerfd_gettime((int)tfd, &cur)",
            "W25_TFD_TIMER_ABSTIME,",
            "w25_timerfd_settime((int)tfd, 0, &cur,",
            "w25_timerfd_create(999, 0)",
            "w25_open(\"/dev/null\"",
            "w25_poll(&pfd, 1, 5000)",
            "w25_poll(&pfd, 1, 150)",
            "w25_nanosleep(0, 50000000)",
            "w25tf init pid=",
            "w25tf tcr fd=",
            "w25tf one rc=",
            "w25tf per rc=",
            "w25tf gtm rc=",
            "w25tf abs ck=",
            "w25tf dis arm=",
            "w25tf inv rc1=",
            "w25tf all tcr=",
            "w25tf tcr fail",
        ] {
            assert!(init.contains(needle), "w25-timerfd-init.c missing {needle}");
        }
        // The door carries the timerfd syscalls verbatim:
        // timerfd_create/settime/gettime + poll +
        // clock_gettime numbers, the TFD_* flag values (the
        // shared O_NONBLOCK/O_CLOEXEC octals + TIMER_ABSTIME),
        // CLOCK_MONOTONIC, POLLIN/POLLOUT, EAGAIN/EINVAL, and
        // the pollfd + itimerspec layouts.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_poll             7",
            "W25_SYS_clock_gettime    228",
            "W25_SYS_timerfd_create   283",
            "W25_SYS_timerfd_settime  286",
            "W25_SYS_timerfd_gettime  287",
            "W25_CLOCK_MONOTONIC 1",
            "W25_POLLIN          0x0001",
            "W25_POLLOUT         0x0004",
            "W25_TFD_NONBLOCK     0x800",
            "W25_TFD_CLOEXEC      0x80000",
            "W25_TFD_TIMER_ABSTIME 1",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
            "struct w25_itimerspec",
            "struct w25_pollfd",
            "int fd;",
            "short events;",
            "short revents;",
            "static long w25_poll(struct w25_pollfd *fds",
            "static long w25_clock_gettime(long clk",
            "static long w25_timerfd_create(long clk",
            "static long w25_timerfd_settime(int fd",
            "static long w25_timerfd_gettime(int fd",
        ] {
            assert!(uart.contains(needle), "w25-timerfd-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-timerfd-init.c", "-nostdlib", "initramfs.cpio"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated timerfd(2) trio surface -- the
    /// TFD_NONBLOCK|TFD_CLOEXEC mint, the one-shot
    /// poll->read exp=1, the periodic accumulation >=2
    /// recorded verbatim, the armed gettime returning nonzero
    /// remaining, the ABSTIME past-deadline immediate fire,
    /// the disarm -> -EAGAIN, and both -EINVAL refusal bounds
    /// -- with the aggregate, the census, and the wire order
    /// asserted.
    #[test]
    fn carrier_log_timerfd_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25tf init pid=1 ppid=0",
            "w25tf tcr fd=",
            "w25tf one rc=",
            "w25tf per rc=",
            "w25tf gtm rc=",
            "w25tf abs ck=",
            "w25tf dis arm=",
            "w25tf inv rc1=",
            "w25tf all tcr=",
            "w25tf done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // init: pid 1 / ppid 0 / CLOCK_MONOTONIC read rc 0.
        let ini = log
            .lines()
            .find(|l| l.contains("w25tf init pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(sfield(ini, "clk="), 0, "clock_gettime rc != 0");
        // tcr: the NONBLOCK|CLOEXEC mint returned a live fd.
        let tcr = log
            .lines()
            .find(|l| l.contains("w25tf tcr fd="))
            .unwrap_or("");
        assert!(field(tcr, "fd=") >= 3, "timerfd fd < 3");
        assert_eq!(field(tcr, "rc="), 1, "tcr stage verdict != 1");
        // one: the 50ms one-shot posted POLLIN, the read
        // returned exactly 1 expiry, the drain -EAGAINs.
        let one = log
            .lines()
            .find(|l| l.contains("w25tf one rc="))
            .unwrap_or("");
        assert_eq!(field(one, "rc="), 0, "one-shot arm rc != 0");
        assert_eq!(field(one, "ev="), 1, "expired poll != POLLIN");
        assert_eq!(field(one, "n="), 8, "expiry read != 8 bytes");
        assert_eq!(field(one, "exp="), 1, "one-shot expiry count != 1");
        assert_eq!(sfield(one, "dr="), -11, "spent read != -EAGAIN");
        assert_eq!(field(one, "ok="), 1, "one stage verdict != 1");
        // per: the 10/20ms periodic accumulated >=2
        // expirations in ~50ms (the count recorded verbatim --
        // coalescing semantics are real), disarm rc 0, the
        // drained read -EAGAINs.
        let per = log
            .lines()
            .find(|l| l.contains("w25tf per rc="))
            .unwrap_or("");
        assert_eq!(field(per, "rc="), 0, "periodic arm rc != 0");
        assert_eq!(field(per, "n="), 8, "expiry read != 8 bytes");
        assert!(field(per, "exp=") >= 2, "periodic expirations < 2");
        assert_eq!(field(per, "dis="), 0, "disarm rc != 0");
        assert_eq!(sfield(per, "dr="), -11, "post-disarm read != -EAGAIN");
        assert_eq!(field(per, "ok="), 1, "per stage verdict != 1");
        // gtm: gettime on the 60s-armed timer returned rc 0
        // with nonzero remaining (s|ns), the cleanup disarm
        // rc 0.
        let gtm = log
            .lines()
            .find(|l| l.contains("w25tf gtm rc="))
            .unwrap_or("");
        assert_eq!(field(gtm, "rc="), 0, "gtm arm rc != 0");
        assert_eq!(sfield(gtm, "g="), 0, "gettime rc != 0");
        let rem_s = sfield(gtm, "s=");
        let rem_ns = sfield(gtm, "ns=");
        /* Re-aim (corr-w25-timerfd): rem_s <= 59 ->
         * rem_s <= 60. The committed bound was over-tight
         * by construction: a valid run can print s=60 when
         * the guest clock has not ticked between the 60s
         * arm and the adjacent gettime. The contract is
         * (0,60] on the remaining seconds field; the
         * (s,ns) != (0,0) pin below carries the open end.
         * (rev N-2 supersession of this lane's own
         * re-derivation self-pin -- loosening the pin,
         * not the evidence.) */
        assert!(
            rem_s >= 0 && rem_s <= 60,
            "remaining sec {rem_s} out of (0,60]"
        );
        assert!(rem_ns >= 0, "remaining nsec negative");
        assert!(rem_s != 0 || rem_ns != 0, "armed gettime returned zero");
        assert_eq!(sfield(gtm, "dis="), 0, "gtm disarm rc != 0");
        assert_eq!(field(gtm, "ok="), 1, "gtm stage verdict != 1");
        // abs: CLOCK_MONOTONIC read rc 0, the ABSTIME arm at
        // now-1s (a past absolute deadline) rc 0, the bounded
        // poll posts POLLIN on the next tick, read exp=1,
        // drain -EAGAIN.
        let abs = log
            .lines()
            .find(|l| l.contains("w25tf abs ck="))
            .unwrap_or("");
        assert_eq!(sfield(abs, "ck="), 0, "clock read rc != 0");
        assert_eq!(field(abs, "rc="), 0, "ABSTIME arm rc != 0");
        assert_eq!(field(abs, "ev="), 1, "past-deadline poll != POLLIN");
        assert_eq!(field(abs, "n="), 8, "expiry read != 8 bytes");
        assert_eq!(field(abs, "exp="), 1, "ABSTIME expiry count != 1");
        assert_eq!(sfield(abs, "dr="), -11, "spent read != -EAGAIN");
        assert_eq!(field(abs, "ok="), 1, "abs stage verdict != 1");
        // dis: arm 60s rc 0, it_value=0 disarm rc 0, the read
        // -EAGAINs, the bounded poll stays silent.
        let dis = log
            .lines()
            .find(|l| l.contains("w25tf dis arm="))
            .unwrap_or("");
        assert_eq!(field(dis, "arm="), 0, "dis-arm rc != 0");
        assert_eq!(sfield(dis, "rc="), 0, "disarm settime rc != 0");
        assert_eq!(sfield(dis, "dr="), -11, "disarmed read != -EAGAIN");
        assert_eq!(sfield(dis, "ev="), 0, "disarmed poll not silent");
        assert_eq!(field(dis, "ok="), 1, "dis stage verdict != 1");
        // inv: settime on the /dev/null fd -EINVAL verbatim;
        // timerfd_create on clockid 999 -EINVAL verbatim.
        let inv = log
            .lines()
            .find(|l| l.contains("w25tf inv rc1="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc1="), -22, "non-timer settime != -EINVAL");
        assert_eq!(sfield(inv, "rc2="), -22, "bad clockid != -EINVAL");
        assert_eq!(field(inv, "ok="), 1, "inv stage verdict != 1");
        let all = log
            .lines()
            .find(|l| l.contains("w25tf all tcr="))
            .unwrap_or("");
        for name in [
            "tcr=", "one=", "per=", "gtm=", "abs=", "dis=", "inv=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // init < tcr < one < per < gtm < abs < dis < inv <
        // all < census.
        let ini = log.find("w25tf init pid=").unwrap();
        let tcr = log.find("w25tf tcr fd=").unwrap();
        let onep = log.find("w25tf one rc=").unwrap();
        let perp = log.find("w25tf per rc=").unwrap();
        let gtmp = log.find("w25tf gtm rc=").unwrap();
        let absp = log.find("w25tf abs ck=").unwrap();
        let disp = log.find("w25tf dis arm=").unwrap();
        let invp = log.find("w25tf inv rc1=").unwrap();
        let al = log.find("w25tf all tcr=").unwrap();
        let cen = log.find("w25tf done: ini=").unwrap();
        assert!(
            ini < tcr
                && tcr < onep
                && onep < perp
                && perp < gtmp
                && gtmp < absp
                && absp < disp
                && disp < invp
                && invp < al
                && al < cen,
            "timerfd chain wire order wrong"
        );
    }

    /// The `w25tf done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire -- with the raw log's own
    /// marker counts agreeing. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25tf done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "tcr=", "one=", "per=", "gtm=", "abs=", "dis=", "inv=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25tf init "), 1);
        assert_eq!(find(&log, "w25tf tcr "), 1);
        assert_eq!(find(&log, "w25tf one "), 1);
        assert_eq!(find(&log, "w25tf per "), 1);
        assert_eq!(find(&log, "w25tf gtm "), 1);
        assert_eq!(find(&log, "w25tf abs "), 1);
        assert_eq!(find(&log, "w25tf dis "), 1);
        assert_eq!(find(&log, "w25tf inv "), 1);
        assert_eq!(find(&log, "w25tf all "), 1);
        // Zero lane abort marks on the wire (the one
        // fail-capable stage succeeded).
        assert_eq!(find(&log, "w25tf tcr fail"), 0);
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on): the nine w25tf
    /// arms + `w25tf done` print unioned on top of the
    /// fanotify union grew the first LOAD one page
    /// (120 -> 121) -- 147 PT_LOAD pages (121+15+11)
    /// = demand 164, band 3888..4052 inside fence
    /// headroom 4052..4096. The lane's provenance entry
    /// records the measure verbatim in the loader's own
    /// chain (lane-tip measure 146/163 verbatim-held).
    /// The merge's union also restored the w25fn
    /// arm-closing `}`s d55eb9a6b dropped at both sites
    /// -- disclosed in the provenance clause.
    #[test]
    fn stage_span_reaimed() {
        // Re-anchored to the armed band 4053 (sanctioned re-anchor,
        // integrator): the pidfd union + F-M-1 convention correction
        // moved the band 4052 -> 4053; the lane's own verbatim clause
        // (147 PT_LOAD 121+15+11, sha 79673515..) stays pinned below.
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-timerfd, FEATURED re-measure)",
            "147 PT_LOAD pages (121+15+11) = demand 164",
            "3840..4096",
            "4053..4096",
            "79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe",
            "agent.ld-linked",
            "w25fn arm-closing",
            "cb811a180",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1717): limit: 4055->limit: 4096, 3888..4053->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-timerfd",
            "timerfd_create",
            "timerfd_settime",
            "timerfd_gettime",
            "TFD_TIMER_ABSTIME",
            "TFD_NONBLOCK",
            "EAGAIN",
            "EINVAL",
            "periodic",
            "one-shot",
            "w25tf all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-timerfd",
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
        assert!(tracker.contains("| w25-timerfd |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_timerfd\"",
            "\"| w25-timerfd |\"",
            "pub mod r_w25_timerfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-timerfd/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_timerfd.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_timerfd;"));
        assert!(successor_admits("| w25-timerfd |"));
    }
}
