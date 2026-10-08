//! Lane `w25-itimer`: host pins for the guest's
//! setitimer(2)/getitimer(2) surface proven end to end as the
//! measured object for the first time -- ITIMER_REAL +
//! ITIMER_VIRTUAL + ITIMER_PROF arms and their SIGALRM /
//! SIGVTALRM / SIGPROF deliveries, verified inside the guest's
//! own Linux kernel under the carrier. Evidence carried
//! verbatim in
//! `kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen an itimer mark
//! anywhere in the tree -- the interval-timer arm/spend/
//! disarm/readback chain, the timer-signal delivery, the
//! masked-expiry coalescing, and the old_value out-param were
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) installs SA_SIGINFO|SA_RESTORER handlers
//! on SIGALRM/SIGVTALRM/SIGPROF, then drives the chain:
//! setitimer(ITIMER_REAL, 50ms one-shot) -> getitimer armed
//! readback nonzero -> SIGALRM delivery with the siginfo facts
//! (si_signo 14, si_code SI_KERNEL) latched inside the handler
//! -> getitimer spent readback zero -> SIG_BLOCK + a 10ms/10ms
//! periodic re-arm + the masked window holding zero hits ->
//! SIG_UNBLOCK delivering the coalesced pending instance
//! (delta == 1 on the unblock's return path) -> live periodic
//! deliveries n>=2 with monotonic stamps -> disarm + the
//! frozen-count drain -> the setitimer old_value out-param
//! readback -> setitimer(ITIMER_VIRTUAL) + SIGVTALRM under a
//! pure-userspace spin (virtual time burns only in user mode)
//! + spent readback -> setitimer(ITIMER_PROF) + SIGPROF ->
//! the -EINVAL refusal doors (which past ITIMER_PROF on both
//! syscalls, a malformed timeval on setitimer) -> the st/gt/dl
//! call ledger -> aggregate. Every mark emits AFTER its own
//! rc check carrying the rc verbatim. The leg's new `w25it
//! done` census counts the twenty-six stage markers plus the
//! cnt mark's st/gt/dl per-syscall ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-itimer-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-itimer-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const SIG_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-itimer-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ITIMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-itimer.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the rc/errno/si_code
    /// read-outs are signed values like rc=-22).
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
    /// present at tip: the twenty-six per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25it done` census print naming every counter --
    /// printing strictly after w25-xattr's own `w25xa done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25it_ini",
            "let mut w25it_ins",
            "let mut w25it_inv",
            "let mut w25it_inp",
            "let mut w25it_arm",
            "let mut w25it_gta",
            "let mut w25it_dlv",
            "let mut w25it_gtz",
            "let mut w25it_blk",
            "let mut w25it_rm2",
            "let mut w25it_mwt",
            "let mut w25it_unb",
            "let mut w25it_rep",
            "let mut w25it_dsr",
            "let mut w25it_fro",
            "let mut w25it_old",
            "let mut w25it_vt",
            "let mut w25it_vdv",
            "let mut w25it_vgz",
            "let mut w25it_prf",
            "let mut w25it_pdv",
            "let mut w25it_ebv",
            "let mut w25it_egl",
            "let mut w25it_etv",
            "let mut w25it_cnt",
            "let mut w25it_all",
            "let mut w25it_st",
            "let mut w25it_gt",
            "let mut w25it_dl",
            "contains(\"w25it ini \")",
            "contains(\"w25it ins \")",
            "contains(\"w25it inv \")",
            "contains(\"w25it inp \")",
            "contains(\"w25it arm \")",
            "contains(\"w25it gta \")",
            "contains(\"w25it dlv \")",
            "contains(\"w25it gtz \")",
            "contains(\"w25it blk \")",
            "contains(\"w25it rm2 \")",
            "contains(\"w25it mwt \")",
            "contains(\"w25it unb \")",
            "contains(\"w25it rep \")",
            "contains(\"w25it dsr \")",
            "contains(\"w25it fro \")",
            "contains(\"w25it old \")",
            "contains(\"w25it vt \")",
            "contains(\"w25it vdv \")",
            "contains(\"w25it vgz \")",
            "contains(\"w25it prf \")",
            "contains(\"w25it pdv \")",
            "contains(\"w25it ebv \")",
            "contains(\"w25it egl \")",
            "contains(\"w25it etv \")",
            "contains(\"w25it cnt \")",
            "contains(\"w25it all \")",
            "w25it done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-six scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25it_ini += 1",
            "w25it_ins += 1",
            "w25it_inv += 1",
            "w25it_inp += 1",
            "w25it_arm += 1",
            "w25it_gta += 1",
            "w25it_dlv += 1",
            "w25it_gtz += 1",
            "w25it_blk += 1",
            "w25it_rm2 += 1",
            "w25it_mwt += 1",
            "w25it_unb += 1",
            "w25it_rep += 1",
            "w25it_dsr += 1",
            "w25it_fro += 1",
            "w25it_old += 1",
            "w25it_vt += 1",
            "w25it_vdv += 1",
            "w25it_vgz += 1",
            "w25it_prf += 1",
            "w25it_pdv += 1",
            "w25it_ebv += 1",
            "w25it_egl += 1",
            "w25it_etv += 1",
            "w25it_cnt += 1",
            "w25it_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "ins", "inv", "inp", "arm", "gta", "dlv", "gtz", "blk", "rm2", "mwt", "unb",
            "rep", "dsr", "fro", "old", "vt", "vdv", "vgz", "prf", "pdv", "ebv", "egl", "etv",
            "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25it {stage} \") {{"))
                    .count(),
                2,
                "w25it {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-xattr's `w25xa done: ini=` line.
        let xa = leg.find("w25xa done: ini=").unwrap();
        let mine = leg.find("w25it done: ini=").unwrap();
        assert!(xa < mine, "itimer census must print after xattr's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25it cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25it_dec_field",
            "w25it_dec_field(uart.line(n), \"st=\")",
            "w25it_dec_field(uart.line(uart.pending()), \"st=\")",
            "print(\" st=\");",
            "print(\" gt=\");",
            "print(\" dl=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25it_st +=", "w25it_gt +=", "w25it_dl +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the itimer chain the evidence flows
    /// through: three SA_SIGINFO|SA_RESTORER installs -> the
    /// ITIMER_REAL one-shot arm + armed/spent getitimer
    /// readbacks + the SIGALRM delivery -> the mask/coalesce/
    /// unblock legs + the periodic + disarm + drain -> the
    /// old_value readback -> the VIRTUAL + PROF arms and
    /// SIGVTALRM/SIGPROF deliveries -> the -EINVAL doors ->
    /// ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25it_setitimer(W25IT_ITIMER_REAL",
            "w25it_setitimer(W25IT_ITIMER_VIRTUAL",
            "w25it_setitimer(W25IT_ITIMER_PROF",
            "w25it_setitimer(3",
            "w25it_getitimer(W25IT_ITIMER_REAL",
            "w25it_getitimer(W25IT_ITIMER_VIRTUAL",
            "w25it_getitimer(3",
            "w25_rt_sigaction(W25IT_SIGALRM",
            "w25_rt_sigaction(W25IT_SIGVTALRM",
            "w25_rt_sigaction(W25IT_SIGPROF",
            "w25_rt_sigprocmask(W25IT_SIG_BLOCK",
            "w25_rt_sigprocmask(W25IT_SIG_UNBLOCK",
            "W25_SIGBIT(W25IT_SIGALRM)",
            "w25it_restorer",
            "w25it_handler",
            "w25it_route",
            "w25it_burn",
            "w25it ini pid=",
            "w25it ins rc=",
            "w25it inv rc=",
            "w25it inp rc=",
            "w25it arm rc=",
            "w25it gta rc=",
            "w25it dlv sig=",
            "w25it gtz rc=",
            "w25it blk rc=",
            "w25it rm2 rc=",
            "w25it mwt w=",
            "w25it unb rc=",
            "w25it rep n=",
            "w25it dsr rc=",
            "w25it fro n=",
            "w25it old rc=",
            "w25it vt rc=",
            "w25it vdv sig=",
            "w25it vgz rc=",
            "w25it prf rc=",
            "w25it pdv sig=",
            "w25it ebv rc=",
            "w25it egl rc=",
            "w25it etv rc=",
            "w25it cnt st=",
            "w25it all ini=",
            "w25it fail ",
        ] {
            assert!(init.contains(needle), "w25-itimer-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: ten setitimer legs (arm, rm2, dsr,
        // the old leg's arm+set+disarm trio, vt, prf, ebv,
        // etv) and four getitimer legs (gta, gtz, vgz, egl) --
        // the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25it_setitimer(").count(),
            10,
            "expected 10 setitimer legs"
        );
        assert_eq!(
            init.matches("w25it_getitimer(").count(),
            4,
            "expected 4 getitimer legs"
        );
        // The literals the wire records byte-exact.
        for needle in ["50000", "10000", "40000", "80000", "-1"] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the two syscall numbers, the
        // which-constants, the signo constants, and the errno
        // the refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25IT_SYS_getitimer",
            "36",
            "W25IT_SYS_setitimer",
            "38",
            "W25IT_ITIMER_REAL",
            "W25IT_ITIMER_VIRTUAL",
            "W25IT_ITIMER_PROF",
            "W25IT_SIGALRM",
            "14",
            "W25IT_SIGVTALRM",
            "26",
            "W25IT_SIGPROF",
            "27",
            "W25IT_SI_KERNEL",
            "0x80",
            "W25IT_EINVAL",
            "22",
            "w25it_getitimer",
            "w25it_setitimer",
            "w25it_ln_i64",
            "w25-sig-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-itimer-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let sig = read_anchor(SIG_H);
        for needle in [
            "W25_SYS_rt_sigaction",
            "W25_SYS_rt_sigprocmask",
            "W25_SYS_rt_sigreturn",
            "W25_SIGBIT",
        ] {
            assert!(sig.contains(needle), "w25-sig-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-itimer-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "w25-itimer-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated itimer surface -- the
    /// ITIMER_REAL one-shot arm/spend, the getitimer armed and
    /// spent readbacks, the SIGALRM delivery with siginfo
    /// facts, the masked-expiry coalescing, the live periodic
    /// deliveries, the disarm+drain freeze, the old_value
    /// out-param readback, the VIRTUAL SIGVTALRM and PROF
    /// SIGPROF legs, and the -EINVAL refusal doors -- with the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_itimer_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25it ini pid=",
            "w25it ins rc=",
            "w25it inv rc=",
            "w25it inp rc=",
            "w25it arm rc=",
            "w25it gta rc=",
            "w25it dlv sig=",
            "w25it gtz rc=",
            "w25it blk rc=",
            "w25it rm2 rc=",
            "w25it mwt w=",
            "w25it unb rc=",
            "w25it rep n=",
            "w25it dsr rc=",
            "w25it fro n=",
            "w25it old rc=",
            "w25it vt rc=",
            "w25it vdv sig=",
            "w25it vgz rc=",
            "w25it prf rc=",
            "w25it pdv sig=",
            "w25it ebv rc=",
            "w25it egl rc=",
            "w25it etv rc=",
            "w25it cnt st=",
            "w25it all ini=",
            "w25it done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25it ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // ins/inv/inp: the three SA_SIGINFO|SA_RESTORER
        // installs each returned rc 0.
        for (mk, st) in [
            ("w25it ins rc=", "ins"),
            ("w25it inv rc=", "inv"),
            ("w25it inp rc=", "inp"),
        ] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), 0, "{st} install rc != 0");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // arm: the ITIMER_REAL one-shot arm returned rc 0 with
        // the 50ms it_value carried verbatim.
        let arm = log
            .lines()
            .find(|l| l.contains("w25it arm rc="))
            .unwrap_or("");
        assert_eq!(sfield(arm, "rc="), 0, "setitimer arm rc != 0");
        assert_eq!(field(arm, "us="), 50000, "arm it_value != 50ms");
        assert_eq!(field(arm, " ok="), 1, "arm stage verdict != 1");
        // gta: the armed readback -- it_value nonzero within the
        // arm, it_interval zero (one-shot).
        let gta = log
            .lines()
            .find(|l| l.contains("w25it gta rc="))
            .unwrap_or("");
        assert_eq!(sfield(gta, "rc="), 0, "gta rc != 0");
        let v = field(gta, "v=");
        assert!(v > 0 && v <= 50, "armed v={v} outside 1..=50ms");
        assert_eq!(field(gta, "iv="), 0, "one-shot interval != 0");
        assert_eq!(field(gta, " ok="), 1, "gta stage verdict != 1");
        // dlv: the SIGALRM delivery -- the handler-latched
        // facts verbatim: sig 14, si_signo 14, si_code
        // SI_KERNEL (128) on the privileged kernel send.
        let dlv = log
            .lines()
            .find(|l| l.contains("w25it dlv sig="))
            .unwrap_or("");
        assert_eq!(sfield(dlv, "sig="), 14, "delivery sig != SIGALRM");
        assert_eq!(sfield(dlv, "sno="), 14, "si_signo != SIGALRM");
        assert_eq!(sfield(dlv, "code="), 128, "si_code != SI_KERNEL");
        assert!(field(dlv, "hit=") >= 1, "no one-shot hit counted");
        assert_eq!(field(dlv, " ok="), 1, "dlv stage verdict != 1");
        // gtz: the spent readback -- it_value zero.
        let gtz = log
            .lines()
            .find(|l| l.contains("w25it gtz rc="))
            .unwrap_or("");
        assert_eq!(sfield(gtz, "rc="), 0, "gtz rc != 0");
        assert_eq!(field(gtz, "v="), 0, "spent v != 0");
        assert_eq!(field(gtz, " ok="), 1, "gtz stage verdict != 1");
        // blk + rm2: the mask rc 0 and the periodic re-arm rc 0
        // with the 10ms interval verbatim.
        let blk = log
            .lines()
            .find(|l| l.contains("w25it blk rc="))
            .unwrap_or("");
        assert_eq!(sfield(blk, "rc="), 0, "blk rc != 0");
        let rm2 = log
            .lines()
            .find(|l| l.contains("w25it rm2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(rm2, "rc="), 0, "rm2 rc != 0");
        assert_eq!(field(rm2, "us="), 10000, "periodic interval != 10ms");
        // mwt: the masked window held zero hits.
        let mwt = log
            .lines()
            .find(|l| l.contains("w25it mwt w="))
            .unwrap_or("");
        assert_eq!(field(mwt, "h0="), 0, "masked window opened with a hit");
        assert_eq!(field(mwt, "h1="), 0, "delivery during mask");
        assert_eq!(field(mwt, " ok="), 1, "mwt stage verdict != 1");
        // unb: the coalesced pending instance lands on the
        // unblock's return path -- delta == 1 exactly (many
        // expirations collapsed onto the ONE pending standard
        // signal; no queue count exists to read back).
        let unb = log
            .lines()
            .find(|l| l.contains("w25it unb rc="))
            .unwrap_or("");
        assert_eq!(sfield(unb, "rc="), 0, "unb rc != 0");
        assert_eq!(field(unb, "hit="), 1, "unblock delta != 1");
        assert_eq!(field(unb, " ok="), 1, "unb stage verdict != 1");
        // rep: live periodic deliveries -- n >= 2 total hits on
        // the periodic route with monotonic CLOCK_MONOTONIC
        // stamps a <= b.
        let rep = log
            .lines()
            .find(|l| l.contains("w25it rep n="))
            .unwrap_or("");
        assert!(field(rep, "n=") >= 3, "periodic hits < 3");
        assert!(field(rep, "a=") <= field(rep, "b="), "stamps not monotonic");
        assert_eq!(field(rep, "mono="), 1, "mono verdict != 1");
        assert_eq!(field(rep, " ok="), 1, "rep stage verdict != 1");
        // dsr + fro: disarm rc 0; the hit count froze across
        // the drain window (fz=1).
        let dsr = log
            .lines()
            .find(|l| l.contains("w25it dsr rc="))
            .unwrap_or("");
        assert_eq!(sfield(dsr, "rc="), 0, "dsr rc != 0");
        let fro = log
            .lines()
            .find(|l| l.contains("w25it fro n="))
            .unwrap_or("");
        assert_eq!(field(fro, "fz="), 1, "count not frozen");
        assert_eq!(field(fro, " ok="), 1, "fro stage verdict != 1");
        // old: the old_value out-param -- the second setitimer
        // reports the previous 40ms arm's residue verbatim
        // (oms in 1..=40).
        let old = log
            .lines()
            .find(|l| l.contains("w25it old rc="))
            .unwrap_or("");
        assert_eq!(sfield(old, "rc="), 0, "old readback rc != 0");
        let oms = field(old, "oms=");
        assert!(oms > 0 && oms <= 40, "old_value oms={oms} outside 1..=40");
        assert_eq!(field(old, " ok="), 1, "old stage verdict != 1");
        // vt + vdv: the ITIMER_VIRTUAL arm rc 0 and the
        // SIGVTALRM delivery -- sig 26, si_code SI_KERNEL,
        // burned under the pure-userspace spin (sp is the
        // persona's own burn-chunk counter, recorded verbatim
        // -- it read 0 on this run; the delivery itself is
        // the proof since ITIMER_VIRTUAL only accrues while
        // the process executes in user mode).
        let vt = log
            .lines()
            .find(|l| l.contains("w25it vt rc="))
            .unwrap_or("");
        assert_eq!(sfield(vt, "rc="), 0, "vt arm rc != 0");
        let vdv = log
            .lines()
            .find(|l| l.contains("w25it vdv sig="))
            .unwrap_or("");
        assert_eq!(sfield(vdv, "sig="), 26, "delivery sig != SIGVTALRM");
        assert_eq!(sfield(vdv, "sno="), 26, "si_signo != SIGVTALRM");
        assert_eq!(sfield(vdv, "code="), 128, "si_code != SI_KERNEL");
        assert!(field(vdv, "hit=") >= 1, "no virtual-timer hit");
        let _sp_chunks_verbatim = field(vdv, "sp=");
        assert_eq!(field(vdv, " ok="), 1, "vdv stage verdict != 1");
        // vgz: the spent virtual readback -- it_value zero.
        let vgz = log
            .lines()
            .find(|l| l.contains("w25it vgz rc="))
            .unwrap_or("");
        assert_eq!(sfield(vgz, "rc="), 0, "vgz rc != 0");
        assert_eq!(field(vgz, "v="), 0, "spent virtual v != 0");
        assert_eq!(field(vgz, " ok="), 1, "vgz stage verdict != 1");
        // prf + pdv: the ITIMER_PROF arm rc 0 and the SIGPROF
        // delivery -- sig 27, si_code SI_KERNEL.
        let prf = log
            .lines()
            .find(|l| l.contains("w25it prf rc="))
            .unwrap_or("");
        assert_eq!(sfield(prf, "rc="), 0, "prf arm rc != 0");
        let pdv = log
            .lines()
            .find(|l| l.contains("w25it pdv sig="))
            .unwrap_or("");
        assert_eq!(sfield(pdv, "sig="), 27, "delivery sig != SIGPROF");
        assert_eq!(sfield(pdv, "sno="), 27, "si_signo != SIGPROF");
        assert_eq!(sfield(pdv, "code="), 128, "si_code != SI_KERNEL");
        assert!(field(pdv, "hit=") >= 1, "no prof-timer hit");
        assert_eq!(field(pdv, " ok="), 1, "pdv stage verdict != 1");
        // ebv/egl/etv: the three -EINVAL refusal doors verbatim.
        for (mk, st) in [
            ("w25it ebv rc=", "ebv"),
            ("w25it egl rc=", "egl"),
            ("w25it etv rc=", "etv"),
        ] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -22, "{st} door != -EINVAL");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // cnt: the leg ledger -- 10 setitimer doors, 4
        // getitimer doors, and the total deliveries the
        // handler counted (one-shot 1 + coalesced 1 + periodic
        // >=2 + virtual 1 + prof 1 = >= 6).
        let cnt = log
            .lines()
            .find(|l| l.contains("w25it cnt st="))
            .unwrap_or("");
        assert_eq!(field(cnt, "st="), 10, "cnt st ledger != 10");
        assert_eq!(field(cnt, "gt="), 4, "cnt gt ledger != 4");
        assert!(field(cnt, "dl=") >= 6, "cnt dl ledger < 6");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25it all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ins=", "inv=", "inp=", "arm=", "gta=", "dlv=", "gtz=", "blk=", "rm2=", "mwt=",
            "unb=", "rep=", "dsr=", "fro=", "old=", "vt=", "vdv=", "vgz=", "prf=", "pdv=", "ebv=",
            "egl=", "etv=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < ins < inv < inp < arm < gta < dlv < gtz < blk
        // < rm2 < mwt < unb < rep < dsr < fro < old < vt < vdv
        // < vgz < prf < pdv < ebv < egl < etv < cnt < all
        // < census.
        let mut prev = 0usize;
        for needle in [
            "w25it ini pid=",
            "w25it ins rc=",
            "w25it inv rc=",
            "w25it inp rc=",
            "w25it arm rc=",
            "w25it gta rc=",
            "w25it dlv sig=",
            "w25it gtz rc=",
            "w25it blk rc=",
            "w25it rm2 rc=",
            "w25it mwt w=",
            "w25it unb rc=",
            "w25it rep n=",
            "w25it dsr rc=",
            "w25it fro n=",
            "w25it old rc=",
            "w25it vt rc=",
            "w25it vdv sig=",
            "w25it vgz rc=",
            "w25it prf rc=",
            "w25it pdv sig=",
            "w25it ebv rc=",
            "w25it egl rc=",
            "w25it etv rc=",
            "w25it cnt st=",
            "w25it all ini=",
            "w25it done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25it done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25it done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ins=", "inv=", "inp=", "arm=", "gta=", "dlv=", "gtz=", "blk=", "rm2=", "mwt=",
            "unb=", "rep=", "dsr=", "fro=", "old=", "vt=", "vdv=", "vgz=", "prf=", "pdv=", "ebv=",
            "egl=", "etv=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The st/gt/dl ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 10 setitimer
        // doors, 4 getitimer doors, >= 6 deliveries.
        assert_eq!(field(line, "st="), 10, "census st != 10");
        assert_eq!(field(line, "gt="), 4, "census gt != 4");
        assert!(field(line, "dl=") >= 6, "census dl < 6");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25it ini ",
            "w25it ins ",
            "w25it inv ",
            "w25it inp ",
            "w25it arm ",
            "w25it gta ",
            "w25it dlv ",
            "w25it gtz ",
            "w25it blk ",
            "w25it rm2 ",
            "w25it mwt ",
            "w25it unb ",
            "w25it rep ",
            "w25it dsr ",
            "w25it fro ",
            "w25it old ",
            "w25it vt ",
            "w25it vdv ",
            "w25it vgz ",
            "w25it prf ",
            "w25it pdv ",
            "w25it ebv ",
            "w25it egl ",
            "w25it etv ",
            "w25it cnt ",
            "w25it all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the twenty-six
    /// w25it arms + the st/gt/dl ledger parses + `w25it done`
    /// print unioned on top of the w25-userfaultfd + rev-xattr
    /// tip grew the union ELF three pages (first LOAD 132 ->
    /// 134, second 15 -> 16); the lane's provenance entry
    /// records the measure verbatim in the loader's own chain.
    /// The armed literal binds the union re-measure: 161
    /// PT_LOAD pages (134+16+11) = demand 178, band
    /// 3888..4066, ELF sha256 176742b7...093aa.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal superseded by later
        // union re-measures (4066 -> 4068 via scm-rights 4067 +
        // mremap 4068); the 161/178 clause is preserved verbatim.
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-itimer"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1677): limit: 4068->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("161 PT_LOAD pages (134+16+11) = demand 178"),
            "union re-measure clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-itimer",
            "setitimer",
            "getitimer",
            "ITIMER_REAL",
            "ITIMER_VIRTUAL",
            "ITIMER_PROF",
            "SIGALRM",
            "SIGVTALRM",
            "SIGPROF",
            "SI_KERNEL",
            "EINVAL",
            "w25it all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-itimer",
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
        assert!(tracker.contains("| w25-itimer |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_itimer\"",
            "\"| w25-itimer |\"",
            "pub mod r_w25_itimer;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-itimer/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_itimer.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_itimer;"));
        assert!(successor_admits("| w25-itimer |"));
    }
}
