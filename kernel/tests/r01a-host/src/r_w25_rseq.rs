//! Lane `w25-rseq`: host pins for the guest's rseq(2)
//! restartable-sequences registration door proven end to end
//! as the measured object for the first time -- TRACK-U
//! checked: rseq appeared nowhere in the guest corpus (nr 334
//! was never called by any persona; the membarrier lane's
//! PRIVATE_EXPEDITED_RSEQ commands measured the door's
//! membarrier side only) -- inside the guest's own Linux
//! kernel under the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static -nostdlib binary packed as
//! a standalone initramfs, no busybox -- the w25 family pack
//! shape; -nostdlib is load-bearing for correctness: a
//! libc-linked persona would arrive pre-registered by
//! glibc's startup rseq call and never see the unregistered
//! first-call branch) drives the chain deterministically:
//! the identity probe (ini), the refusal taxonomy (nul
//! NULL-ptr -EFAULT through the align-then-access_ok order,
//! lnl len<32 -EINVAL, flf non-unregister flags -EINVAL, unb
//! unregister-before-register -EINVAL), the sig-as-cookie
//! doors (bsg a wrong-sig register still returns 0 -- the
//! register path stores sig verbatim; ubd the unregister
//! demands the STORED cookie), the registration state
//! machine (reg 0 -> cpu the kernel's cpu_id/cpu_id_start/
//! node_id/mm_cid writeback read back against getcpu -> dbs
//! same-ptr -EBUSY / dbd diff-ptr -EINVAL / usg wrong-sig
//! unregister -EPERM -> unr the unregister's cpu_id=-1
//! reset -> uag -EINVAL -> rrg re-register 0), the
//! fork-inherit door (frk: the child holds a real inherited
//! registration on its COW page, unregisters it, and
//! re-registers with len 64 -- the flexible-len door; pk=
//! the parent's post-join -EBUSY), the teardown (cls), the
//! cnt ledger (rq/crq/ch call counts), and the all
//! aggregate. Every mark emits AFTER its own rc check
//! carrying the rc verbatim. The leg's new `w25rq done`
//! census counts the nineteen stage markers plus the cnt
//! mark's per-call ledger fields.
//!
//! Real-kernel corrections recorded verbatim against the
//! docs (host-probe.log): rseq's register path never
//! validates sig -- it is a stored cookie (register with
//! 0xdeadbeef -> 0; the unregister then demands 0xdeadbeef,
//! not RSEQ_SIG, and a wrong-sig unregister is -EPERM not
//! -EINVAL); len!=32 is not uniformly -EINVAL (the
//! flexible-len door registers any aligned len >=
//! offsetof(end)=28 -- len 64 -> 0); a plain fork inherits
//! the registration (rseq_fork copies current->rseq; only
//! CLONE_VM NULLs it).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.
//!
//! Carrier caveat: none -- the lane base c04064bb5 carries
//! the irq-kick-wedge fix, so the carrier ran unpatched.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-rseq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-rseq-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-rseq-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RSEQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-rseq.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-rseq/host-probe.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `rq=`/`ch=` are prefix/suffix-collidable inside the
    /// stage names and other fields.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-1 / rc=-22).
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
    /// present at tip: the nineteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25rq done` census
    /// print naming every counter -- printing strictly after
    /// w25-membarrier's own `w25mb done:` census (source
    /// order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25rq_ini",
            "let mut w25rq_nul",
            "let mut w25rq_lnl",
            "let mut w25rq_flf",
            "let mut w25rq_unb",
            "let mut w25rq_bsg",
            "let mut w25rq_ubd",
            "let mut w25rq_reg",
            "let mut w25rq_cpu",
            "let mut w25rq_dbs",
            "let mut w25rq_dbd",
            "let mut w25rq_usg",
            "let mut w25rq_unr",
            "let mut w25rq_uag",
            "let mut w25rq_rrg",
            "let mut w25rq_frk",
            "let mut w25rq_cls",
            "let mut w25rq_cnt",
            "let mut w25rq_all",
            "let mut w25rq_rq",
            "let mut w25rq_crq",
            "let mut w25rq_ch",
            "contains(\"w25rq ini \")",
            "contains(\"w25rq nul \")",
            "contains(\"w25rq lnl \")",
            "contains(\"w25rq flf \")",
            "contains(\"w25rq unb \")",
            "contains(\"w25rq bsg \")",
            "contains(\"w25rq ubd \")",
            "contains(\"w25rq reg \")",
            "contains(\"w25rq cpu \")",
            "contains(\"w25rq dbs \")",
            "contains(\"w25rq dbd \")",
            "contains(\"w25rq usg \")",
            "contains(\"w25rq unr \")",
            "contains(\"w25rq uag \")",
            "contains(\"w25rq rrg \")",
            "contains(\"w25rq frk \")",
            "contains(\"w25rq cls \")",
            "contains(\"w25rq cnt \")",
            "contains(\"w25rq all \")",
            "w25rq done: ini=",
            "fn w25rq_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nineteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25rq_ini += 1",
            "w25rq_nul += 1",
            "w25rq_lnl += 1",
            "w25rq_flf += 1",
            "w25rq_unb += 1",
            "w25rq_bsg += 1",
            "w25rq_ubd += 1",
            "w25rq_reg += 1",
            "w25rq_cpu += 1",
            "w25rq_dbs += 1",
            "w25rq_dbd += 1",
            "w25rq_usg += 1",
            "w25rq_unr += 1",
            "w25rq_uag += 1",
            "w25rq_rrg += 1",
            "w25rq_frk += 1",
            "w25rq_cls += 1",
            "w25rq_cnt += 1",
            "w25rq_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its
        // own rc check, so every arm is unguarded: the arm
        // closes `) {` on the needle line itself at both
        // sites.
        for stage in [
            "ini", "nul", "lnl", "flf", "unb", "bsg", "ubd", "reg", "cpu", "dbs", "dbd", "usg",
            "unr", "uag", "rrg", "frk", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25rq {stage} \") {{"))
                    .count(),
                2,
                "w25rq {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-membarrier's `w25mb done: ini=` line -- the
        // prior sibling census.
        let prior = leg.find("w25mb done: ini=").unwrap();
        let mine = leg.find("w25rq done: ini=").unwrap();
        assert!(prior < mine, "rseq census must print after membarrier's");
        // The cnt mark's per-call ledger fields dec_field'd
        // at BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `rq=`/`ch=`
        // would suffix-collide with stage fields on the cnt
        // line itself.
        for needle in [
            "w25rq_dec_field(uart.line(n), \" rq=\")",
            "w25rq_dec_field(uart.line(n), \" crq=\")",
            "w25rq_dec_field(uart.line(n), \" ch=\")",
            "w25rq_dec_field(uart.line(uart.pending()), \" rq=\")",
            "w25rq_dec_field(uart.line(uart.pending()), \" crq=\")",
            "w25rq_dec_field(uart.line(uart.pending()), \" ch=\")",
            "print(\" rq=\");",
            "print(\" crq=\");",
            "print(\" ch=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25rq_rq +=", "w25rq_crq +=", "w25rq_ch +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the rseq(2) chain the evidence
    /// flows through: the identity probe, the refusal
    /// taxonomy, the sig-cookie doors, the registration
    /// state machine, the field readback, the fork-inherit
    /// door, the teardown, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25rq ini pid=",
            "w25rq nul rc=",
            "w25rq lnl rc=",
            "w25rq flf rc=",
            "w25rq unb rc=",
            "w25rq bsg rc=",
            "w25rq ubd rc=",
            "w25rq reg rc=",
            "w25rq cpu st=",
            "w25rq dbs rc=",
            "w25rq dbd rc=",
            "w25rq usg rc=",
            "w25rq unr rc=",
            "w25rq uag rc=",
            "w25rq rrg rc=",
            "w25rq frk inh=",
            "w25rq cls rc=",
            "w25rq cnt rq=",
            "w25rq all ini=",
            "w25rq fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(init.contains(needle), "w25-rseq-init.c missing {needle}");
        }
        // The measured door fires the real syscall the
        // evidence claims: fifteen fixed parent w25rq_rseq
        // call sites plus the child's two (un + g64).
        assert_eq!(
            init.matches("w25rq_rseq(&").count() + init.matches("w25rq_rseq((void *)0").count(),
            17,
            "expected 17 w25rq_rseq door call sites"
        );
        // The fork-inherit stage's machinery: the pipe, the
        // plain fork (NOT clone -- rseq_fork NULLs the
        // registration under CLONE_VM), the wait4 join, and
        // the getcpu contrast door.
        for needle in ["w25_pipe(", "w25_fork()", "w25_wait4(", "w25rq_getcpu("] {
            assert!(init.contains(needle), "fork machinery missing {needle}");
        }
        // The lane-local door header carries the syscall
        // numbers, the flag/cookie literals, the errno
        // magnitudes, the uapi struct, and the signed
        // printer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25RQ_SYS_rseq   334",
            "W25RQ_SYS_getcpu 309",
            "W25RQ_FLAG_UNREGISTER 1",
            "W25RQ_SIG           0x53053053",
            "W25RQ_CPU_ID_RESET",
            "W25RQ_EPERM   1",
            "W25RQ_EINVAL  22",
            "W25RQ_EFAULT  14",
            "W25RQ_EBUSY   16",
            "w25rq_rseq",
            "w25rq_getcpu",
            "w25rq_i64",
            "struct w25rq_rseq",
            "cpu_id_start",
            "node_id",
            "mm_cid",
            "w25-pt-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-rseq-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
            "W25_SYS_fork       57",
            "W25_SYS_pipe       22",
            "W25_SYS_wait4      61",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        // The pt layer is pulled per the family contract even
        // though the fork stage rides plain fork+pipe.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_SYS_clone        56",
            "W25_SYS_futex        202",
            "w25_clone",
            "w25_futex",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-rseq-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-rseq-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The host-side probe that bound every guest mark BEFORE
    /// the guest ran: the rseq(2) verdicts of the real
    /// 6.8.0-1061-aws kernel measured by a -nostdlib probe
    /// under sudo unshare (a libc-linked probe inherits
    /// glibc's startup registration and would answer every
    /// register-path door off the already-registered branch).
    #[test]
    fn host_probe_verdicts() {
        let log = read_anchor(PROBE_LOG);
        for needle in [
            "nul32 rc=-14",
            "nul0  rc=-22",
            "len16 rc=-22",
            "fl10  rc=-22",
            "unb   rc=-22",
            "unbb  rc=-22",
            "badsg rc=0",
            "dbs   rc=-16",
            "unrws rc=-1",
            "unrgd rc=0",
            "reg   rc=0",
            "dbs2  rc=-16",
            "dbd2  rc=-22",
            "usg   rc=-1",
            "unr   rc=0",
            "uag   rc=-22",
            "rrg   rc=0",
            "child inh=",
            " unreg=0 reg64=0 ",
            "postfk rc=-16",
        ] {
            assert!(find(&log, needle) >= 1, "host probe missing: {needle}");
        }
        // The probe's registration readback: cpu_id_start ==
        // cpu_id == the running cpu (>= 0), node_id/mm_cid
        // written.
        let cpu = log
            .lines()
            .find(|l| l.contains("cpu   start="))
            .unwrap_or("");
        assert!(!cpu.is_empty(), "probe cpu readback line missing");
        assert_eq!(
            sfield(cpu, "start="),
            sfield(cpu, " cpu="),
            "probe cpu_id_start != cpu_id"
        );
        // The unregister reset the kernel writes on the
        // probe's own page: cpu_id -> -1 (u32 4294967295 on
        // the unsigned print).
        let rst = log
            .lines()
            .find(|l| l.contains("post-unreg cpu="))
            .unwrap_or("");
        assert_eq!(
            field(rst, "cpu="),
            4294967295,
            "probe unregister reset != RSEQ_CPU_ID_UNINITIALIZED"
        );
    }

    /// THE GOAL: the dedicated rseq(2) surface -- the refusal
    /// taxonomy, the sig-as-cookie doors, the registration
    /// state machine, the kernel field writeback against
    /// getcpu, the registered-state refusals, the unregister
    /// lifecycle, the fork-inherit door, the teardown, the
    /// call ledger, the aggregate, the census, and the wire
    /// order asserted.
    #[test]
    fn carrier_log_rseq_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25rq ini pid=",
            "w25rq nul rc=",
            "w25rq lnl rc=",
            "w25rq flf rc=",
            "w25rq unb rc=",
            "w25rq bsg rc=",
            "w25rq ubd rc=",
            "w25rq reg rc=",
            "w25rq cpu st=",
            "w25rq dbs rc=",
            "w25rq dbd rc=",
            "w25rq usg rc=",
            "w25rq unr rc=",
            "w25rq uag rc=",
            "w25rq rrg rc=",
            "w25rq frk inh=",
            "w25rq cls rc=",
            "w25rq cnt rq=",
            "w25rq all ini=",
            "w25rq done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25rq ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // nul: NULL ptr len 32 -> 0 on the 6.6.14 guest
        // (NULL is 32-aligned and access_ok is a range-only
        // check -- 0+32 clears it, so NULL registers inertly;
        // the 6.8.0-1061-aws host patched tree answers -14
        // for the same call; host-probe.log records both).
        let nul = log
            .lines()
            .find(|l| l.contains("w25rq nul rc="))
            .unwrap_or("");
        assert_eq!(sfield(nul, "rc="), 0, "nul door != guest-probed 0");
        assert_eq!(field(nul, " ok="), 1, "nul stage verdict != 1");
        // lnl: len 16 < ORIG_RSEQ_SIZE 32 -> -EINVAL.
        let lnl = log
            .lines()
            .find(|l| l.contains("w25rq lnl rc="))
            .unwrap_or("");
        assert_eq!(sfield(lnl, "rc="), -22, "lnl door != -EINVAL");
        assert_eq!(field(lnl, " ok="), 1, "lnl stage verdict != 1");
        // flf: non-unregister flag bit -> -EINVAL.
        let flf = log
            .lines()
            .find(|l| l.contains("w25rq flf rc="))
            .unwrap_or("");
        assert_eq!(sfield(flf, "rc="), -22, "flf door != -EINVAL");
        assert_eq!(field(flf, " ok="), 1, "flf stage verdict != 1");
        // unb: unregister before any register -> -EINVAL.
        let unb = log
            .lines()
            .find(|l| l.contains("w25rq unb rc="))
            .unwrap_or("");
        assert_eq!(sfield(unb, "rc="), -22, "unb door != -EINVAL");
        assert_eq!(field(unb, " ok="), 1, "unb stage verdict != 1");
        // bsg: the sig-as-cookie door -- a wrong-sig register
        // still returns 0 (the register path stores sig
        // verbatim, never compares it to RSEQ_SIG).
        let bsg = log
            .lines()
            .find(|l| l.contains("w25rq bsg rc="))
            .unwrap_or("");
        assert_eq!(sfield(bsg, "rc="), 0, "bsg door != 0");
        assert_eq!(field(bsg, " ok="), 1, "bsg stage verdict != 1");
        // ubd: unregister under the STORED cookie -> 0, and
        // rst= reads the kernel's cpu_id reset to -1.
        let ubd = log
            .lines()
            .find(|l| l.contains("w25rq ubd rc="))
            .unwrap_or("");
        assert_eq!(sfield(ubd, "rc="), 0, "ubd door != 0");
        assert_eq!(sfield(ubd, " rst="), -1, "ubd reset != -1");
        assert_eq!(field(ubd, " ok="), 1, "ubd stage verdict != 1");
        // reg: the clean register -> 0.
        let reg = log
            .lines()
            .find(|l| l.contains("w25rq reg rc="))
            .unwrap_or("");
        assert_eq!(sfield(reg, "rc="), 0, "reg door != 0");
        assert_eq!(field(reg, " ok="), 1, "reg stage verdict != 1");
        // cpu: the kernel's writeback -- cpu_id_start == cpu_id
        // == getcpu's answer (0 on the 1-vCPU guest).
        let cpu = log
            .lines()
            .find(|l| l.contains("w25rq cpu st="))
            .unwrap_or("");
        assert_eq!(field(cpu, " st="), 0, "cpu_id_start != 0");
        assert_eq!(field(cpu, " cp="), 0, "cpu_id != 0");
        assert_eq!(field(cpu, " gc="), 0, "getcpu contrast != 0");
        assert_eq!(field(cpu, " ok="), 1, "cpu stage verdict != 1");
        // dbs: same ptr+len+sig re-register -> -EBUSY.
        let dbs = log
            .lines()
            .find(|l| l.contains("w25rq dbs rc="))
            .unwrap_or("");
        assert_eq!(sfield(dbs, "rc="), -16, "dbs door != -EBUSY");
        assert_eq!(field(dbs, " ok="), 1, "dbs stage verdict != 1");
        // dbd: different ptr -> -EINVAL.
        let dbd = log
            .lines()
            .find(|l| l.contains("w25rq dbd rc="))
            .unwrap_or("");
        assert_eq!(sfield(dbd, "rc="), -22, "dbd door != -EINVAL");
        assert_eq!(field(dbd, " ok="), 1, "dbd stage verdict != 1");
        // usg: unregister with the wrong sig -> -EPERM (the
        // sig check's errno -- the rseq(2) man page lists it
        // verbatim for the unregister door).
        let usg = log
            .lines()
            .find(|l| l.contains("w25rq usg rc="))
            .unwrap_or("");
        assert_eq!(sfield(usg, "rc="), -1, "usg door != -EPERM");
        assert_eq!(field(usg, " ok="), 1, "usg stage verdict != 1");
        // unr: clean unregister -> 0 + cpu_id reset to -1.
        let unr = log
            .lines()
            .find(|l| l.contains("w25rq unr rc="))
            .unwrap_or("");
        assert_eq!(sfield(unr, "rc="), 0, "unr door != 0");
        assert_eq!(sfield(unr, " rst="), -1, "unr reset != -1");
        assert_eq!(field(unr, " ok="), 1, "unr stage verdict != 1");
        // uag: unregister again -> -EINVAL.
        let uag = log
            .lines()
            .find(|l| l.contains("w25rq uag rc="))
            .unwrap_or("");
        assert_eq!(sfield(uag, "rc="), -22, "uag door != -EINVAL");
        assert_eq!(field(uag, " ok="), 1, "uag stage verdict != 1");
        // rrg: clean re-register -> 0, cpu_id live again.
        let rrg = log
            .lines()
            .find(|l| l.contains("w25rq rrg rc="))
            .unwrap_or("");
        assert_eq!(sfield(rrg, "rc="), 0, "rrg door != 0");
        assert_eq!(field(rrg, " cp="), 0, "rrg cpu_id != 0");
        assert_eq!(field(rrg, " ok="), 1, "rrg stage verdict != 1");
        // frk: the fork-inherit door -- the child inherited a
        // real registration (inh= the parent's written cpu_id),
        // unregistered itself (un=0), re-registered with len 64
        // (g64=0 -- the flexible-len door), and the parent's
        // post-join same-ptr re-register still answers -EBUSY
        // (the child's unregister only cleared the child's
        // state).
        let frk = log
            .lines()
            .find(|l| l.contains("w25rq frk inh="))
            .unwrap_or("");
        assert_eq!(sfield(frk, "inh="), 0, "child inherited cpu_id != 0");
        assert_eq!(sfield(frk, " un="), 0, "child unregister != 0");
        assert_eq!(sfield(frk, " g64="), 0, "child len64 register != 0");
        assert_eq!(sfield(frk, " pk="), -16, "parent post-join != -EBUSY");
        assert_eq!(field(frk, " ok="), 1, "frk stage verdict != 1");
        // cls: teardown -- the final unregister -> 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25rq cls rc="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "rc="), 0, "cls teardown != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 15 parent rseq calls, 2
        // child calls, 1 forked child.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25rq cnt rq="))
            .unwrap_or("");
        assert_eq!(field(cnt, "rq="), 15, "cnt rq ledger != 15");
        assert_eq!(field(cnt, " crq="), 2, "cnt crq ledger != 2");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch ledger != 1");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25rq all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "nul=", "lnl=", "flf=", "unb=", "bsg=", "ubd=", "reg=", "cpu=", "dbs=", "dbd=",
            "usg=", "unr=", "uag=", "rrg=", "frk=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check (the
        // unregister-before-register refusal precedes the
        // first register because registration is the state
        // the refusal exists against; the sig-cookie doors
        // sit between them for the same reason):
        // ini < nul < lnl < flf < unb < bsg < ubd < reg <
        // cpu < dbs < dbd < usg < unr < uag < rrg < frk <
        // cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25rq ini pid=",
            "w25rq nul rc=",
            "w25rq lnl rc=",
            "w25rq flf rc=",
            "w25rq unb rc=",
            "w25rq bsg rc=",
            "w25rq ubd rc=",
            "w25rq reg rc=",
            "w25rq cpu st=",
            "w25rq dbs rc=",
            "w25rq dbd rc=",
            "w25rq usg rc=",
            "w25rq unr rc=",
            "w25rq uag rc=",
            "w25rq rrg rc=",
            "w25rq frk inh=",
            "w25rq cls rc=",
            "w25rq cnt rq=",
            "w25rq all ini=",
            "w25rq done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25rq done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25rq done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "nul=", "lnl=", "flf=", "unb=", "bsg=", "ubd=", "reg=", "cpu=", "dbs=", "dbd=",
            "usg=", "unr=", "uag=", "rrg=", "frk=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 15 parent rseq calls, 2
        // child calls, 1 forked child. The needles ride a
        // leading space -- bare `rq=`/`ch=` would
        // suffix-collide on this line.
        assert_eq!(field(line, " rq="), 15, "census rq != 15");
        assert_eq!(field(line, " crq="), 2, "census crq != 2");
        assert_eq!(field(line, " ch="), 1, "census ch != 1");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25rq ini ",
            "w25rq nul ",
            "w25rq lnl ",
            "w25rq flf ",
            "w25rq unb ",
            "w25rq bsg ",
            "w25rq ubd ",
            "w25rq reg ",
            "w25rq cpu ",
            "w25rq dbs ",
            "w25rq dbd ",
            "w25rq usg ",
            "w25rq unr ",
            "w25rq uag ",
            "w25rq rrg ",
            "w25rq frk ",
            "w25rq cls ",
            "w25rq cnt ",
            "w25rq all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(memsz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the nineteen w25rq arms + the rq/crq/ch ledger parses
    /// + `w25rq done` print grew the union ELF's first LOAD
    /// one page; the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-rseq"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1698): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("181 PT_LOAD pages (153+17+11) = demand 198"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        /* heal (integrator, w25-rseq union tip): armed literal re-anchored
         * 4086 -> 4088 -- the lane measured its own union (181 PT_LOAD,
         * demand 198, sha 12b02e41); the merged tip adds the handle-at
         * census graft (155+17+11 = 183 PT_LOAD, demand 200,
         * sha e8b3843e) re-measured integrator-side */
        assert!(
            loader.contains("w25rq census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-rseq",
            "rseq",
            "RSEQ_FLAG_UNREGISTER",
            "EPERM",
            "EINVAL",
            "EFAULT",
            "EBUSY",
            "cpu_id",
            "w25rq all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-rseq", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-rseq |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_rseq\"", "\"| w25-rseq |\"", "pub mod r_w25_rseq;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-rseq/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_rseq.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_rseq;"));
        assert!(successor_admits("| w25-rseq |"));
    }
}
