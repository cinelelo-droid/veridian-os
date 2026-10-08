//! Lane `w25-futex`: host pins for the guest's futex(2)
//! wait/wake surface proven end to end as the measured object
//! for the first time -- TRACK-U checked: futex traffic
//! appeared only inside personas as an implementation detail
//! (w25-pthread's mutex/join machinery, w25-process-lifecycle's
//! gates); a FUTEX_WAIT/FUTEX_WAKE rendezvous, the -EAGAIN
//! mismatch refusal, the -ETIMEDOUT timeout door, the
//! empty-queue wake, and the _PRIVATE pair were never the
//! measured object themselves -- inside the guest's own Linux
//! kernel under the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-futex/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the solo doors first (ini -> -EAGAIN wrong-expected wait
//! -> empty-queue WAKE rc 0 -> 50ms FUTEX_WAIT -ETIMEDOUT),
//! then the create legs (stack mmap -> clone waker with
//! PARENT_SETTID + CHILD_CLEARTID), then the three rendezvous
//! proofs: the shared wait/wake pair (the child bumps the
//! word and wakes exactly the 1 parked waiter -- wkr=1 is the
//! kernel's own waiter count), the _PRIVATE pair end to end,
//! and the kernel's own clear_child_tid clear+wake join (the
//! mm-shared-keyed exit wake -- a _PRIVATE wait there sleeps
//! through it forever). Then the drained-queue wake, the
//! stack unmap, the w/e/t/z/k/n/pw/thr call ledger, and the
//! aggregate. Every mark emits AFTER its own rc check
//! carrying the rc verbatim. The leg's new `w25fu done`
//! census counts the thirteen stage markers plus the cnt
//! mark's per-call ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-futex-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-futex-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-futex.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-futex/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `w=`/`k=`/`n=` are prefix/suffix-collidable inside the
    /// stage names (`wak`/`ewk`/`unm`/`thr`).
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
    /// signed values like rc=-11 / rc=-110).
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
    /// present at tip: the thirteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25fu done` census
    /// print naming every counter -- printing strictly after
    /// w25-syncfs's own `w25fs done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fu_ini",
            "let mut w25fu_ega",
            "let mut w25fu_ewk",
            "let mut w25fu_tmo",
            "let mut w25fu_map",
            "let mut w25fu_crt",
            "let mut w25fu_wak",
            "let mut w25fu_prv",
            "let mut w25fu_ext",
            "let mut w25fu_zro",
            "let mut w25fu_unm",
            "let mut w25fu_cnt",
            "let mut w25fu_all",
            "let mut w25fu_w",
            "let mut w25fu_e",
            "let mut w25fu_t",
            "let mut w25fu_z",
            "let mut w25fu_k",
            "let mut w25fu_n",
            "let mut w25fu_pw",
            "let mut w25fu_thr",
            "contains(\"w25fu ini \")",
            "contains(\"w25fu ega \")",
            "contains(\"w25fu ewk \")",
            "contains(\"w25fu tmo \")",
            "contains(\"w25fu map \")",
            "contains(\"w25fu crt \")",
            "contains(\"w25fu wak \")",
            "contains(\"w25fu prv \")",
            "contains(\"w25fu ext \")",
            "contains(\"w25fu zro \")",
            "contains(\"w25fu unm \")",
            "contains(\"w25fu cnt \")",
            "contains(\"w25fu all \")",
            "w25fu done: ini=",
            "fn w25fu_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fu_ini += 1",
            "w25fu_ega += 1",
            "w25fu_ewk += 1",
            "w25fu_tmo += 1",
            "w25fu_map += 1",
            "w25fu_crt += 1",
            "w25fu_wak += 1",
            "w25fu_prv += 1",
            "w25fu_ext += 1",
            "w25fu_zro += 1",
            "w25fu_unm += 1",
            "w25fu_cnt += 1",
            "w25fu_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "ega", "ewk", "tmo", "map", "crt", "wak", "prv", "ext", "zro", "unm", "cnt",
            "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25fu {stage} \") {{"))
                    .count(),
                2,
                "w25fu {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-syncfs's
        // `w25fs done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25fs done: ini=").unwrap();
        let mine = leg.find("w25fu done: ini=").unwrap();
        assert!(prior < mine, "futex census must print after syncfs's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `w=`/`k=`/`n=`
        // would suffix-collide with `pw=`/`ok=`/`thr=` on the
        // cnt line itself.
        for needle in [
            "w25fu_dec_field(uart.line(n), \" w=\")",
            "w25fu_dec_field(uart.line(n), \" e=\")",
            "w25fu_dec_field(uart.line(n), \" t=\")",
            "w25fu_dec_field(uart.line(n), \" z=\")",
            "w25fu_dec_field(uart.line(n), \" k=\")",
            "w25fu_dec_field(uart.line(n), \" n=\")",
            "w25fu_dec_field(uart.line(n), \" pw=\")",
            "w25fu_dec_field(uart.line(n), \" thr=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" w=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" e=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" t=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" z=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" k=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" n=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" pw=\")",
            "w25fu_dec_field(uart.line(uart.pending()), \" thr=\")",
            "print(\" w=\");",
            "print(\" e=\");",
            "print(\" t=\");",
            "print(\" z=\");",
            "print(\" k=\");",
            "print(\" n=\");",
            "print(\" pw=\");",
            "print(\" thr=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25fu_w +=",
            "w25fu_e +=",
            "w25fu_t +=",
            "w25fu_z +=",
            "w25fu_k +=",
            "w25fu_n +=",
            "w25fu_pw +=",
            "w25fu_thr +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the futex chain the evidence flows
    /// through: the -EAGAIN/-ETIMEDOUT/empty-wake solo doors,
    /// the clone + CAS-published ctid, the shared and private
    /// rendezvous waits, the mm-shared-keyed ctid join, the
    /// drained wake, the unmap, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25fu ini pid=",
            "w25fu ega rc=",
            "w25fu ewk rc=",
            "w25fu tmo rc=",
            "w25fu map stk=",
            "w25fu crt tid=",
            "w25fu wak waits=",
            "w25fu prv waits=",
            "w25fu ext waits=",
            "w25fu zro rc=",
            "w25fu unm rc=",
            "w25fu cnt w=",
            "w25fu all ini=",
            "w25fu map fail",
            "w25fu crt fail",
            "w25fu unm fail",
            "w25fw printk-mute rc=",
            "w25fw echo-off",
            "w25fw mounts=",
            "w25fw dbg kid=",
        ] {
            assert!(init.contains(needle), "w25-futex-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: fifteen w25fu_futex call sites
        // (five child + ten parent) and one clone.
        assert_eq!(
            init.matches("w25fu_futex(").count(),
            15,
            "expected 15 w25fu_futex door call sites"
        );
        assert_eq!(
            init.matches("w25_clone(").count(),
            1,
            "expected 1 w25_clone door call site"
        );
        // The literals the wire records byte-exact: the futex
        // ops, the clone flag members, the errno magnitudes,
        // the timing constants.
        for needle in [
            "W25_FUTEX_WAIT,",
            "W25_FUTEX_WAKE,",
            "W25_FUTEX_WAIT_PRIVATE",
            "W25_FUTEX_WAKE_PRIVATE",
            "W25_CLONE_VM",
            "W25_CLONE_THREAD",
            "W25_CLONE_PARENT_SETTID",
            "W25_CLONE_CHILD_CLEARTID",
            "-W25FU_EAGAIN",
            "-W25FU_ETIMEDOUT",
            "W25FU_TMO_NS",
            "W25FU_WAKE_TAIL_NS",
            "W25FU_EXIT_TAIL_NS",
            "noinline",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the
        // clock_gettime number, the monotonic clock id, the
        // errno magnitudes, the 4-arg futex door, and the
        // signed printer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FU_SYS_clock_gettime 228",
            "W25FU_CLOCK_MONOTONIC   1",
            "W25FU_EAGAIN     11",
            "W25FU_ETIMEDOUT  110",
            "w25fu_futex",
            "w25fu_clock_gettime",
            "w25fu_ln_i64",
            "w25_sc4",
            "w25-pt-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-futex-uart.h missing {needle}");
        }
        // The pt door the lane layers on carries the futex
        // number, the ops (incl. the PRIVATE bit), the clone
        // door, and the CLONE_* flag members.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_SYS_futex        202",
            "W25_SYS_clone        56",
            "W25_SYS_gettid       186",
            "W25_FUTEX_WAIT         0",
            "W25_FUTEX_WAKE         1",
            "W25_FUTEX_PRIVATE      0x80",
            "W25_CLONE_CHILD_CLEARTID 0x00200000ul",
            "w25-proc-uart.h",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_nanosleep  35",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-futex-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-futex-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated futex(2) surface -- the
    /// wait/wake rendezvous on the shared queue, the PRIVATE
    /// pair, the kernel's own clear_child_tid wake, the
    /// -EAGAIN/-ETIMEDOUT/empty-wake doors, the call ledger,
    /// the aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_futex_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fu ini pid=",
            "w25fu ega rc=",
            "w25fu ewk rc=",
            "w25fu tmo rc=",
            "w25fu map stk=",
            "w25fu crt tid=",
            "w25fu wak waits=",
            "w25fu prv waits=",
            "w25fu ext waits=",
            "w25fu zro rc=",
            "w25fu unm rc=",
            "w25fu cnt w=",
            "w25fu all ini=",
            "w25fu done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25fu ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // ega: -EAGAIN verbatim on the wrong-expected wait.
        let ega = log
            .lines()
            .find(|l| l.contains("w25fu ega rc="))
            .unwrap_or("");
        assert_eq!(sfield(ega, "rc="), -11, "ega door != -EAGAIN");
        assert_eq!(field(ega, " ok="), 1, "ega stage verdict != 1");
        // ewk: the empty-queue wake returned exactly 0 waiters.
        let ewk = log
            .lines()
            .find(|l| l.contains("w25fu ewk rc="))
            .unwrap_or("");
        assert_eq!(sfield(ewk, "rc="), 0, "empty wake rc != 0");
        assert_eq!(field(ewk, " ok="), 1, "ewk stage verdict != 1");
        // tmo: -ETIMEDOUT verbatim on the 50ms timeout wait.
        let tmo = log
            .lines()
            .find(|l| l.contains("w25fu tmo rc="))
            .unwrap_or("");
        assert_eq!(sfield(tmo, "rc="), -110, "tmo door != -ETIMEDOUT");
        assert_eq!(field(tmo, " ok="), 1, "tmo stage verdict != 1");
        // map: the stack arena mapped (a real nonzero address).
        let map = log
            .lines()
            .find(|l| l.contains("w25fu map stk="))
            .unwrap_or("");
        assert!(!map.contains("stk=0000000000000000"), "stack unmapped");
        assert_eq!(field(map, " ok="), 1, "map stage verdict != 1");
        // crt: the clone returned a positive tid stored at ptid.
        let crt = log
            .lines()
            .find(|l| l.contains("w25fu crt tid="))
            .unwrap_or("");
        let tid = field(crt, "tid=");
        assert!(tid > 1, "clone returned no child tid");
        assert_eq!(field(crt, " ptid="), tid, "ptid != create tid");
        assert_eq!(field(crt, " ok="), 1, "crt stage verdict != 1");
        // wak: THE shared rendezvous -- the parent parked once
        // (waits=1), woke once (woke=1), observed the child's
        // bump (val=1), and the child's own wake rc recorded
        // the 1 parked waiter (wkr=1).
        let wak = log
            .lines()
            .find(|l| l.contains("w25fu wak waits="))
            .unwrap_or("");
        assert_eq!(field(wak, " waits="), 1, "shared waits != 1");
        assert_eq!(field(wak, " woke="), 1, "shared woke != 1");
        assert_eq!(field(wak, " val="), 1, "shared cond word != 1");
        assert_eq!(sfield(wak, " wkr="), 1, "waker rc != 1 waiter");
        assert_eq!(field(wak, " ok="), 1, "wak stage verdict != 1");
        // prv: the FUTEX_*_PRIVATE rendezvous end to end.
        let prv = log
            .lines()
            .find(|l| l.contains("w25fu prv waits="))
            .unwrap_or("");
        assert_eq!(field(prv, " waits="), 1, "private waits != 1");
        assert_eq!(field(prv, " woke="), 1, "private woke != 1");
        assert_eq!(field(prv, " val="), 1, "private cond word != 1");
        assert_eq!(sfield(prv, " wkr="), 1, "private waker rc != 1");
        assert_eq!(field(prv, " ok="), 1, "prv stage verdict != 1");
        // ext: the kernel's clear_child_tid door -- the parent
        // parked once on ctid (shared key) and the exit-side
        // clear+wake resumed it; ctid reads 0 and the child's
        // recorded tid is the create return.
        let ext = log
            .lines()
            .find(|l| l.contains("w25fu ext waits="))
            .unwrap_or("");
        assert_eq!(field(ext, " waits="), 1, "join waits != 1");
        assert_eq!(field(ext, " woke="), 1, "join woke != 1");
        assert_eq!(field(ext, " ctid="), 0, "ctid not drained to 0");
        assert_eq!(field(ext, " kid="), tid, "kid tid != create tid");
        assert_eq!(field(ext, " ok="), 1, "ext stage verdict != 1");
        // zro: the post-drain empty wake returned 0.
        let zro = log
            .lines()
            .find(|l| l.contains("w25fu zro rc="))
            .unwrap_or("");
        assert_eq!(sfield(zro, "rc="), 0, "drained wake rc != 0");
        assert_eq!(field(zro, " ok="), 1, "zro stage verdict != 1");
        // unm: the stack arena unmapped (rc 0).
        let unm = log
            .lines()
            .find(|l| l.contains("w25fu unm rc="))
            .unwrap_or("");
        assert_eq!(sfield(unm, "rc="), 0, "munmap rc != 0");
        assert_eq!(field(unm, " ok="), 1, "unm stage verdict != 1");
        // cnt: the leg ledger -- 5 wait calls (ega + tmo + one
        // per rendezvous leg), 1 -EAGAIN, 1 -ETIMEDOUT, 2
        // empty-wake rc-0 doors (ewk + zro), 5 wake calls
        // (ewk + arm + arm2 + join_in + zro), n=2 child
        // waiter-hits, pw=1 private wait, thr=1 child.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25fu cnt w="))
            .unwrap_or("");
        assert_eq!(field(cnt, "w="), 5, "cnt w ledger != 5");
        assert_eq!(field(cnt, "e="), 1, "cnt e ledger != 1");
        assert_eq!(field(cnt, "t="), 1, "cnt t ledger != 1");
        assert_eq!(field(cnt, "z="), 2, "cnt z ledger != 2");
        assert_eq!(field(cnt, "k="), 5, "cnt k ledger != 5");
        assert_eq!(field(cnt, "n="), 2, "cnt n ledger != 2");
        assert_eq!(field(cnt, "pw="), 1, "cnt pw ledger != 1");
        assert_eq!(field(cnt, "thr="), 1, "cnt thr ledger != 1");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25fu all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ega=", "ewk=", "tmo=", "map=", "crt=", "wak=", "prv=", "ext=", "zro=", "unm=",
            "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < ega < ewk < tmo < map < crt < wak < prv < ext
        // < zro < unm < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25fu ini pid=",
            "w25fu ega rc=",
            "w25fu ewk rc=",
            "w25fu tmo rc=",
            "w25fu map stk=",
            "w25fu crt tid=",
            "w25fu wak waits=",
            "w25fu prv waits=",
            "w25fu ext waits=",
            "w25fu zro rc=",
            "w25fu unm rc=",
            "w25fu cnt w=",
            "w25fu all ini=",
            "w25fu done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25fu done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fu done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ega=", "ewk=", "tmo=", "map=", "crt=", "wak=", "prv=", "ext=", "zro=", "unm=",
            "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 5 waits, 1 -EAGAIN, 1
        // -ETIMEDOUT, 2 empty-wake rc-0 doors, 5 wake calls,
        // n=2 waiter-hits, pw=1 private wait, thr=1 child.
        // The needles ride a leading space -- bare `w=` would
        // suffix-collide with `pw=` on this line.
        assert_eq!(field(line, " w="), 5, "census w != 5");
        assert_eq!(field(line, " e="), 1, "census e != 1");
        assert_eq!(field(line, " t="), 1, "census t != 1");
        assert_eq!(field(line, " z="), 2, "census z != 2");
        assert_eq!(field(line, " k="), 5, "census k != 5");
        assert_eq!(field(line, " n="), 2, "census n != 2");
        assert_eq!(field(line, " pw="), 1, "census pw != 1");
        assert_eq!(field(line, " thr="), 1, "census thr != 1");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25fu ini ",
            "w25fu ega ",
            "w25fu ewk ",
            "w25fu tmo ",
            "w25fu map ",
            "w25fu crt ",
            "w25fu wak ",
            "w25fu prv ",
            "w25fu ext ",
            "w25fu zro ",
            "w25fu unm ",
            "w25fu cnt ",
            "w25fu all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the thirteen w25fu arms + the w/e/t/z/k/n/pw/thr ledger
    /// parses + `w25fu done` print; the lane's provenance
    /// entry records the measure verbatim in the loader's own
    /// chain. The armed literal binds the union re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-futex",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1671): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("170 PT_LOAD pages (143+16+11) = demand 187"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25fu census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-futex",
            "futex",
            "FUTEX_WAIT",
            "FUTEX_WAKE",
            "FUTEX_WAIT_PRIVATE",
            "EAGAIN",
            "ETIMEDOUT",
            "CLONE_CHILD_CLEARTID",
            "w25fu all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-futex", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-futex |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_futex\"",
            "\"| w25-futex |\"",
            "pub mod r_w25_futex;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-futex/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_futex.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_futex;"));
        assert!(successor_admits("| w25-futex |"));
    }
}
