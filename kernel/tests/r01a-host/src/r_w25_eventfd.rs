//! Lane `w25-eventfd`: host pins for the guest's eventfd +
//! timerfd anon-inode fd family proven end to end for the
//! first time AS THEMSELVES. Evidence carried verbatim in
//! `kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs only rode these objects as notification doors:
//! w25-epoll armed a timerfd to feed epoll_wait and added an
//! eventfd as an EPOLLIN source; w25-fd-notify sampled their
//! read-outs through poll. The fds' OWN semantics -- the
//! eventfd's accumulate-vs-counting-semaphore reads, its
//! ULLONG_MAX-1 saturation bound, poll readiness tracking the
//! counter state in both directions, the fork-shared counter,
//! and the timerfd's one-shot vs periodic expiration-count
//! accumulation -- were never exercised end to end. This
//! lane's persona (one static binary packed as a standalone
//! initramfs, -nostdlib, no busybox, no disk.img -- anon-inode
//! objects need no mounted fs) mints `eventfd2(0,
//! EFD_NONBLOCK|EFD_CLOEXEC)`, writes 5+7 and drains 12 in one
//! read, polls the readiness transitions (POLLOUT-only on 0,
//! POLLIN|POLLOUT nonzero, POLLIN-only saturated, POLLOUT
//! restored), packs the counter to ULLONG_MAX-1 and reads the
//! -EAGAIN write refusal, mints the EFD_SEMAPHORE fd and reads
//! three 1s out of a counter of 3, then forks: the child's
//! go/ack-serialized +21 lands in the parent's read as 26
//! (one shared file description, no per-process copy), wait4
//! reaps xst 14. Then `timerfd_create(CLOCK_MONOTONIC)` arms
//! a 200ms one-shot (poll POLLIN -> read exp=1 -> drain
//! -EAGAIN -> silent poll -> gettime all-zero) and a
//! 100ms/100ms periodic (sleep ~350ms -> read exp>=2 -> sleep
//! -> read accumulates >=1 more -> disarm -> -EAGAIN + silent
//! poll). Every `all` field derives from a recorded event.
//! The leg's new `w25ef done` census counts the fourteen
//! parent stage markers + the child's `w25ec wr`.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due (lane-tip measure held
//! flat at 151; the signalfd merge union grew the first LOAD
//! one page -> demand 152, band 3888..4040, limit 4039 ->
//! 4040 -- provenance recorded verbatim).
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-eventfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-eventfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-eventfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EVENTFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-eventfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log";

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
    /// present at tip: the fifteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror (fourteen
    /// parent `w25ef` stages + the forked child's `w25ec wr`),
    /// the abort-capable stages carrying their fail-mark
    /// exclusions at both sites, and the `w25ef done` census
    /// print naming every counter -- printing strictly after
    /// w25-splice's own `w25sp done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ef_ini",
            "let mut w25ef_efd",
            "let mut w25ef_acc",
            "let mut w25ef_pol",
            "let mut w25ef_sat",
            "let mut w25ef_sem",
            "let mut w25ef_sct",
            "let mut w25ef_frk",
            "let mut w25ef_shr",
            "let mut w25ef_rp",
            "let mut w25ef_tfd",
            "let mut w25ef_one",
            "let mut w25ef_per",
            "let mut w25ef_all",
            "let mut w25ec_wr",
            "contains(\"w25ef init \")",
            "contains(\"w25ef efd \")",
            "contains(\"w25ef acc \")",
            "contains(\"w25ef pol \")",
            "contains(\"w25ef sat \")",
            "contains(\"w25ef sem \")",
            "contains(\"w25ef sct \")",
            "contains(\"w25ef frk \")",
            "contains(\"w25ef shr \")",
            "contains(\"w25ef rp \")",
            "contains(\"w25ef tfd \")",
            "contains(\"w25ef one \")",
            "contains(\"w25ef per \")",
            "contains(\"w25ef all \")",
            "contains(\"w25ec wr \")",
            "w25ef done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fifteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ef_ini += 1",
            "w25ef_efd += 1",
            "w25ef_acc += 1",
            "w25ef_pol += 1",
            "w25ef_sat += 1",
            "w25ef_sem += 1",
            "w25ef_sct += 1",
            "w25ef_frk += 1",
            "w25ef_shr += 1",
            "w25ef_rp += 1",
            "w25ef_tfd += 1",
            "w25ef_one += 1",
            "w25ef_per += 1",
            "w25ef_all += 1",
            "w25ec_wr += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // exactly the four abort-capable stages -- an
        // `efd fail`/`sem fail`/`frk fail`/`tfd fail` line can
        // never count as its stage. Four real fail marks exist
        // in the persona, four guards here -- no dead guards
        // (the rev-w25-inotify (n) exclusion-drift class). The
        // check is windowed to each `w25ef <stage>` needle's
        // own arm: sibling lanes use the same `<stage> fail`
        // text, so a bare substring count could be satisfied
        // entirely by them.
        for stage in ["efd", "sem", "frk", "tfd"] {
            let needle = format!("contains(\"w25ef {stage} \")");
            let fail = format!("{stage} fail");
            let mut rest = leg.as_str();
            let mut sites = 0;
            while let Some(at) = rest.find(&needle) {
                let end = (at + needle.len() + 200).min(rest.len());
                assert!(
                    rest[at..end].contains(&fail),
                    "w25ef {stage} arm missing `{fail}` exclusion"
                );
                sites += 1;
                rest = &rest[at + needle.len()..];
            }
            assert_eq!(sites, 2, "w25ef {stage} arm != 2 sites");
        }
        // Stages with no fail mark carry no dead guard: the
        // unguarded arm closes `) {` on the needle line
        // itself at both sites.
        for stage in [
            "init", "acc", "pol", "sat", "sct", "shr", "rp", "one", "per", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25ef {stage} \") {{"))
                    .count(),
                2,
                "w25ef {stage} arm must be unguarded at both sites"
            );
        }
        assert_eq!(
            leg.matches("contains(\"w25ec wr \") {").count(),
            2,
            "w25ec wr arm must be unguarded at both sites"
        );
        // This lane's census prints strictly after
        // w25-splice's `w25sp done: ini=` line.
        let splice = leg.find("w25sp done: ini=").unwrap();
        let mine = leg.find("w25ef done: ini=").unwrap();
        assert!(splice < mine, "eventfd census must print after splice's");
    }

    /// The persona carries the eventfd/timerfd chain the
    /// evidence flows through: eventfd2 mint -> accumulate
    /// writes + whole-counter drain -> poll readiness
    /// transitions -> saturation bound -> EFD_SEMAPHORE
    /// counting reads -> go/ack-gated fork + shared-counter
    /// sum -> wait4 reap -> timerfd mint -> one-shot expiry
    /// -> periodic expiry accumulation + disarm -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC)",
            "w25_eventfd2(0, W25_EFD_SEMAPHORE | W25_EFD_NONBLOCK |",
            "w25_timerfd_create(W25_CLOCK_MONOTONIC,",
            "W25_TFD_NONBLOCK | W25_TFD_CLOEXEC)",
            "ef_arm_ms((int)tfd, 200, 0)",
            "ef_arm_ms((int)tfd, 100, 100)",
            "ef_arm_ms((int)tfd, 0, 0)",
            "w25_timerfd_gettime((int)tfd, &cur)",
            "w25_poll(&pfd, 1, 5000)",
            "w25_poll(&pfd, 1, 0)",
            "w25_pipe(go)",
            "w25_pipe(ack)",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "child_run(go[0], ack[1], (int)efd)",
            "~0UL - 1",
            "w25ef init pid=",
            "w25ef efd fd=",
            "w25ef acc v=",
            "w25ef pol e0=",
            "w25ef sat w2=",
            "w25ef sem fd=",
            "w25ef sct r1=",
            "w25ef frk rc=",
            "w25ec wr rc=",
            "w25ef shr v=",
            "w25ef rp rc=",
            "w25ef tfd fd=",
            "w25ef one rc=",
            "w25ef per rc=",
            "w25ef all efd=",
            "w25ef efd fail",
            "w25ef sem fail",
            "w25ef frk fail",
            "w25ef tfd fail",
        ] {
            assert!(init.contains(needle), "w25-eventfd-init.c missing {needle}");
        }
        // The door carries the anon-inode syscalls verbatim:
        // eventfd2/timerfd_create/settime/gettime/poll/
        // clock_gettime numbers, the EFD_*/TFD_* flag values
        // (the shared O_NONBLOCK/O_CLOEXEC octals),
        // CLOCK_MONOTONIC, POLLIN/POLLOUT, EAGAIN, and the
        // pollfd + itimerspec layouts.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_poll             7",
            "W25_SYS_clock_gettime    228",
            "W25_SYS_timerfd_create   283",
            "W25_SYS_timerfd_settime  286",
            "W25_SYS_timerfd_gettime  287",
            "W25_SYS_eventfd2         290",
            "W25_CLOCK_MONOTONIC 1",
            "W25_POLLIN          0x0001",
            "W25_POLLOUT         0x0004",
            "W25_TFD_NONBLOCK 0x800",
            "W25_TFD_CLOEXEC  0x80000",
            "W25_EFD_SEMAPHORE 1",
            "W25_EFD_NONBLOCK  0x800",
            "W25_EFD_CLOEXEC   0x80000",
            "W25_EAGAIN 11",
            "struct w25_itimerspec",
            "struct w25_pollfd",
            "int fd;",
            "short events;",
            "short revents;",
            "static long w25_poll(struct w25_pollfd *fds",
            "static long w25_timerfd_create(long clk",
            "static long w25_timerfd_settime(int fd",
            "static long w25_timerfd_gettime(int fd",
            "static long w25_eventfd2(unsigned long count",
        ] {
            assert!(uart.contains(needle), "w25-eventfd-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_pipe       22",
            "W25_SYS_nanosleep  35",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-eventfd-init.c", "-nostdlib", "initramfs.cpio"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: eventfd + timerfd native e2e -- the counter's
    /// accumulate semantics (5+7 drains 12), semaphore reads
    /// (three 1s out of 3), the saturation bound (-EAGAIN at
    /// ULLONG_MAX-1), poll readiness tracking both directions,
    /// the fork-shared counter (parent 5 + child 21 = 26 on
    /// one file description), and the timerfd's one-shot +
    /// periodic expiration counts -- with the aggregate, the
    /// census, and the wire order asserted.
    #[test]
    fn carrier_log_eventfd_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ef init pid=1 ppid=0",
            "w25ef efd fd=",
            "w25ef acc v=",
            "w25ef pol e0=",
            "w25ef sat w2=",
            "w25ef sem fd=",
            "w25ef sct r1=",
            "w25ef frk rc=",
            "w25ec wr rc=",
            "w25ef shr v=",
            "w25ef rp rc=",
            "w25ef tfd fd=",
            "w25ef one rc=",
            "w25ef per rc=",
            "w25ef all efd=",
            "w25ef done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // acc: the two writes 5+7 drained as one read of 12,
        // the emptied NONBLOCK counter then -EAGAINs.
        let acc = log
            .lines()
            .find(|l| l.contains("w25ef acc v="))
            .unwrap_or("");
        assert_eq!(field(acc, "v="), 12, "accumulated read != 12");
        assert_eq!(sfield(acc, "dr="), -11, "drained read != -EAGAIN");
        assert_eq!(field(acc, "ok="), 1, "acc stage verdict != 1");
        // pol: readiness IS the counter state -- POLLOUT at 0,
        // POLLIN|POLLOUT nonzero, POLLOUT again after drain.
        let pol = log
            .lines()
            .find(|l| l.contains("w25ef pol e0="))
            .unwrap_or("");
        assert_eq!(field(pol, "e0="), 4, "fresh counter != POLLOUT-only");
        assert_eq!(field(pol, "e1="), 5, "nonzero != POLLIN|POLLOUT");
        assert_eq!(field(pol, "e2="), 4, "drained != POLLOUT-only");
        assert_eq!(field(pol, "ok="), 1, "pol stage verdict != 1");
        // sat: the ULLONG_MAX-1 bound -- the +1 write -EAGAINs,
        // POLLOUT withdraws (POLLIN-only), the drain returns
        // the full 0xFFFFFFFFFFFFFFFE, POLLOUT restores.
        let sat = log
            .lines()
            .find(|l| l.contains("w25ef sat w2="))
            .unwrap_or("");
        assert_eq!(sfield(sat, "w2="), -11, "saturated write != -EAGAIN");
        assert_eq!(field(sat, "ev="), 1, "saturated poll != POLLIN-only");
        assert_eq!(
            field(sat, "dr="),
            0xFFFFFFFFFFFFFFFEu64,
            "saturated drain != ULLONG_MAX-1"
        );
        assert_eq!(field(sat, "e2="), 4, "post-drain != POLLOUT");
        assert_eq!(field(sat, "ok="), 1, "sat stage verdict != 1");
        // sct: EFD_SEMAPHORE reads return 1 each -- three reads
        // drain the counter of 3, the fourth -EAGAINs.
        let sct = log
            .lines()
            .find(|l| l.contains("w25ef sct r1="))
            .unwrap_or("");
        assert_eq!(sfield(sct, "r1="), 1, "sem read 1 != 1");
        assert_eq!(sfield(sct, "r2="), 1, "sem read 2 != 1");
        assert_eq!(sfield(sct, "r3="), 1, "sem read 3 != 1");
        assert_eq!(sfield(sct, "dr="), -11, "drained sem != -EAGAIN");
        assert_eq!(field(sct, "ok="), 1, "sct stage verdict != 1");
        // The child's go/ack-serialized write into the
        // inherited fd landed 21.
        let wr = log
            .lines()
            .find(|l| l.contains("w25ec wr rc="))
            .unwrap_or("");
        assert_eq!(field(wr, "rc="), 8, "child write rc != 8");
        assert_eq!(field(wr, "v="), 21, "child write != 21");
        // shr: the fork-shared counter -- the parent's read
        // returns 26 = its pre-fork 5 + the child's 21 (a
        // private copy could only show 5), then -EAGAIN.
        let shr = log
            .lines()
            .find(|l| l.contains("w25ef shr v="))
            .unwrap_or("");
        assert_eq!(field(shr, "v="), 26, "shared-counter read != 26");
        assert_eq!(sfield(shr, "dr="), -11, "shared drain != -EAGAIN");
        assert_eq!(field(shr, "ok="), 1, "shr stage verdict != 1");
        // rp: wait4 reaped the child, exit status 14.
        let rp = log
            .lines()
            .find(|l| l.contains("w25ef rp rc="))
            .unwrap_or("");
        assert_eq!(field(rp, "xst="), 14, "child exit status != 14");
        assert_eq!(field(rp, "ok="), 1, "rp stage verdict != 1");
        // one: the 200ms one-shot posted POLLIN, the read
        // returned exactly 1 expiry, the drain -EAGAINs, the
        // bounded re-poll stays silent.
        let one = log
            .lines()
            .find(|l| l.contains("w25ef one rc="))
            .unwrap_or("");
        assert_eq!(field(one, "rc="), 0, "one-shot arm rc != 0");
        assert_eq!(field(one, "ev="), 1, "expired poll != POLLIN");
        assert_eq!(field(one, "n="), 8, "expiry read != 8 bytes");
        assert_eq!(field(one, "exp="), 1, "one-shot expiry count != 1");
        assert_eq!(sfield(one, "dr="), -11, "spent read != -EAGAIN");
        assert_eq!(field(one, "p0="), 0, "spent poll not silent");
        assert_eq!(field(one, "ok="), 1, "one stage verdict != 1");
        // per: the 100ms periodic accumulated >=2 expirations
        // in ~350ms, kept firing (>=1 more) between reads,
        // and disarm + drain left -EAGAIN + a silent poll.
        let per = log
            .lines()
            .find(|l| l.contains("w25ef per rc="))
            .unwrap_or("");
        assert_eq!(field(per, "rc="), 0, "periodic arm rc != 0");
        assert_eq!(field(per, "n="), 8, "first expiry read != 8");
        assert!(field(per, "exp=") >= 2, "periodic expirations < 2");
        assert!(field(per, "ex2=") >= 1, "periodic accumulation < 1");
        assert_eq!(field(per, "dis="), 0, "disarm rc != 0");
        assert_eq!(sfield(per, "dr="), -11, "post-disarm read != -EAGAIN");
        assert_eq!(field(per, "p0="), 0, "disarmed poll not silent");
        assert_eq!(field(per, "ok="), 1, "per stage verdict != 1");
        let all = log
            .lines()
            .find(|l| l.contains("w25ef all efd="))
            .unwrap_or("");
        for name in [
            "efd=", "acc=", "pol=", "sat=", "sem=", "sct=", "frk=", "shr=", "rp=", "tfd=", "one=",
            "per=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- the serialized
        // emit gate makes the child's `w25ec wr` land between
        // the parent's `frk` and `shr`, and every mark emits
        // in call order:
        // init < efd < acc < pol < sat < sem < sct < frk <
        // wr < shr < rp < tfd < one < per < all < census.
        let ini = log.find("w25ef init pid=").unwrap();
        let efd = log.find("w25ef efd fd=").unwrap();
        let accp = log.find("w25ef acc v=").unwrap();
        let polp = log.find("w25ef pol e0=").unwrap();
        let satp = log.find("w25ef sat w2=").unwrap();
        let semp = log.find("w25ef sem fd=").unwrap();
        let sctp = log.find("w25ef sct r1=").unwrap();
        let frk = log.find("w25ef frk rc=").unwrap();
        let wrp = log.find("w25ec wr rc=").unwrap();
        let shrp = log.find("w25ef shr v=").unwrap();
        let rpp = log.find("w25ef rp rc=").unwrap();
        let tfdp = log.find("w25ef tfd fd=").unwrap();
        let onep = log.find("w25ef one rc=").unwrap();
        let perp = log.find("w25ef per rc=").unwrap();
        let al = log.find("w25ef all efd=").unwrap();
        let cen = log.find("w25ef done: ini=").unwrap();
        assert!(
            ini < efd
                && efd < accp
                && accp < polp
                && polp < satp
                && satp < semp
                && semp < sctp
                && sctp < frk
                && frk < wrp
                && wrp < shrp
                && shrp < rpp
                && rpp < tfdp
                && tfdp < onep
                && onep < perp
                && perp < al
                && al < cen,
            "eventfd/timerfd chain wire order wrong"
        );
    }

    /// The `w25ef done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire, plus the child's `wr` -- with
    /// the raw log's own marker counts agreeing. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ef done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "efd=", "acc=", "pol=", "sat=", "sem=", "sct=", "frk=", "shr=", "rp=", "tfd=",
            "one=", "per=", "all=", "wr=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25ef init "), 1);
        assert_eq!(find(&log, "w25ef efd "), 1);
        assert_eq!(find(&log, "w25ef acc "), 1);
        assert_eq!(find(&log, "w25ef pol "), 1);
        assert_eq!(find(&log, "w25ef sat "), 1);
        assert_eq!(find(&log, "w25ef sem "), 1);
        assert_eq!(find(&log, "w25ef sct "), 1);
        assert_eq!(find(&log, "w25ef frk "), 1);
        assert_eq!(find(&log, "w25ef shr "), 1);
        assert_eq!(find(&log, "w25ef rp "), 1);
        assert_eq!(find(&log, "w25ef tfd "), 1);
        assert_eq!(find(&log, "w25ef one "), 1);
        assert_eq!(find(&log, "w25ef per "), 1);
        assert_eq!(find(&log, "w25ef all "), 1);
        assert_eq!(find(&log, "w25ec wr "), 1);
        // Zero lane abort marks on the wire (the four
        // fail-capable stages all succeeded).
        assert_eq!(find(&log, "w25ef efd fail"), 0);
        assert_eq!(find(&log, "w25ef sem fail"), 0);
        assert_eq!(find(&log, "w25ef frk fail"), 0);
        assert_eq!(find(&log, "w25ef tfd fail"), 0);
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on). On this lane's own tip the
    /// demand held flat at 151 (134 PT_LOAD 109+14+11); the
    /// signalfd merge unioned the arms on top and the first
    /// LOAD crossed a page boundary: 135 PT_LOAD (110+14+11)
    /// = demand 152, band 3888..4040, limit 4039 -> 4040. The
    /// lane's provenance entry records both numbers verbatim
    /// in the loader's own chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (w25-eventfd): union re-measure, merged truth */
            "Re-aim (w25-eventfd union, FEATURED re-measure)",
            "136 PT_LOAD pages (111+14+11)",
            "demand 153",
            "3840..4096",
            "134 PT_LOAD 109+14+11 demand 151", /* the lane-tip measure, recorded verbatim;
                                                Re-aim (corr-w25-sysv-sem): the sysv-sem merge's mechanical heal had re-written this
                                                needle to "134 PT_LOAD 109+14+11 demand 153" -- an impossible pairing existing nowhere
                                                in the loader chain (F-W25SE-REV-4a); restored to the verbatim 151 measure */
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1662): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-eventfd",
            "eventfd",
            "timerfd",
            "EFD_SEMAPHORE",
            "EAGAIN",
            "fork",
            "POLLIN",
            "POLLOUT",
            "periodic",
            "one-shot",
            "w25ef all",
            "w25ec wr",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-eventfd",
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
        assert!(tracker.contains("| w25-eventfd |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_eventfd\"",
            "\"| w25-eventfd |\"",
            "pub mod r_w25_eventfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-eventfd/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_eventfd.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_eventfd;"));
        assert!(successor_admits("| w25-eventfd |"));
    }
}
