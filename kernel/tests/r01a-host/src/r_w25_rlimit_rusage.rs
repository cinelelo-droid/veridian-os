//! Lane `w25-rlimit-rusage`: host pins for the guest's
//! resource-limit / resource-usage surface proven end to end
//! for the first time as a dedicated persona path. Evidence
//! carried verbatim in
//! `kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process accounting (w25-acct) and
//! POSIX per-process timers (w25-posix-timer), process wiring
//! (w25-fork-exec, w25-process-lifecycle, w25-pthread), IPC
//! transports, signals, and debug control -- but the
//! resource-limit / resource-usage door itself (getrlimit nr
//! 97, getrusage nr 98, setrlimit nr 160 on x86_64 -- all
//! pinned present in the committed bzImage's decompressed
//! vmlinux kallsyms: __x64_sys_getrlimit, __x64_sys_setrlimit,
//! __x64_sys_getrusage, __x64_sys_wait4) was never exercised.
//! This lane's persona (one static -nostdlib binary packed as
//! a standalone initramfs) walks: getrlimit(RLIMIT_NOFILE)
//! records the boot's real {cur,max} verbatim ->
//! setrlimit({8,8}) tightens the bound -> open("/dev/null")
//! until the kernel's alloc_fd refuses the SIXTH open
//! -EMFILE at the soft bound (five opens land fds 3..7 over
//! stdio's three live descriptors) -- a REAL enforced
//! refusal, not a simulated check -> setrlimit back to the
//! recorded pair + close the fds -> a bounded ~250M-iter
//! userspace spin -> getrusage(RUSAGE_SELF) reports the
//! kernel-measured fields (ru_utime or ru_stime nonzero,
//! ru_maxrss>0, ru_minflt>0) -> a silent child spins and
//! exits 3 -> wait4 reaps st=0x0300 xst=3 ->
//! getrusage(RUSAGE_CHILDREN) AFTER the reap shows the
//! child's accumulated usage -> setrlimit(RLIMIT_CORE,
//! {0,0}) then getrlimit reads the zeroed pair back -> the
//! bounds: a setuid(65534) child's setrlimit(RLIMIT_CORE,
//! {1,1}) raises the inherited hard zero without
//! CAP_SYS_RESOURCE and answers -EPERM verbatim over the
//! report pipe (xst=5), and getrlimit(255) answers -EINVAL
//! verbatim (resource >= RLIM_NLIMITS never names a slot).
//!
//! Census discipline (dispatch contract): every counted
//! `w25rl <stage>` mark is emitted ONLY after its stage's rc
//! check passes -- an aborting stage emits
//! `w25rl fail <stage>` instead, a line the stage needles
//! structurally cannot alias (the `fail` token sits between
//! the prefix and the stage name), so the census needs zero
//! fail-exclusion guards (the F-W25EFD-REV-1
//! emit-before-check defect class cannot exist here). A
//! bound answering differently than the textbook errno still
//! carries the OBSERVED rc verbatim on the counted mark --
//! the wire is honest either way. The leg's `w25rl done`
//! census counts the fourteen stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins
//! + docs + bookkeeping + the init/src stage_span re-aim the
//! re-measured demand named (FEATURED union ELF: 141 PT_LOAD
//! pages (116+14+11) = demand 158 -> band 3888..4046). ZERO
//! kernel/src bytes; ZERO shared/libveridian bytes; init
//! touched only at loader.rs; vmm_smoke declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-rlimit-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-rlimit-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-rlimit-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RLIMIT_RUSAGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the emf/epm/inv legs' rc
    /// fields carry the verbatim negatives).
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
    /// present at tip: the fourteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25rl done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25rl fail emf`), which no `w25rl emf ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25rl_ini",
            "let mut w25rl_grl",
            "let mut w25rl_srl",
            "let mut w25rl_emf",
            "let mut w25rl_rst",
            "let mut w25rl_spn",
            "let mut w25rl_rus",
            "let mut w25rl_kid",
            "let mut w25rl_xit",
            "let mut w25rl_ruc",
            "let mut w25rl_cor",
            "let mut w25rl_epm",
            "let mut w25rl_inv",
            "let mut w25rl_all",
            "contains(\"w25rl ini \")",
            "contains(\"w25rl grl \")",
            "contains(\"w25rl srl \")",
            "contains(\"w25rl emf \")",
            "contains(\"w25rl rst \")",
            "contains(\"w25rl spn \")",
            "contains(\"w25rl rus \")",
            "contains(\"w25rl kid \")",
            "contains(\"w25rl xit \")",
            "contains(\"w25rl ruc \")",
            "contains(\"w25rl cor \")",
            "contains(\"w25rl epm \")",
            "contains(\"w25rl inv \")",
            "contains(\"w25rl all \")",
            "w25rl done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fourteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25rl_ini += 1",
            "w25rl_grl += 1",
            "w25rl_srl += 1",
            "w25rl_emf += 1",
            "w25rl_rst += 1",
            "w25rl_spn += 1",
            "w25rl_rus += 1",
            "w25rl_kid += 1",
            "w25rl_xit += 1",
            "w25rl_ruc += 1",
            "w25rl_cor += 1",
            "w25rl_epm += 1",
            "w25rl_inv += 1",
            "w25rl_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25rl fail").count(),
            0,
            "a w25rl fail guard would be dead code"
        );
    }

    /// The persona carries the rlimit/rusage chain the evidence
    /// flows through: getrlimit -> setrlimit {8,8} -> the
    /// open-until-refusal EMFILE loop -> restore + close -> the
    /// bounded spin -> getrusage(SELF) -> fork + wait4 reap ->
    /// getrusage(CHILDREN) -> the RLIMIT_CORE zero round-trip
    /// -> the setuid child's hard-raise -EPERM over the pipe ->
    /// the bad-resource -EINVAL.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-rlimit-uart.h",
            "w25_getrlimit(W25_RLIMIT_NOFILE, &rl)",
            "w25_setrlimit(W25_RLIMIT_NOFILE, &rl)",
            "w25_setrlimit(W25_RLIMIT_CORE, &rl)",
            "w25_getrlimit(W25_RLIMIT_CORE, &rl2)",
            "w25_getrlimit(255, &rl)",
            "w25_getrusage(W25_RUSAGE_SELF, &ru)",
            "w25_getrusage(W25_RUSAGE_CHILDREN, &ru)",
            "w25_open(\"/dev/null\", O_RDONLY, 0)",
            "w25_setuid(65534)",
            "w25_wait4(c, &st, 0)",
            "w25_wait4(c2, &st, 0)",
            "(st & 0x7f) == 0",
            "(st >> 8) & 0xff",
            "w25_exit_group(3)",
            "w25_pipe(pip)",
            "rl.cur = 8",
            "rl.max = 8",
            "spin_cycles(250000000UL)",
            "spin_cycles(150000000UL)",
            "rss_press(4UL * 1024 * 1024, &pg)",
            "rss_press(2UL * 1024 * 1024, &pg)",
            "veridian-ldd guest: w25rl ini pid=",
            "veridian-ldd guest: w25rl grl rc=0",
            "veridian-ldd guest: w25rl fail grl",
            "veridian-ldd guest: w25rl srl rc=0",
            "veridian-ldd guest: w25rl fail srl",
            "veridian-ldd guest: w25rl emf rc=",
            "veridian-ldd guest: w25rl fail emf",
            "veridian-ldd guest: w25rl rst rc=0",
            "veridian-ldd guest: w25rl fail rst",
            "veridian-ldd guest: w25rl spn",
            "veridian-ldd guest: w25rl kid pid=",
            "veridian-ldd guest: w25rl xit",
            "veridian-ldd guest: w25rl fail xit",
            "veridian-ldd guest: w25rl cor",
            "veridian-ldd guest: w25rl fail cor",
            "veridian-ldd guest: w25rl epm",
            "veridian-ldd guest: w25rl fail epm",
            "veridian-ldd guest: w25rl inv rc=",
            "veridian-ldd guest: w25rl fail inv",
            "veridian-ldd guest: w25rl all grl=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every `w25rl fail <stage>` string in the
        // persona carries the `fail` token between the prefix
        // and the stage name -- the census needles can
        // structurally never match them.
        let fail_marks = init.matches(" guest: w25rl fail ").count();
        assert!(fail_marks >= 9, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract: the resource window is
        // grl < srl < emf < rst < spn < rus < kid < xit < ruc,
        // then cor before the negative bounds (the epm child's
        // raise collides with the zeroed CORE hard bound).
        let grl = init.find("w25_getrlimit(W25_RLIMIT_NOFILE, &rl)").unwrap();
        let srl = init
            .find("w25_setrlimit(W25_RLIMIT_NOFILE, &rl);\n    srl_ok")
            .unwrap();
        let emf = init.find("while (opn < 32)").unwrap();
        let rst = init.find("rl.cur = oc;\n    rl.max = om;").unwrap();
        let spn = init.find("spin_cycles(250000000UL);").unwrap();
        let rus = init.find("w25_getrusage(W25_RUSAGE_SELF, &ru)").unwrap();
        let kid = init.find("c = w25_fork()").unwrap();
        let xit = init.find("w = w25_wait4(c, &st, 0)").unwrap();
        let ruc = init
            .find("w25_getrusage(W25_RUSAGE_CHILDREN, &ru)")
            .unwrap();
        // The cor leg's own read-back: `w25_setrlimit(
        // W25_RLIMIT_CORE, &rl)` also fires inside epm_kid
        // (the dropped-privilege raise), so the parent's leg
        // anchors on the getrlimit that only its own block
        // performs.
        let cor = init.find("w25_getrlimit(W25_RLIMIT_CORE, &rl2)").unwrap();
        let epm = init.find("epm_kid(pip[1])").unwrap();
        let inv = init.find("w25_getrlimit(255, &rl)").unwrap();
        assert!(
            grl < srl
                && srl < emf
                && emf < rst
                && rst < spn
                && spn < rus
                && rus < kid
                && kid < xit
                && xit < ruc
                && ruc < cor
                && cor < epm
                && epm < inv,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_getrlimit  97",
            "W25_SYS_getrusage  98",
            "W25_SYS_setuid    105",
            "W25_SYS_setrlimit 160",
            "W25_RLIMIT_CORE   4",
            "W25_RLIMIT_NOFILE 7",
            "W25_RUSAGE_SELF     0",
            "W25_RUSAGE_CHILDREN (-1)",
            "W25_EPERM   1",
            "W25_EINVAL 22",
            "W25_EMFILE 24",
            "struct w25_rlimit",
            "struct w25_rusage",
            "w25_sc2(W25_SYS_getrlimit",
            "w25_sc2(W25_SYS_setrlimit",
            "w25_sc2(W25_SYS_getrusage",
            "W25_SYS_mmap       9",
            "w25_sc6(W25_SYS_mmap",
            "w25_mmap_anon",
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
            "w25-rlimit-initramfs",
            "w25-rlimit-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "dev/null",
            "TRAILER!!!",
            "[w25rl-rlimit] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole
    /// rlimit/rusage chain verbatim and in causal order -- the
    /// wire order IS the proof: ini < grl < srl < emf < rst <
    /// spn < rus < kid < xit < ruc < cor < epm < inv < all <
    /// census.
    #[test]
    fn carrier_log_rlimit_rusage_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25rl ini pid=1 ppid=0",
            "w25rl grl rc=0",
            " ok=1",
            "w25rl srl rc=0 cur=8 max=8 ok=1",
            "w25rl emf rc=",
            " opn=",
            " nth=",
            "w25rl rst rc=0",
            " cls=",
            "w25rl spn map=ok",
            " n=250000000 ok=1",
            "w25rl rus rc=0",
            " ut=",
            " st=",
            " mx=",
            " mn=",
            " mj=",
            "w25rl kid pid=",
            "w25rl xit st=00000300 xst=3 ok=1",
            "w25rl ruc rc=0",
            "w25rl cor rc=0 cur=0 max=0 ok=1",
            "w25rl epm rc=",
            "w25rl inv rc=",
            " res=255",
            "w25rl all grl=",
            "w25rl done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // grl recorded the boot's real NOFILE pair verbatim and
        // rst restored exactly it (cur/max cross-field equal),
        // with the five opened descriptors closed.
        let grl = log
            .lines()
            .find(|l| l.contains("w25rl grl rc="))
            .unwrap_or("");
        assert_eq!(sfield(grl, "rc="), 0, "getrlimit(NFILE) rc != 0");
        let gcur = field(grl, "cur=");
        let gmax = field(grl, "max=");
        assert!(gcur >= 8, "boot NOFILE cur < 8: {grl}");
        assert!(gmax >= gcur, "boot NOFILE max < cur: {grl}");
        let rst = log
            .lines()
            .find(|l| l.contains("w25rl rst rc="))
            .unwrap_or("");
        assert_eq!(sfield(rst, "rc="), 0, "restore rc != 0");
        assert_eq!(field(rst, "cur="), gcur, "restore cur != grl cur");
        assert_eq!(field(rst, "max="), gmax, "restore max != grl max");
        // The EMFILE refusal was REAL: five opens landed fds
        // 3..7 under the {8,8} bound and the sixth refused --
        // the observed errno prints verbatim (-EMFILE).
        let emf = log
            .lines()
            .find(|l| l.contains("w25rl emf rc="))
            .unwrap_or("");
        let emf_rc = sfield(emf, "rc=");
        assert!(emf_rc < 0, "the bound did not refuse: {emf}");
        assert_eq!(emf_rc, -24, "the observed refusal != -EMFILE");
        assert_eq!(field(emf, "opn="), 5, "open count != 5: {emf}");
        assert_eq!(field(emf, "nth="), 6, "refusal ordinal != 6: {emf}");
        assert_eq!(field(rst, "cls="), 5, "closed count != 5: {rst}");
        // The RSS press landed: 1024 anon pages touched (the
        // kernel only samples hiwater on new faults, so the
        // exec'd mappings alone reported mx=0 verbatim on the
        // first carrier pass).
        let spn = log.lines().find(|l| l.contains("w25rl spn ")).unwrap_or("");
        assert!(spn.contains("map=ok"), "anon mmap failed: {spn}");
        assert_eq!(field(spn, "pg="), 1024, "touched pages != 1024: {spn}");
        // SELF usage: the spin's CPU is kernel-measured (ut or
        // st nonzero), maxrss > 0, minflt > 0 -- the three
        // field classes the brief names.
        let rus = log
            .lines()
            .find(|l| l.contains("w25rl rus rc="))
            .unwrap_or("");
        assert_eq!(sfield(rus, "rc="), 0, "getrusage(SELF) rc != 0");
        assert!(
            field(rus, "ut=") > 0 || field(rus, "st=") > 0,
            "SELF utime+stime both zero after the spin: {rus}"
        );
        assert!(field(rus, "mx=") > 0, "SELF maxrss zero: {rus}");
        assert!(field(rus, "mn=") > 0, "SELF minflt zero: {rus}");
        // The reaped child: xst=3, and CHILDREN usage carries
        // the child's fields only AFTER the wait4 reap.
        let kid = log
            .lines()
            .find(|l| l.contains("w25rl kid pid="))
            .unwrap_or("");
        assert!(field(kid, "pid=") > 1, "kid pid not real: {kid}");
        let xit = log
            .lines()
            .find(|l| l.contains("w25rl xit st="))
            .unwrap_or("");
        assert!(xit.contains("st=00000300"), "kid status != 0x300");
        assert_eq!(field(xit, "xst="), 3, "kid exit status != 3");
        let ruc = log
            .lines()
            .find(|l| l.contains("w25rl ruc rc="))
            .unwrap_or("");
        assert_eq!(sfield(ruc, "rc="), 0, "getrusage(CHILDREN) rc != 0");
        assert!(
            field(ruc, "ut=") > 0 || field(ruc, "st=") > 0,
            "CHILDREN utime+stime both zero after the reap: {ruc}"
        );
        assert!(field(ruc, "mx=") > 0, "CHILDREN maxrss zero: {ruc}");
        assert!(field(ruc, "mn=") > 0, "CHILDREN minflt zero: {ruc}");
        // The negative bounds, verbatim: the setuid child's
        // hard-limit raise answered -EPERM and its exit-5 reap
        // reported it; the out-of-range resource answered
        // -EINVAL.
        let epm = log
            .lines()
            .find(|l| l.contains("w25rl epm rc="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "rc="), -1, "dropped raise != -EPERM");
        assert!(epm.contains("st=00000500"), "epm child status != 0x500");
        assert_eq!(field(epm, "xst="), 5, "epm child exit != 5");
        let inv = log
            .lines()
            .find(|l| l.contains("w25rl inv rc="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc="), -22, "bad resource != -EINVAL");
        // The aggregate: every parent verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25rl all grl="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25rl fail grl",
            "w25rl fail srl",
            "w25rl fail emf",
            "w25rl fail rst",
            "w25rl fail xit",
            "w25rl fail cor",
            "w25rl fail epm",
            "w25rl fail inv",
            "w25rl fail frk",
            "w25rl fail fr2",
            "w25rl fail pip",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25rl ini pid=").unwrap();
        let grl2 = log.find("w25rl grl rc=").unwrap();
        let srl = log.find("w25rl srl rc=").unwrap();
        let emf2 = log.find("w25rl emf rc=").unwrap();
        let rst2 = log.find("w25rl rst rc=").unwrap();
        let spn = log.find("w25rl spn ").unwrap();
        let rus2 = log.find("w25rl rus rc=").unwrap();
        let kid2 = log.find("w25rl kid pid=").unwrap();
        let xit2 = log.find("w25rl xit st=").unwrap();
        let ruc2 = log.find("w25rl ruc rc=").unwrap();
        let cor = log.find("w25rl cor rc=").unwrap();
        let epm2 = log.find("w25rl epm rc=").unwrap();
        let inv2 = log.find("w25rl inv rc=").unwrap();
        let allp = log.find("w25rl all grl=").unwrap();
        let cen = log.find("w25rl done: ini=").unwrap();
        assert!(
            ini < grl2
                && grl2 < srl
                && srl < emf2
                && emf2 < rst2
                && rst2 < spn
                && spn < rus2
                && rus2 < kid2
                && kid2 < xit2
                && xit2 < ruc2
                && ruc2 < cor
                && cor < epm2
                && epm2 < inv2
                && inv2 < allp
                && allp < cen,
            "rlimit/rusage chain wire order wrong"
        );
    }

    /// The `w25rl done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25rl done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("grl=", 1),
            ("srl=", 1),
            ("emf=", 1),
            ("rst=", 1),
            ("spn=", 1),
            ("rus=", 1),
            ("kid=", 1),
            ("xit=", 1),
            ("ruc=", 1),
            ("cor=", 1),
            ("epm=", 1),
            ("inv=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25rl ini ",
            "w25rl grl ",
            "w25rl srl ",
            "w25rl emf ",
            "w25rl rst ",
            "w25rl spn ",
            "w25rl rus ",
            "w25rl kid ",
            "w25rl xit ",
            "w25rl ruc ",
            "w25rl cor ",
            "w25rl epm ",
            "w25rl inv ",
            "w25rl all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages carried:
    /// the fourteen w25rl arms + the `w25rl done` print grew
    /// the FEATURED union ELF's first PT_LOAD one page
    /// (115 -> 116) -- re-measured on the built ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on), demand 158 re-aims the band
    /// `limit: 4045 -> 4046` inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-rlimit-rusage", "demand 158"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1697): limit: 4046->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-rlimit",
            "getrlimit",
            "setrlimit",
            "getrusage",
            "RLIMIT_NOFILE",
            "RLIMIT_CORE",
            "RUSAGE_SELF",
            "RUSAGE_CHILDREN",
            "ru_utime",
            "ru_maxrss",
            "ru_minflt",
            "EMFILE",
            "EPERM",
            "EINVAL",
            "CAP_SYS_RESOURCE",
            "wait4",
            "w25rl all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-rlimit",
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
            tracker.contains("| w25-rlimit-rusage |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_rlimit_rusage\"",
            "\"| w25-rlimit-rusage |\"",
            "pub mod r_w25_rlimit_rusage;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-rlimit-rusage/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_rlimit_rusage.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_rlimit_rusage;"));
        assert!(successor_admits("| w25-rlimit-rusage |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- the literal lane window
    /// 01f81be2d..94758becd (impl merge-base -> impl branch tip;
    /// heal, integrator, w25-irq-delivery-fixes union tip: the
    /// merge-base/HEAD positional died once successor merges -- the
    /// irq lane legitimately touched kernel/src -- so the window is
    /// pinned to the impl lane's own endpoints) touches zero bytes
    /// under kernel/src, shared, libveridian, and init beyond the
    /// loader.rs stage_span re-aim (the declared bookkeeping file
    /// the re-measured demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let base = "01f81be2d2abeee9fd135b87a79dc5671307fd78";
        let range = format!("{base}..94758becd");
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
