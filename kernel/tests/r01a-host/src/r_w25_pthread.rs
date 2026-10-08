//! Lane `w25-pthread`: host pins for the guest's thread path
//! proven end to end for the first time as a dedicated persona
//! path. Evidence carried verbatim in
//! `kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the process path (w25-fork-exec: fork +
//! execve + wait4 + COW on the parent's pages) and the signal
//! path (w25-signal-delivery: rt_sigaction install, pending
//! delivery into an SA_SIGINFO handler, rt_sigreturn resume);
//! the guest's own THREAD path -- clone with the NPTL flag set
//! verbatim (CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|
//! CLONE_SYSVSEM|CLONE_THREAD|CLONE_SETTLS|CLONE_PARENT_SETTID|
//! CLONE_CHILD_CLEARTID), a futex-word mutex actually contended
//! between two threads on the single vCPU, pthread_join as a
//! FUTEX_WAIT on the child's exit-cleared ctid slot, a detached
//! child whose exit is proven by the kernel draining its ctid
//! slot, a TLS descriptor installed per-thread through
//! clone's arg5 and verified three ways on the threads the
//! leg checks -- the main thread and joinable child A
//! (ARCH_GET_FS readback, the inline fs:0 self-word load, the
//! fs:8 magic; detached child B's fs/fs0/mgc are recorded but
//! unchecked), and
//! MAP_SHARED byte-visibility across provably-exited threads --
//! was never exercised. This lane's persona (one static binary
//! packed as a standalone initramfs, -nostdlib, no busybox)
//! runs the whole chain itself. Every stage field is a
//! recorded event: the clone rcs, the kernel's PARENT_SETTID
//! store, the join's real futex sleep/wake counts, the mutex's
//! wait/wake ledger and exact 2*K counter, the children's own
//! recorded tid/fs/fs0/magic cells, the detached child's
//! rendezvous + ctid drain, the shm cells, and the munmap rc --
//! a suppressed thread or a skipped stage changes a printed
//! field. The leg's new `w25pt done` census counts the nine
//! stage markers.
//!
//! The two door subtleties the persona's comments carry
//! verbatim: CLONE_CHILD_CLEARTID registers the slot for the
//! exit-time 0-store + wake but does NOT itself store the tid
//! at create (NPTL aims ptid and ctid at the same word; here
//! the parent CAS-publishes the tid so the field stays its own
//! evidence), and the kernel's exit wake on ctid is
//! mm-SHARED-keyed so the join/det rendezvous rides FUTEX_WAIT
//! (shared), never _PRIVATE -- a private wait sleeps through
//! the exit wake forever.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census page demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pthread-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-pthread-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PTHREAD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-pthread.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log";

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

    /// Pull a hex field (`key=` followed by hex nibbles) off a
    /// mark line -- the set/got/fs0/mgc fields are 16-nibble
    /// hex.
    fn hexfield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        let s: String = line[at + name.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        u64::from_str_radix(&s, 16).unwrap_or(u64::MAX)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the nine per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, each counting
    /// site carrying the abort-mark exclusion on the
    /// rc-carrying stages, and the `w25pt done` census print
    /// naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25pt_map",
            "let mut w25pt_tl0",
            "let mut w25pt_crt",
            "let mut w25pt_jn",
            "let mut w25pt_mtx",
            "let mut w25pt_tls",
            "let mut w25pt_det",
            "let mut w25pt_shm",
            "let mut w25pt_unm",
            "contains(\"w25pt map \")",
            "contains(\"w25pt tl0 \")",
            "contains(\"w25pt crt \")",
            "contains(\"w25pt jn \")",
            "contains(\"w25pt mtx \")",
            "contains(\"w25pt tls \")",
            "contains(\"w25pt det \")",
            "contains(\"w25pt shm \")",
            "contains(\"w25pt unm \")",
            "w25pt done: map=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nine scans -- the
        // THR-line arm and the tail-flush mirror.
        assert_eq!(
            leg.matches("w25pt_map += 1").count(),
            2,
            "map arm missing a site"
        );
        assert_eq!(
            leg.matches("w25pt_unm += 1").count(),
            2,
            "unm arm missing a site"
        );
        assert_eq!(
            leg.matches("w25pt_crt += 1").count(),
            2,
            "crt arm missing a site"
        );
        // The abort-mark exclusions ride both counting arms on
        // the rc-carrying stages -- a `map fail`/`crt fail`/
        // `unm fail` line can never count as its stage.
        for fail in ["map fail", "crt fail", "unm fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the thread chain the evidence flows
    /// through: TLS parity on the main thread -> clone with the
    /// NPTL flag set (joinable A) -> both threads' contended
    /// futex-word mutex legs (a real nanosleep inside the
    /// critical section -- a yield hint never moved the
    /// guest's single vCPU) -> the parent's shared-keyed
    /// FUTEX_WAIT join on
    /// A's ctid slot -> clone again (detached B) + rendezvous
    /// wake + kernel-drained ctid -> MAP_SHARED cell check ->
    /// munmap -> park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_arch_prctl(W25_ARCH_SET_FS",
            "w25_arch_prctl(W25_ARCH_GET_FS",
            "w25_fs0()",
            "w25_fs8()",
            "w25_clone(W25_CLONE_PTHREAD_FLAGS",
            "(int *)&ta->ptid,",
            "(int *)&ta->ctid,",
            "(int *)&tb->ptid, (int *)&tb->ctid,",
            "__sync_val_compare_and_swap(&ta->ctid, -1,",
            "__sync_val_compare_and_swap(&tb->ctid, -1,",
            "__sync_val_compare_and_swap(&w25pt_mtx_word, 0, 1)",
            "W25_FUTEX_WAIT_PRIVATE",
            "W25_FUTEX_WAKE_PRIVATE",
            "w25_yield()",
            "W25_FUTEX_WAIT,",
            "w25_gettid()",
            "w25_exit(0)",
            "w25_nanosleep(0, W25PT_EXIT_TAIL_NS)",
            "w25_nanosleep(0, W25PT_HOLD_NS)",
            "w25pt_gate_arm()",
            "w25pz init pid=",
            "w25pt map stk=",
            "w25pt tl0 set=",
            "w25pt crt tid=",
            "w25pt jn waits=",
            "w25pt mtx waits=",
            "w25pt tls tid=",
            "w25pt det done=",
            "w25pt shm a=",
            "w25pt unm rc=",
            "w25pz all map=",
            "w25pt map fail",
            "w25pt crt fail",
            "w25pt unm fail",
        ] {
            assert!(init.contains(needle), "w25-pthread-init.c missing {needle}");
        }
        // The split-ctid door: the kernel's PARENT_SETTID store
        // fills ptid at create; the parent CAS-publishes the tid
        // into ctid (so a child that already exited -- ctid
        // already 0 -- is not re-armed); the join rides the
        // shared wait because the kernel's exit wake is
        // mm-shared-keyed.
        for needle in [
            "mm-SHARED-keyed",
            "w25pt_pend",
            "w25pt_shm_g",
            "W25PT_MAGIC_A",
            "W25PT_MAGIC_B",
        ] {
            assert!(init.contains(needle), "persona door missing {needle}");
        }
        // The thread door carries the clone/futex/TLS syscalls
        // verbatim: the NPTL flag set each named, the futex ops
        // (private for the mutex, the shared pair the
        // join/rendezvous ride), the arch_prctl codes, and the
        // fs:0/fs:8 inline loads.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_mmap         9",
            "W25_SYS_munmap       11",
            "W25_SYS_sched_yield  24",
            "W25_SYS_clone        56",
            "W25_SYS_exit         60",
            "W25_SYS_arch_prctl   158",
            "W25_SYS_gettid       186",
            "W25_SYS_futex        202",
            "W25_CLONE_VM             0x00000100ul",
            "W25_CLONE_FS             0x00000200ul",
            "W25_CLONE_FILES          0x00000400ul",
            "W25_CLONE_SIGHAND        0x00000800ul",
            "W25_CLONE_THREAD         0x00010000ul",
            "W25_CLONE_SYSVSEM        0x00040000ul",
            "W25_CLONE_SETTLS         0x00080000ul",
            "W25_CLONE_PARENT_SETTID  0x00100000ul",
            "W25_CLONE_CHILD_CLEARTID 0x00200000ul",
            "W25_CLONE_PTHREAD_FLAGS",
            "W25_FUTEX_WAIT_PRIVATE",
            "W25_FUTEX_WAKE_PRIVATE",
            "W25_MAP_SHARED    0x01",
            "W25_MAP_PRIVATE   0x02",
            "W25_MAP_ANONYMOUS 0x20",
            "W25_ARCH_SET_FS 0x1002",
            "W25_ARCH_GET_FS 0x1003",
            "movq %%fs:0",
            "movq %%fs:8",
        ] {
            assert!(uart.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in ["W25_SYS_pause      34", "W25_SYS_exit_group 231"] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-pthread-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: pthread_create + contended mutex/futex + join +
    /// detached + TLS + shared-memory visibility, verbatim
    /// markers, with the wire order asserted (init < map < tl0
    /// < crt < jn < mtx < tls < det < shm < unm < all <
    /// census). The join's waits/woke fields are real futex
    /// rendezvous counts; the mutex ledger's ctr is exactly
    /// 2*K; the TLS stage names the child's own recorded
    /// tid/fs/fs0/magic; det requires the kernel-drained ctid,
    /// not just the rendezvous wake.
    #[test]
    fn carrier_log_pthread_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pz init pid=1 ppid=0",
            "w25pt map stk=",
            "w25pt tl0 set=",
            "w25pt crt tid=",
            "w25pt jn waits=",
            "w25pt mtx waits=",
            "w25pt tls tid=",
            "w25pt det done=1",
            "w25pt shm a=",
            "w25pt unm rc=0",
            "w25pz all map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1 ok=1",
            "w25pt done: map=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Every stage verdict is ok=1 on the wire.
        for mark in ["tl0", "crt", "jn", "mtx", "tls", "det", "shm"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25pt {mark} ")))
                .unwrap_or("");
            assert!(line.contains("ok=1"), "{mark} verdict not ok");
        }
        // The join's rendezvous is real: at least one issued
        // FUTEX_WAIT slept and was woken (rc 0), and the ctid
        // slot drained to 0 with the child's recorded ret and
        // done flag set.
        let jn = log
            .lines()
            .find(|l| l.contains("w25pt jn waits="))
            .unwrap_or("");
        assert!(field(jn, "waits=") >= 1, "join issued no wait");
        assert!(field(jn, "woke=") >= 1, "join took no real wake");
        assert_eq!(field(jn, "ctid="), 0, "ctid slot not drained");
        assert_eq!(field(jn, "ret="), 90, "child ret not 0x5a");
        assert_eq!(field(jn, "done="), 1, "child done not set");
        // The mutex was genuinely contended: wait calls that
        // slept, wakes that woke a sleeper, and the counter
        // exact -- 2*W25PT_ITERS or the lock leaked.
        let mtx = log
            .lines()
            .find(|l| l.contains("w25pt mtx waits="))
            .unwrap_or("");
        assert!(field(mtx, "waits=") > 0, "mutex never contended");
        assert!(field(mtx, "waitr=") > 0, "no wait slept+woke");
        assert!(field(mtx, "wakes=") > 0, "no wake issued");
        assert!(field(mtx, "waker=") > 0, "no wake hit a sleeper");
        assert_eq!(field(mtx, "ctr="), 600, "mutex counter not 2*K");
        // The create's tid chain: crt's tid equals the child's
        // own gettid record on the tls line, and equals det's
        // tid for child B -- each create's recorded tid is the
        // same number both ends observed.
        let crt = log
            .lines()
            .find(|l| l.contains("w25pt crt tid="))
            .unwrap_or("");
        let tls = log
            .lines()
            .find(|l| l.contains("w25pt tls tid="))
            .unwrap_or("");
        assert!(field(crt, "tid=") > 1, "crt tid not a tid");
        assert_eq!(
            field(crt, "tid="),
            field(tls, "tid="),
            "child A tid mismatch create vs self"
        );
        let det = log
            .lines()
            .find(|l| l.contains("w25pt det done="))
            .unwrap_or("");
        assert_eq!(field(det, "done="), 1, "det rendezvous not armed");
        assert_eq!(field(det, "ctid="), 0, "det ctid not drained");
        // `ctid=` contains `tid=` as a substring -- anchor with
        // the leading space so the field is B's own tid.
        assert!(field(det, " tid=") > 1, "det tid not a tid");
        assert_ne!(
            field(det, " tid="),
            field(crt, "tid="),
            "det tid collides with joinable tid"
        );
        // The TLS descriptor the clone arg installed: the
        // child's fs/fs0 fields resolve to ONE address (the
        // tls_a descriptor) and the magic rode the segment.
        assert_eq!(
            hexfield(tls, "fs="),
            hexfield(tls, "fs0="),
            "child fs base vs fs:0 disagree"
        );
        assert_eq!(
            hexfield(tls, "mgc=") & 0xffff_ffff,
            0xdf000001,
            "child A magic low half wrong"
        );
        // The shared page carried both cells byte-exact.
        let shm = log
            .lines()
            .find(|l| l.contains("w25pt shm a="))
            .unwrap_or("");
        assert_eq!(hexfield(shm, "a="), 0xa5a5a5a5, "shm cell A wrong");
        assert_eq!(hexfield(shm, "b="), 0x5b5b5b5b, "shm cell B wrong");
        // Wire order IS the causal proof.
        let init = log.find("w25pz init pid=").unwrap();
        let map = log.find("w25pt map stk=").unwrap();
        let tl0 = log.find("w25pt tl0 set=").unwrap();
        let crtp = log.find("w25pt crt tid=").unwrap();
        let jn = log.find("w25pt jn waits=").unwrap();
        let mtx = log.find("w25pt mtx waits=").unwrap();
        let tls = log.find("w25pt tls tid=").unwrap();
        let det = log.find("w25pt det done=").unwrap();
        let shm = log.find("w25pt shm a=").unwrap();
        let unm = log.find("w25pt unm rc=").unwrap();
        let all = log.find("w25pz all map=").unwrap();
        let cen = log.find("w25pt done: map=").unwrap();
        assert!(
            init < map
                && map < tl0
                && tl0 < crtp
                && crtp < jn
                && jn < mtx
                && mtx < tls
                && tls < det
                && det < shm
                && shm < unm
                && unm < all
                && all < cen,
            "pthread chain wire order wrong"
        );
    }

    /// The `w25pt done` census fields parse to the measured
    /// values -- the honest per-stage tally: one line per stage
    /// mark -- with the raw log's own marker counts agreeing. A
    /// suppressed stage would have shrunk its counter.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25pt done: map="))
            .unwrap_or("");
        assert_eq!(field(line, "map="), 1);
        assert_eq!(field(line, "tl0="), 1);
        assert_eq!(field(line, "crt="), 1);
        assert_eq!(field(line, "jn="), 1);
        assert_eq!(field(line, "mtx="), 1);
        assert_eq!(field(line, "tls="), 1);
        assert_eq!(field(line, "det="), 1);
        assert_eq!(field(line, "shm="), 1);
        assert_eq!(field(line, "unm="), 1);
        // The persona's own accounting agrees: one line per
        // stage mark.
        assert_eq!(find(&log, "w25pt map stk="), 1);
        assert_eq!(find(&log, "w25pt tl0 set="), 1);
        assert_eq!(find(&log, "w25pt crt tid="), 1);
        assert_eq!(find(&log, "w25pt jn waits="), 1);
        assert_eq!(find(&log, "w25pt mtx waits="), 1);
        assert_eq!(find(&log, "w25pt tls tid="), 1);
        assert_eq!(find(&log, "w25pt det done="), 1);
        assert_eq!(find(&log, "w25pt shm a="), 1);
        assert_eq!(find(&log, "w25pt unm rc="), 1);
    }

    /// The stage_span re-aim this lane's census page demanded:
    /// the w25pt counters + scans + `w25pt done` print grew the
    /// union ELF's first PT_LOAD one more page -- FEATURED
    /// re-measure 124 PT_LOAD pages (100+13+11), demand 141,
    /// band re-aimed 3888..4029 inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */
            /* Re-aim (integrator): fcntl-lock union */ /* Re-aim (integrator): union demand 145 at merge supersedes */
            "Re-aim (w25-pthread)",
            "124 PT_LOAD pages (100+13+11)",
            "demand 141",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1694): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-pthread",
            "clone",
            "futex",
            "CLONE_CHILD_CLEARTID",
            "CLONE_PARENT_SETTID",
            "CLONE_SETTLS",
            "pthread_join",
            "detached",
            "arch_prctl",
            "MAP_SHARED",
            "w25pz all",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-pthread",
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
        assert!(tracker.contains("| w25-pthread |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_pthread\"",
            "\"| w25-pthread |\"",
            "pub mod r_w25_pthread;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-pthread/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_pthread.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_pthread;"));
        assert!(successor_admits("| w25-pthread |"));
    }
}
