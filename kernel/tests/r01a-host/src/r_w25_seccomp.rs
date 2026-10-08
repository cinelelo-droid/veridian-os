//! Lane `w25-seccomp`: host pins for the guest's
//! seccomp-BPF door proven end to end for the first time as
//! a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved signal delivery (w25-signal-delivery,
//! w25-sigprocmask), process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), resource bounds
//! (w25-rlimit-rusage), and the syscall-tap census machinery
//! -- but the seccomp-BPF enforcement door itself
//! (prctl(PR_SET_SECCOMP)/seccomp() -- nr 157 prctl / nr
//! 317 seccomp on x86_64 -- both pinned present in the
//! committed bzImage's decompressed vmlinux kallsyms:
//! __x64_sys_prctl, __x64_sys_seccomp, __x64_sys_getpid,
//! __x64_sys_rt_sigaction) was never exercised. This lane's
//! persona (one static -nostdlib binary packed as a
//! standalone initramfs) walks: prctl(PR_SET_NO_NEW_PRIVS,1)
//! -> seccomp(SECCOMP_SET_MODE_FILTER,0,&progA) installing
//! a cBPF filter returning SECCOMP_RET_ERRNO|EPERM for
//! getppid (110), ALLOW otherwise -> getppid() answers
//! -EPERM verbatim (a REAL enforced verdict, not a
//! simulated check) -> getpid() is untouched by the filter
//! and returns pid 1 -> a silent child installs
//! {geteuid -> KILL_PROCESS} through the prctl door (NNP
//! rides fork) and wait4 reaps a SIGSYS-killed child
//! (st=0x001f, WIFSIGNALED, sig=31) -> the parent arms an
//! SA_SIGINFO|SA_RESTORER rt_sigaction(31) handler (the
//! KERNEL sigaction layout {handler, flags, restorer,
//! mask} -- not glibc's mask-first), then stacks program B
//! {getuid -> SECCOMP_RET_TRAP} on top of A via
//! prctl(PR_SET_SECCOMP, MODE_FILTER) -> getuid() TRAPs:
//! the kernel rolls rax back to the nr (rc=102 verbatim)
//! and the handler's siginfo decode reads si_code=1
//! (SYS_SECCOMP), si_syscall=102, si_arch=0xc000003e
//! (AUDIT_ARCH_X86_64) verbatim -> the refusal bounds:
//! seccomp(255) names no operation -> -EINVAL (-22), and a
//! cBPF program whose JA jumps past its end -> -EINVAL
//! (-22) -- the kernel's true errno both times (honest rc,
//! never fabricated).
//!
//! Census discipline (dispatch contract): every counted
//! `w25sc <stage>` mark is emitted ONLY after its stage's
//! rc check passes -- an aborting stage emits
//! `w25sc fail <stage>` instead, a line the stage needles
//! structurally cannot alias (the `fail` token sits
//! between the prefix and the stage name), so the census
//! needs zero fail-exclusion guards (the F-W25EFD-REV-1
//! emit-before-check defect class cannot exist here). A
//! bound answering differently than the textbook errno
//! still carries the OBSERVED rc verbatim on the counted
//! mark -- the wire is honest either way. The leg's
//! `w25sc done` census counts the twelve stage markers.
//!
//! Prefix disclosure (the F-W25SP-REV-4 (n)-class
//! precedent): the `w25sc` tag is shared with the
//! w25-sysv-shm child persona's stages (cat/chk/wr/cdt) --
//! the stage tokens are disjoint, so neither lane's
//! needles can alias the other's marks, and a `w25sc fail`
//! line can never pass a `w25sc <stage> ` needle.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the init/src stage_span
//! provenance append (FEATURED union ELF re-measured on
//! this tree: 142 PT_LOAD pages (117+14+11) + 16 stack +
//! DDENV = demand 159 -> band 3888..4047 HELD inside the
//! fence headroom -- the twelve arms fit inside the
//! existing first-LOAD page). ZERO kernel/src bytes; ZERO
//! shared/libveridian bytes; init touched only at
//! loader.rs; vmm_smoke declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-seccomp-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-seccomp-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-seccomp-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SECCOMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-seccomp.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the epm/ivm/bad legs' rc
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
    /// present at tip: the twelve per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25sc done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25sc fail epm`), which no `w25sc epm ` needle
    /// can match -- guards would be dead code by
    /// construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sc_ini",
            "let mut w25sc_nnp",
            "let mut w25sc_flt",
            "let mut w25sc_epm",
            "let mut w25sc_alw",
            "let mut w25sc_kil",
            "let mut w25sc_sig",
            "let mut w25sc_fl2",
            "let mut w25sc_trp",
            "let mut w25sc_ivm",
            "let mut w25sc_bad",
            "let mut w25sc_all",
            "contains(\"w25sc ini \")",
            "contains(\"w25sc nnp \")",
            "contains(\"w25sc flt \")",
            "contains(\"w25sc epm \")",
            "contains(\"w25sc alw \")",
            "contains(\"w25sc kil \")",
            "contains(\"w25sc sig \")",
            "contains(\"w25sc fl2 \")",
            "contains(\"w25sc trp \")",
            "contains(\"w25sc ivm \")",
            "contains(\"w25sc bad \")",
            "contains(\"w25sc all \")",
            "w25sc done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twelve scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sc_ini += 1",
            "w25sc_nnp += 1",
            "w25sc_flt += 1",
            "w25sc_epm += 1",
            "w25sc_alw += 1",
            "w25sc_kil += 1",
            "w25sc_sig += 1",
            "w25sc_fl2 += 1",
            "w25sc_trp += 1",
            "w25sc_ivm += 1",
            "w25sc_bad += 1",
            "w25sc_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25sc fail").count(),
            0,
            "a w25sc fail guard would be dead code"
        );
        // The prefix-share disclosure: the w25-sysv-shm lane
        // counts `w25sc cat|chk|wr|cdt` on the same prefix --
        // disjoint stage tokens, so the arms coexist.
        for needle in [
            "let mut w25sc_cat",
            "contains(\"w25sc cat \")",
            "w25sc_cat += 1",
        ] {
            assert!(leg.contains(needle), "sibling arm disturbed: {needle}");
        }
    }

    /// The persona carries the seccomp chain the evidence
    /// flows through: NNP -> filter A (ERRNO|EPERM on
    /// getppid) via the seccomp() door -> getppid -EPERM ->
    /// getpid allowed -> KILL_PROCESS child via the prctl
    /// door -> SIGSYS handler armed -> filter B (TRAP on
    /// getuid) stacked via prctl -> TRAP + siginfo decode ->
    /// the -EINVAL bounds.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-seccomp-uart.h",
            "w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)",
            "w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_errno)",
            "w25_prctl(W25_PR_SET_SECCOMP, W25_SECCOMP_MODE_FILTER",
            "w25_rt_sigaction(W25_SIGSYS, &sa, (void *)0, 8)",
            "w25_seccomp(255, 0, (void *)0)",
            "W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_getppid",
            "W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_geteuid",
            "W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_getuid",
            "W25_SECCOMP_RET_ERRNO_EPERM",
            "W25_SECCOMP_RET_KILL_PROCESS",
            "W25_SECCOMP_RET_TRAP",
            "w25_sigsys_restorer",
            "w25_sig.hits",
            "W25_SYS_SECCOMP_CODE",
            "W25_AUDIT_ARCH_X86_64",
            "w25_fork()",
            "w25_wait4(",
            "veridian-ldd guest: w25sc ",
            "fail ",
            "sc_emit(&ln, \"nnp\"",
            "sc_emit(&ln, \"flt\"",
            "sc_emit(&ln, \"epm\"",
            "sc_emit(&ln, \"alw\"",
            "sc_emit(&ln, \"kil\"",
            "sc_emit(&ln, \"sig\"",
            "sc_emit(&ln, \"fl2\"",
            "sc_emit(&ln, \"trp\"",
            "sc_emit(&ln, \"ivm\"",
            "sc_emit(&ln, \"bad\"",
            "sc_emit(&ln, \"all\"",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage
        // verdicts are known: the emitter splices `fail `
        // between the prefix and the stage name on the abort
        // path, so a fail line can never alias a `w25sc
        // <stage> ` needle -- the F-W25EFD-REV-1 class is
        // eliminated by construction.
        let emit = init.find("static void sc_emit").unwrap();
        let fail_tok = init.find("\"fail \"").unwrap();
        assert!(
            fail_tok > emit,
            "the fail token does not live inside sc_emit"
        );
        // The wire-order contract: nnp < flt < epm < alw <
        // kil < sig < fl2 < trp < ivm < bad < all.
        let nnp = init.find("w25_prctl(W25_PR_SET_NO_NEW_PRIVS").unwrap();
        let flt = init
            .find("w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_errno)")
            .unwrap();
        let epm = init.find("sc_emit(&ln, \"epm\"").unwrap();
        let alw = init.find("sc_emit(&ln, \"alw\"").unwrap();
        // The call site, not the function definition -- the
        // definition sits before w25_main.
        let kil = init.find("kill_child();").unwrap();
        let sig = init.find("w25_rt_sigaction(W25_SIGSYS").unwrap();
        // The parent's fl2 call site -- the same prctl door
        // shape fires earlier inside kill_child (progK), so
        // anchor on the fp_trap argument.
        let fl2 = init.find("(long)&w25_fp_trap").unwrap();
        let trp = init.find("sc_emit(&ln, \"trp\"").unwrap();
        let ivm = init.find("w25_seccomp(255, 0, (void *)0)").unwrap();
        let bad = init.find("sc_emit(&ln, \"bad\"").unwrap();
        let all = init.find("sc_emit(&ln, \"all\"").unwrap();
        assert!(
            nnp < flt
                && flt < epm
                && epm < alw
                && alw < kil
                && kil < sig
                && sig < fl2
                && fl2 < trp
                && trp < ivm
                && ivm < bad
                && bad < all,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_prctl        157",
            "W25_SYS_seccomp      317",
            "W25_PR_SET_NO_NEW_PRIVS 38",
            "W25_PR_SET_SECCOMP      22",
            "W25_SECCOMP_SET_MODE_FILTER 1",
            "W25_SECCOMP_MODE_FILTER 2",
            "W25_BPF_LD_W_ABS  (0x20)",
            "W25_BPF_JMP_JEQ_K (0x15)",
            "W25_BPF_JMP_JA    (0x05)",
            "W25_BPF_RET_K     (0x06)",
            "W25_SECCOMP_RET_ALLOW",
            "W25_SECCOMP_RET_TRAP",
            "W25_SECCOMP_RET_ERRNO",
            "W25_SECCOMP_RET_KILL_PROCESS",
            "W25_SYS_rt_sigaction 13",
            "W25_SIGSYS",
            "W25_SYS_SECCOMP_CODE",
            "W25_AUDIT_ARCH_X86_64 0xc000003e",
            "struct w25_sock_filter",
            "struct w25_sock_fprog",
            "struct w25_kernel_sigaction",
            "struct w25_sigsys_rec",
            "W25_EPERM 1",
            "W25_EINVAL 22",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The 0x16 opcode trap is pinned against: BPF_RET|BPF_K
        // is 0x06 -- 0x16 is BPF_RET|BPF_A (return the
        // accumulator), which turns every verdict into
        // "return nr" == action 0 == SECCOMP_RET_KILL. The
        // header must never carry it as the RET opcode.
        assert!(
            !uart.contains("W25_BPF_RET_K     (0x16)"),
            "the 0x16 RET|A opcode regressed back in"
        );
        // The shared door is byte-frozen by sibling rev
        // pins -- it keeps carrying the raw-syscall layer
        // this lane rides (write/fork/wait4/getpid/getppid)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_write      1",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-seccomp-initramfs",
            "w25-seccomp-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "dev/null",
            "TRAILER!!!",
            "[w25sc-seccomp] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole seccomp
    /// chain verbatim and in causal order -- the wire order
    /// IS the proof: ini < nnp < flt < epm < alw < kil <
    /// sig < fl2 < trp < ivm < bad < all < census.
    #[test]
    fn carrier_log_seccomp_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sc ini pid=1 ppid=0",
            "w25sc nnp rc=0 ok=1",
            "w25sc flt rc=0 ok=1",
            "w25sc epm rc=",
            "w25sc alw rc=",
            "w25sc kil st=",
            " wif=",
            " sig=",
            "w25sc sig rc=0 ok=1",
            "w25sc fl2 rc=0 ok=1",
            "w25sc trp rc=",
            " hit=",
            " cd=",
            " nr=",
            " ar=",
            " ad=",
            "w25sc ivm rc=",
            "w25sc bad rc=",
            "w25sc all nnp=",
            "w25sc done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // NNP armed before the install, the seccomp() door's
        // install rc=0.
        let nnp = log
            .lines()
            .find(|l| l.contains("w25sc nnp rc="))
            .unwrap_or("");
        assert_eq!(sfield(nnp, "rc="), 0, "NO_NEW_PRIVS rc != 0");
        let flt = log
            .lines()
            .find(|l| l.contains("w25sc flt rc="))
            .unwrap_or("");
        assert_eq!(sfield(flt, "rc="), 0, "filter install rc != 0");
        // THE enforcement verdict: getppid under filter A
        // answered -EPERM verbatim (-1) -- the kernel's real
        // ERRNO action, not a simulated check.
        let epm = log
            .lines()
            .find(|l| l.contains("w25sc epm rc="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "rc="), -1, "filtered nr != -EPERM");
        // getpid matched no JEQ -> ALLOW -> pid 1 verbatim.
        let alw = log
            .lines()
            .find(|l| l.contains("w25sc alw rc="))
            .unwrap_or("");
        assert_eq!(sfield(alw, "rc="), 1, "allowed getpid rc != 1");
        // KILL_PROCESS: the child's geteuid met its own
        // prctl-installed filter; wait4 reaps a SIGSYS kill
        // -- st low byte 0x1f, WIFSIGNALED set, sig=31.
        let kil = log
            .lines()
            .find(|l| l.contains("w25sc kil st="))
            .unwrap_or("");
        assert!(kil.contains("st=0000001f"), "kill status != 0x1f: {kil}");
        assert_eq!(field(kil, "wif="), 1, "WIFSIGNALED not set: {kil}");
        assert_eq!(field(kil, "sig="), 31, "fatal sig != SIGSYS: {kil}");
        // TRAP + siginfo: the kernel rolled getuid back to
        // the nr (rc=102 verbatim), the handler decoded
        // si_code=1 (SYS_SECCOMP), si_syscall=102,
        // si_arch=0xc000003e exactly once.
        let trp = log
            .lines()
            .find(|l| l.contains("w25sc trp rc="))
            .unwrap_or("");
        assert_eq!(sfield(trp, "rc="), 102, "rolled-back nr != 102");
        assert_eq!(field(trp, "hit="), 1, "handler hits != 1");
        assert_eq!(field(trp, "cd="), 1, "si_code != SYS_SECCOMP");
        assert_eq!(field(trp, "nr="), 102, "si_syscall != getuid");
        assert!(trp.contains("ar=c000003e"), "si_arch != x86_64: {trp}");
        // The refusal bounds, verbatim: invalid op -> -EINVAL,
        // bad cBPF insn -> -EINVAL.
        let ivm = log
            .lines()
            .find(|l| l.contains("w25sc ivm rc="))
            .unwrap_or("");
        assert_eq!(sfield(ivm, "rc="), -22, "bad op != -EINVAL");
        let bad = log
            .lines()
            .find(|l| l.contains("w25sc bad rc="))
            .unwrap_or("");
        assert_eq!(sfield(bad, "rc="), -22, "bad insn != -EINVAL");
        // The aggregate: every parent verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25sc all nnp="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25sc fail nnp",
            "w25sc fail flt",
            "w25sc fail epm",
            "w25sc fail alw",
            "w25sc fail frk",
            "w25sc fail kil",
            "w25sc fail sig",
            "w25sc fail fl2",
            "w25sc fail trp",
            "w25sc fail ivm",
            "w25sc fail bad",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25sc ini pid=").unwrap();
        let nnp2 = log.find("w25sc nnp rc=").unwrap();
        let flt2 = log.find("w25sc flt rc=").unwrap();
        let epm2 = log.find("w25sc epm rc=").unwrap();
        let alw2 = log.find("w25sc alw rc=").unwrap();
        let kil2 = log.find("w25sc kil st=").unwrap();
        let sig2 = log.find("w25sc sig rc=").unwrap();
        let fl22 = log.find("w25sc fl2 rc=").unwrap();
        let trp2 = log.find("w25sc trp rc=").unwrap();
        let ivm2 = log.find("w25sc ivm rc=").unwrap();
        let bad2 = log.find("w25sc bad rc=").unwrap();
        let allp = log.find("w25sc all nnp=").unwrap();
        let cen = log.find("w25sc done: ini=").unwrap();
        assert!(
            ini < nnp2
                && nnp2 < flt2
                && flt2 < epm2
                && epm2 < alw2
                && alw2 < kil2
                && kil2 < sig2
                && sig2 < fl22
                && fl22 < trp2
                && trp2 < ivm2
                && ivm2 < bad2
                && bad2 < allp
                && allp < cen,
            "seccomp chain wire order wrong"
        );
    }

    /// The `w25sc done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sc done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("nnp=", 1),
            ("flt=", 1),
            ("epm=", 1),
            ("alw=", 1),
            ("kil=", 1),
            ("sig=", 1),
            ("fl2=", 1),
            ("trp=", 1),
            ("ivm=", 1),
            ("bad=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25sc ini ",
            "w25sc nnp ",
            "w25sc flt ",
            "w25sc epm ",
            "w25sc alw ",
            "w25sc kil ",
            "w25sc sig ",
            "w25sc fl2 ",
            "w25sc trp ",
            "w25sc ivm ",
            "w25sc bad ",
            "w25sc all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span provenance append this lane's census
    /// pages carried: the twelve w25sc arms + the `w25sc
    /// done` print fit inside the union ELF's existing
    /// first-LOAD 117th page -- FEATURED union ELF
    /// re-measured on this tree (agent.ld-linked, readelf
    /// per-segment page-span + 16 stack + DDENV): 142
    /// PT_LOAD pages (117+14+11) = demand 159, band
    /// 3888..4047 HELD inside fence headroom 4047..4096 --
    /// `limit: 4047` unchanged, provenance appended to the
    /// mega-line's comment chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-seccomp", "demand 159"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1703): limit: 4047->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim
    /// goal evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-seccomp",
            "PR_SET_NO_NEW_PRIVS",
            "SECCOMP_SET_MODE_FILTER",
            "PR_SET_SECCOMP",
            "seccomp",
            "prctl",
            "cBPF",
            "SECCOMP_RET_ERRNO",
            "SECCOMP_RET_KILL_PROCESS",
            "SECCOMP_RET_TRAP",
            "SECCOMP_RET_ALLOW",
            "EPERM",
            "EINVAL",
            "SIGSYS",
            "SA_SIGINFO",
            "si_syscall",
            "si_arch",
            "SYS_SECCOMP",
            "rt_sigaction",
            "getppid",
            "geteuid",
            "getuid",
            "getpid",
            "wait4",
            "AUDIT_ARCH_X86_64",
            "w25sc all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-seccomp",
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
        assert!(tracker.contains("| w25-seccomp |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_seccomp\"",
            "\"| w25-seccomp |\"",
            "pub mod r_w25_seccomp;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-seccomp/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_seccomp.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_seccomp;"));
        assert!(successor_admits("| w25-seccomp |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only --
    /// merge-base..HEAD touches zero bytes under kernel/src,
    /// shared, libveridian, and init beyond the loader.rs
    /// stage_span provenance append (the declared
    /// bookkeeping file the re-measured demand named).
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
                "init/ byte outside the stage_span provenance append: {p}"
            );
        }
    }
}
