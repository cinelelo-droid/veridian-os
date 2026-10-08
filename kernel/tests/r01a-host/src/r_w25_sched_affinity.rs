//! Lane `w25-sched-affinity`: host pins for the guest's
//! sched_setaffinity(203)/sched_getaffinity(204) surface
//! proven end to end as the measured object for the first
//! time -- the w25-sched sibling rode only the doors'
//! basic {cpu0} narrow/restore round-trip (its aff/anr/ars
//! legs); the affinity contract itself -- the cpumask_size
//! copy bound, the undersized/zero-size refusals, the
//! empty-vs-mixed intersect semantics, the -EPERM cred
//! boundary, the -ESRCH dead-pid pair, the -EFAULT bad
//! pointer pair, fork inheritance, and the cross-pid
//! doors -- was never the measured object (its doc's "Not
//! exercised" section names exactly this space) -- inside
//! the guest's own Linux kernel under the carrier.
//! Evidence carried verbatim in
//! `kernel/logs/w25-sched-affinity/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probes first (ini persona check, boo the
//! boot mask anchor `rc=32 w0=0000000000000001 n=1` -- the
//! guest build's 32-byte cpumask_size and the smp1-runnable
//! cpu0 -- pid the self-vs-0 field-equal), the copy bound
//! (wrt the 0xAA-sentinel tail `ub=32` -- the kernel writes
//! exactly cpumask_size -- nrm the four-len alignment/
//! minimum probe, zro
//! the zero-size -EINVAL), the set round-trip (set {cpu0}
//! `rc=0 rb=32 n=1`), the intersect semantics (emt the
//! empty mask -EINVAL, off the all-offline {cpu200}
//! -EINVAL, mix the {cpu0,cpu200} NON-empty intersect
//! `rc=0` narrowed `n=1` -- the leg separating
//! element-invalid from call-invalid -- hib the top-bit
//! {cpu255} -EINVAL, szz the zero-size -EINVAL), the
//! fixture arc (kid fork inheritance `eq=1`, xst the
//! cross-pid set+read-back, epm the uid-65534 child's
//! `psr=-1` -EPERM on the parent's task vs its readable
//! `pgr=32` get and allowed `ssr=0` self-set, esr the
//! reaped child's -ESRCH pair on both doors), the fault
//! refusal (eft -EFAULT x2), the untouched-mask closing
//! witness (eq0 eq=1), the teardown (cls u=4), the
//! sa/ga/fx call ledger, and the aggregate. Every mark
//! emits AFTER its own rc check carrying the rc verbatim;
//! the fixture child's verdicts ride the ack pipe so COM1
//! stays single-writer. The leg's new `w25sa done` census
//! counts the twenty-one stage markers plus the cnt mark's
//! per-call ledger fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-affinity-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sched-affinity-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sched-affinity-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED_AFFINITY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sched-affinity.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sched-affinity/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `sa=`/`ga=` are prefix/suffix-collidable inside the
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
    /// signed values like rc=-22 / rc=-14).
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
    /// present at tip: the twenty-one per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25sa done` census
    /// print naming every counter -- printing strictly after
    /// w25-statx's own `w25tx done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sa_ini",
            "let mut w25sa_boo",
            "let mut w25sa_pid",
            "let mut w25sa_wrt",
            "let mut w25sa_nrm",
            "let mut w25sa_zro",
            "let mut w25sa_set",
            "let mut w25sa_emt",
            "let mut w25sa_off",
            "let mut w25sa_mix",
            "let mut w25sa_hib",
            "let mut w25sa_szz",
            "let mut w25sa_kid",
            "let mut w25sa_xst",
            "let mut w25sa_epm",
            "let mut w25sa_esr",
            "let mut w25sa_eft",
            "let mut w25sa_eq0",
            "let mut w25sa_cls",
            "let mut w25sa_cnt",
            "let mut w25sa_all",
            "let mut w25sa_sa",
            "let mut w25sa_ga",
            "let mut w25sa_fx",
            "contains(\"w25sa ini \")",
            "contains(\"w25sa boo \")",
            "contains(\"w25sa pid \")",
            "contains(\"w25sa wrt \")",
            "contains(\"w25sa nrm \")",
            "contains(\"w25sa zro \")",
            "contains(\"w25sa set \")",
            "contains(\"w25sa emt \")",
            "contains(\"w25sa off \")",
            "contains(\"w25sa mix \")",
            "contains(\"w25sa hib \")",
            "contains(\"w25sa szz \")",
            "contains(\"w25sa kid \")",
            "contains(\"w25sa xst \")",
            "contains(\"w25sa epm \")",
            "contains(\"w25sa esr \")",
            "contains(\"w25sa eft \")",
            "contains(\"w25sa eq0 \")",
            "contains(\"w25sa cls \")",
            "contains(\"w25sa cnt \")",
            "contains(\"w25sa all \")",
            "w25sa done: ini=",
            "fn w25sa_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-one scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sa_ini += 1",
            "w25sa_boo += 1",
            "w25sa_pid += 1",
            "w25sa_wrt += 1",
            "w25sa_nrm += 1",
            "w25sa_zro += 1",
            "w25sa_set += 1",
            "w25sa_emt += 1",
            "w25sa_off += 1",
            "w25sa_mix += 1",
            "w25sa_hib += 1",
            "w25sa_szz += 1",
            "w25sa_kid += 1",
            "w25sa_xst += 1",
            "w25sa_epm += 1",
            "w25sa_esr += 1",
            "w25sa_eft += 1",
            "w25sa_eq0 += 1",
            "w25sa_cls += 1",
            "w25sa_cnt += 1",
            "w25sa_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "boo", "pid", "wrt", "nrm", "zro", "set", "emt", "off", "mix", "hib", "szz",
            "kid", "xst", "epm", "esr", "eft", "eq0", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25sa {stage} \") {{"))
                    .count(),
                2,
                "w25sa {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-statx's
        // `w25tx done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25tx done: ini=").unwrap();
        let mine = leg.find("w25sa done: ini=").unwrap();
        assert!(
            prior < mine,
            "sched-affinity census must print after statx's"
        );
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `sa=`/`ga=`/
        // `fx=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25sa_dec_field(uart.line(n), \" sa=\")",
            "w25sa_dec_field(uart.line(n), \" ga=\")",
            "w25sa_dec_field(uart.line(n), \" fx=\")",
            "w25sa_dec_field(uart.line(uart.pending()), \" sa=\")",
            "w25sa_dec_field(uart.line(uart.pending()), \" ga=\")",
            "w25sa_dec_field(uart.line(uart.pending()), \" fx=\")",
            "print(\" sa=\");",
            "print(\" ga=\");",
            "print(\" fx=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25sa_sa +=", "w25sa_ga +=", "w25sa_fx +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the sched-affinity chain the
    /// evidence flows through: the identity probes, the copy
    /// bound, the intersect semantics, the fixture arc
    /// (inheritance, cross-pid, the -EPERM boundary, the
    /// -ESRCH pair), the fault refusal, the closing witness,
    /// the teardown, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25sa ini pid=",
            "w25sa boo rc=",
            "w25sa pid rc=",
            "w25sa wrt rc=",
            "w25sa nrm r4=",
            "w25sa zro rc=",
            "w25sa set rc=",
            "w25sa emt rc=",
            "w25sa off rc=",
            "w25sa mix rc=",
            "w25sa hib rc=",
            "w25sa szz rc=",
            "w25sa kid pid=",
            "w25sa xst rc=",
            "w25sa epm sur=",
            "w25sa esr w=",
            "w25sa eft src=",
            "w25sa eq0 rc=",
            "w25sa cls u=",
            "w25sa cnt sa=",
            "w25sa all ini=",
            "w25sa fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-sched-affinity-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: eleven sched_setaffinity call
        // sites (nine parent + two child), sixteen
        // sched_getaffinity call sites (fifteen parent +
        // one child -- nrm alone holds four).
        assert_eq!(
            init.matches("w25sa_setaffinity(").count(),
            11,
            "expected 11 w25sa_setaffinity door call sites"
        );
        assert_eq!(
            init.matches("w25sa_getaffinity(").count(),
            16,
            "expected 16 w25sa_getaffinity door call sites"
        );
        assert_eq!(
            init.matches("w25sa_setuid(").count(),
            1,
            "expected 1 w25sa_setuid door call site"
        );
        // The lane-local door header carries the syscall
        // numbers, the userspace cpuset, and the printers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25SA_SYS_setuid             105",
            "W25SA_SYS_sched_setaffinity  203",
            "W25SA_SYS_sched_getaffinity  204",
            "w25sa_setaffinity",
            "w25sa_getaffinity",
            "w25sa_setuid",
            "w25sa_popcount",
            "w25sa_eq",
            "w25sa_hex16",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-sched-affinity-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-sched-affinity-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-sched-affinity-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated sched_setaffinity/
    /// sched_getaffinity surface -- the boot-mask anchor and
    /// the pid identity, the cpumask_size copy bound with its
    /// undersized/zero-size refusals, the set round-trip, the
    /// intersect semantics (empty and all-offline refuse; the
    /// mixed mask narrows), the high-bit and zero-size set
    /// refusals, fork inheritance, the cross-pid doors on the
    /// live child, the -EPERM cred boundary against the
    /// readable get, the -ESRCH dead-pid pair, the -EFAULT
    /// pair, the closing witness, the call ledger, the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_sched_affinity_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sa ini pid=",
            "w25sa boo rc=",
            "w25sa pid rc=",
            "w25sa wrt rc=",
            "w25sa nrm r4=",
            "w25sa zro rc=",
            "w25sa set rc=",
            "w25sa emt rc=",
            "w25sa off rc=",
            "w25sa mix rc=",
            "w25sa hib rc=",
            "w25sa szz rc=",
            "w25sa kid pid=",
            "w25sa xst rc=",
            "w25sa epm sur=",
            "w25sa esr w=",
            "w25sa eft src=",
            "w25sa eq0 rc=",
            "w25sa cls u=",
            "w25sa cnt sa=",
            "w25sa all ini=",
            "w25sa done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25sa ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // boo: the boot mask anchor -- rc names the guest
        // build's cpumask_size (32 bytes), word0 is cpu0,
        // popcount 1 under --smp 1.
        let boo = log
            .lines()
            .find(|l| l.contains("w25sa boo rc="))
            .unwrap_or("");
        assert_eq!(sfield(boo, "rc="), 32, "boo cpumask_size != 32");
        assert!(boo.contains("w0=0000000000000001"), "boot mask != cpu0");
        assert_eq!(field(boo, " n="), 1, "boo popcount != 1");
        assert_eq!(field(boo, " ok="), 1, "boo stage verdict != 1");
        // pid: getpid() and pid 0 name the same task.
        let pid = log
            .lines()
            .find(|l| l.contains("w25sa pid rc="))
            .unwrap_or("");
        assert_eq!(sfield(pid, "rc="), 32, "pid rc != 32");
        assert_eq!(field(pid, " eq="), 1, "pid mask not field-equal");
        assert_eq!(field(pid, " ok="), 1, "pid stage verdict != 1");
        // wrt: the copy bound -- 32 bytes written into the
        // 64-byte ask, the 0xAA tail survives (ub=32).
        let wrt = log
            .lines()
            .find(|l| l.contains("w25sa wrt rc="))
            .unwrap_or("");
        assert_eq!(sfield(wrt, "rc="), 32, "wrt rc != 32");
        assert_eq!(field(wrt, " ub="), 32, "wrt tail sentinel broken");
        assert_eq!(field(wrt, " ok="), 1, "wrt stage verdict != 1");
        // nrm: the get-door's real size contract, probed
        // at four lens. 6.6's sys_sched_getaffinity refuses
        // EINVAL when len*8 < nr_cpu_ids or len is not
        // word-aligned, else returns min(len,
        // cpumask_size): -22 at 4 and 12 (alignment), 8 at
        // 8, 24 at 24 -- the min(len,32) clamp, not the
        // blanket "undersized -EINVAL" the host's own
        // cpumask_size=8 build happened to agree with.
        let nrm = log
            .lines()
            .find(|l| l.contains("w25sa nrm r4="))
            .unwrap_or("");
        assert_eq!(sfield(nrm, "r4="), -22, "nrm len 4 != -EINVAL");
        assert_eq!(sfield(nrm, " r8="), 8, "nrm len 8 != 8");
        assert_eq!(sfield(nrm, " r12="), -22, "nrm len 12 != -EINVAL");
        assert_eq!(sfield(nrm, " r24="), 24, "nrm len 24 != 24");
        assert_eq!(field(nrm, " ok="), 1, "nrm stage verdict != 1");
        let zro = log
            .lines()
            .find(|l| l.contains("w25sa zro rc="))
            .unwrap_or("");
        assert_eq!(sfield(zro, "rc="), -22, "zro door != -EINVAL");
        assert_eq!(field(zro, " ok="), 1, "zro stage verdict != 1");
        // set: the {cpu0} set round-trip -- rc 0 + read-back
        // 32 bytes, n=1.
        let set = log
            .lines()
            .find(|l| l.contains("w25sa set rc="))
            .unwrap_or("");
        assert_eq!(sfield(set, "rc="), 0, "set rc != 0");
        assert_eq!(sfield(set, " rb="), 32, "set read-back rc != 32");
        assert_eq!(field(set, " n="), 1, "set read-back popcount != 1");
        assert_eq!(field(set, " ok="), 1, "set stage verdict != 1");
        // emt/off/hib/szz: the four set refusals, -EINVAL
        // verbatim (empty intersect, all-offline intersect,
        // top-bit intersect, zero size).
        for (name, needle) in [
            ("emt", "w25sa emt rc="),
            ("off", "w25sa off rc="),
            ("hib", "w25sa hib rc="),
            ("szz", "w25sa szz rc="),
        ] {
            let l = log.lines().find(|l| l.contains(needle)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -22, "{name} door != -EINVAL");
            assert_eq!(field(l, " ok="), 1, "{name} stage verdict != 1");
        }
        // mix: THE intersect leg -- {cpu0,cpu200} SUCCEEDS
        // and narrows: the read-back is exactly {cpu0}.
        let mix = log
            .lines()
            .find(|l| l.contains("w25sa mix rc="))
            .unwrap_or("");
        assert_eq!(sfield(mix, "rc="), 0, "mix refused a non-empty intersect");
        assert_eq!(sfield(mix, " rb="), 32, "mix read-back rc != 32");
        assert_eq!(field(mix, " n="), 1, "mix did not narrow to cpu0");
        assert_eq!(field(mix, " ok="), 1, "mix stage verdict != 1");
        // kid: fork inheritance -- the parked child's mask
        // field-equals the parent's.
        let kid = log
            .lines()
            .find(|l| l.contains("w25sa kid pid="))
            .unwrap_or("");
        assert!(sfield(kid, "pid=") > 1, "kid fork returned no child pid");
        assert_eq!(sfield(kid, " rc="), 32, "kid getaffinity rc != 32");
        assert_eq!(field(kid, " eq="), 1, "kid mask not inherited");
        assert_eq!(field(kid, " ok="), 1, "kid stage verdict != 1");
        // xst: the cross-pid set door -- {cpu0} on the live
        // child, read back n=1.
        let xst = log
            .lines()
            .find(|l| l.contains("w25sa xst rc="))
            .unwrap_or("");
        assert_eq!(sfield(xst, "rc="), 0, "xst cross-pid set rc != 0");
        assert_eq!(sfield(xst, " rb="), 32, "xst read-back rc != 32");
        assert_eq!(field(xst, " n="), 1, "xst read-back popcount != 1");
        assert_eq!(field(xst, " ok="), 1, "xst stage verdict != 1");
        // epm: the -EPERM boundary -- the uid-65534 child's
        // set on the parent's task refuses (psr=-1), its get
        // on that same task reads rc 32 (pgr=32), and its
        // self-set stays allowed (ssr=0). sur=0 is the
        // setuid itself.
        let epm = log
            .lines()
            .find(|l| l.contains("w25sa epm sur="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "sur="), 0, "epm setuid rc != 0");
        assert_eq!(sfield(epm, " psr="), -1, "epm cross-uid set != -EPERM");
        assert_eq!(sfield(epm, " ssr="), 0, "epm self-set refused");
        assert_eq!(sfield(epm, " pgr="), 32, "epm cross-uid get unreadable");
        assert_eq!(field(epm, " ok="), 1, "epm stage verdict != 1");
        // esr: after wait4 reaps the child both doors name
        // it -ESRCH; xst=0 is the child's clean exit code.
        let esr = log
            .lines()
            .find(|l| l.contains("w25sa esr w="))
            .unwrap_or("");
        assert_eq!(sfield(esr, " xst="), 0, "esr child exit code != 0");
        assert_eq!(sfield(esr, " grc="), -3, "esr get door != -ESRCH");
        assert_eq!(sfield(esr, " src="), -3, "esr set door != -ESRCH");
        assert_eq!(field(esr, " ok="), 1, "esr stage verdict != 1");
        // eft: -EFAULT verbatim on both doors' bad pointer.
        let eft = log
            .lines()
            .find(|l| l.contains("w25sa eft src="))
            .unwrap_or("");
        assert_eq!(sfield(eft, "src="), -14, "eft set door != -EFAULT");
        assert_eq!(sfield(eft, " grc="), -14, "eft get door != -EFAULT");
        assert_eq!(field(eft, " ok="), 1, "eft stage verdict != 1");
        // eq0: the closing witness -- after every refusal the
        // mask still field-equals the boot mask.
        let eq0 = log
            .lines()
            .find(|l| l.contains("w25sa eq0 rc="))
            .unwrap_or("");
        assert_eq!(sfield(eq0, "rc="), 32, "eq0 rc != 32");
        assert_eq!(field(eq0, " n="), 1, "eq0 popcount != 1");
        assert_eq!(field(eq0, " eq="), 1, "eq0 mask drifted from boot");
        assert_eq!(field(eq0, " ok="), 1, "eq0 stage verdict != 1");
        // cls: the teardown -- four pipe fds closed.
        let cls = log
            .lines()
            .find(|l| l.contains("w25sa cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 4, "teardown closes != 4");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 11 setaffinity calls, 16
        // getaffinity calls, 13 fixture ops (both processes).
        let cnt = log
            .lines()
            .find(|l| l.contains("w25sa cnt sa="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sa="), 11, "cnt sa ledger != 11");
        assert_eq!(field(cnt, "ga="), 16, "cnt ga ledger != 16");
        assert_eq!(field(cnt, "fx="), 13, "cnt fx ledger != 13");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25sa all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "boo=", "pid=", "wrt=", "nrm=", "zro=", "set=", "emt=", "off=", "mix=", "hib=",
            "szz=", "kid=", "xst=", "epm=", "esr=", "eft=", "eq0=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < boo < pid < wrt < nrm < zro < set < emt < off
        // < mix < hib < szz < kid < xst < epm < esr < eft
        // < eq0 < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25sa ini pid=",
            "w25sa boo rc=",
            "w25sa pid rc=",
            "w25sa wrt rc=",
            "w25sa nrm r4=",
            "w25sa zro rc=",
            "w25sa set rc=",
            "w25sa emt rc=",
            "w25sa off rc=",
            "w25sa mix rc=",
            "w25sa hib rc=",
            "w25sa szz rc=",
            "w25sa kid pid=",
            "w25sa xst rc=",
            "w25sa epm sur=",
            "w25sa esr w=",
            "w25sa eft src=",
            "w25sa eq0 rc=",
            "w25sa cls u=",
            "w25sa cnt sa=",
            "w25sa all ini=",
            "w25sa done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25sa done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sa done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "boo=", "pid=", "wrt=", "nrm=", "zro=", "set=", "emt=", "off=", "mix=", "hib=",
            "szz=", "kid=", "xst=", "epm=", "esr=", "eft=", "eq0=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 11 setaffinity calls, 16
        // getaffinity calls, 13 fixture ops. The needles ride
        // a leading space -- bare `sa=`/`fx=` would
        // suffix-collide on this line.
        assert_eq!(field(line, " sa="), 11, "census sa != 11");
        assert_eq!(field(line, " ga="), 16, "census ga != 16");
        assert_eq!(field(line, " fx="), 13, "census fx != 13");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25sa ini ",
            "w25sa boo ",
            "w25sa pid ",
            "w25sa wrt ",
            "w25sa nrm ",
            "w25sa zro ",
            "w25sa set ",
            "w25sa emt ",
            "w25sa off ",
            "w25sa mix ",
            "w25sa hib ",
            "w25sa szz ",
            "w25sa kid ",
            "w25sa xst ",
            "w25sa epm ",
            "w25sa esr ",
            "w25sa eft ",
            "w25sa eq0 ",
            "w25sa cls ",
            "w25sa cnt ",
            "w25sa all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the
    /// twenty-one w25sa arms + the sa/ga/fx ledger parses +
    /// `w25sa done` print grew the union ELF's first LOAD one
    /// page; the lane's provenance entry records the measure
    /// verbatim in the loader's own chain. The armed literal
    /// binds the union re-measure. Re-aim (w25-sched-affinity
    /// union): the merge onto the sendfile/statx-rev tip grew
    /// the first LOAD one more page -- live armed cell is the
    /// union clause's 4081, the lane-side 4080/192/ef8c8ade
    /// clause stands verbatim in the same chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-sched-affinity"] {
            /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
 /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1701): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("175 PT_LOAD pages (148+16+11) = demand 192"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("ef8c8adee677f748611492d5e100ab9aa042bbd8a6a015e6b24e755e58dcff83"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("sched-affinity census graft"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sched-affinity",
            "sched_setaffinity",
            "sched_getaffinity",
            "cpumask_size",
            "EPERM",
            "ESRCH",
            "EINVAL",
            "EFAULT",
            "fork",
            "intersect",
            "cpu200",
            "w25sa all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-sched-affinity",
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
            tracker.contains("| w25-sched-affinity |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sched_affinity\"",
            "\"| w25-sched-affinity |\"",
            "pub mod r_w25_sched_affinity;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sched-affinity/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sched_affinity.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sched_affinity;"));
        assert!(successor_admits("| w25-sched-affinity |"));
    }
}
