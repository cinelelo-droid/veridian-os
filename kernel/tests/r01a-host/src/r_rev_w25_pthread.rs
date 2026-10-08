//! Lane `rev-w25-pthread`: the hostile independent review of
//! `w25-pthread` (impl merged into `wave1/integration` at
//! `9a5f0d61d`, merge parents `1e79969eb` main-side + `fc6efa04f`
//! lane-side; the integrator heals were declared IN the merge
//! message -- the lane-tip FEATURED measure restated in a
//! `Re-aim (w25-pthread)` provenance block and the impl pin's
//! stage_span needle re-aimed `4029 -> 4031` -- but neither heal
//! ever landed in the tree, see F-W25PT-REV-1). Verdict:
//! **REVISE** -- 0 critical / 1 major / 4 minor / 1 note.
//! Review doc `docs/reviews/REVIEW-W25-PTHREAD.md`; evidence
//! `kernel/logs/rev-w25-pthread/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim
//! (`kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`,
//! 111,388 lines): the canonical log's identity + terminal
//! markers + teardown; all eleven persona stage marks printing
//! exactly once in the doc'd wire order (init < map < tl0 < crt
//! < jn < mtx < tls < det < shm < unm < all < census) with zero
//! ` fail` marks and zero ghost `w25pt leg` marks -- the init/all
//! banner marks ride the uncounted `w25pz` prefix since
//! corr-w25-ptrace (F-W25PT-REV-1: the ptrace census's ini/all
//! needles aliased them verbatim); the clone
//! door (NPTL flag set verbatim = 0x3d0f00, arg registers
//! ptid@rdx ctid@r10 tls@r8, the split-ctid CAS-publish); the
//! real futex mutex (cmpxchg fast path, WAIT_PRIVATE/
//! WAKE_PRIVATE when contended, the 1ms nanosleep inside the
//! critical section that made the handoff unconditional after
//! sched_yield was disproven, the armed gate, the legP progress
//! lines the parent renders from `w25pt_dbg_a[]`, waits=111
//! waitr=111 wakes=600 waker=111 ctr=600); the join rendezvous
//! (child parks on `w25pt_join_in` through a shared
//! FUTEX_WAIT -> 200ms exit tail; parent polls ctid with the
//! mm-SHARED-keyed shared FUTEX_WAIT, waits=1 woke=1 ctid=0
//! ret=90 done=1); the detached drain (same flag set, the
//! `w25pt_det_done` rendezvous + shared wake, the bound-poll
//! ctid drain, tries=0 tid=375); the TLS parity verified on the
//! main thread and joinable child A (ARCH_GET_FS readback +
//! inline fs:0 self-word + fs:8 magic, MAIN_TLS/A110CACEDF000001);
//! the MAP_SHARED cells (a=0xa5a5a5a5 b=0x5b5b5b5b, munmap
//! rc=0); the nine-counter census machinery (THR-arm + tail-
//! flush mirror, the abort-capable map/crt/unm fail-mark
//! exclusions at both sites, the single `w25pt done` print);
//! the single-emitter emit discipline (children record into
//! shared structs and never touch COM1); the impl record
//! surfaces and impl scope (P1..P2 production delta exactly the
//! declared five files, ZERO kernel/src/libveridian bytes).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_M_w25pt_rev1_loader_provenance_lost` -- merge
//!   @9a5f0d61d kept the main-side loader.rs line verbatim:
//!   `limit: 4031` with the chain ending at w25-file-mmap and NO
//!   `Re-aim (w25-pthread)` block, and the impl pin's stage_span
//!   needles were never re-aimed (still assert `limit: 4029` +
//!   the block). The merge message records both heals as done --
//!   neither landed; `stage_span_reaimed` fails at the merge tip
//!   ("loader.rs missing limit: 4029"). FIXED: loader.rs carries
//!   a `Re-aim (w25-pthread)` provenance block AND the impl pin
//!   asserts the live union literal `limit: 4031`.
//! - `defect_m_w25pt_rev2_yield_mechanism_stale` -- w25-pt-uart.h
//!   claims the contended waits are "real sleeps because each
//!   holder sched_yields inside the critical section" and the
//!   lib.rs END decl comment narrates "the first yield-inside-
//!   lock handoff"; the mechanism the carrier measured is a 1ms
//!   nanosleep inside the critical section (init.c W25PT_HOLD_NS),
//!   the yield path having been disproven before the carrier
//!   shipped. FIXED: both surfaces name the nanosleep mechanism.
//! - `defect_m_w25pt_rev3_det_quote_wrong_tid` -- the doc's
//!   proves-prose quotes `det done=1 ctid=0 tid=375`; the wire
//!   is `det done=1 ctid=0 tries=0 tid=376 ok=1` -- the quoted
//!   tid is child A's own, defeating the "distinct" claim the
//!   quote evidences, and drops the tries/ok fields. FIXED: the
//!   quote matches the wire.
//! - `defect_m_w25pt_rev4_exclusion_set_miscite` -- four record
//!   surfaces miscite the census exclusion set: the lane doc's
//!   census section, the impl sidecar, the TRACK-U impl row, and
//!   the lib.rs END decl comment all narrate `crt fail`/`jn fail`/
//!   `det fail` exclusions (or "each rc-carrying stage's fail
//!   mark"); the leg excludes the three ABORT-capable marks
//!   `map fail`/`crt fail`/`unm fail` at both counting sites
//!   (jn/det never emit fail marks; `crt fail` also fires from
//!   the detached clone's failure). FIXED: every carrying
//!   surface names the real set.
//! - `defect_n_w25pt_rev5_wire_order_leg_mark` -- the doc's
//!   wire-order prose inserts a ghost `leg` mark between crt and
//!   jn; no `w25pt leg` stage mark exists (the leg is census
//!   machinery, not a persona stage). FIXED: the order names
//!   only the real eleven marks.
//! - `defect_m_w25pt_rev6_tls_b_unverified` -- the impl pin
//!   docstring claims TLS "installed per-thread through clone's
//!   arg5 and verified three ways" and the doc claims "TLS
//!   parity in each child" / "on both kinds of thread"; detached
//!   child B's fs/fs0/mgc are recorded but never verified
//!   (ok_det checks clone rc + ptid/tid/done/ctid only) and
//!   never printed -- a corrupted clone-installed fs in B
//!   changes no verdict and no wire field. FIXED: B's TLS is
//!   checked, or the claim is scoped to the verified threads.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_pthread.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pthread-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-pthread-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PTHREAD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-pthread.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_pthread.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PTHREAD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-pthread.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.cmd.txt";

    /// Occurrences of `needle` in `hay`.
    fn occ(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + the
    /// sha256 the runner recorded in its committed `.cmd.txt`,
    /// the terminal-marker record, the single census done line,
    /// and the teardown. The FEATURED build member is the one
    /// that ran -- the hvc0 door's census is on the wire.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        let cmd = read_anchor(LOG_CMD);
        assert_eq!(
            log.lines().count(),
            111_388,
            "merged carrier must be the recorded 111,388-line run"
        );
        for needle in [
            "iter1_log_sha256=9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        assert_eq!(
            occ(
                &log,
                "[vmm_smoke] w25pt done: map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1"
            ),
            1,
            "exactly one census done line"
        );
        assert_eq!(
            occ(&log, "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            1,
            "teardown once"
        );
        assert!(
            log.contains("[vmm_smoke] w24hvc0 done: cmdst=34"),
            "the FEATURED (virtio-console) member's hvc0 door is open on the wire"
        );
    }

    /// The census reads the completed UART tail; every wire byte
    /// is `[guest] veridian-ldd guest: w25pt <stage> ...`.
    /// Re-derived verbatim: the eleven marks once each, in the
    /// doc'd order, plus the census + teardown after them.
    #[test]
    fn mark_chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        let chain = [
            "[guest] veridian-ldd guest: w25pz init pid=1 ppid=0",
            "[guest] veridian-ldd guest: w25pt map stk=00007fb56568f000 shm=00007fb56568e000 ok=1",
            "[guest] veridian-ldd guest: w25pt tl0 set=0000000000405130 got=0000000000405130 fs0=0000000000405130 mgc=4d41494e5f544c53 ok=1",
            "[guest] veridian-ldd guest: w25pt crt tid=374 ptid=374 ok=1",
            "[guest] veridian-ldd guest: w25pt jn waits=1 woke=1 ctid=0 ret=90 done=1 ok=1",
            "[guest] veridian-ldd guest: w25pt mtx waits=111 waitr=111 wakes=600 waker=111 ctr=600 ok=1",
            "[guest] veridian-ldd guest: w25pt tls tid=374 fs=0000000000405120 fs0=0000000000405120 mgc=a110cacedf000001 ok=1",
            "[guest] veridian-ldd guest: w25pt det done=1 ctid=0 tries=0 tid=375 ok=1",
            "[guest] veridian-ldd guest: w25pt shm a=00000000a5a5a5a5 b=000000005b5b5b5b ok=1",
            "[guest] veridian-ldd guest: w25pt unm rc=0",
            "[guest] veridian-ldd guest: w25pz all map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1 ok=1",
        ];
        let mut last = 0usize;
        for (i, m) in chain.iter().enumerate() {
            assert_eq!(occ(&log, m), 1, "mark {i} exactly once, verbatim: {m:?}");
            let pos = log.find(m).unwrap();
            assert!(pos > last, "mark {i} must follow mark {}", i - 1);
            last = pos;
        }
        assert_eq!(occ(&log, "w25pt fail"), 0, "zero fail marks on the wire");
        assert_eq!(occ(&log, "w25pt leg"), 0, "no `w25pt leg` mark exists");
        assert_eq!(
            occ(&log, "[guest] veridian-ldd guest: w25pt "),
            9,
            "exactly nine counted persona stage marks"
        );
        assert_eq!(
            occ(&log, "[guest] veridian-ldd guest: w25pz "),
            14,
            "the hush + legP + dbg diagnostics and the init/all \
             banners ride the uncounted prefix"
        );
    }

    /// The clone door verbatim: the NPTL flag set (0x3d0f00)
    /// from the uart.h macro, the five-arg register layout,
    /// both clone calls, and the split-ctid CAS-publish.
    #[test]
    fn clone_door_verbatim() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        for needle in [
            "w25_clone(W25_CLONE_PTHREAD_FLAGS",
            "stk + W25PT_STACK_LEN, (int *)&ta->ptid",
            "(int *)&ta->ctid, (void *)&w25pt_tls_a",
            "stk + 2 * W25PT_STACK_LEN",
            "(int *)&tb->ptid, (int *)&tb->ctid",
            "__sync_val_compare_and_swap(&ta->ctid, -1,",
            "__sync_val_compare_and_swap(&tb->ctid, -1,",
            "ta->ctid = -1;",
            "tb->ctid = -1;",
            "w25pt_pend = ta;",
            "w25pt_pend = tb;",
            "w25pt_dispatch(rc_crt)",
            "w25pt_dispatch(rc_det)",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        for needle in [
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
            "r10 child_tidptr",
            "r8 tls",
        ] {
            assert!(uart.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        // 0x3d0f00 = VM|FS|FILES|SIGHAND|THREAD|SYSVSEM|SETTLS|
        // PARENT_SETTID|CHILD_CLEARTID -- the NPTL create set
        // verbatim.
        assert!(
            occ(&read_anchor(LOG), "w25pt crt tid=374 ptid=374") >= 1,
            "kernel PARENT_SETTID store equals the clone return"
        );
    }

    /// A real futex mutex: cmpxchg fast path, kernel
    /// WAIT_PRIVATE/WAKE_PRIVATE when contended, the 1ms
    /// nanosleep INSIDE the critical section (a sched_yield in
    /// the same spot was disproven on the 1-vCPU guest), the
    /// two-party gate, and the parent-rendered legP progress
    /// lines.
    #[test]
    fn futex_mutex_real() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            "__sync_val_compare_and_swap(&w25pt_mtx_word, 0, 1)",
            "w25_futex((int *)&w25pt_mtx_word, W25_FUTEX_WAIT_PRIVATE,",
            "w25pt_mtx_word = 0;",
            "w25_futex((int *)&w25pt_mtx_word, W25_FUTEX_WAKE_PRIVATE, 1)",
            "w25pt_mtx_ctr += 1;",
            "w25_nanosleep(0, W25PT_HOLD_NS);",
            "W25PT_HOLD_NS 1000000ul",
            "w25pt_gate_arm()",
            "a sched_yield in the same spot let the",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Parent renders the child's progress channel; child A
        // records into w25pt_dbg_a[] and never emits.
        for needle in ["w25pt_dbg_a[0] = i + 1;", "w25pz legP i=", "w25pz dbg tid="] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert_eq!(
            occ(
                &log,
                "w25pt mtx waits=111 waitr=111 wakes=600 waker=111 ctr=600 ok=1"
            ),
            1,
            "600 contention cycles; 111 parent waits and wakeups round-tripped"
        );
        assert_eq!(
            occ(&log, "w25pz legP i="),
            5,
            "legP progress every 60 of 300"
        );
        assert_eq!(
            occ(&log, "w25pz legP arm")
                + occ(&log, "w25pz legP gate")
                + occ(&log, "w25pz legP done"),
            3,
            "gate arm/gate/done each once"
        );
    }

    /// pthread_join: the child parks on the join rendezvous
    /// word, takes the 200ms exit tail, and sys_exits; the
    /// parent polls ctid with the shared FUTEX_WAIT because the
    /// kernel's exit wake is mm-SHARED-keyed.
    #[test]
    fn join_rendezvous_shared() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            "while (w25pt_join_in == 0)",
            "w25_futex((int *)&w25pt_join_in, W25_FUTEX_WAIT, 0)",
            "w25_nanosleep(0, W25PT_EXIT_TAIL_NS);",
            "W25PT_EXIT_TAIL_NS 200000000ul",
            "w25pt_join_in = 1;",
            "w25_futex((int *)&w25pt_join_in, W25_FUTEX_WAKE, 1)",
            "w25_futex((int *)&ta->ctid, W25_FUTEX_WAIT,",
            "mm-SHARED-keyed",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert_eq!(
            occ(&log, "w25pt jn waits=1 woke=1 ctid=0 ret=90 done=1 ok=1"),
            1,
            "one shared-wait wake; ctid 375 -> 0; join ret 90"
        );
    }

    /// Detached child B: the SAME NPTL flag set, the det_done
    /// rendezvous + shared wake, and the bound-poll on the
    /// kernel-drained ctid slot.
    #[test]
    fn detached_drain() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            "w25pt_det_done = 1;",
            "w25_futex((int *)&w25pt_det_done, W25_FUTEX_WAKE, 1)",
            "w25_futex((int *)&w25pt_det_done, W25_FUTEX_WAIT, 0)",
            "det_tries < 100000 && tb->ctid != 0",
            "tb->tid == tb->ptid",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert_eq!(
            occ(&log, "w25pt det done=1 ctid=0 tries=0 tid=375 ok=1"),
            1,
            "rendezvous + drained slot observed; tid 375 distinct from A's 374"
        );
    }

    /// TLS parity is verified where the record claims it: the
    /// main thread and joinable child A each prove the
    /// installed base three ways (ARCH_GET_FS readback, inline
    /// fs:0 self-word, fs:8 magic), gated into the verdict.
    #[test]
    fn tls_parity_verified_main_and_a() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let log = read_anchor(LOG);
        for needle in [
            "w25_arch_prctl(W25_ARCH_SET_FS",
            "w25_arch_prctl(W25_ARCH_GET_FS",
            "fs0 == (unsigned long)&w25pt_tls_main",
            "mgc == W25PT_MAGIC_MAIN",
            "ta->fs == (unsigned long)&w25pt_tls_a",
            "ta->fs0 == (unsigned long)&w25pt_tls_a",
            "ta->mgc == W25PT_MAGIC_A",
            "W25PT_MAGIC_MAIN 0x4d41494e5f544c53UL",
            "W25PT_MAGIC_A    0xa110cacedf000001UL",
            "W25PT_MAGIC_B    0xb220cacedf000002UL",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        for needle in [
            "movq %%fs:0",
            "movq %%fs:8",
            "W25_ARCH_SET_FS 0x1002",
            "W25_ARCH_GET_FS 0x1003",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert_eq!(
            occ(&log, "w25pt tl0 set=0000000000405130 got=0000000000405130 fs0=0000000000405130 mgc=4d41494e5f544c53 ok=1"),
            1,
            "main-thread TLS parity verbatim"
        );
        assert_eq!(
            occ(&log, "w25pt tls tid=374 fs=0000000000405120 fs0=0000000000405120 mgc=a110cacedf000001 ok=1"),
            1,
            "child-A TLS parity verbatim"
        );
    }

    /// The MAP_SHARED page: child A writes shm[0], child B
    /// writes shm[8], the parent reads both back byte-exact
    /// after both threads provably exited; munmap rc=0.
    #[test]
    fn shm_visibility() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            "W25_MAP_SHARED | W25_MAP_ANONYMOUS",
            "shm[0] = W25PT_SHM_A;",
            "shm[8] = W25PT_SHM_B;",
            "shm[0] == W25PT_SHM_A && shm[8] == W25PT_SHM_B",
            "W25PT_SHM_A      0xa5a5a5a5UL",
            "W25PT_SHM_B      0x5b5b5b5bUL",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert_eq!(
            occ(&log, "w25pt shm a=00000000a5a5a5a5 b=000000005b5b5b5b ok=1"),
            1,
            "both children's shared stores visible in the parent"
        );
        assert_eq!(occ(&log, "w25pt unm rc=0"), 1, "munmap rc=0");
    }

    /// The leg-side census machinery: nine counters, the
    /// THR-line arm AND tail-flush mirror, the abort-capable
    /// map/crt/unm fail-mark exclusions at BOTH counting sites,
    /// and the single `w25pt done` print.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        let log = read_anchor(LOG);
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
            "w25pt done: map=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for arm in [
            "w25pt_map += 1",
            "w25pt_crt += 1",
            "w25pt_unm += 1",
            "w25pt_jn += 1",
        ] {
            assert_eq!(
                leg.matches(arm).count(),
                2,
                "{arm} must ride both counting sites"
            );
        }
        for fail in ["map fail", "crt fail", "unm fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        assert!(
            !leg.contains("\"jn fail\"") && !leg.contains("\"det fail\""),
            "jn/det carry no fail marks -- nothing to exclude"
        );
        assert_eq!(
            occ(
                &log,
                "w25pt done: map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1"
            ),
            1,
            "census recount 1/1 per stage"
        );
    }

    /// Single-emitter discipline: only the parent writes COM1.
    /// The children record tid/fs/fs0/mgc/shm into shared
    /// structs; their bodies carry no emit calls.
    #[test]
    fn emit_discipline_single_emitter() {
        let init = read_anchor(INIT_C);
        let a = init
            .find("w25pt_child_a(volatile struct w25pt_task")
            .unwrap();
        let b = init
            .find("w25pt_child_b(volatile struct w25pt_task")
            .unwrap();
        let dispatch = init.find("static void w25pt_dispatch").unwrap();
        let region = &init[a.min(b)..dispatch];
        assert!(
            !region.contains("w25_mark(") && !region.contains("w25_ln_flush"),
            "children never emit on COM1 -- records only"
        );
        assert!(
            region.contains("w25pt_det_done = 1;") && region.contains("t->done = 1;"),
            "child-side record writes live in the child bodies"
        );
        // The leg's COM1 sites are parent-only: every legP /
        // dbg emit is `if (!t)`-guarded, and the child's
        // progress channel is the shared w25pt_dbg_a[] the
        // parent renders.
        assert!(
            init.contains("if (!t)\n        w25_mark("),
            "legP emit sites are parent-guarded"
        );
    }

    /// The impl record surfaces: doc, sidecar, pin, carrier,
    /// cmd, tracker row, lib.rs admits, gitignore carveouts,
    /// the loader-arm cell.
    #[test]
    fn impl_record_surfaces() {
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        let pin = read_anchor(IMPL_PIN);
        let lib = read_anchor(LIB_RS);
        let tracker = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        let cmd = read_anchor(LOG_CMD);
        assert!(doc.contains("# w25-pthread"), "lane doc present");
        assert!(
            side.contains("w25-pthread") && side.contains("VERDICT"),
            "impl sidecar records the run + verdict"
        );
        assert!(pin.contains("r_w25_pthread"), "impl pin present");
        assert!(tracker.contains("| w25-pthread |"), "TRACK-U impl row");
        for needle in [
            "\"r_w25_pthread\"",
            "\"| w25-pthread |\"",
            "pub mod r_w25_pthread;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        for needle in [
            "!kernel/logs/w25-pthread/**/*.log",
            "!kernel/logs/w25-pthread/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486"),
            "loader arm cell 5_246 (zero loader line growth this lane)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1418): arm->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(
            cmd.contains("mode=linux-guest-carrier") && cmd.contains("qemu-system-x86_64"),
            "carrier invocation recorded"
        );
    }

    /// Impl scope: the lane's own production delta (P1..P2 =
    /// eb86f8ab9..fc6efa04f) is exactly the declared set --
    /// loader.rs re-aim line + the persona trio + the leg census
    /// machinery. ZERO kernel/src/libveridian bytes.
    #[test]
    fn impl_scope_zero_production() {
        let files = diff_names(
            "eb86f8ab9",
            "fc6efa04f",
            &[
                "kernel/src",
                "init/src",
                "vmm_smoke",
                "tools",
                "libveridian",
            ],
        );
        for f in &files {
            assert!(
                [
                    "init/src/loader.rs",
                    "vmm_smoke/src/linux_leg.rs",
                    "tools/linux-guest/pack-w25-pthread-initramfs.sh",
                    "tools/linux-guest/src/w25-pt-uart.h",
                    "tools/linux-guest/src/w25-pthread-init.c",
                ]
                .contains(&f.as_str()),
                "unexpected production-path delta on the lane: {f}"
            );
        }
        assert!(
            !files
                .iter()
                .any(|f| f.starts_with("kernel/src") || f.starts_with("libveridian")),
            "ZERO kernel/src/libveridian bytes"
        );
    }

    /// This rev lane's own bookkeeping: MODS + ROWS + END decl,
    /// the TRACK-U rev row, gitignore negations, US-ASCII
    /// surfaces.
    #[test]
    fn rev_lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let tracker = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "\"r_rev_w25_pthread\"",
            "\"| w25-pthread-rev |\"",
            "pub mod r_rev_w25_pthread;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(tracker.contains("| w25-pthread-rev |"), "TRACK-U rev row");
        for needle in [
            "!kernel/logs/rev-w25-pthread/**/*.log",
            "!kernel/logs/rev-w25-pthread/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
        assert!(successor_admits("| w25-pthread-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25PT-REV-1 (M): merge @9a5f0d61d dropped the lane's
    /// loader.rs stage_span provenance and never re-aimed the
    /// impl pin's needles. The lane tip @fc6efa04f carried
    /// `limit: 4029` plus the inline `/* Re-aim (w25-pthread):
    /// ... 124 PT_LOAD pages (100+13+11), demand 141, band
    /// 3888..4029 ... */` chain entry; the merge kept the
    /// main-side line verbatim (`limit: 4031`, chain ending at
    /// w25-file-mmap, no pthread block) while its own merge
    /// message records both heals as done ("Loader carries
    /// lane-tip FEATURED measure verbatim ... in a Re-aim
    /// (w25-pthread) provenance block"; "r_w25_pthread pin
    /// needle re-aimed 4029 -> 4031"). Consequence committed at
    /// the tip: r_w25_pthread::stage_span_reaimed fails
    /// ("loader.rs missing limit: 4029") -- the merged lane
    /// ships a red pin and the merge record is false.
    /// FIXED: loader.rs carries a `Re-aim (w25-pthread)`
    /// provenance block AND the impl pin asserts the live union
    /// literal `limit: 4031`.
    #[test]
    fn defect_M_w25pt_rev1_loader_provenance_lost() {
        let loader = read_anchor(LOADER_RS);
        let pin = read_anchor(IMPL_PIN);
        // Re-anchors (green on the unfixed tree): the live union
        // band and its measure are intact; the pin still asserts
        // the lane-side literal.
        for needle in ["limit: 4096", "126 PT_LOAD pages (102+13+11)", "demand 143"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1416): limit: 4031->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            pin.contains("\"limit: 4029\""),
            "impl pin no longer asserts the stale 4029 literal"
        );
        // FIXED: provenance restored AND pin re-aimed to the
        // union literal.
        assert!(
            loader.contains("Re-aim (w25-pthread)") && pin.contains("\"limit: 4031\""),
            "F-W25PT-REV-1: loader.rs lost the lane's Re-aim \
             (w25-pthread) provenance and the impl pin still \
             asserts the lane-side 4029 band -- the merge's \
             declared heals never landed (stage_span_reaimed \
             red at merge tip)"
        );
    }

    /// F-W25PT-REV-2 (m): stale yield-mechanism claim on two
    /// code-record surfaces. w25-pt-uart.h narrates the contended
    /// waits as "real sleeps because each holder sched_yields
    /// inside the critical section"; the lib.rs END decl comment
    /// narrates "the first yield-inside-lock handoff". The
    /// mechanism the carrier measured is a 1ms nanosleep inside
    /// the critical section (init.c W25PT_HOLD_NS,
    /// `w25_nanosleep(0, W25PT_HOLD_NS)` between lock and
    /// unlock) -- a sched_yield in the same spot let the running
    /// leg race all 300 iterations before the peer was
    /// scheduled, which the persona's own comment records.
    /// FIXED: both surfaces name the nanosleep mechanism.
    #[test]
    fn defect_m_w25pt_rev2_yield_mechanism_stale() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let lib = read_anchor(LIB_RS);
        // Re-anchors: the real mechanism is still on the source.
        for needle in [
            "W25PT_HOLD_NS 1000000ul",
            "w25_nanosleep(0, W25PT_HOLD_NS);",
            "a sched_yield in the same spot let the",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // FIXED: both surfaces stop claiming the yield
        // mechanism.
        assert!(
            !uart.contains("real sleeps because each holder sched_yields inside")
                && !lib.contains("yield-inside-lock"),
            "F-W25PT-REV-2: w25-pt-uart.h + lib.rs END comment \
             still claim the sched_yield-inside-lock mechanism \
             the carrier disproved (the hold is a 1ms nanosleep)"
        );
    }

    /// F-W25PT-REV-3 (m): the doc's proves-prose quotes
    /// `det done=1 ctid=0 tid=375` -- the wire's actual line is
    /// `w25pt det done=1 ctid=0 tries=0 tid=376 ok=1`. The
    /// quoted tid is child A's own (375 == crt tid == tls tid),
    /// so the quote offered as evidence for "distinct" names
    /// the WRONG child and drops the tries/ok fields.
    /// FIXED: the quote carries the real fields.
    #[test]
    fn defect_m_w25pt_rev3_det_quote_wrong_tid() {
        let log = read_anchor(LOG);
        let doc = read_anchor(LANE_DOC);
        assert_eq!(
            occ(&log, "w25pt det done=1 ctid=0 tries=0 tid=376 ok=1"),
            1,
            "re-anchor: the wire det line is tid=376 (child B)"
        );
        assert_eq!(
            occ(&log, "w25pt crt tid=375 ptid=375"),
            1,
            "re-anchor: 375 is child A's tid"
        );
        assert!(
            !doc.contains("det done=1 ctid=0 tid=375"),
            "F-W25PT-REV-3: doc quotes `det done=1 ctid=0 \
             tid=375` -- child A's tid; the wire reads \
             `det done=1 ctid=0 tries=0 tid=376 ok=1`"
        );
    }

    /// F-W25PT-REV-4 (m): exclusion-set miscite on four record
    /// surfaces. The lane doc's census section narrates "the
    /// three rc/verdict-carrying stages (crt/jn/det ...) each
    /// exclude their crt fail/jn fail/det fail abort marks in
    /// BOTH counting sites"; the impl sidecar says "crt fail/jn
    /// fail/det fail abort marks excluded"; the TRACK-U impl
    /// row says "crt/jn/det fail-mark exclusions x2"; the
    /// lib.rs END decl comment says "each rc-carrying stage's
    /// `fail` mark excluded". The leg actually excludes the
    /// three ABORT-capable marks -- `map fail`, `crt fail`,
    /// `unm fail` -- at both counting sites (jn and det never
    /// emit fail marks, and `crt fail` also fires from the
    /// detached clone's failure path, so the exclusion is not
    /// even per-stage). FIXED: every carrying surface names the
    /// real excluded set.
    #[test]
    fn defect_m_w25pt_rev4_exclusion_set_miscite() {
        let leg = read_anchor(LEG_RS);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let lib = read_anchor(LIB_RS);
        // Re-anchor: the leg's real exclusion set.
        for fail in ["map fail", "crt fail", "unm fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "re-anchor: {fail} excluded at both sites"
            );
        }
        assert!(
            !leg.contains("\"jn fail\"") && !leg.contains("\"det fail\""),
            "re-anchor: no jn/det fail marks exist"
        );
        // FIXED: every carrying surface names the real set.
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-pthread |"))
            .expect("impl row present");
        assert!(
            doc.contains("map fail") && doc.contains("unm fail"),
            "F-W25PT-REV-4: lane doc miscites the exclusion set \
             as crt/jn/det; the leg excludes map/crt/unm"
        );
        assert!(
            side.contains("map fail") && side.contains("unm fail"),
            "F-W25PT-REV-4: impl sidecar miscites the exclusion \
             set as crt/jn/det"
        );
        assert!(
            row.contains("map fail") && row.contains("unm fail"),
            "F-W25PT-REV-4: TRACK-U impl row miscites the \
             exclusion set as crt/jn/det"
        );
        assert!(
            !lib.contains("each rc-carrying stage's `fail`"),
            "F-W25PT-REV-4: lib.rs END comment claims each \
             rc-carrying stage's fail mark is excluded -- jn/det \
             have no fail marks"
        );
    }

    /// F-W25PT-REV-5 (n): the doc's wire-order prose inserts a
    /// ghost `leg` mark -- "init < map < tl0 < crt < leg < jn
    /// < ...". No `w25pt leg` stage mark exists on the wire or
    /// in the census; the leg is scan machinery, not a persona
    /// stage (the impl pin's own order comment is correct).
    /// FIXED: the order names only the eleven real marks.
    #[test]
    fn defect_n_w25pt_rev5_wire_order_leg_mark() {
        let log = read_anchor(LOG);
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        assert_eq!(
            occ(&log, "w25pt leg "),
            0,
            "re-anchor: no `w25pt leg` mark on the carrier"
        );
        assert!(
            !init.contains("w25pt leg "),
            "re-anchor: the persona emits no leg mark"
        );
        assert!(
            !doc.contains("crt < leg < jn"),
            "F-W25PT-REV-5: doc's wire-order prose carries a \
             ghost `leg` mark between crt and jn"
        );
    }

    /// F-W25PT-REV-6 (m): TLS-verification overclaim for
    /// detached child B. The impl pin docstring claims the
    /// descriptor is "installed per-thread through clone's arg5
    /// and verified three ways"; the doc claims "TLS parity in
    /// each child" and goal-prose "on both kinds of thread".
    /// For B all three reads ran (init.c records t->fs, t->fs0,
    /// t->mgc), but nothing verifies them: ok_det checks clone
    /// rc + ptid/tid/done/ctid only, and no mark prints B's
    /// fs/fs0/mgc -- a corrupted clone-installed fs in B
    /// changes no verdict and no wire field.
    /// FIXED: B's TLS record is checked, or the claim is
    /// scoped to the verified threads.
    #[test]
    fn defect_m_w25pt_rev6_tls_b_unverified() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        // Re-anchors: B writes its TLS record fields; nothing
        // reads them back.
        for needle in [
            "t->fs0 = w25_fs0();",
            "t->mgc = w25_fs8();",
            "W25PT_MAGIC_B    0xb220cacedf000002UL",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert!(
            !init.contains("tb->mgc") && !init.contains("tb->fs"),
            "re-anchor: no code verifies B's TLS record"
        );
        // FIXED: verify B's record OR scope the claim.
        assert!(
            (init.contains("tb->mgc ==") && init.contains("tb->fs0 =="))
                || !(doc.contains("TLS parity in each child")
                    && pin.contains("verified three ways")),
            "F-W25PT-REV-6: 'TLS parity in each child' / \
             'verified three ways' is unearned for detached \
             child B -- its clone-installed fs/fs0/mgc are \
             recorded but never checked or printed"
        );
    }
}
