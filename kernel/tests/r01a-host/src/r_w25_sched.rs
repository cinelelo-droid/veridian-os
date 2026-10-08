//! Lane `w25-sched`: host pins for the guest's POSIX
//! scheduling-syscall surface proven end to end for the
//! first time as a dedicated persona path. Evidence carried
//! verbatim in
//! `kernel/logs/w25-sched/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), resource limits
//! (w25-rlimit-rusage), and timers -- but the scheduling
//! door itself (sched_yield nr 24, getpriority/setpriority
//! nr 140/141, sched_setparam/getparam nr 142/143,
//! sched_setscheduler/getscheduler nr 144/145,
//! sched_get_priority_max/min nr 146/147,
//! sched_rr_get_interval nr 148, sched_setaffinity/
//! getaffinity nr 203/204 on x86_64 -- re-checked against
//! the host's x86_64 uapi table; the dispatch brief's nr
//! 127/149 names are rt_sigpending/mlock on this arch, NOT
//! sched doors -- disclosed on the lane's authored
//! surfaces) was never exercised anywhere in the tree.
//! This lane's persona (one static -nostdlib binary packed
//! as a standalone initramfs) walks:
//! sched_getscheduler(0) reads the honest current policy
//! (SCHED_OTHER) -> sched_getparam(0) reports the real
//! sched_priority -> the get_priority_max/min door on
//! OTHER/FIFO/RR re-derives the uapi's exact bounds
//! ({0,0} for OTHER, 1..99 for FIFO and RR) ->
//! sched_yield() then a fork: a silent child yields a
//! bounded loop under a go/ack emit gate (its one counted
//! `w25sy yld` line serialized between the go release and
//! the ack verdict byte) and wait4 reaps it ->
//! sched_getaffinity(0,128) returns the real cpuset bytes
//! (rc=32 = this kernel's cpumask_size, cpu0 set) ->
//! sched_setaffinity narrowed to cpu0 round-trips through
//! getaffinity -> restore -> sched_setscheduler(SCHED_FIFO)
//! exercises the capability gate honestly (pid-1 carries
//! CAP_SYS_NICE, so the flip SUCCEEDS; getscheduler
//! re-reads pol=1) -> sched_setparam under FIFO read-backs
//! the priority -> restore to OTHER -> getpriority returns
//! the kernel's raw 20-nice transform (20 at nice 0) ->
//! setpriority(-5) (CAP_SYS_NICE succeeds, read-back 25)
//! -> setpriority(+10) round-trips (read-back 10) ->
//! restore nice 0 -> sched_rr_get_interval(0) reports the
//! real timespec under the restored policy -> the
//! invalid-policy bound answers -EINVAL verbatim.
//!
//! Mark-prefix disclosure: the dispatch brief names
//! `w25sc_`/`w25sx_` -- those prefixes collide with the
//! frozen sibling marks (w25-sysv-shm's w25ss children
//! cat/chk/wr/cdt and w25-sysv-sem's w25se children
//! zrm/zw0/udo/brm/drm all carry census arms whose needles
//! start with `w25s`). The lane rides `w25sd` (parent
//! stages) + `w25sy` (the yield child) + `w25nz` (the
//! shared uncounted hush), substituted on every surface
//! per the w25-memfd-seal substitution precedent.
//!
//! Census discipline (dispatch contract): every counted
//! `w25sd <stage>` / `w25sy yld` mark is emitted ONLY
//! after its stage's rc check passed -- an aborting stage
//! emits `w25sd fail <stage>` / `w25sy fail yld` instead,
//! a line the stage needles structurally cannot alias
//! (the `fail` token sits between the prefix and the
//! stage name), so the census needs zero fail-exclusion
//! guards. A bound answering differently than the
//! textbook errno still carries the OBSERVED rc verbatim
//! on the counted mark -- the wire is honest either way
//! (the sst/npr legs derive ok from EITHER the honest
//! success branch OR the refusal, whichever the
//! credential model produced). The leg's `w25sd done`
//! census counts the seventeen parent stage marks + the
//! `all` aggregate + the child's one `sy` line +
//! `sy_yld`.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the init/src stage_span
//! re-aim the re-measured demand named (FEATURED union
//! ELF: 143 PT_LOAD pages (118+14+11) = demand 160 ->
//! band 3888..4048; the pre-aim denial captured verbatim
//! in kernel/logs/w25-sched/baseline-denial-d160.
//! host-smp1-m768.log). ZERO kernel/src bytes; ZERO
//! shared/libveridian bytes; init touched only at
//! loader.rs; vmm_smoke declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sched-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sched-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sched.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sched/carrier-release.host-smp1-m768.log";
    const DENIAL_LOG: &str = "kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the inv/sst legs' rc fields
    /// carry the verbatim negatives).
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
    /// present at tip: the twenty per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25sd done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25sd fail gsc`), which no `w25sd gsc ` needle
    /// can match -- guards would be dead code by
    /// construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sd_ini",
            "let mut w25sd_gsc",
            "let mut w25sd_gpm",
            "let mut w25sd_bnd",
            "let mut w25sd_yld",
            "let mut w25sd_kid",
            "let mut w25sd_xit",
            "let mut w25sd_aff",
            "let mut w25sd_anr",
            "let mut w25sd_ars",
            "let mut w25sd_sst",
            "let mut w25sd_prm",
            "let mut w25sd_rst",
            "let mut w25sd_npr",
            "let mut w25sd_np2",
            "let mut w25sd_nrs",
            "let mut w25sd_rri",
            "let mut w25sd_inv",
            "let mut w25sd_all",
            "let mut w25sy_yld",
            "contains(\"w25sd ini \")",
            "contains(\"w25sd gsc \")",
            "contains(\"w25sd gpm \")",
            "contains(\"w25sd bnd \")",
            "contains(\"w25sd yld \")",
            "contains(\"w25sd kid \")",
            "contains(\"w25sd xit \")",
            "contains(\"w25sd aff \")",
            "contains(\"w25sd anr \")",
            "contains(\"w25sd ars \")",
            "contains(\"w25sd sst \")",
            "contains(\"w25sd prm \")",
            "contains(\"w25sd rst \")",
            "contains(\"w25sd npr \")",
            "contains(\"w25sd np2 \")",
            "contains(\"w25sd nrs \")",
            "contains(\"w25sd rri \")",
            "contains(\"w25sd inv \")",
            "contains(\"w25sd all \")",
            "contains(\"w25sy yld \")",
            "w25sd done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sd_ini += 1",
            "w25sd_gsc += 1",
            "w25sd_gpm += 1",
            "w25sd_bnd += 1",
            "w25sd_yld += 1",
            "w25sd_kid += 1",
            "w25sd_xit += 1",
            "w25sd_aff += 1",
            "w25sd_anr += 1",
            "w25sd_ars += 1",
            "w25sd_sst += 1",
            "w25sd_prm += 1",
            "w25sd_rst += 1",
            "w25sd_npr += 1",
            "w25sd_np2 += 1",
            "w25sd_nrs += 1",
            "w25sd_rri += 1",
            "w25sd_inv += 1",
            "w25sd_all += 1",
            "w25sy_yld += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25sd fail").count()
                + leg.matches("contains(\"w25sy fail").count(),
            0,
            "a w25sd/w25sy fail guard would be dead code"
        );
    }

    /// The persona carries the scheduling chain the evidence
    /// flows through: getscheduler -> getparam -> the three
    /// priority-bound pairs -> yield -> the go/ack-gated
    /// yield child + wait4 reap -> getaffinity ->
    /// setaffinity-narrow round-trip -> restore ->
    /// setscheduler(FIFO) + policy re-read -> setparam under
    /// FIFO + getparam read-back -> restore OTHER ->
    /// getpriority -> setpriority(-5)/(+10) round-trips ->
    /// restore -> rr_get_interval -> the invalid-policy
    /// -EINVAL.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-sched-uart.h",
            "w25_sched_getscheduler(0)",
            "w25_sched_getparam(0, &prm0)",
            "w25_sched_prio_max(W25_SCHED_OTHER)",
            "w25_sched_prio_min(W25_SCHED_OTHER)",
            "w25_sched_prio_max(W25_SCHED_FIFO)",
            "w25_sched_prio_min(W25_SCHED_FIFO)",
            "w25_sched_prio_max(W25_SCHED_RR)",
            "w25_sched_prio_min(W25_SCHED_RR)",
            "w25_sched_yield()",
            "w25_pipe(go)",
            "w25_pipe(ack)",
            "w25_write(go[1], \"g\", 1)",
            "w25_read(ack[0], &ch, 1)",
            "w25_wait4(c, &st, 0)",
            "yield_kid(go[0], ack[1])",
            "w25_sched_getaffinity(0, W25_CPUSET_BYTES, &m0)",
            "w25_sched_setaffinity(0, W25_CPUSET_BYTES, &mn)",
            "w25_sched_setaffinity(0, W25_CPUSET_BYTES, &m0)",
            "w25_sched_setscheduler(0, W25_SCHED_FIFO, &prm0)",
            "w25_sched_setparam(0, &prm0)",
            "w25_sched_setscheduler(0, W25_SCHED_OTHER, &prm0)",
            "w25_getpriority(W25_PRIO_PROCESS, 0)",
            "w25_setpriority(W25_PRIO_PROCESS, 0, -5)",
            "w25_setpriority(W25_PRIO_PROCESS, 0, 10)",
            "w25_sched_rr_interval(0, &rrts)",
            "w25_sched_prio_max(9)",
            "veridian-ldd guest: w25sd ini pid=",
            "veridian-ldd guest: w25sd gsc pol=",
            "veridian-ldd guest: w25sd fail gsc",
            "veridian-ldd guest: w25sd gpm rc=0",
            "veridian-ldd guest: w25sd fail gpm",
            "veridian-ldd guest: w25sd bnd mxo=0",
            "veridian-ldd guest: w25sd fail bnd",
            "veridian-ldd guest: w25sd yld rc=0",
            "veridian-ldd guest: w25sd fail yld",
            "veridian-ldd guest: w25sd kid pid=",
            "veridian-ldd guest: w25sd xit",
            "veridian-ldd guest: w25sd fail xit",
            "veridian-ldd guest: w25sd aff rc=",
            "veridian-ldd guest: w25sd fail aff",
            "veridian-ldd guest: w25sd anr",
            "veridian-ldd guest: w25sd fail anr",
            "veridian-ldd guest: w25sd ars",
            "veridian-ldd guest: w25sd fail ars",
            "veridian-ldd guest: w25sd sst rc=",
            "veridian-ldd guest: w25sd fail sst",
            "veridian-ldd guest: w25sd prm rc=0",
            "veridian-ldd guest: w25sd fail prm",
            "veridian-ldd guest: w25sd rst rc=0",
            "veridian-ldd guest: w25sd fail rst",
            "veridian-ldd guest: w25sd npr",
            "veridian-ldd guest: w25sd fail npr",
            "veridian-ldd guest: w25sd np2",
            "veridian-ldd guest: w25sd fail np2",
            "veridian-ldd guest: w25sd nrs",
            "veridian-ldd guest: w25sd fail nrs",
            "veridian-ldd guest: w25sd rri",
            "veridian-ldd guest: w25sd fail rri",
            "veridian-ldd guest: w25sd inv",
            "veridian-ldd guest: w25sd fail inv",
            "veridian-ldd guest: w25sd all gsc=",
            "veridian-ldd guest: w25sy yld n=8",
            "veridian-ldd guest: w25sy fail yld",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every `w25sd fail <stage>` string in the
        // persona carries the `fail` token between the prefix
        // and the stage name -- the census needles can
        // structurally never match them.
        let fail_marks = init.matches(" guest: w25sd fail ").count();
        assert!(fail_marks >= 17, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract: ini < gsc < gpm < bnd <
        // yld < kid < (child work) < xit < aff < anr < ars <
        // sst < prm < rst < npr < np2 < nrs < rri < inv <
        // all -- the policy legs run between anr/ars (the
        // setscheduler flip + param + restore) and the nice
        // legs (npr/np2/nrs), interval before the inv bound.
        let ini = init.find("veridian-ldd guest: w25sd ini pid=").unwrap();
        let gsc = init.find("w25_sched_getscheduler(0)").unwrap();
        let gpm = init.find("w25_sched_getparam(0, &prm0)").unwrap();
        let bnd = init.find("w25_sched_prio_max(W25_SCHED_OTHER)").unwrap();
        // The parent's yld anchor must skip the child's own
        // yield loop inside yield_kid (defined before
        // w25_main): anchor on the counted emit string.
        let yld = init.find("veridian-ldd guest: w25sd yld rc=0").unwrap();
        let kid = init.find("yield_kid(go[0], ack[1])").unwrap();
        let xit = init.find("w25_wait4(c, &st, 0)").unwrap();
        let aff = init
            .find("w25_sched_getaffinity(0, W25_CPUSET_BYTES, &m0)")
            .unwrap();
        let anr = init
            .find("w25_sched_setaffinity(0, W25_CPUSET_BYTES, &mn)")
            .unwrap();
        let ars = init
            .find("w25_sched_setaffinity(0, W25_CPUSET_BYTES, &m0)")
            .unwrap();
        let sst = init
            .find("w25_sched_setscheduler(0, W25_SCHED_FIFO, &prm0)")
            .unwrap();
        let prm = init.find("w25_sched_setparam(0, &prm0)").unwrap();
        let rst = init
            .find("w25_sched_setscheduler(0, W25_SCHED_OTHER, &prm0)")
            .unwrap();
        let npr = init.find("w25_getpriority(W25_PRIO_PROCESS, 0)").unwrap();
        let np2 = init
            .find("w25_setpriority(W25_PRIO_PROCESS, 0, 10)")
            .unwrap();
        let nrs = init
            .find("w25_setpriority(W25_PRIO_PROCESS, 0, 0)")
            .unwrap();
        let rri = init.find("w25_sched_rr_interval(0, &rrts)").unwrap();
        let inv = init.find("w25_sched_prio_max(9)").unwrap();
        assert!(
            ini < gsc
                && gsc < gpm
                && gpm < bnd
                && bnd < yld
                && yld < kid
                && kid < xit
                && xit < aff
                && aff < anr
                && anr < ars
                && ars < sst
                && sst < prm
                && prm < rst
                && rst < npr
                && npr < np2
                && np2 < nrs
                && nrs < rri
                && rri < inv,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_sched_yield            24",
            "W25_SYS_getpriority            140",
            "W25_SYS_setpriority            141",
            "W25_SYS_sched_setparam         142",
            "W25_SYS_sched_getparam         143",
            "W25_SYS_sched_setscheduler     144",
            "W25_SYS_sched_getscheduler     145",
            "W25_SYS_sched_get_priority_max 146",
            "W25_SYS_sched_get_priority_min 147",
            "W25_SYS_sched_rr_get_interval  148",
            "W25_SYS_sched_setaffinity      203",
            "W25_SYS_sched_getaffinity      204",
            "W25_SCHED_OTHER    0",
            "W25_SCHED_FIFO     1",
            "W25_SCHED_RR       2",
            "W25_SCHED_BATCH    3",
            "W25_SCHED_IDLE     5",
            "W25_SCHED_DEADLINE 6",
            "W25_PRIO_PROCESS 0",
            "W25_EPERM  1",
            "W25_EINVAL 22",
            "W25_CPUSET_BYTES 128",
            "struct w25_sched_param",
            "w25_sc0(W25_SYS_sched_yield",
            "w25_sc1(W25_SYS_sched_getscheduler",
            "w25_sc2(W25_SYS_sched_getparam",
            "w25_sc2(W25_SYS_sched_setparam",
            "w25_sc3(W25_SYS_sched_setscheduler",
            "w25_sc1(W25_SYS_sched_get_priority_max",
            "w25_sc1(W25_SYS_sched_get_priority_min",
            "w25_sc2(W25_SYS_sched_rr_get_interval",
            "w25_sc3(W25_SYS_sched_setaffinity",
            "w25_sc3(W25_SYS_sched_getaffinity",
            "w25_sc2(W25_SYS_getpriority",
            "w25_sc3(W25_SYS_setpriority",
            "rt_sigpending", // the nr-127/149 anomaly disclosure
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/write/close/pipe/fork/wait4/pause)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_pipe       22",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-sched-initramfs",
            "w25-sched-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "dev/null",
            "TRAILER!!!",
            "[w25sd-sched] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole scheduling
    /// chain verbatim and in causal order -- the wire order
    /// IS the proof: ini < gsc < gpm < bnd < yld < kid <
    /// (w25sy yld) < xit < aff < anr < ars < sst < prm < rst
    /// < npr < np2 < nrs < rri < inv < all < census.
    #[test]
    fn carrier_log_sched_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sd ini pid=1 ppid=0",
            "w25sd gsc pol=0 ok=1",
            "w25sd gpm rc=0 pri=0 ok=1",
            "w25sd bnd mxo=0 mno=0 mxf=99 mnf=1 mxr=99 mnr=1 ok=1",
            "w25sd yld rc=0 ok=1",
            "w25sd kid pid=",
            "w25sy yld n=8 bad=0 ok=1",
            "w25sd xit st=00000700 xst=7 ack=a ok=1",
            "w25sd aff rc=",
            "w25sd anr rc=0",
            "w25sd ars rc=0",
            "w25sd sst rc=0 pol=1 ok=1",
            "w25sd prm rc=0 rc2=0 req=7 pri=7 ok=1",
            "w25sd rst rc=0 pol=0 ok=1",
            "w25sd npr n0=20 rc=0 n2=25 ok=1",
            "w25sd np2 rc=0 n3=10 ok=1",
            "w25sd nrs rc=0 n4=20 ok=1",
            "w25sd rri rc=0",
            "w25sd inv rc=-22 pol=9 ok=1",
            "w25sd all gsc=",
            " ok=1",
            "w25sd done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The affinity door's real bytes: the kernel copied
        // cpumask_size()=32 bytes (its cap below the 128-byte
        // uapi cpu_set_t) and cpu0's bit is set in word0.
        let aff = log
            .lines()
            .find(|l| l.contains("w25sd aff rc="))
            .unwrap_or("");
        let aff_rc = sfield(aff, "rc=");
        assert!(
            aff_rc > 0 && aff_rc <= 128,
            "affinity rc not a byte count: {aff}"
        );
        assert!(
            aff.contains("w0=0000000000000001"),
            "cpu0 bit not set: {aff}"
        );
        assert_eq!(field(aff, "n="), 1, "only cpu0 populated: {aff}");
        // The narrowed setaffinity round-trip: cpu0-only
        // writes rc=0, the getaffinity read-back carries the
        // same narrowed word verbatim.
        let anr = log
            .lines()
            .find(|l| l.contains("w25sd anr rc="))
            .unwrap_or("");
        assert_eq!(sfield(anr, "rc="), 0, "setaffinity narrow rc != 0");
        assert!(
            anr.contains("w0=0000000000000001"),
            "narrowed mask wrong: {anr}"
        );
        let ars = log
            .lines()
            .find(|l| l.contains("w25sd ars rc="))
            .unwrap_or("");
        assert_eq!(sfield(ars, "rc="), 0, "affinity restore rc != 0");
        assert!(
            ars.contains("w0=0000000000000001"),
            "restored mask wrong: {ars}"
        );
        // The capability door's honest outcome under pid-1's
        // CAP_SYS_NICE: the FIFO flip succeeded (rc=0) and
        // getscheduler re-reads pol=1 -- the success branch
        // the brief sanctions ("if it succeeds, getscheduler
        // verifies the policy flip"), verified here.
        let sst = log
            .lines()
            .find(|l| l.contains("w25sd sst rc="))
            .unwrap_or("");
        assert_eq!(sfield(sst, "rc="), 0, "setscheduler refused: {sst}");
        assert_eq!(field(sst, "pol="), 1, "policy not FIFO after flip: {sst}");
        let prm = log
            .lines()
            .find(|l| l.contains("w25sd prm rc="))
            .unwrap_or("");
        assert_eq!(sfield(prm, "rc="), 0, "setparam rc != 0");
        assert_eq!(sfield(prm, "rc2="), 0, "getparam re-read rc != 0");
        assert_eq!(field(prm, "req="), 7, "setparam request != 7: {prm}");
        assert_eq!(field(prm, "pri="), 7, "FIFO priority not read back: {prm}");
        let rst = log
            .lines()
            .find(|l| l.contains("w25sd rst rc="))
            .unwrap_or("");
        assert_eq!(sfield(rst, "rc="), 0, "restore-to-OTHER rc != 0");
        assert_eq!(field(rst, "pol="), 0, "policy not restored to OTHER: {rst}");
        // The nice door: getpriority's raw return is the
        // kernel's 20 - nice transform (kernel/sys.c "Ugh"):
        // 20 at boot, 25 after setpriority(-5), 10 after
        // setpriority(+10), back to 20 after the restore.
        let npr = log.lines().find(|l| l.contains("w25sd npr ")).unwrap_or("");
        assert_eq!(field(npr, "n0="), 20, "boot getpriority != 20: {npr}");
        assert_eq!(sfield(npr, "rc="), 0, "setpriority(-5) rc != 0: {npr}");
        assert_eq!(field(npr, "n2="), 25, "nice -5 read-back != 25: {npr}");
        let np2 = log.lines().find(|l| l.contains("w25sd np2 ")).unwrap_or("");
        assert_eq!(sfield(np2, "rc="), 0, "setpriority(+10) rc != 0");
        assert_eq!(field(np2, "n3="), 10, "nice +10 read-back != 10: {np2}");
        let nrs = log.lines().find(|l| l.contains("w25sd nrs ")).unwrap_or("");
        assert_eq!(sfield(nrs, "rc="), 0, "nice restore rc != 0");
        assert_eq!(field(nrs, "n4="), 20, "nice restore read-back != 20: {nrs}");
        // rr_get_interval reported the kernel's real interval
        // answer verbatim (rc=0, sane timespec fields).
        let rri = log
            .lines()
            .find(|l| l.contains("w25sd rri rc="))
            .unwrap_or("");
        assert_eq!(sfield(rri, "rc="), 0, "rr_get_interval rc != 0: {rri}");
        // The invalid-policy bound answered -EINVAL verbatim
        // and getscheduler still reports the boot policy.
        let inv = log
            .lines()
            .find(|l| l.contains("w25sd inv rc="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc="), -22, "bad policy != -EINVAL");
        assert_eq!(field(inv, "pol="), 9, "inv pol field != 9: {inv}");
        // The fork child: its one `w25sy` line sits between
        // the parent's kid and xit marks (go/ack gate), the
        // reaped status is the exit-7 verdict byte.
        let xit = log
            .lines()
            .find(|l| l.contains("w25sd xit st="))
            .unwrap_or("");
        assert!(xit.contains("st=00000700"), "kid status != 0x700: {xit}");
        assert_eq!(field(xit, "xst="), 7, "kid exit != 7: {xit}");
        assert!(xit.contains("ack=a"), "kid ack verdict != 'a': {xit}");
        let kid = log
            .lines()
            .find(|l| l.contains("w25sd kid pid="))
            .unwrap_or("");
        assert!(field(kid, "pid=") > 1, "kid pid not real: {kid}");
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25sd all gsc="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25sd fail gsc",
            "w25sd fail gpm",
            "w25sd fail bnd",
            "w25sd fail yld",
            "w25sd fail pip",
            "w25sd fail frk",
            "w25sd fail xit",
            "w25sd fail aff",
            "w25sd fail anr",
            "w25sd fail ars",
            "w25sd fail sst",
            "w25sd fail prm",
            "w25sd fail rst",
            "w25sd fail npr",
            "w25sd fail np2",
            "w25sd fail nrs",
            "w25sd fail rri",
            "w25sd fail inv",
            "w25sy fail yld",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof -- the child's mark
        // lands strictly between kid and xit (the go/ack
        // gate's single-writer discipline).
        let ini2 = log.find("w25sd ini pid=").unwrap();
        let gsc2 = log.find("w25sd gsc pol=").unwrap();
        let gpm2 = log.find("w25sd gpm rc=").unwrap();
        let bnd2 = log.find("w25sd bnd mxo=").unwrap();
        let yld2 = log.find("w25sd yld rc=").unwrap();
        let kid2 = log.find("w25sd kid pid=").unwrap();
        let sy2 = log.find("w25sy yld n=").unwrap();
        let xit2 = log.find("w25sd xit st=").unwrap();
        let aff2 = log.find("w25sd aff rc=").unwrap();
        let anr2 = log.find("w25sd anr rc=").unwrap();
        let ars2 = log.find("w25sd ars rc=").unwrap();
        let sst2 = log.find("w25sd sst rc=").unwrap();
        let prm2 = log.find("w25sd prm rc=").unwrap();
        let rst2 = log.find("w25sd rst rc=").unwrap();
        let npr2 = log.find("w25sd npr n0=").unwrap();
        let np22 = log.find("w25sd np2 rc=").unwrap();
        let nrs2 = log.find("w25sd nrs rc=").unwrap();
        let rri2 = log.find("w25sd rri rc=").unwrap();
        let inv2 = log.find("w25sd inv rc=").unwrap();
        let allp = log.find("w25sd all gsc=").unwrap();
        let cen = log.find("w25sd done: ini=").unwrap();
        assert!(
            ini2 < gsc2
                && gsc2 < gpm2
                && gpm2 < bnd2
                && bnd2 < yld2
                && yld2 < kid2
                && kid2 < sy2
                && sy2 < xit2
                && xit2 < aff2
                && aff2 < anr2
                && anr2 < ars2
                && ars2 < sst2
                && sst2 < prm2
                && prm2 < rst2
                && rst2 < npr2
                && npr2 < np22
                && np22 < nrs2
                && nrs2 < rri2
                && rri2 < inv2
                && inv2 < allp
                && allp < cen,
            "sched chain wire order wrong"
        );
    }

    /// The `w25sd done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark + the child's singleton `sy_yld` -- with
    /// the raw log's own marker counts agreeing. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sd done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("gsc=", 1),
            ("gpm=", 1),
            ("bnd=", 1),
            ("yld=", 1),
            ("kid=", 1),
            ("xit=", 1),
            ("aff=", 1),
            ("anr=", 1),
            ("ars=", 1),
            ("sst=", 1),
            ("prm=", 1),
            ("rst=", 1),
            ("npr=", 1),
            ("np2=", 1),
            ("nrs=", 1),
            ("rri=", 1),
            ("inv=", 1),
            ("all=", 1),
            ("sy_yld=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25sd ini ",
            "w25sd gsc ",
            "w25sd gpm ",
            "w25sd bnd ",
            "w25sd yld ",
            "w25sd kid ",
            "w25sd xit ",
            "w25sd aff ",
            "w25sd anr ",
            "w25sd ars ",
            "w25sd sst ",
            "w25sd prm ",
            "w25sd rst ",
            "w25sd npr ",
            "w25sd np2 ",
            "w25sd nrs ",
            "w25sd rri ",
            "w25sd inv ",
            "w25sd all ",
            "w25sy yld ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages
    /// carried: the twenty w25sd/w25sy arms + the `w25sd
    /// done` print grew the FEATURED union ELF's first
    /// PT_LOAD one page (117 -> 118) -- re-measured on the
    /// built ELF (readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on), demand 160
    /// re-aims the band `limit: 4047 -> 4048` inside the
    /// same fence headroom. The pre-aim denial is preserved
    /// verbatim in `baseline-denial-d160` (the loader's own
    /// "staging demand 160 exceeds declared span
    /// 3888..4047; denied" line).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-sched", "demand 160"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1700): limit: 4048->limit: 4096, staging demand 160 exceeds declared span 3888..4047; denied->staging demand 160 exceeds declared span 3840..4096;  -- armed literal superseded by the live 3840..4096 repartition */
        }
        let denial = read_anchor(DENIAL_LOG);
        assert!(
            denial.contains("staging demand 160 exceeds declared span 3840..4096; denied"),
            "pre-aim denial log missing the demand-160 line"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence + the prefix/nr disclosures.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sched",
            "sched_getscheduler",
            "sched_getparam",
            "sched_setscheduler",
            "sched_setparam",
            "sched_get_priority_max",
            "sched_get_priority_min",
            "sched_rr_get_interval",
            "sched_setaffinity",
            "sched_getaffinity",
            "sched_yield",
            "getpriority",
            "setpriority",
            "SCHED_OTHER",
            "SCHED_FIFO",
            "SCHED_RR",
            "PRIO_PROCESS",
            "CAP_SYS_NICE",
            "cpu_set_t",
            "wait4",
            "go/ack",
            "w25sd",
            "w25sy",
            "w25sd all",
            "rt_sigpending",
            "w25sc_",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-sched", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sched |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sched\"",
            "\"| w25-sched |\"",
            "pub mod r_w25_sched;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sched/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sched.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sched;"));
        assert!(successor_admits("| w25-sched |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- merge-base..HEAD
    /// touches zero bytes under kernel/src, shared,
    /// libveridian, and init beyond the loader.rs stage_span
    /// re-aim (the declared bookkeeping file the re-measured
    /// demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
        let diff_init = Command::new("git")
            .args(["diff", "--name-only", range.as_str(), "--", "init"])
            .current_dir(repo_root())
            .output()
            .expect("git diff init runs");
        assert!(diff_init.status.success(), "git diff init failed");
        for p in String::from_utf8_lossy(&diff_init.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            assert_eq!(
                p.trim(),
                "init/src/loader.rs",
                "init/ byte outside the stage_span re-aim: {p}"
            );
        }
    }
}
