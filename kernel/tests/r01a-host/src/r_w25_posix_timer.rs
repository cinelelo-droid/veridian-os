//! Lane `w25-posix-timer`: host pins for the guest's POSIX
//! per-process timer surface proven end to end for the first
//! time as a dedicated persona path. Evidence carried verbatim
//! in `kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the underlying plumbing this lane rides:
//! the guest tick (w24-guest-tick) is the real clock source the
//! timers expire on, signal delivery end to end
//! (w25-signal-delivery: rt_sigaction SA_SIGINFO + the blocked-
//! pending coalescing semantics), and timerfd expiry on the
//! same committed bzImage+carrier (w25-eventfd's `w25ef one
//! exp=1` / `w25ef per exp=4` -- the kernel's posix-timers.c
//! core expiring, just not yet via the timer_create syscall
//! ABI). The POSIX timer API itself -- timer_create(2),
//! timer_settime, timer_gettime, timer_getoverrun,
//! timer_delete -- was never exercised. This lane's persona
//! (one static -nostdlib binary packed as a standalone
//! initramfs, all in pid 1 -- no fork) runs:
//! rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER) ->
//! timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL, signo 10,
//! sigval = a 64-bit cookie) -> a 50ms one-shot arm ->
//! timer_gettime armed (it_value nonzero, `gta`) -> the expiry
//! posts a real signal, the handler latches the delivery
//! fields into a once-only memory snapshot, and main's
//! `dlv`/`hdl` print it verbatim at the next safe point:
//! si_code == SI_TIMER (-2), si_tid the create-returned id,
//! and the full
//! 8-byte si_value round-trip of the caller's union sigval ->
//! timer_gettime post-expiry reads it_value == 0 (`gtz`).
//! Then the deliberate handler-late overrun leg: SIGUSR1
//! masked (`blk`), tidA re-armed 10ms/10ms (`rm2`), an ~85ms
//! wait budget of masked expirations coalescing onto the one
//! pending standard-signal instance (the real masked span is
//! flush-dominated: ~3,640 guest-ms on the raced clock), and
//! the unblock's return path delivers it -- the
//! handler's `odv` reports si_overrun >= 1 before `unb` even
//! prints, and timer_getoverrun's own syscall read agrees
//! (`gto`). timer_delete then proves the deleted timer never
//! fires (`dng`: post-delete drain, hit count frozen across a
//! multi-interval window). A fresh timer (`cr2`) armed
//! 30ms/30ms proves the repeating form: 2+ deliveries with
//! monotonic CLOCK_MONOTONIC stamps the handler recorded
//! (`rep`), and delete stops further delivery (`neg`: frozen
//! again). The `nvr` leg arms a third timer 60 SECONDS out and
//! deletes inside the arm window: the hit count stays zero --
//! a deleted-before-first-expiry timer never fires.
//!
//! Census discipline (dispatch contract): every counted
//! `w25tm <stage>` mark emits ONLY after its stage's rc check
//! passes -- an aborting stage emits `w25tm fail <stage>`
//! instead, a line the stage needles structurally cannot
//! alias (the `fail` token sits between the prefix and the
//! stage name), so the census needs zero fail-exclusion
//! guards (the F-W25EFD-REV-1 emit-before-check defect class
//! cannot exist here). Honest bound: a -ENOSYS answer on
//! timer_create would mark `fail cre` and park -- the census
//! then records zero armed stages. Handler-side emits are
//! bounded by a consumed emit flag: `dlv`/`hdl`/`odv` print
//! once each; the repeating stage's deliveries ride the hit
//! counter and the `rep` line, not per-delivery traffic.
//! The leg's `w25tm done` census counts the 22 stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census pages demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-posix-timer-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-posix-timer-uart.h";
    const SIG_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-posix-timer-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_TIMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-timer.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the dlv/odv legs' si_code
    /// field carries the verbatim -2 of SI_TIMER).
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
    /// present at tip: the 22 per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25tm done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25tm fail cre`), which no `w25tm cre ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25tm_ini",
            "let mut w25tm_ins",
            "let mut w25tm_cre",
            "let mut w25tm_arm",
            "let mut w25tm_gta",
            "let mut w25tm_dlv",
            "let mut w25tm_hdl",
            "let mut w25tm_gtz",
            "let mut w25tm_blk",
            "let mut w25tm_rm2",
            "let mut w25tm_unb",
            "let mut w25tm_odv",
            "let mut w25tm_gto",
            "let mut w25tm_del",
            "let mut w25tm_dng",
            "let mut w25tm_cr2",
            "let mut w25tm_rp2",
            "let mut w25tm_rep",
            "let mut w25tm_dl2",
            "let mut w25tm_neg",
            "let mut w25tm_nvr",
            "let mut w25tm_all",
            "contains(\"w25tm ini \")",
            "contains(\"w25tm ins \")",
            "contains(\"w25tm cre \")",
            "contains(\"w25tm arm \")",
            "contains(\"w25tm gta \")",
            "contains(\"w25tm dlv \")",
            "contains(\"w25tm hdl \")",
            "contains(\"w25tm gtz \")",
            "contains(\"w25tm blk \")",
            "contains(\"w25tm rm2 \")",
            "contains(\"w25tm unb \")",
            "contains(\"w25tm odv \")",
            "contains(\"w25tm gto \")",
            "contains(\"w25tm del \")",
            "contains(\"w25tm dng \")",
            "contains(\"w25tm cr2 \")",
            "contains(\"w25tm rp2 \")",
            "contains(\"w25tm rep \")",
            "contains(\"w25tm dl2 \")",
            "contains(\"w25tm neg \")",
            "contains(\"w25tm nvr \")",
            "contains(\"w25tm all \")",
            "w25tm done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same 22 scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25tm_ini += 1",
            "w25tm_ins += 1",
            "w25tm_cre += 1",
            "w25tm_arm += 1",
            "w25tm_gta += 1",
            "w25tm_dlv += 1",
            "w25tm_hdl += 1",
            "w25tm_gtz += 1",
            "w25tm_blk += 1",
            "w25tm_rm2 += 1",
            "w25tm_unb += 1",
            "w25tm_odv += 1",
            "w25tm_gto += 1",
            "w25tm_del += 1",
            "w25tm_dng += 1",
            "w25tm_cr2 += 1",
            "w25tm_rp2 += 1",
            "w25tm_rep += 1",
            "w25tm_dl2 += 1",
            "w25tm_neg += 1",
            "w25tm_nvr += 1",
            "w25tm_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25tm fail").count(),
            0,
            "a w25tm fail guard would be dead code"
        );
    }

    /// The persona carries the timer chain the evidence flows
    /// through: SA_SIGINFO install + timer_create(CLOCK_MONOTONIC,
    /// SIGEV_SIGNAL, signo 10, cookie sigval) + the 50ms one-shot
    /// settime + armed gettime + the in-handler dlv/hdl verdicts
    /// (si_code == SI_TIMER, si_value round-trip) + zero gettime +
    /// the blocked repeating re-arm + unblock delivery overrun +
    /// timer_getoverrun + delete + the frozen drain + the fresh
    /// 30ms/30ms repeating timer's monotonic deliveries + delete
    /// + the arm-then-delete never-fires negative.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-posix-timer-uart.h",
            "w25_rt_sigaction(W25_SIGUSR1, act,",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidA)",
            "w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidB)",
            "w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidC)",
            "w25_timer_settime(tidA, 0, &its,",
            "w25_timer_settime(tidB, 0, &its,",
            "w25_timer_settime(tidC, 0, &its,",
            "w25_timer_gettime(tidA, &cur)",
            "w25_timer_getoverrun(tidA)",
            "w25_timer_delete(tidA)",
            "w25_timer_delete(tidB)",
            "w25_timer_delete(tidC)",
            "w25_rt_sigprocmask(W25_SIG_BLOCK, &mask,",
            "w25_rt_sigprocmask(W25_SIG_UNBLOCK, &mask,",
            "it_value.tv_nsec = 50000000",
            "it_interval.tv_nsec = 10000000",
            "it_interval.tv_nsec = 30000000",
            "it_value.tv_sec = 60",
            "W25_COOKIE_A",
            "W25_COOKIE_B",
            "code == W25_SI_TIMER",
            "val == w25tm_expect",
            "si[0]",
            "si[2]",
            "si[4]",
            "si[5]",
            "w25tm_handler(int sig, void *info, void *uctx)",
            "w25tm_restorer",
            "movq $15, %%rax",
            "w25tm_route",
            "w25tm_expect",
            "++w25tm_hit[route]",
            "w25tm_f_dlv",
            "w25tm_f_odv",
            "w25tm_ok_dlv",
            "w25tm_ok_odv",
            "ovr >= 1",
            "w25tm_hit[2] >= 2",
            "w25tm_hit[3] == 0",
            "w25_exit_group(0)",
            "veridian-ldd guest: w25tm ini pid=",
            "veridian-ldd guest: w25tm ins rc=",
            "veridian-ldd guest: w25tm cre rc=",
            "veridian-ldd guest: w25tm arm rc=",
            "veridian-ldd guest: w25tm gta rc=",
            "veridian-ldd guest: w25tm dlv sig=",
            "veridian-ldd guest: w25tm hdl val=0x",
            "veridian-ldd guest: w25tm gtz rc=",
            "veridian-ldd guest: w25tm blk rc=",
            "veridian-ldd guest: w25tm rm2 rc=",
            "veridian-ldd guest: w25tm unb rc=",
            "veridian-ldd guest: w25tm odv sig=",
            "veridian-ldd guest: w25tm gto rc=",
            "veridian-ldd guest: w25tm del rc=",
            "veridian-ldd guest: w25tm dng n=",
            "veridian-ldd guest: w25tm cr2 rc=",
            "veridian-ldd guest: w25tm rp2 rc=",
            "veridian-ldd guest: w25tm rep n=",
            "veridian-ldd guest: w25tm dl2 rc=",
            "veridian-ldd guest: w25tm neg n=",
            "veridian-ldd guest: w25tm nvr fz=",
            "veridian-ldd guest: w25tm all ins=",
            "veridian-ldd guest: w25tm fail ",
            "void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // Every stage has its abort path: the generic `fail`
        // printer is invoked per stage, each call carrying the
        // stage name that lands between the prefix and the
        // stage on the wire -- the census needles can
        // structurally never match those lines.
        for stage in [
            "fail(&ln, \"ins\")",
            "fail(&ln, \"cre\")",
            "fail(&ln, \"arm\")",
            "fail(&ln, \"gta\")",
            "fail(&ln, \"dlv\")",
            "fail(&ln, \"gtz\")",
            "fail(&ln, \"blk\")",
            "fail(&ln, \"rm2\")",
            "fail(&ln, \"unb\")",
            "fail(&ln, \"odv\")",
            "fail(&ln, \"gto\")",
            "fail(&ln, \"del\")",
            "fail(&ln, \"dng\")",
            "fail(&ln, \"cr2\")",
            "fail(&ln, \"rp2\")",
            "fail(&ln, \"rep\")",
            "fail(&ln, \"dl2\")",
            "fail(&ln, \"neg\")",
            "fail(&ln, \"nvr\")",
        ] {
            assert!(init.contains(stage), "persona missing abort site {stage}");
        }
        let fail_marks = init.matches("w25tm fail ").count() + init.matches("fail(&ln,").count();
        assert!(fail_marks >= 10, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract inside w25_main: install <
        // create < arm < armed-gettime < block < re-arm <
        // unblock < getoverrun < delete < second create <
        // repeat arm < second delete < third create < third
        // delete < the aggregate (the handler snapshots the
        // dlv/hdl/odv fields but never writes COM1 -- the
        // marks emit from main at the safe point).
        let ins = init.find("w25_rt_sigaction(W25_SIGUSR1").unwrap();
        let cre = init
            .find("w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidA)")
            .unwrap();
        let arm = init.find("w25_timer_settime(tidA, 0, &its,").unwrap();
        let gta = init.find("w25_timer_gettime(tidA, &cur)").unwrap();
        let blk = init.find("w25_rt_sigprocmask(W25_SIG_BLOCK").unwrap();
        let rm2 = init.find("it_interval.tv_nsec = 10000000").unwrap();
        let unb = init.find("w25_rt_sigprocmask(W25_SIG_UNBLOCK").unwrap();
        let gto = init.find("w25_timer_getoverrun(tidA)").unwrap();
        let del = init.find("w25_timer_delete(tidA)").unwrap();
        let cr2 = init
            .find("w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidB)")
            .unwrap();
        let rp2 = init.find("w25_timer_settime(tidB, 0, &its,").unwrap();
        let dl2 = init.find("w25_timer_delete(tidB)").unwrap();
        let cr3 = init
            .find("w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidC)")
            .unwrap();
        let dl3 = init.find("w25_timer_delete(tidC)").unwrap();
        let all = init.find("w25tm all ins=").unwrap();
        assert!(
            ins < cre
                && cre < arm
                && arm < gta
                && gta < blk
                && blk < rm2
                && rm2 < unb
                && unb < gto
                && gto < del
                && del < cr2
                && cr2 < rp2
                && rp2 < dl2
                && dl2 < cr3
                && cr3 < dl3
                && dl3 < all,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-sig-uart.h",
            "W25_SYS_timer_create     222",
            "W25_SYS_timer_settime    223",
            "W25_SYS_timer_gettime    224",
            "W25_SYS_timer_getoverrun 225",
            "W25_SYS_timer_delete     226",
            "W25_SYS_clock_gettime    228",
            "W25_CLOCK_MONOTONIC 1",
            "W25_SIGEV_SIGNAL    0",
            "W25_SI_TIMER        (-2)",
            "struct w25_sigevent",
            "struct w25_itimerspec",
            "w25_sc3(W25_SYS_timer_create",
            "w25_sc4(W25_SYS_timer_settime",
            "w25_sc2(W25_SYS_timer_gettime",
            "w25_sc1(W25_SYS_timer_getoverrun",
            "w25_sc1(W25_SYS_timer_delete",
            "w25_sc2(W25_SYS_clock_gettime",
            "w25_ln_i64",
            "w25_ln_hex16",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The sig layer this lane rides is byte-frozen by the
        // w25-signal-delivery lane's pins -- SA_SIGINFO, the
        // restorer contract, the mask ops.
        let sig = read_anchor(SIG_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigprocmask 14",
            "W25_SYS_rt_sigreturn   15",
            "W25_SIG_BLOCK   0",
            "W25_SIG_UNBLOCK 1",
            "W25_SIGUSR1 10",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "W25_SIGBIT(n)",
            "w25_rt_sigaction",
            "w25_rt_sigprocmask",
        ] {
            assert!(sig.contains(needle), "sig header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/ioctl/mount/nanosleep/pause/getpid)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-posix-timer-initramfs",
            "w25-posix-timer-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25tm] wrote",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole timer chain
    /// verbatim and in causal order -- the wire order IS the
    /// proof: ini < ins < cre < arm < gta < dlv < hdl < gtz <
    /// blk < rm2 < unb < odv < gto < del < dng < cr2 < rp2 <
    /// rep < dl2 < neg < nvr < all < census (the unblock-path
    /// delivery lands inside the sigprocmask return path; the
    /// `unb` mark prints on return, `odv` right after from
    /// the handler's snapshot).
    #[test]
    fn carrier_log_timer_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25tm ini pid=1 ppid=0",
            "w25tm ins rc=0",
            "w25tm cre rc=0 tid=",
            "w25tm arm rc=0 ns=50000000",
            "w25tm gta rc=0 v=",
            "w25tm dlv sig=10 sno=10 code=-2 tid=",
            "w25tm hdl val=0x25c0ffee1122aa55 ok=1",
            "w25tm gtz rc=0 v=0 ok=1",
            "w25tm blk rc=0",
            "w25tm rm2 rc=0 ns=10000000",
            "w25tm odv sig=10 sno=10 code=-2 tid=",
            "w25tm unb rc=0 hit=",
            "w25tm gto rc=0 gto=",
            "w25tm del rc=0",
            "w25tm dng n=",
            "w25tm cr2 rc=0 tid=",
            "w25tm rp2 rc=0 ns=30000000",
            "w25tm rep n=",
            "w25tm dl2 rc=0",
            "w25tm neg n=",
            "w25tm nvr fz=1 n=0",
            "w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1",
            "w25tm done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The one-shot delivery decoded real: si_signo and the
        // handler's sig arg both 10, si_code verbatim -2
        // (SI_TIMER), overrun 0 on a single expiry.
        let dlv = log
            .lines()
            .find(|l| l.contains("w25tm dlv sig="))
            .unwrap_or("");
        assert_eq!(sfield(dlv, "sig="), 10, "dlv sig != 10");
        assert_eq!(sfield(dlv, "sno="), 10, "dlv si_signo != 10");
        assert_eq!(sfield(dlv, "code="), -2, "dlv si_code != SI_TIMER");
        assert_eq!(field(dlv, "ovr="), 0, "one-shot overrun != 0");
        // The si_value round-trip: the handler read back the
        // exact 64-bit cookie the caller armed.
        let hdl = log
            .lines()
            .find(|l| l.contains("w25tm hdl val="))
            .unwrap_or("");
        assert!(
            hdl.contains("val=0x25c0ffee1122aa55"),
            "si_value round-trip wrong"
        );
        assert_eq!(field(hdl, "ok="), 1, "hdl verdict not ok");
        // Armed gettime read it_value nonzero; the post-expiry
        // read is zero.
        let gta = log
            .lines()
            .find(|l| l.contains("w25tm gta rc="))
            .unwrap_or("");
        assert!(field(gta, "v=") > 0, "armed it_value zero");
        assert_eq!(field(gta, "ok="), 1, "gta verdict not ok");
        let gtz = log
            .lines()
            .find(|l| l.contains("w25tm gtz rc="))
            .unwrap_or("");
        assert_eq!(field(gtz, "v="), 0, "spent it_value nonzero");
        // The handler-late overrun: the kernel attached the
        // coalesced count to the pending instance -- si_overrun
        // >= 1 -- and the syscall's own getoverrun read agrees.
        let odv = log
            .lines()
            .find(|l| l.contains("w25tm odv sig="))
            .unwrap_or("");
        assert!(sfield(odv, "ovr=") >= 1, "si_overrun < 1");
        assert_eq!(field(odv, "ok="), 1, "odv verdict not ok");
        let gto = log
            .lines()
            .find(|l| l.contains("w25tm gto rc="))
            .unwrap_or("");
        assert!(sfield(gto, "gto=") >= 1, "timer_getoverrun < 1");
        // The deleted timer never fired again: the post-delete
        // drain froze the hit count.
        let dng = log
            .lines()
            .find(|l| l.contains("w25tm dng n="))
            .unwrap_or("");
        assert_eq!(field(dng, "fz="), 1, "post-delete hit count moved");
        // The repeating timer: 2+ deliveries with monotonic
        // stamps.
        let rep = log
            .lines()
            .find(|l| l.contains("w25tm rep n="))
            .unwrap_or("");
        assert!(field(rep, "n=") >= 2, "repeating deliveries < 2");
        assert_eq!(field(rep, "mono="), 1, "delivery stamps not monotonic");
        let neg = log
            .lines()
            .find(|l| l.contains("w25tm neg n="))
            .unwrap_or("");
        assert_eq!(field(neg, "fz="), 1, "dl2 hit count moved");
        // The arm-then-delete negative: zero deliveries, and
        // the delete provably landed inside the 60s arm
        // window (w < 60000 guest-ms between arm and the
        // delete's return).
        let nvr = log
            .lines()
            .find(|l| l.contains("w25tm nvr fz="))
            .unwrap_or("");
        assert_eq!(field(nvr, "n="), 0, "deleted timer fired");
        assert!(field(nvr, "w=") < 60000, "delete outside arm window");
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25tm all ins="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25tm fail ins",
            "w25tm fail cre",
            "w25tm fail arm",
            "w25tm fail gta",
            "w25tm fail dlv",
            "w25tm fail gtz",
            "w25tm fail blk",
            "w25tm fail rm2",
            "w25tm fail unb",
            "w25tm fail odv",
            "w25tm fail gto",
            "w25tm fail del",
            "w25tm fail dng",
            "w25tm fail cr2",
            "w25tm fail rp2",
            "w25tm fail rep",
            "w25tm fail dl2",
            "w25tm fail neg",
            "w25tm fail nvr",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof -- unb precedes odv
        // because the delivery lands inside the unblock's
        // return path and main prints its own rc mark first.
        let ini = log.find("w25tm ini pid=").unwrap();
        let ins = log.find("w25tm ins rc=").unwrap();
        let cre = log.find("w25tm cre rc=").unwrap();
        let arm = log.find("w25tm arm rc=").unwrap();
        let gta2 = log.find("w25tm gta rc=").unwrap();
        let dlv2 = log.find("w25tm dlv sig=").unwrap();
        let hdl2 = log.find("w25tm hdl val=").unwrap();
        let gtz2 = log.find("w25tm gtz rc=").unwrap();
        let blk = log.find("w25tm blk rc=").unwrap();
        let rm2 = log.find("w25tm rm2 rc=").unwrap();
        let unb = log.find("w25tm unb rc=").unwrap();
        let odv2 = log.find("w25tm odv sig=").unwrap();
        let gto2 = log.find("w25tm gto rc=").unwrap();
        let del = log.find("w25tm del rc=").unwrap();
        let dng2 = log.find("w25tm dng n=").unwrap();
        let cr2 = log.find("w25tm cr2 rc=").unwrap();
        let rp2 = log.find("w25tm rp2 rc=").unwrap();
        let rep2 = log.find("w25tm rep n=").unwrap();
        let dl2 = log.find("w25tm dl2 rc=").unwrap();
        let neg2 = log.find("w25tm neg n=").unwrap();
        let nvr = log.find("w25tm nvr fz=").unwrap();
        let allp = log.find("w25tm all ins=").unwrap();
        let cen = log.find("w25tm done: ini=").unwrap();
        assert!(
            ini < ins
                && ins < cre
                && cre < arm
                && arm < gta2
                && gta2 < dlv2
                && dlv2 < hdl2
                && hdl2 < gtz2
                && gtz2 < blk
                && blk < rm2
                && rm2 < unb
                && unb < odv2
                && odv2 < gto2
                && gto2 < del
                && del < dng2
                && dng2 < cr2
                && cr2 < rp2
                && rp2 < rep2
                && rep2 < dl2
                && dl2 < neg2
                && neg2 < nvr
                && nvr < allp
                && allp < cen,
            "timer chain wire order wrong"
        );
    }

    /// The `w25tm done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark -- with the raw log's own marker counts agreeing.
    /// A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25tm done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("ins=", 1),
            ("cre=", 1),
            ("arm=", 1),
            ("gta=", 1),
            ("dlv=", 1),
            ("hdl=", 1),
            ("gtz=", 1),
            ("blk=", 1),
            ("rm2=", 1),
            ("unb=", 1),
            ("odv=", 1),
            ("gto=", 1),
            ("del=", 1),
            ("dng=", 1),
            ("cr2=", 1),
            ("rp2=", 1),
            ("rep=", 1),
            ("dl2=", 1),
            ("neg=", 1),
            ("nvr=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25tm ini ",
            "w25tm ins ",
            "w25tm cre ",
            "w25tm arm ",
            "w25tm gta ",
            "w25tm dlv ",
            "w25tm hdl ",
            "w25tm gtz ",
            "w25tm blk ",
            "w25tm rm2 ",
            "w25tm unb ",
            "w25tm odv ",
            "w25tm gto ",
            "w25tm del ",
            "w25tm dng ",
            "w25tm cr2 ",
            "w25tm rp2 ",
            "w25tm rep ",
            "w25tm dl2 ",
            "w25tm neg ",
            "w25tm nvr ",
            "w25tm all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages
    /// demanded: the 22 w25tm census arms + the `w25tm done`
    /// print grew the FEATURED union ELF's first PT_LOAD one
    /// page -- re-measured on the built ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on): 140 PT_LOAD pages (115+14+11),
    /// demand 157, band re-aimed 3888..4045 inside the same
    /// fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-posix-timer",
            "140 PT_LOAD",
            "demand 157",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1690): limit: 4045->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim
    /// goal evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-posix-timer",
            "timer_create",
            "timer_settime",
            "timer_gettime",
            "timer_getoverrun",
            "timer_delete",
            "CLOCK_MONOTONIC",
            "SIGEV_SIGNAL",
            "SIGUSR1",
            "SI_TIMER",
            "si_value",
            "si_overrun",
            "SA_SIGINFO",
            "w25tm all",
            "w25tm done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-posix-timer",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negations, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-posix-timer |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_posix_timer\"",
            "\"| w25-posix-timer |\"",
            "pub mod r_w25_posix_timer;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-posix-timer/**/*.log",
            "!kernel/logs/w25-posix-timer/**/*.txt",
        ] {
            assert!(
                gitignore.contains(needle),
                "gitignore negation missing: {needle}"
            );
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_posix_timer.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_posix_timer;"));
        assert!(successor_admits("| w25-posix-timer |"));
    }
}
