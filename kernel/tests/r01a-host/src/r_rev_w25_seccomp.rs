//! Lane `rev-w25-seccomp`: the hostile independent review
//! of `w25-seccomp` (impl merged at `9848de921` onto
//! `wave1/integration` -- parents `c312b3f2e` lane /
//! `6eaa8cd49` integration; review cut at the merge itself,
//! so every anchor below is verified against the merged
//! tree). Verdict: **REVISE** -- 1 critical / 0 major /
//! 0 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W25-SECCOMP.md`; evidence
//! `kernel/logs/rev-w25-seccomp/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256
//! `d1242b5b..1641c2`, 91,195 lines, Alpine guest kernel
//! 6.6.14-0-virt, clean `[vmm_smoke] exiting; teardown via
//! SYS_PROCESS_EXIT` tail), the twelve-stage persona mark
//! chain at the carrier's own line numbers (ini :32954 ->
//! nnp :33836 -> flt :34717 -> epm :35621 -> alw :36502 ->
//! kil :37985 -> sig :38867 -> fl2 :39749 -> trp :41775 ->
//! ivm :42701 -> bad :43626 -> all :45719 -> census
//! `w25sc done:` :91186, every field =1), the cBPF decode
//! (program A {getppid/110 -> SECCOMP_RET_ERRNO|EPERM},
//! program K {geteuid/107 -> SECCOMP_RET_KILL_PROCESS},
//! program B {getuid/102 -> SECCOMP_RET_TRAP}, bad_prog a
//! single JA k=5 that jumps out of its own range; every
//! program is {LD_W_ABS nr@0; JEQ_K nr jt=1 jf=0; RET_K
//! ALLOW; RET_K verdict} and W25_BPF_RET_K is 0x06 not the
//! falsified 0x16=RET|A), the verdict decodes (epm rc=-1
//! is a real enforced -EPERM -- an unfiltered getppid on
//! pid 1 would answer 0; alw rc=1 proves the filter is
//! per-nr; kil st=0x001f decodes WIFSIGNALED termsig
//! SIGSYS=31 with coredump bit CLEAR; trp rc=102 is the
//! rollback verdict with hit=1 cd=1 nr=102 ar=c000003e
//! ad=0x401770 -- si_call_addr the post-syscall rip this
//! review re-derived by rebuilding + disassembling the
//! persona, mov $0x66 @0x401769 / syscall @0x40176e /
//! resume @0x401770; ivm/bad both rc=-22=-EINVAL while
//! valid programs load rc=0 on both doors), the
//! emit-after-check audit (ten counted verdict stages gate
//! on their own <stage>_ok BEFORE `sc_emit(&ln, "<stage>",
//! <stage>_ok)` -- the helper inserts `fail` between prefix
//! and stage so a fail mark can never alias a counted
//! needle; failure paths park; the `all` aggregate derives
//! every field from a <stage>_ok; `ini` is the unconditional
//! pid-1 stamp whose printed fields ARE the evidence), the
//! census discipline (twelve `w25sc_<stage>` counters at
//! both scan sites -- THR-line arm + tail-flush mirror --
//! plus the `w25sc done:` print; the `w25sc` prefix share
//! with w25-sysv-shm's cat/chk/wr/cdt stages is disjoint:
//! zero foreign marks in this carrier), the merge scope
//! (the lane side of `6eaa8cd49..9848de921` touches exactly
//! the 13 sanctioned files with zero kernel/src/shared/
//! libveridian bytes), the pack reproduction (this review
//! rebuilt byte-identical: init sha256 `23d099f9..f521`,
//! cpio sha256 `6befa6dd..ceecd`), and the impl's own 9
//! pins green live on the merged tip.
//!
//! Three `defect_*` pins assert the corrected states and
//! stay expected-red until corr lands:
//!
//! - `defect_C_w25sc_rev1_stage_span_band_denies` -- (C,
//!   same class as F-W25RL-REV-1 / F-W25FP-REV-1): the
//!   lane's prov entry records the lane-tree measure "142
//!   PT_LOAD pages (117+14+11) = demand 159, band
//!   3888..4047 HELD" verbatim as a union "re-measured on
//!   this tree" fact; this review's FEATURED union ELF
//!   rebuild on the merged tip measures 143 PT_LOAD
//!   (118+14+11) = demand 160 -- the wave1 union brought
//!   w25-unshare's census block (+187 linux_leg lines)
//!   into the shipped member and BOTH lanes' arms no
//!   longer fit inside the first-LOAD's 117-page slack
//!   (the carrier itself proves the run ELF predated the
//!   union: zero `w25un done` census lines in it).
//!   `stage_demand_fits` (claim_span.rs:186, called at
//!   loader.rs:4075) denies `3888+160 > 4047` -- the merge
//!   tip refuses vmm_smoke staging for the shipped
//!   `--features w22-virtio-console` member, and no
//!   integrator heal landed. FIXED: `limit: 4048` (160
//!   slots inside fence headroom 4048..4096) and the prov
//!   records the real union demand 160.
//! - `defect_n_w25sc_rev2_tracku_test_count` -- the
//!   TRACK-U `| w25-seccomp |` row records "8 tests" but
//!   `r_w25_seccomp.rs` carries nine `#[test]` fns (the
//!   lane's own sidecar says "all 9 `r_w25_seccomp::`
//!   tests green"). FIXED: the row records 9.
//! - `defect_n_w25sc_rev3_kil_comment_falsified` -- the
//!   persona header's kil bullet is falsified twice: it
//!   labels the leg `SCMP_ACT_KILL` (0x00000000, the
//!   thread-kill action) where program K encodes
//!   SECCOMP_RET_KILL_PROCESS (0x80000000 -- every other
//!   surface, incl. the same bullet's parenthetical,
//!   names KILL_PROCESS), and it predicts "on this guest
//!   the coredump bit comes too -> st=0x9f" where the
//!   committed wire records st=0000001f crd=0. FIXED:
//!   the bullet names KILL_PROCESS and records the
//!   wire's real status.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_seccomp.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-seccomp-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-seccomp-uart.h";
    const SHARED_UART: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-seccomp-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SECCOMP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-seccomp.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_seccomp.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SECCOMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-seccomp.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-seccomp/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-seccomp/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-seccomp/suite-failed-diff.txt";

    /// The self-union merge this lane reviews.
    const MERGE: &str = "9848de921";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the guest banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 91_195, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "d1242b5bf1e5b2849441d5f352196adb6fde39bb5944b0f71b090e83421641c2",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("d1242b5bf1e5b2849441d5f352196adb6fde39bb5944b0f71b090e83421641c2"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 6.6.14-0-virt"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The twelve-stage persona mark chain + the leg
    /// census, verbatim, at the carrier's own line numbers,
    /// in the claimed wire order. Every counted mark appears
    /// exactly once; the census prints exactly once; zero
    /// `w25sc fail` marks; the three uncounted hush marks
    /// ride the `w25nz` prefix; the `w25sc` prefix share
    /// with w25-sysv-shm is disjoint (zero cat/chk/wr/cdt
    /// marks in this carrier).
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let at = |n: usize, needle: &str| {
            let line = line_at(&log, n);
            assert!(line.contains(needle), "line {n} missing {needle:?}: {line}");
            n
        };
        let chain = [
            at(32954, "w25sc ini pid=1 ppid=0"),
            at(33836, "w25sc nnp rc=0 ok=1"),
            at(34717, "w25sc flt rc=0 ok=1"),
            at(35621, "w25sc epm rc=-1 ok=1"),
            at(36502, "w25sc alw rc=1 ok=1"),
            at(37985, "w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1"),
            at(38867, "w25sc sig rc=0 ok=1"),
            at(39749, "w25sc fl2 rc=0 ok=1"),
            at(
                41775,
                "w25sc trp rc=102 hit=1 cd=1 nr=102 ar=c000003e \
                 ad=0000000000401770 ok=1",
            ),
            at(42701, "w25sc ivm rc=-22 ok=1"),
            at(43626, "w25sc bad rc=-22 ok=1"),
            at(
                45719,
                "w25sc all nnp=1 flt=1 epm=1 alw=1 kil=1 sig=1 \
                 fl2=1 trp=1 ivm=1 bad=1 ok=1",
            ),
            at(
                91186,
                "w25sc done: ini=1 nnp=1 flt=1 epm=1 alw=1 kil=1 \
                 sig=1 fl2=1 trp=1 ivm=1 bad=1 all=1",
            ),
        ];
        for w in chain.windows(2) {
            assert!(w[0] < w[1], "wire order broken");
        }
        // Each counted persona mark emits exactly once.
        for needle in [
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
            assert_eq!(
                log.matches(needle).count(),
                1,
                "mark {needle:?} not singleton"
            );
        }
        // The leg census prints exactly once (teardown);
        // zero fail marks anywhere; the hush marks stay on
        // the uncounted w25nz prefix; the shared w25sc
        // prefix carries zero w25-sysv-shm marks here.
        assert_eq!(log.matches("w25sc done:").count(), 1);
        assert_eq!(log.matches("w25sc fail").count(), 0);
        assert_eq!(log.matches("w25nz ").count(), 3);
        for foreign in ["w25sc cat ", "w25sc chk ", "w25sc wr ", "w25sc cdt "] {
            assert_eq!(
                log.matches(foreign).count(),
                0,
                "foreign w25-sysv-shm mark {foreign:?} in this carrier"
            );
        }
        // Negative space: no kernel death or vec storm.
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
    }

    /// Emit-after-check audit: the persona emits through
    /// `sc_emit(&ln, "<stage>", ok)` -- the helper prints
    /// `w25sc ` + optional `fail ` + the stage name, so a
    /// fail line can never alias a counted `w25sc <stage> `
    /// needle. Every verdict stage computes its <stage>_ok
    /// BEFORE the emit call and parks on failure. The `all`
    /// aggregate derives every printed field from a
    /// <stage>_ok -- zero literals. `ini` is the only
    /// unconditional counted mark and it is a stamp: the
    /// printed pid/ppid fields ARE the evidence (the census
    /// counts presence; the pins bind `pid=1 ppid=0`).
    /// Twelve sc_emit call sites total: ten ok-gated
    /// verdict stages + `frk` (the fork-failure fail path)
    /// + `all`.
    #[test]
    fn emit_after_check_audit() {
        let init = read_anchor(INIT_C);
        // sc_emit inserts `fail` between prefix and stage --
        // aliasing is structurally impossible.
        assert!(init.contains("w25_ln_str(ln, \"veridian-ldd guest: w25sc \")"));
        assert!(init.contains("w25_ln_str(ln, \"fail \");"));
        // Each verdict stage emits via its own *_ok gate,
        // computed on the lines immediately before.
        for stage in [
            "nnp", "flt", "epm", "alw", "kil", "sig", "fl2", "trp", "ivm", "bad",
        ] {
            let emit = line_idx(&init, &format!("sc_emit(&ln, \"{stage}\", {stage}_ok);"));
            let pre: String = init.lines().take(emit).collect();
            assert!(
                pre.contains(&format!("{stage}_ok =")),
                "{stage} emits before any {stage}_ok computation"
            );
            // No unconditional emission: the emit site is
            // the ONLY sc_emit carrying this stage name.
            assert_eq!(
                init.matches(&format!("sc_emit(&ln, \"{stage}\",")).count(),
                1,
                "{stage} has more than one emit site"
            );
            // The failure path parks.
            assert!(
                init.contains(&format!("if (!{stage}_ok)")),
                "{stage} missing its park gate"
            );
        }
        // Twelve sc_emit calls total: ten gated stages +
        // frk fail + all aggregate (composed through
        // sc_emit, not by hand).
        assert_eq!(init.matches("sc_emit(&ln, ").count(), 12);
        assert!(init.contains("sc_emit(&ln, \"frk\", 0)"));
        assert!(init.contains("sc_emit(&ln, \"all\", ok)"));
        // The aggregate derives every field from an ok bit.
        assert!(init.contains("ok = nnp_ok && flt_ok && epm_ok && alw_ok && kil_ok && sig_ok"));
        assert!(init.contains("&& fl2_ok && trp_ok && ivm_ok && bad_ok;"));
        assert!(!init.contains(" nnp=1"), "all line hardcodes a field");
        // ini is the unconditional stamp: present with its
        // evidence fields, no ok bit, excluded from the all
        // aggregate (ini_ok does not exist).
        assert!(init.contains("\"veridian-ldd guest: w25sc ini pid=\""));
        assert!(!init.contains("ini_ok"), "ini carries an ok bit");
    }

    /// The cBPF programs decode to the claimed verdicts.
    /// Every enforcement program is the 4-insn shape
    /// {LD_W_ABS nr@0; JEQ_K <nr> jt=1 jf=0; RET_K ALLOW;
    /// RET_K verdict} -- jt=1 skips ONE insn on match to the
    /// verdict, jf=0 falls through to ALLOW (an inverted
    /// jt/jf would filter everything else and falsify alw).
    /// W25_BPF_RET_K is 0x06 (BPF_RET|BPF_K -- the recorded
    /// 0x16=RET|A bug would return the accumulator, turning
    /// every verdict into action ~0 = KILL). bad_prog is a
    /// len-1 program whose single JA k=5 jumps past its own
    /// end -> the classic checker refuses -EINVAL.
    #[test]
    fn cbpf_verdicts_decode_verbatim() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let shared = read_anchor(SHARED_UART);
        // cBPF opcode + verdict constants, verified against
        // uapi (linux/bpf_common.h + linux/seccomp.h).
        for needle in [
            "#define W25_BPF_LD_W_ABS  (0x20)",
            "#define W25_BPF_JMP_JEQ_K (0x15)",
            "#define W25_BPF_JMP_JA    (0x05)",
            "#define W25_BPF_RET_K     (0x06)",
            "#define W25_SECCOMP_RET_ALLOW        0x7fff0000UL",
            "#define W25_SECCOMP_RET_TRAP         0x00030000UL",
            "#define W25_SECCOMP_RET_ERRNO        0x00050000UL",
            "#define W25_SECCOMP_RET_KILL_PROCESS 0x80000000UL",
            "#define W25_SECCOMP_RET_ERRNO_EPERM  (W25_SECCOMP_RET_ERRNO | W25_EPERM)",
            "#define W25_EPERM 1",
            "#define W25_EINVAL 22",
            "#define W25_SECCOMP_DATA_NR_OFF 0",
            "#define W25_SI_OFF_CODE   8",
            "#define W25_SI_OFF_ADDR   16",
            "#define W25_SI_OFF_NR     24",
            "#define W25_SI_OFF_ARCH   28",
            "#define W25_SYS_SECCOMP_CODE 1",
            "#define W25_AUDIT_ARCH_X86_64 0xc000003eUL",
            "#define W25_SECCOMP_SET_MODE_FILTER 1",
            "#define W25_SECCOMP_MODE_FILTER 2",
            "#define W25_PR_SET_NO_NEW_PRIVS 38",
            "#define W25_PR_SET_SECCOMP      22",
            "#define W25_SYS_rt_sigaction 13",
            "#define W25_SYS_prctl        157",
            "#define W25_SYS_seccomp      317",
            "#define W25_SYS_getuid       102",
            "#define W25_SYS_geteuid      107",
            "#define W25_SIGSYS        31",
            "#define W25_SA_SIGINFO    0x00000004UL",
            "#define W25_SA_RESTORER   0x04000000UL",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle:?}");
        }
        // The falsified form must not appear as a define.
        assert!(
            !uart.contains("#define W25_BPF_RET_K     (0x16)"),
            "RET|A bug form present"
        );
        // Shared-door nrs the programs test against.
        for needle in [
            "#define W25_SYS_getpid     39",
            "#define W25_SYS_fork       57",
            "#define W25_SYS_wait4      61",
            "#define W25_SYS_getppid    110",
            "#define W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "shared door missing {needle:?}");
        }
        // The three enforcement programs: LD nr@0; JEQ jt=1
        // jf=0; RET ALLOW; RET <verdict>.
        for (nr, verdict) in [
            ("W25_SYS_getppid", "W25_SECCOMP_RET_ERRNO_EPERM"),
            ("W25_SYS_geteuid", "W25_SECCOMP_RET_KILL_PROCESS"),
            ("W25_SYS_getuid", "W25_SECCOMP_RET_TRAP"),
        ] {
            assert!(
                init.contains(&format!("{{ W25_BPF_JMP_JEQ_K, 1, 0, {nr} }}")),
                "program missing JEQ {nr}"
            );
            assert!(
                init.contains(&format!("{{ W25_BPF_RET_K,     0, 0, {verdict} }}")),
                "program missing verdict {verdict}"
            );
        }
        assert_eq!(
            init.matches("{ W25_BPF_LD_W_ABS,  0, 0, W25_SECCOMP_DATA_NR_OFF }")
                .count(),
            3,
            "LD prologue not shared by all three programs"
        );
        assert_eq!(
            init.matches("{ W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_ALLOW }")
                .count(),
            3,
            "ALLOW fall-through not shared by all three programs"
        );
        // bad_prog: a single JA that jumps past its own end;
        // fprog len 1 makes k=5 out of range.
        assert!(init.contains("{ W25_BPF_JMP_JA, 0, 0, 5 }"));
        assert!(init.contains("1, w25_prog_bad"));
        for fprog in ["4, w25_prog_errno", "4, w25_prog_kill", "4, w25_prog_trap"] {
            assert!(init.contains(fprog), "fprog missing {fprog:?}");
        }
    }

    /// The enforcement verdicts are REAL, re-derived from
    /// the raw fields -- never trusted:
    /// (a) epm: pid 1's unfiltered getppid answers 0 (it
    ///     has no parent); the recorded rc=-1 can only be
    ///     ERRNO|EPERM delivered into the return slot.
    /// (b) alw: getpid answers 1 under the loaded program
    ///     -- the filter is per-nr, not blanket.
    /// (c) kil: st=0x001f re-decodes WIFSIGNALED (low 7
    ///     bits = 31 = SIGSYS, bit-7 coredump flag CLEAR);
    ///     the child installs program K through the prctl
    ///     door (legal because NNP rides fork) then calls
    ///     geteuid; SECCOMP_RET_KILL_PROCESS (0x80000000,
    ///     not the legacy 0x0 KILL) kills the whole
    ///     process -- the parent wait4 reap IS the kill.
    ///     exit_group(99) is the unreachable-if-killed
    ///     fallback; a missed kill would print exit-status
    ///     0x6300, not a signal reap.
    /// (d) trp: TRAP rolls the syscall back (rax still
    ///     holds nr 102 -- the verbatim rc) and
    ///     force-delivers SIGSYS; the handler records the
    ///     _sigsys frame memory-only (code@8, addr@16,
    ///     nr@24, arch@28); this review rebuilt the persona
    ///     and disassembled: getuid's syscall insn sits at
    ///     0x40176e so si_call_addr=0x401770 is the
    ///     post-syscall rip -- the recorded `ad=` is exact.
    /// (e) ivm/bad: seccomp(255) names no operation ->
    ///     -EINVAL; the len-1 JA-out-of-range program ->
    ///     -EINVAL; and BOTH doors still load valid
    ///     programs rc=0 (flt via nr-317 seccomp(), fl2 via
    ///     prctl) -- the refusals are honest, not a
    ///     blanket-dead door.
    #[test]
    fn enforcement_verdicts_decoded_live() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // The filter installs + verdict sites.
        for needle in [
            "rc = w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);",
            "rc = w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_errno);",
            "rc = w25_getppid();",
            "epm_ok = rc == -W25_EPERM;",
            "rc = w25_getpid();",
            "alw_ok = rc == 1;",
            "c = w25_fork();",
            "rc = w25_wait4(c, &st, 0);",
            "kil_ok = rc == c && (st & 0x7f) == W25_SIGSYS;",
            "w25_prctl(W25_PR_SET_SECCOMP, W25_SECCOMP_MODE_FILTER,\n              (long)&w25_fp_kill, 0, 0);",
            "w25_geteuid();",
            "w25_exit_group(99); /* only reached if the kill fails */",
            "rc = w25_rt_sigaction(W25_SIGSYS, &sa, (void *)0, 8);",
            "rc = w25_prctl(W25_PR_SET_SECCOMP, W25_SECCOMP_MODE_FILTER,\n                   (long)&w25_fp_trap, 0, 0);",
            "rc = w25_getuid();",
            "trp_ok = w25_sig.hits == 1 && w25_sig.code == W25_SYS_SECCOMP_CODE",
            "&& w25_sig.nr == W25_SYS_getuid",
            "&& w25_sig.arch == W25_AUDIT_ARCH_X86_64;",
            "rc = w25_seccomp(255, 0, (void *)0);",
            "ivm_ok = rc == -W25_EINVAL;",
            "rc = w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_bad);",
            "bad_ok = rc < 0;",
        ] {
            assert!(init.contains(needle), "init.c missing {needle:?}");
        }
        // The wait-status print is verbatim-decomposed:
        // hex8 raw + wif/sig/crd fields, all from `st`.
        for needle in [
            "w25_ln_str(&ln, \" st=\");",
            "w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);",
            "w25_ln_u32(&ln, (st & 0x7f) != 0 && (st & 0x7f) != 0x7f);",
            "w25_ln_u32(&ln, (unsigned long)(st & 0x7f));",
            "w25_ln_u32(&ln, (unsigned long)((st >> 7) & 1));",
        ] {
            assert!(init.contains(needle), "kil print missing {needle:?}");
        }
        // 0x1f decodes: termsig = 0x1f & 0x7f = 31 (SIGSYS),
        // core bit = (0x1f >> 7) & 1 = 0.
        let st: u32 = 0x1f;
        assert_eq!(st & 0x7f, 31);
        assert_eq!((st >> 7) & 1, 0);
        assert!(st & 0x7f != 0 && st & 0x7f != 0x7f);
        // The wire's verdict fields, verbatim.
        for (line, needle) in [
            (35621usize, "w25sc epm rc=-1 ok=1"),
            (36502, "w25sc alw rc=1 ok=1"),
            (37985, "w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1"),
            (38867, "w25sc sig rc=0 ok=1"),
            (39749, "w25sc fl2 rc=0 ok=1"),
            (
                41775,
                "w25sc trp rc=102 hit=1 cd=1 nr=102 ar=c000003e \
                 ad=0000000000401770 ok=1",
            ),
            (42701, "w25sc ivm rc=-22 ok=1"),
            (43626, "w25sc bad rc=-22 ok=1"),
        ] {
            let l = line_at(&log, line);
            assert!(l.contains(needle), "line {line} missing {needle:?}");
        }
        // The SIGSYS record is memory-only inside the
        // handler (no syscalls in a handler): five globals
        // copied, then rt_sigreturn resumes via the
        // SA_RESTORER trampoline (nr 15).
        for needle in [
            "w25_sig.hits++;",
            "w25_sig.code    = *(int *)(si + W25_SI_OFF_CODE);",
            "w25_sig.nr      = *(int *)(si + W25_SI_OFF_NR);",
            "w25_sig.arch    = *(unsigned int *)(si + W25_SI_OFF_ARCH);",
            "movq $15, %%rax",
            "sa.handler  = w25_sigsys_hdl;",
            "sa.flags    = W25_SA_SIGINFO | W25_SA_RESTORER;",
            "sa.restorer = w25_sigsys_restorer;",
        ] {
            assert!(init.contains(needle), "sigsys wiring missing {needle:?}");
        }
    }

    /// Census discipline: twelve `w25sc_<stage>` counters
    /// declared once, each incremented at exactly TWO scan
    /// sites (the THR-fed line arm and the tail-flush
    /// mirror), each matching `contains("w25sc <stage> ")`
    /// -- the trailing space plus the fail token between
    /// prefix and stage make double-count and fail-alias
    /// structurally impossible. The teardown prints
    /// `w25sc done:` with all twelve fields. The persona's
    /// own hush marks ride the uncounted `w25nz` prefix.
    #[test]
    fn census_discipline_honest() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "ini", "nnp", "flt", "epm", "alw", "kil", "sig", "fl2", "trp", "ivm", "bad", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("let mut w25sc_{stage} = 0u64;"))
                    .count(),
                1,
                "w25sc_{stage} counter not declared once"
            );
            assert_eq!(
                leg.matches(&format!("w25sc_{stage} += 1;")).count(),
                2,
                "w25sc_{stage} not counted at both scan sites"
            );
            assert_eq!(
                leg.matches(&format!("contains(\"w25sc {stage} \")"))
                    .count(),
                2,
                "w25sc {stage} needle not at both scan sites"
            );
            assert_eq!(
                leg.matches(&format!("print_u64(w25sc_{stage});")).count(),
                1,
                "w25sc_{stage} not printed in the census"
            );
        }
        assert!(leg.contains("print(\"[vmm_smoke] w25sc done: ini=\")"));
        // No exclusion guards exist or are needed: a fail
        // mark carries `fail` between prefix and stage, so
        // `w25sc <stage> ` can never match it -- and no
        // fail mark is armed or counted (the two `w25sc
        // fail` strings in linux_leg are comments).
        assert_eq!(leg.matches("w25sc_fail").count(), 0);
        assert_eq!(leg.matches("contains(\"w25sc fail").count(), 0);
        // The w25nz hush marks are uncounted -- no counter
        // names them.
        assert_eq!(leg.matches("w25nz").count(), 0);
    }

    /// Persona wiring: hush() runs BEFORE the first counted
    /// mark (devtmpfs+proc mounts, printk mute, console
    /// echo-off -- all under the uncounted w25nz prefix);
    /// the kill child is silent (COM1 is the parent's
    /// single-writer channel) and installs program K through
    /// the prctl door; the rt_sigaction uses the KERNEL
    /// layout {handler, flags, restorer, mask} with
    /// sigsetsize 8 (not glibc's mask-first); the restorer
    /// is naked asm invoking rt_sigreturn nr 15; _start is
    /// naked asm that realigns rsp then calls w25_main and
    /// exits via nr 231.
    #[test]
    fn persona_wiring_intact() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        // hush before the ini stamp: mount devtmpfs+proc,
        // write "0" to /proc/sys/kernel/printk, drop tty
        // echo -- all before w25sc ini.
        let hush_call = line_idx(&init, "hush(&ln);");
        let ini = line_idx(&init, "w25sc ini pid=");
        assert!(hush_call < ini, "hush runs after the first mark");
        for needle in [
            "w25_mount(\"devtmpfs\", \"/dev\", \"devtmpfs\", 0)",
            "w25_mount(\"proc\", \"/proc\", \"proc\", 0)",
            "w25_open(\"/proc/sys/kernel/printk\", O_WRONLY, 0)",
            "w25_write((int)fd, \"0\", 1)",
            "w25_open(\"/dev/ttyS0\", O_RDWR | O_NOCTTY | O_NONBLOCK, 0)",
            "t.c_lflag &= ~(unsigned int)W25_ECHOMASK;",
            "veridian-ldd guest: w25nz printk-mute rc=",
            "veridian-ldd guest: w25nz echo-off",
            "veridian-ldd guest: w25nz mounts=",
        ] {
            assert!(init.contains(needle), "hush missing {needle:?}");
        }
        // The kernel-layout sigaction struct order (NOT
        // glibc's mask-first): {handler, flags, restorer,
        // mask}.
        let sa = line_idx(&uart, "struct w25_kernel_sigaction {");
        let struct_txt: String = uart.lines().skip(sa).take(8).collect::<Vec<_>>().join("\n");
        let h = struct_txt.find("handler").expect("handler field");
        let f = struct_txt.find("flags").expect("flags field");
        let r = struct_txt.find("restorer").expect("restorer field");
        let m = struct_txt.find("mask").expect("mask field");
        assert!(h < f && f < r && r < m, "sigaction layout not kernel order");
        // The restorer + entry trampolines.
        for needle in [
            "__attribute__((naked)) static void w25_sigsys_restorer(void)",
            "\"movq $15, %%rax\\n\\t\"",
            "__attribute__((naked)) void _start(void)",
            "\"andq $-16, %%rsp\\n\\t\"",
            "\"call w25_main\\n\\t\"",
            "\"movq $231, %%rax\\n\\t\"",
        ] {
            assert!(init.contains(needle), "trampoline missing {needle:?}");
        }
        // Single-writer contract: the child prints nothing.
        let child = init
            .split("static void kill_child(void)")
            .nth(1)
            .expect("kill_child body")
            .split("void w25_main(void)")
            .next()
            .unwrap();
        assert!(
            !child.contains("w25_ln_str") && !child.contains("w25_mark"),
            "kill child writes COM1"
        );
    }

    /// The merge carries exactly the 13 sanctioned files
    /// and zero kernel/src/shared/libveridian bytes beyond
    /// the loader prov comment; the pack script invocation
    /// + gcc line are verbatim.
    #[test]
    fn impl_surface_and_merge_scope() {
        // Lane-side delta of the merge (P2..merge): exactly
        // the sanctioned 13-file set.
        let names = git_out(&[
            "diff",
            "--name-only",
            "6eaa8cd49ed93a79b5d256a301202b2d6a1c70b8",
            MERGE,
        ]);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(files.len(), 13, "merge touches {} files", files.len());
        for f in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SECCOMP.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-seccomp.cmd.txt",
            "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_seccomp.rs",
            "tools/linux-guest/pack-w25-seccomp-initramfs.sh",
            "tools/linux-guest/src/w25-seccomp-init.c",
            "tools/linux-guest/src/w25-seccomp-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(files.contains(&f), "merge missing sanctioned file {f}");
        }
        // Zero frozen-tree bytes.
        let frozen = git_out(&[
            "diff",
            "--name-only",
            "6eaa8cd49ed93a79b5d256a301202b2d6a1c70b8",
            MERGE,
            "--",
            "kernel/src",
            "shared",
            "libveridian",
        ]);
        assert!(
            frozen.trim().is_empty(),
            "merge touched frozen dirs: {frozen}"
        );
        // init/src touched only at loader.rs.
        let init_delta = git_out(&[
            "diff",
            "--name-only",
            "6eaa8cd49ed93a79b5d256a301202b2d6a1c70b8",
            MERGE,
            "--",
            "init/src",
        ]);
        assert_eq!(init_delta.trim(), "init/src/loader.rs");
        // The loader delta is comment-only: the single
        // spec row is edited in place (the w25-seccomp prov
        // entry appended to its chain). The only removed
        // line is that same spec row's prior version -- no
        // other line is lost, and the limit value is
        // unchanged on the + side.
        let loader_diff = git_out(&[
            "diff",
            "6eaa8cd49ed93a79b5d256a301202b2d6a1c70b8",
            MERGE,
            "--",
            "init/src/loader.rs",
        ]);
        let removed: Vec<&str> = loader_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        assert_eq!(
            removed.len(),
            1,
            "loader diff removes more than the spec row"
        );
        assert!(
            removed[0].contains("limit: "),
            "loader diff removes a non-spec line"
        );
        assert!(
            loader_diff
                .lines()
                .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
                .all(|l| l.contains("limit: ")),
            "loader diff adds a non-spec line"
        );
        // Pack script: verbatim gcc line + newc cpio.
        let pack = read_anchor(PACK_SH);
        for needle in [
            "CFLAGS=\"-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra\"",
            "gcc $CFLAGS -o \"$work/init\" \"$root/tools/linux-guest/src/w25-seccomp-init.c\"",
            "\"070701\"",
            "\"TRAILER!!!\"",
            "sha256sum \"$work/init\" \"$output\"",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle:?}");
        }
    }

    /// The stage_span prov chain is intact and this
    /// lane's entry is its END: the mega-line carries
    /// `base: 3840` + a live `limit:` and the oldest-first
    /// `Re-aim (` comment chain whose LAST entry belongs
    /// to the w25-seccomp lineage (the impl's own
    /// re-measure, or a corr supersession of it after
    /// F-W25SC-REV-1 lands). Whether the band still HELD
    /// on the merged tip is the finding itself; this pin
    /// asserts structure only so it survives the corr
    /// rewrite.
    #[test]
    fn stage_span_prov_verbatim_at_end() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        let limit = live_stage_span_limit(&loader);
        assert!(
            limit.parse::<u64>().unwrap_or(0) >= 4047,
            "stage_span limit regressed below 4047"
        );
        let row = loader
            .lines()
            .find(|l| l.contains("limit: ") && l.contains("Re-aim ("))
            .expect("stage_span prov row");
        let last_entry = row.rsplit("Re-aim (").next().expect("prov chain tail");
        assert!(
            last_entry.contains("w25-mount-setattr"),
            "prov chain END is not the w25-seccomp lineage: {last_entry}"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1427): lineage->w25-mount-setattr -- loader census arm superseded by the live recount 5486 */
        assert!(row.trim_end().ends_with("*/"));
    }

    /// The lane's own bookkeeping is intact: the TRACK-U
    /// `| w25-seccomp |` row is the ledger's last table
    /// row (until this review's own row follows it); lib.rs
    /// carries the sorted MODS entry, the pair-adjacent
    /// ROWS entry, and the END decl; the .gitignore
    /// negation pair for the carrier dir is a singleton;
    /// the lane doc exists with the claimed verdict +
    /// census fields; the impl's nine pins exist.
    #[test]
    fn lane_bookkeeping_intact() {
        let ledger = read_anchor(TRACKER);
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-seccomp |"))
            .collect();
        assert_eq!(rows.len(), 1, "TRACK-U impl row not singleton");
        let last_row = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.trim_start().starts_with("| w25-seccomp |")
                || last_row.trim_start().starts_with("| w25-seccomp-rev |"),
            "TRACK-U impl row must be the ledger's last row \
             (or followed only by this review's own row)"
        );
        let lib = read_anchor(LIB_RS);
        // Impl MODS sorted: r_w25_seccomp sits after
        // r_w25_rtc_wallclock and before
        // r_w25_signal_delivery in the impl block.
        let rtc = line_idx(&lib, "\"r_w25_rtc_wallclock\"");
        let impl_mod = line_idx(&lib, "\"r_w25_seccomp\"");
        let sigd = line_idx(&lib, "\"r_w25_signal_delivery\"");
        assert!(
            rtc < impl_mod && impl_mod < sigd,
            "impl MODS insert not sorted"
        );
        // Review MODS sorted: r_rev_w25_seccomp sits after
        // r_rev_w25_rtc_wallclock and before
        // r_rev_w25_signal_delivery.
        let prev = line_idx(&lib, "\"r_rev_w25_rtc_wallclock\"");
        let mine = line_idx(&lib, "\"r_rev_w25_seccomp\"");
        let next = line_idx(&lib, "\"r_rev_w25_signal_delivery\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-seccomp | then
        // | w25-seccomp-rev | then | w25-signal-delivery |.
        let impl_row = line_idx(&lib, "\"| w25-seccomp |\"");
        let rev_row = line_idx(&lib, "\"| w25-seccomp-rev |\"");
        let sigd_row = line_idx(&lib, "\"| w25-signal-delivery |\"");
        assert!(
            impl_row < rev_row && rev_row < sigd_row,
            "ROWS insert not pair-adjacent"
        );
        // The carrier's gitignore negation pair is a
        // singleton pair.
        let gi = read_anchor(GITIGNORE);
        assert_eq!(gi.matches("!kernel/logs/w25-seccomp/**/*.log").count(), 1);
        assert_eq!(gi.matches("!kernel/logs/w25-seccomp/**/*.txt").count(), 1);
        // The lane doc + impl pin module exist with the
        // claimed fields.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25sc done: ini=",
            "all=1",
            "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log",
            "SECCOMP_RET_ERRNO",
            "SECCOMP_RET_KILL_PROCESS",
            "SECCOMP_RET_TRAP",
            "SYS_SECCOMP",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle:?}");
        }
        let pins = read_anchor(IMPL_PIN);
        for needle in [
            "machinery_intact_at_tip",
            "guest_init_wired",
            "carrier_log_seccomp_proof",
            "census_honest",
            "stage_span_reaimed",
            "docs_hold_mechanism",
            "sidecar_holds_invocation",
            "lane_bookkeeping",
            "scope_zero_frozen_bytes",
        ] {
            assert!(pins.contains(needle), "impl pin missing {needle}");
        }
        // The sidecar holds the carrier invocation.
        let cmd = read_anchor(LANE_SIDECAR);
        assert!(cmd.contains("carrier-release.host-smp1-m768.log"));
    }

    /// Review bookkeeping: this pin module's own admits --
    /// the END decl (or its successor hatch), the sorted
    /// MODS insert, the pair-adjacent ROWS insert, the
    /// singleton TRACK-U rev row, the gitignore negations,
    /// US-ASCII on every authored file, and the evidence
    /// files on disk.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_seccomp;" || successor_admits(last_mod.trim()),
            "r_rev_w25_seccomp must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_seccomp\""));
        assert!(lib.contains("\"| w25-seccomp-rev |\""));
        // TRACK-U singleton rev row after the impl row.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-seccomp-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-seccomp-rev |").unwrap();
        let impl_pos = tracker.find("| w25-seccomp |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-seccomp/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-seccomp/**/*.txt"),
            "gitignore missing .txt negation"
        );
        // Every authored file exists and is US-ASCII.
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
        // The review doc names the verdict + the F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W25SC-REV-1", "F-W25SC-REV-2", "F-W25SC-REV-3"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until corr lands.

    /// F-W25SC-REV-1 (C): the union stage_span band is
    /// under-provisioned for the shipped member by one
    /// slot -- the F-W25RL-REV-1 / F-W25FP-REV-1 class.
    /// The lane's prov entry records "142 PT_LOAD pages
    /// (117+14+11) = demand 159, band 3888..4047 HELD"
    /// verbatim as a union "re-measured on this tree" fact.
    /// This review rebuilt the FEATURED union ELF on the
    /// merged tip with the recorded invocation
    /// (`--features w22-virtio-console`, agent.ld, pinned
    /// nightly-2026-09-02): readelf per-segment page-span
    /// is 118+14+11 = 143 PT_LOAD pages + 16 stack + 1
    /// DDENV = demand 160. The wave1 union brought
    /// w25-unshare's +187-line census block into the
    /// member; both lanes' arms together overflow the
    /// first-LOAD's 117-page slack -> 118. The carrier
    /// itself proves the run ELF predated the union: zero
    /// `w25un done` census lines in it.
    /// `claim_span::stage_demand_fits` (loader.rs:4075)
    /// denies `3888 + 160 > 4047`: the merge tip refuses
    /// vmm_smoke staging for the shipped member
    /// ("[loader] staging demand 160 exceeds declared span
    /// 3888..4047; denied") -- the union-supersession
    /// re-derivation the sibling prov entries record was
    /// not performed at merge and no integrator heal
    /// landed. FIXED: `limit: 4048` (band 3888..4048 = 160
    /// slots inside fence headroom 4048..4096) and the
    /// prov entry records the real union demand.
    #[test]
    fn defect_C_w25sc_rev1_stage_span_band_denies() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(
            live_stage_span_limit(&loader),
            "4096",
            "stage_span band still under-provisions the union member \
             (live demand 160 vs declared 159 slots)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1425): limit: 4048->limit: 4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        let row = loader
            .lines()
            .find(|l| l.contains("limit: 4096"))
            .expect("re-aimed stage_span row");
        // The corrected prov names the real union measure
        // and the supersession, and no longer asserts the
        // stale lane measure as held.
        assert!(
            row.contains("demand 160"),
            "prov must record the real union demand 160"
        );
        assert!(
            !row.contains("= demand 159, band 3888..4047 HELD"),
            "prov still asserts the falsified held-band"
        );
    }

    /// F-W25SC-REV-2 (n): the TRACK-U `| w25-seccomp |`
    /// row records "8 tests" but the committed pin module
    /// `r_w25_seccomp.rs` carries NINE `#[test]` fns --
    /// and the lane's own sidecar agrees ("own-module
    /// pins: all 9 `r_w25_seccomp::` tests green"). The
    /// count is falsified by one on the ledger surface.
    /// FIXED: the row records 9 tests.
    #[test]
    fn defect_n_w25sc_rev2_tracku_test_count() {
        let pins = read_anchor(IMPL_PIN);
        assert_eq!(
            pins.matches("#[test]").count(),
            9,
            "impl pin module does not carry 9 tests"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.trim_start().starts_with("| w25-seccomp |"))
            .expect("TRACK-U impl row");
        assert!(
            !row.contains("8 tests"),
            "TRACK-U impl row still records the falsified 8 tests"
        );
        assert!(
            row.contains("9 tests"),
            "TRACK-U impl row must record the true 9 tests"
        );
    }

    /// F-W25SC-REV-3 (n): the persona header's kil bullet
    /// is falsified in two ways. (i) It labels the leg
    /// `SCMP_ACT_KILL/SIGSYS` -- the libseccomp name for
    /// 0x00000000 thread-kill -- where program K encodes
    /// SECCOMP_RET_KILL_PROCESS (0x80000000, the
    /// whole-process kill every other surface names,
    /// including the same bullet's own parenthetical).
    /// (ii) It predicts "on this guest the coredump bit
    /// comes too -> st=0x9f" where the committed wire
    /// records st=0000001f crd=0 -- the coredump bit did
    /// NOT come. A reader trusting the header carries away
    /// both the wrong verdict action and a status the wire
    /// never printed. FIXED: the bullet names
    /// KILL_PROCESS and records the wire's real status.
    #[test]
    fn defect_n_w25sc_rev3_kil_comment_falsified() {
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("SCMP_ACT_KILL"),
            "kil bullet still names the legacy SCMP_ACT_KILL action"
        );
        assert!(
            !init.contains("st=0x9f"),
            "kil bullet still predicts the falsified 0x9f status"
        );
        // Re-anchor: the wire's real verdict is KILL_PROCESS
        // with the coredump bit clear -- the corrected
        // comment must name the action the code sends.
        assert!(init.contains("W25_SECCOMP_RET_KILL_PROCESS"));
        let log = read_anchor(LOG);
        assert!(log.contains("w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1"));
    }
}
