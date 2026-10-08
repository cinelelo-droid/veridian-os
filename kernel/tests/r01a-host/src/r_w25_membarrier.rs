//! Lane `w25-membarrier`: host pins for the guest's
//! membarrier(2) inter-CPU barrier door proven end to end as
//! the measured object for the first time -- TRACK-U checked:
//! membarrier appeared nowhere in the guest corpus (nr 324
//! was never called by any persona, and its cmd/flags/cpu_id
//! door rode no persona path) -- inside the guest's own Linux
//! kernel under the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probe first (ini), then the QUERY mask
//! readback (qry: the ten-command mask 0x3ff, plus the
//! cpu_id-ignored contrast cp=), the flag/refusal taxonomy
//! (ufl flags=1 -EINVAL on QUERY; unk out-of-range 1024 and
//! negative nb= -EINVAL; mlt the multi-bit cmd 3 -EINVAL;
//! glf/pxf/rqf/grf the flags word on a non-RSEQ door), the
//! GLOBAL door (glb rc=0 + the cpu_id-ignored cp=), the
//! expedited registration state machine (gxp the
//! GLOBAL_EXPEDITED door's missing READY gate -- 0
//! unregistered, rge/gxe the register pair; pxp/rpe/pxe,
//! sxp/rsc/sxs, rqp/rrs/rqx the three private family
//! -EPERM -> register -> 0 cycles), the FLAG_CPU doors
//! (rqc: self cpu 0 -> 0, bad cpu 9999 a silent no-op),
//! the GET_REGISTRATIONS mask readback (grg 340), then the
//! ordering litmus (ord: a CLONE_VM child's {r1=y;barrier;
//! r2=x} against the parent's {x=1; SYNC_CORE door; y=1}
//! window over 128 iterations, forbidden count reported),
//! the teardown (cls: join + munmap), the cnt ledger (mb/it/
//! thr call counts), and the all aggregate. Every mark emits
//! AFTER its own rc check carrying the rc verbatim. The
//! leg's new `w25mb done` census counts the twenty-eight
//! stage markers plus the cnt mark's per-call ledger fields.
//!
//! Real-kernel corrections recorded verbatim against the
//! docs: GLOBAL_EXPEDITED carries no registration gate on
//! 6.6 (rc=0 unregistered -- the man page's -EPERM claim is
//! the private family's shape only), and FLAG_CPU bad/offline
//! cpu_id is a silent no-op rc=0, not -EINVAL (the
//! mechanism is real in the 6.6 dispatch; this wire's
//! observed 0 lands on the single-mm early return --
//! mm_users==1 at both calls pre-clone -- so the cpu_id
//! gate is unexercised).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.
//!
//! Carrier caveat (F-IRQ-7 wedge): the integration tip's
//! vcpu_kick early-return wedges guests pre-/init; the leg
//! ran with a local-only vm.rs patch that consumes the kick
//! without the early VmExit::Kick return -- never committed,
//! disclosed per the lane contract.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-membarrier-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-membarrier-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-membarrier-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMBARRIER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-membarrier.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `mb=`/`it=`/`thr=` are prefix/suffix-collidable inside
    /// the stage names and other fields.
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
    /// present at tip: the twenty-eight per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25mb done` census
    /// print naming every counter -- printing strictly after
    /// w25-copy-file-range's own `w25cf done:` census (source
    /// order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mb_ini",
            "let mut w25mb_qry",
            "let mut w25mb_ufl",
            "let mut w25mb_unk",
            "let mut w25mb_mlt",
            "let mut w25mb_glb",
            "let mut w25mb_glf",
            "let mut w25mb_gxp",
            "let mut w25mb_rge",
            "let mut w25mb_gxe",
            "let mut w25mb_pxf",
            "let mut w25mb_pxp",
            "let mut w25mb_rpe",
            "let mut w25mb_pxe",
            "let mut w25mb_sxp",
            "let mut w25mb_rsc",
            "let mut w25mb_sxs",
            "let mut w25mb_rqp",
            "let mut w25mb_rrs",
            "let mut w25mb_rqx",
            "let mut w25mb_rqf",
            "let mut w25mb_rqc",
            "let mut w25mb_grg",
            "let mut w25mb_grf",
            "let mut w25mb_ord",
            "let mut w25mb_cls",
            "let mut w25mb_cnt",
            "let mut w25mb_all",
            "let mut w25mb_mb",
            "let mut w25mb_it",
            "let mut w25mb_thr",
            "contains(\"w25mb ini \")",
            "contains(\"w25mb qry \")",
            "contains(\"w25mb ufl \")",
            "contains(\"w25mb unk \")",
            "contains(\"w25mb mlt \")",
            "contains(\"w25mb glb \")",
            "contains(\"w25mb glf \")",
            "contains(\"w25mb gxp \")",
            "contains(\"w25mb rge \")",
            "contains(\"w25mb gxe \")",
            "contains(\"w25mb pxf \")",
            "contains(\"w25mb pxp \")",
            "contains(\"w25mb rpe \")",
            "contains(\"w25mb pxe \")",
            "contains(\"w25mb sxp \")",
            "contains(\"w25mb rsc \")",
            "contains(\"w25mb sxs \")",
            "contains(\"w25mb rqp \")",
            "contains(\"w25mb rrs \")",
            "contains(\"w25mb rqx \")",
            "contains(\"w25mb rqf \")",
            "contains(\"w25mb rqc \")",
            "contains(\"w25mb grg \")",
            "contains(\"w25mb grf \")",
            "contains(\"w25mb ord \")",
            "contains(\"w25mb cls \")",
            "contains(\"w25mb cnt \")",
            "contains(\"w25mb all \")",
            "w25mb done: ini=",
            "fn w25mb_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-eight scans
        // -- the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25mb_ini += 1",
            "w25mb_qry += 1",
            "w25mb_ufl += 1",
            "w25mb_unk += 1",
            "w25mb_mlt += 1",
            "w25mb_glb += 1",
            "w25mb_glf += 1",
            "w25mb_gxp += 1",
            "w25mb_rge += 1",
            "w25mb_gxe += 1",
            "w25mb_pxf += 1",
            "w25mb_pxp += 1",
            "w25mb_rpe += 1",
            "w25mb_pxe += 1",
            "w25mb_sxp += 1",
            "w25mb_rsc += 1",
            "w25mb_sxs += 1",
            "w25mb_rqp += 1",
            "w25mb_rrs += 1",
            "w25mb_rqx += 1",
            "w25mb_rqf += 1",
            "w25mb_rqc += 1",
            "w25mb_grg += 1",
            "w25mb_grf += 1",
            "w25mb_ord += 1",
            "w25mb_cls += 1",
            "w25mb_cnt += 1",
            "w25mb_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "qry", "ufl", "unk", "mlt", "glb", "glf", "gxp", "rge", "gxe", "pxf", "pxp",
            "rpe", "pxe", "sxp", "rsc", "sxs", "rqp", "rrs", "rqx", "rqf", "rqc", "grg", "grf",
            "ord", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25mb {stage} \") {{"))
                    .count(),
                2,
                "w25mb {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-copy-file-range's `w25cf done: ini=` line -- the
        // prior sibling census.
        let prior = leg.find("w25cf done: ini=").unwrap();
        let mine = leg.find("w25mb done: ini=").unwrap();
        assert!(prior < mine, "membarrier census must print after cfr's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `mb=`/`it=`/
        // `thr=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25mb_dec_field(uart.line(n), \" mb=\")",
            "w25mb_dec_field(uart.line(n), \" it=\")",
            "w25mb_dec_field(uart.line(n), \" thr=\")",
            "w25mb_dec_field(uart.line(uart.pending()), \" mb=\")",
            "w25mb_dec_field(uart.line(uart.pending()), \" it=\")",
            "w25mb_dec_field(uart.line(uart.pending()), \" thr=\")",
            "print(\" mb=\");",
            "print(\" it=\");",
            "print(\" thr=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25mb_mb +=", "w25mb_it +=", "w25mb_thr +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the membarrier(2) chain the
    /// evidence flows through: the identity probe, the QUERY
    /// mask, the flag/refusal taxonomy, the expedited
    /// registration state machine, the FLAG_CPU doors, the
    /// registrations readback, the ordering litmus, the
    /// teardown, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mb ini pid=",
            "w25mb qry m=",
            "w25mb ufl rc=",
            "w25mb unk rc=",
            "w25mb mlt rc=",
            "w25mb glb rc=",
            "w25mb glf rc=",
            "w25mb gxp rc=",
            "w25mb rge rc=",
            "w25mb gxe rc=",
            "w25mb pxf rc=",
            "w25mb pxp rc=",
            "w25mb rpe rc=",
            "w25mb pxe rc=",
            "w25mb sxp rc=",
            "w25mb rsc rc=",
            "w25mb sxs rc=",
            "w25mb rqp rc=",
            "w25mb rrs rc=",
            "w25mb rqx rc=",
            "w25mb rqf rc=",
            "w25mb rqc rc=",
            "w25mb grg rc=",
            "w25mb grf rc=",
            "w25mb ord crt=",
            "w25mb cls u=",
            "w25mb cnt mb=",
            "w25mb all ini=",
            "w25mb fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-membarrier-init.c missing {needle}"
            );
        }
        // The measured door fires the real syscall the
        // evidence claims: twenty-seven fixed w25mb_mb call
        // sites plus the litmus's looped door.
        assert_eq!(
            init.matches("w25mb_mb(").count(),
            28,
            "expected 28 w25mb_mb door call sites"
        );
        // The ordering stage's thread machinery: the clone
        // door, the child's noinline landing pad, the CAS
        // publish on ctid, the futex rendezvous ops.
        for needle in [
            "w25_clone(",
            "__attribute__((noinline))",
            "__sync_val_compare_and_swap",
            "W25_FUTEX_WAIT_PRIVATE",
            "W25_FUTEX_WAKE_PRIVATE",
            "w25_munmap(",
            "W25MB_ITER 128",
        ] {
            assert!(init.contains(needle), "thread machinery missing {needle}");
        }
        // The lane-local door header carries the syscall
        // number, the command literals, the flag literal, the
        // errno magnitudes, and the signed printer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MB_SYS_membarrier 324",
            "W25MB_CMD_QUERY",
            "W25MB_CMD_GLOBAL",
            "W25MB_CMD_GEXP",
            "W25MB_CMD_RGEXP",
            "W25MB_CMD_PEXP",
            "W25MB_CMD_RPEXP",
            "W25MB_CMD_PSC",
            "W25MB_CMD_RPSC",
            "W25MB_CMD_RSEQ",
            "W25MB_CMD_RRSEQ",
            "W25MB_CMD_GETREG",
            "W25MB_FLAG_CPU",
            "W25MB_EPERM  1",
            "W25MB_EINVAL 22",
            "w25mb_mb",
            "w25mb_i64",
            "w25-pt-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-membarrier-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        // The thread layer the ordering stage's clone/futex
        // rendezvous rides.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_SYS_clone        56",
            "W25_SYS_futex        202",
            "W25_CLONE_PTHREAD_FLAGS",
            "w25_clone",
            "w25_futex",
            "w25_mmap",
            "w25_munmap",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-membarrier-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-membarrier-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated membarrier(2) surface -- the
    /// QUERY mask readback, the flag/refusal taxonomy, the
    /// expedited registration state machine (including the
    /// real-kernel correction: GLOBAL_EXPEDITED has no READY
    /// gate), the FLAG_CPU doors, the registrations readback,
    /// the ordering litmus, the teardown, the call ledger,
    /// the aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_membarrier_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mb ini pid=",
            "w25mb qry m=",
            "w25mb ufl rc=",
            "w25mb unk rc=",
            "w25mb mlt rc=",
            "w25mb glb rc=",
            "w25mb glf rc=",
            "w25mb gxp rc=",
            "w25mb rge rc=",
            "w25mb gxe rc=",
            "w25mb pxf rc=",
            "w25mb pxp rc=",
            "w25mb rpe rc=",
            "w25mb pxe rc=",
            "w25mb sxp rc=",
            "w25mb rsc rc=",
            "w25mb sxs rc=",
            "w25mb rqp rc=",
            "w25mb rrs rc=",
            "w25mb rqx rc=",
            "w25mb rqf rc=",
            "w25mb rqc rc=",
            "w25mb grg rc=",
            "w25mb grf rc=",
            "w25mb ord crt=",
            "w25mb cls u=",
            "w25mb cnt mb=",
            "w25mb all ini=",
            "w25mb done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25mb ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // qry: THE QUERY door -- the advertised mask is the
        // full ten-command 0x3ff, and cpu_id=7 is silently
        // ignored (the dispatch forces it to -1 without
        // FLAG_CPU).
        let qry = log
            .lines()
            .find(|l| l.contains("w25mb qry m="))
            .unwrap_or("");
        assert_eq!(sfield(qry, "m="), 1023, "query mask != 1023");
        assert_eq!(sfield(qry, " cp="), 1023, "query cpu_id door != 1023");
        assert_eq!(field(qry, " ok="), 1, "qry stage verdict != 1");
        // ufl: QUERY with a flags word -> -EINVAL.
        let ufl = log
            .lines()
            .find(|l| l.contains("w25mb ufl rc="))
            .unwrap_or("");
        assert_eq!(sfield(ufl, "rc="), -22, "ufl door != -EINVAL");
        assert_eq!(field(ufl, " ok="), 1, "ufl stage verdict != 1");
        // unk: cmd 1024 and a negative cmd -> -EINVAL both.
        let unk = log
            .lines()
            .find(|l| l.contains("w25mb unk rc="))
            .unwrap_or("");
        assert_eq!(sfield(unk, "rc="), -22, "unk door != -EINVAL");
        assert_eq!(sfield(unk, " nb="), -22, "unk negative cmd != -EINVAL");
        assert_eq!(field(unk, " ok="), 1, "unk stage verdict != 1");
        // mlt: multi-bit cmd 3 -> -EINVAL.
        let mlt = log
            .lines()
            .find(|l| l.contains("w25mb mlt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mlt, "rc="), -22, "mlt door != -EINVAL");
        assert_eq!(field(mlt, " ok="), 1, "mlt stage verdict != 1");
        // glb: GLOBAL -> 0, cpu_id=7 ignored -> 0.
        let glb = log
            .lines()
            .find(|l| l.contains("w25mb glb rc="))
            .unwrap_or("");
        assert_eq!(sfield(glb, "rc="), 0, "global door != 0");
        assert_eq!(sfield(glb, " cp="), 0, "global cpu_id door != 0");
        assert_eq!(field(glb, " ok="), 1, "glb stage verdict != 1");
        // glf: GLOBAL flags=1 -> -EINVAL.
        let glf = log
            .lines()
            .find(|l| l.contains("w25mb glf rc="))
            .unwrap_or("");
        assert_eq!(sfield(glf, "rc="), -22, "glf door != -EINVAL");
        assert_eq!(field(glf, " ok="), 1, "glf stage verdict != 1");
        // gxp: GLOBAL_EXPEDITED UNREGISTERED -> 0: the 6.6
        // dispatch checks no READY bit on this door (the real
        // kernel contradicts the man page's -EPERM shape --
        // that gate exists only on the private family).
        let gxp = log
            .lines()
            .find(|l| l.contains("w25mb gxp rc="))
            .unwrap_or("");
        assert_eq!(sfield(gxp, "rc="), 0, "gxp unregistered != 0");
        assert_eq!(field(gxp, " ok="), 1, "gxp stage verdict != 1");
        // rge/gxe: register then fire -> 0 both.
        let rge = log
            .lines()
            .find(|l| l.contains("w25mb rge rc="))
            .unwrap_or("");
        assert_eq!(sfield(rge, "rc="), 0, "rge door != 0");
        assert_eq!(field(rge, " ok="), 1, "rge stage verdict != 1");
        let gxe = log
            .lines()
            .find(|l| l.contains("w25mb gxe rc="))
            .unwrap_or("");
        assert_eq!(sfield(gxe, "rc="), 0, "gxe door != 0");
        assert_eq!(field(gxe, " ok="), 1, "gxe stage verdict != 1");
        // pxf: PRIVATE_EXPEDITED FLAG_CPU -> -EINVAL (the flag
        // door exists only on RSEQ).
        let pxf = log
            .lines()
            .find(|l| l.contains("w25mb pxf rc="))
            .unwrap_or("");
        assert_eq!(sfield(pxf, "rc="), -22, "pxf door != -EINVAL");
        assert_eq!(field(pxf, " ok="), 1, "pxf stage verdict != 1");
        // pxp: PRIVATE_EXPEDITED unregistered -> -EPERM.
        let pxp = log
            .lines()
            .find(|l| l.contains("w25mb pxp rc="))
            .unwrap_or("");
        assert_eq!(sfield(pxp, "rc="), -1, "pxp door != -EPERM");
        assert_eq!(field(pxp, " ok="), 1, "pxp stage verdict != 1");
        // rpe/pxe: register then fire -> 0 both.
        let rpe = log
            .lines()
            .find(|l| l.contains("w25mb rpe rc="))
            .unwrap_or("");
        assert_eq!(sfield(rpe, "rc="), 0, "rpe door != 0");
        assert_eq!(field(rpe, " ok="), 1, "rpe stage verdict != 1");
        let pxe = log
            .lines()
            .find(|l| l.contains("w25mb pxe rc="))
            .unwrap_or("");
        assert_eq!(sfield(pxe, "rc="), 0, "pxe door != 0");
        assert_eq!(field(pxe, " ok="), 1, "pxe stage verdict != 1");
        // sxp: SYNC_CORE unregistered -> -EPERM (its own READY
        // bit, independent of the plain private door's).
        let sxp = log
            .lines()
            .find(|l| l.contains("w25mb sxp rc="))
            .unwrap_or("");
        assert_eq!(sfield(sxp, "rc="), -1, "sxp door != -EPERM");
        assert_eq!(field(sxp, " ok="), 1, "sxp stage verdict != 1");
        // rsc/sxs: register then fire -> 0 both.
        let rsc = log
            .lines()
            .find(|l| l.contains("w25mb rsc rc="))
            .unwrap_or("");
        assert_eq!(sfield(rsc, "rc="), 0, "rsc door != 0");
        assert_eq!(field(rsc, " ok="), 1, "rsc stage verdict != 1");
        let sxs = log
            .lines()
            .find(|l| l.contains("w25mb sxs rc="))
            .unwrap_or("");
        assert_eq!(sfield(sxs, "rc="), 0, "sxs door != 0");
        assert_eq!(field(sxs, " ok="), 1, "sxs stage verdict != 1");
        // rqp: RSEQ unregistered -> -EPERM.
        let rqp = log
            .lines()
            .find(|l| l.contains("w25mb rqp rc="))
            .unwrap_or("");
        assert_eq!(sfield(rqp, "rc="), -1, "rqp door != -EPERM");
        assert_eq!(field(rqp, " ok="), 1, "rqp stage verdict != 1");
        // rrs/rqx: register then fire -> 0 both.
        let rrs = log
            .lines()
            .find(|l| l.contains("w25mb rrs rc="))
            .unwrap_or("");
        assert_eq!(sfield(rrs, "rc="), 0, "rrs door != 0");
        assert_eq!(field(rrs, " ok="), 1, "rrs stage verdict != 1");
        let rqx = log
            .lines()
            .find(|l| l.contains("w25mb rqx rc="))
            .unwrap_or("");
        assert_eq!(sfield(rqx, "rc="), 0, "rqx door != 0");
        assert_eq!(field(rqx, " ok="), 1, "rqx stage verdict != 1");
        // rqf: RSEQ flags=3 -> -EINVAL.
        let rqf = log
            .lines()
            .find(|l| l.contains("w25mb rqf rc="))
            .unwrap_or("");
        assert_eq!(sfield(rqf, "rc="), -22, "rqf door != -EINVAL");
        assert_eq!(field(rqf, " ok="), 1, "rqf stage verdict != 1");
        // rqc: RSEQ FLAG_CPU -- self cpu 0 -> 0, bad cpu 9999
        // a silent no-op -> 0.
        let rqc = log
            .lines()
            .find(|l| l.contains("w25mb rqc rc="))
            .unwrap_or("");
        assert_eq!(sfield(rqc, "rc="), 0, "rqc self-cpu != 0");
        assert_eq!(sfield(rqc, " bc="), 0, "rqc bad-cpu != 0");
        assert_eq!(field(rqc, " ok="), 1, "rqc stage verdict != 1");
        // grg: GET_REGISTRATIONS -- the mask of the four
        // REGISTER_* doors this mm holds: 4|16|64|256 = 340.
        let grg = log
            .lines()
            .find(|l| l.contains("w25mb grg rc="))
            .unwrap_or("");
        assert_eq!(sfield(grg, "rc="), 340, "registrations != 340");
        assert_eq!(field(grg, " ok="), 1, "grg stage verdict != 1");
        // grf: GET_REGISTRATIONS flags=1 -> -EINVAL.
        let grf = log
            .lines()
            .find(|l| l.contains("w25mb grf rc="))
            .unwrap_or("");
        assert_eq!(sfield(grf, "rc="), -22, "grf door != -EINVAL");
        assert_eq!(field(grf, " ok="), 1, "grf stage verdict != 1");
        // ord: the ordering litmus -- a cloned thread, all 128
        // iterations, forbidden count 0 on the measured guest.
        let ord = log
            .lines()
            .find(|l| l.contains("w25mb ord crt="))
            .unwrap_or("");
        assert!(sfield(ord, "crt=") > 0, "ord clone failed");
        assert_eq!(field(ord, " it="), 128, "ord iterations != 128");
        assert_eq!(field(ord, " forb="), 0, "ord forbidden != 0");
        assert_eq!(field(ord, " ok="), 1, "ord stage verdict != 1");
        // cls: teardown -- the wake + the CLEARTID join + the
        // munmap = 3 done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25mb cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 3, "teardown ops != 3");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 155 membarrier calls (27
        // fixed + 128 litmus), 128 iterations, 1 thread.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mb cnt mb="))
            .unwrap_or("");
        assert_eq!(field(cnt, "mb="), 155, "cnt mb ledger != 155");
        assert_eq!(field(cnt, " it="), 128, "cnt it ledger != 128");
        assert_eq!(field(cnt, " thr="), 1, "cnt thr ledger != 1");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25mb all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "qry=", "ufl=", "unk=", "mlt=", "glb=", "glf=", "gxp=", "rge=", "gxe=", "pxf=",
            "pxp=", "rpe=", "pxe=", "sxp=", "rsc=", "sxs=", "rqp=", "rrs=", "rqx=", "rqf=", "rqc=",
            "grg=", "grf=", "ord=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check (the -EPERM
        // probes precede their REGISTER_* counterpart because
        // registration is a one-way mm latch):
        // ini < qry < ufl < unk < mlt < glb < glf < gxp < rge
        // < gxe < pxf < pxp < rpe < pxe < sxp < rsc < sxs <
        // rqp < rrs < rqx < rqf < rqc < grg < grf < ord < cls
        // < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25mb ini pid=",
            "w25mb qry m=",
            "w25mb ufl rc=",
            "w25mb unk rc=",
            "w25mb mlt rc=",
            "w25mb glb rc=",
            "w25mb glf rc=",
            "w25mb gxp rc=",
            "w25mb rge rc=",
            "w25mb gxe rc=",
            "w25mb pxf rc=",
            "w25mb pxp rc=",
            "w25mb rpe rc=",
            "w25mb pxe rc=",
            "w25mb sxp rc=",
            "w25mb rsc rc=",
            "w25mb sxs rc=",
            "w25mb rqp rc=",
            "w25mb rrs rc=",
            "w25mb rqx rc=",
            "w25mb rqf rc=",
            "w25mb rqc rc=",
            "w25mb grg rc=",
            "w25mb grf rc=",
            "w25mb ord crt=",
            "w25mb cls u=",
            "w25mb cnt mb=",
            "w25mb all ini=",
            "w25mb done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25mb done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mb done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "qry=", "ufl=", "unk=", "mlt=", "glb=", "glf=", "gxp=", "rge=", "gxe=", "pxf=",
            "pxp=", "rpe=", "pxe=", "sxp=", "rsc=", "sxs=", "rqp=", "rrs=", "rqx=", "rqf=", "rqc=",
            "grg=", "grf=", "ord=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 155 membarrier calls, 128
        // litmus iterations, 1 created thread. The needles
        // ride a leading space -- bare `mb=`/`it=`/`thr=`
        // would suffix-collide on this line.
        assert_eq!(field(line, " mb="), 155, "census mb != 155");
        assert_eq!(field(line, " it="), 128, "census it != 128");
        assert_eq!(field(line, " thr="), 1, "census thr != 1");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25mb ini ",
            "w25mb qry ",
            "w25mb ufl ",
            "w25mb unk ",
            "w25mb mlt ",
            "w25mb glb ",
            "w25mb glf ",
            "w25mb gxp ",
            "w25mb rge ",
            "w25mb gxe ",
            "w25mb pxf ",
            "w25mb pxp ",
            "w25mb rpe ",
            "w25mb pxe ",
            "w25mb sxp ",
            "w25mb rsc ",
            "w25mb sxs ",
            "w25mb rqp ",
            "w25mb rrs ",
            "w25mb rqx ",
            "w25mb rqf ",
            "w25mb rqc ",
            "w25mb grg ",
            "w25mb grf ",
            "w25mb ord ",
            "w25mb cls ",
            "w25mb cnt ",
            "w25mb all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-eight w25mb arms + the mb/it/thr ledger
    /// parses + `w25mb done` print grew the union ELF's first
    /// LOAD two pages; the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-membarrier"] {
            /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
 /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1679): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("180 PT_LOAD pages (152+17+11) = demand 197"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25mb census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-membarrier",
            "membarrier",
            "MEMBARRIER_CMD_QUERY",
            "EPERM",
            "EINVAL",
            "GET_REGISTRATIONS",
            "PRIVATE_EXPEDITED",
            "w25mb all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-membarrier",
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
        assert!(
            tracker.contains("| w25-membarrier |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_membarrier\"",
            "\"| w25-membarrier |\"",
            "pub mod r_w25_membarrier;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-membarrier/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_membarrier.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_membarrier;"));
        assert!(successor_admits("| w25-membarrier |"));
    }
}
