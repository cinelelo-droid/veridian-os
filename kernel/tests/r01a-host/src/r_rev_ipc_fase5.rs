//! Review lane `rev-ipc-fase5` — hostile independent review pins for
//! lane `ipc-fase5-absolute-deadline` @`2769cf23d` (PR #161 — IPC
//! Fase 5 of the evolution program: `R15` redefined clean to an
//! absolute µs instant on the scheduler's published monotonic clock
//! `TelemetryData.sched_now_us` — the BSP `local_ticks` face,
//! RO-published on the n page, idle-heartbeat 1 ms; `0` = forever
//! unchanged; `deadline ≤ sched_now_us` at arm time = immediate
//! `SYS_ERR_IPC_TIMEOUT` via the `IPC_TIMEOUT_LAPSED` leg; the
//! `deadline_remaining` conversion arms TimerEvents in the owning
//! core's `local_ticks` domain; `SYS_CALL`'s R15 binds the whole
//! call; NB doors never consult R15; `SYS_WAIT` refuses `r15 != 0`
//! loudly; review doc `docs/reviews/REVIEW_IPC_FASE5.md`). Read-only
//! on production files and on the lane's own files: every committed
//! claim was re-derived first-hand at the review head
//! (`feat/ipc-fase5` tip fused with `wave1/integration`, merge-base
//! `eca571290`) — the `rev_*` legs re-read the shipped shapes and
//! the defect pins assert the FIXED shape against this tree.
//!
//! Verdict REVISE — 1c/1M/0m/2n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC5-REV-1 (c): the published-clock read address is wrong.
//!   `TelemetryData` (repr(C), all-AtomicU64) lays out
//!   context_switches@0, syscall_count@8, page_faults@16,
//!   cpu_ticks@24, context_switches_cores[4]@32..64, online_cpus@64,
//!   **`sched_now_us`@72 (0x48)**, size 80 — verified by
//!   `offset_of!` against the real struct. Every userland reader —
//!   `libveridian::syscalls::sched_now_us` (:104, the
//!   `ipc_deadline_after` base), `ipc_copyout/src/main.rs`:99,
//!   `ipc_timeout/src/main.rs`:42 — reads `0x7FFF_FF00_0056`, byte
//!   0x56 = **86**, unaligned and past the 80-byte struct into
//!   never-written frame tail. Docs claim "offset 56" (ADR :71,
//!   lane doc :14, decision :41, manifest §13 :1728) — even
//!   decimal-56 lands inside `context_switches_cores[3]`. Userland
//!   `sched_now_us()` returns stale tail bytes → `ipc_deadline_after`
//!   returns `garbage + budget` ≈ the raw budget → the relative
//!   semantics the redefinition exists to remove leak back onto the
//!   wire → `budget ≪ now` → every bounded wait lapses instantly as
//!   SYS_ERR_IPC_TIMEOUT (or, on tail ≥ now, never fires). The lane's
//!   own pin asserts `0x7FFF_FF00_0056u64` verbatim — it pinned the
//!   wrong literal. The contract never names the numeric address —
//!   that is the propagation channel.
//! - F-IPC5-REV-2 (M): the LAPSED arm bail never reverts the
//!   parked-state stamp. `ep.send`/`ep.receive`'s Blocked outcome
//!   writes `entry.tcb.state = BlockedOn{Send,Receive}` (endpoint.rs
//!   :1266/:1296) + queue links + `blocked_on` BEFORE
//!   `arm_ipc_timeout_from_frame` runs; the lapsed bail
//!   `ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT` skips
//!   `block_current`, and `take_ipc_timeout`'s consume (scheduler.rs
//!   :2900) purges flags + queue links + `blocked_on` (via
//!   `remove_thread_from_ipc_queues` :2934) but not `state`. The
//!   caller returns to userland still marked blocked; at the next
//!   `reschedule_current_inner` the `state == Running` re-enqueue
//!   gate (:2011) refuses it — the thread is silently descheduled
//!   with no waiter record to ever wake it. Same bail shape
//!   pre-existed on the timer-queue-full REFUSED leg; Fase 5 makes
//!   it reachable on every `deadline ≤ now` call — the advertised
//!   first-class path. (Feature-gated sub-residue: the delivered
//!   CALL's `pi_donated_to` edge under `pi-inheritance` survives the
//!   consume too.)
//! - F-IPC5-REV-3 (n): the three sibling review pins shell
//!   `Command::new("git") diff <sha>..<sha>`
//!   (`r_rev_w1_dma_unmap_tcg.rs`:241, `r_rev_w1_linux_guest_kvm.rs`
//!   :240, `r_rev_w3_linux_guest_r2.rs`:434) — verified
//!   SHA-dependent (objects present in a full clone, absent in CI
//!   checkouts → the sidecar's red class is honest) — but the
//!   guarded merge-fidelity property is pinnable from tree content
//!   without git objects.
//! - F-IPC5-REV-4 (n): lane doc + TRACK-U say "11 testes"/"11
//!   tests"; `r_ipc_fase5.rs` carries 13 `#[test]`s.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::timer_rearm::{deadline_remaining, IDLE_CLOCK_HEARTBEAT_US};
    use veridian_shared::syscall_abi::{is_lapse_word, SYS_ERR_IPC_TIMEOUT};

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TIMER_REARM: &str = "kernel/src/sched/timer_rearm.rs";
    const TELEMETRY: &str = "kernel/src/syscall/telemetry.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";
    const LOOM: &str = "kernel/tests/ipc-model/src/loom_model.rs";
    const KANI: &str = "kernel/tests/ipc-model/src/kani_proofs.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase5.rs";
    const LANEDOC: &str = "docs/tracku/IPC_FASE5.md";
    const ADR: &str = "docs/adr/IPC-FASE5.md";
    const DECISION: &str = "docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const USERLAND_RT: &str = "userland_rt/src/lib.rs";
    const IPC_COPYOUT: &str = "ipc_copyout/src/main.rs";
    const IPC_TIMEOUT: &str = "ipc_timeout/src/main.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_DELEGATION: &str = "init/src/pm_delegation.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const VIRTIO_BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const PAYLOADS: &[&str] = &[
        "bootcheck/src/payload_registry.rs",
        "bootcheck/src/payload_echo.rs",
        "bootcheck/src/payload_console.rs",
        "bootcheck/src/payload_shmem.rs",
        "bootcheck/src/payload_shell.rs",
    ];
    const REV_DMA: &str = "kernel/tests/r01a-host/src/r_rev_w1_dma_unmap_tcg.rs";
    const REV_KVM: &str = "kernel/tests/r01a-host/src/r_rev_w1_linux_guest_kvm.rs";
    const REV_R2: &str = "kernel/tests/r01a-host/src/r_rev_w3_linux_guest_r2.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase5.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE5.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` from `start_marker` to `end_marker` (or the next
    /// `#[test]`/`fn` when `end_marker` is empty).
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
    }

    // ── F-IPC5-REV-1 (c): the published-clock address is wrong ─────
    // Fixed shape: every userland reader reads `0x7FFF_FF00_0048`
    // (byte 72 — `sched_now_us`'s real offset in the 80-byte
    // `TelemetryData`), no surface carries `0x7FFF_FF00_0056` or
    // "offset 56", and the ABI contract names the numeric address.
    // Expected-red: all three readers carry `0x..._0056` (byte 86 —
    // unaligned, past the struct tail), ADR/decision/manifest claim
    // "offset 56", the contract names no address at all.
    #[test]
    fn defect_c_ipc5_rev1_published_clock_address_must_be_0x48() {
        for path in [LIBVERIDIAN, IPC_COPYOUT, IPC_TIMEOUT] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("0x7FFF_FF00_0056"),
                "F-IPC5-REV-1: {path} still reads 0x7FFF_FF00_0056 — byte \
                 86 is past the 80-byte TelemetryData; sched_now_us sits \
                 at byte 72 (0x48)"
            );
            assert!(
                src.contains("0x7FFF_FF00_0048"),
                "F-IPC5-REV-1: {path} must read 0x7FFF_FF00_0048"
            );
        }
        for (path, surface) in [
            (ADR, "ADR"),
            (DECISION, "decision doc"),
            (LANEDOC, "lane doc"),
            (MANIFEST, "§13 manifest row"),
        ] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("0x7FFF_FF00_0056") && !src.contains("offset56"),
                "F-IPC5-REV-1: {surface} still carries the wrong address/offset"
            );
        }
        // The durable guard: the contract must name the numeric
        // address — an unwritten one is how the wrong literal
        // propagated to five surfaces unchecked.
        let contract = flat(&read_anchor(CONTRACT));
        assert!(
            contract.contains("0x7FFF_FF00_0048"),
            "F-IPC5-REV-1: the ABI contract still never names the \
             published clock's numeric address — the propagation \
             channel for the wrong literal"
        );
    }

    // ── F-IPC5-REV-2 (M): lapsed bail strands the caller ───────────
    // Fixed shape: the lapsed-bail consume path reverts the caller's
    // `tcb.state` to `Running` (the single honest point is
    // `take_ipc_timeout` — it runs only on the caller's own running
    // frame, where the write is a no-op on the genuinely-fired path).
    // Expected-red: the consume purges links/blocked_on/flags but the
    // `BlockedOn{Send,Receive}` stamp `ep.send`/`ep.receive` wrote
    // before the arm survives — `reschedule_current_inner` then
    // refuses to re-enqueue the never-parked thread.
    #[test]
    fn defect_m_ipc5_rev2_lapsed_bail_must_revert_parked_state() {
        let sched = flat(&read_anchor(SCHED));
        let consume = hunk(
            &sched,
            "pubfntake_ipc_timeout(",
            "pubfntake_ipc_object_destroyed(",
        );
        assert!(
            consume.contains("state=ThreadState::Running") || consume.contains("tcb.state=Running"),
            "F-IPC5-REV-2: the timeout consume still never reverts \
             tcb.state — a lapsed arm leaves BlockedOn{{Send,Receive}} \
             on a Running thread and the next reschedule drops it \
             with no waiter record"
        );
    }

    // ── F-IPC5-REV-3 (n): sibling pins shell git ───────────────────
    // Fixed shape: the merge-fidelity properties the three sibling
    // review pins guard are asserted against tree content — no
    // `git`/`sha256sum`/`grep` subprocess anywhere in the pin files
    // (object-less CI checkouts cannot resolve hardcoded SHAs).
    // Expected-red: each file runs `Command::new("git") diff
    // <sha>..<sha>`.
    #[test]
    fn defect_n_ipc5_rev3_sibling_pins_must_not_shell_git_diff() {
        for path in [REV_DMA, REV_KVM, REV_R2] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("Command::new(\"git\")"),
                "F-IPC5-REV-3: {path} still shells `git diff <sha>..<sha>` \
                 — red in object-less CI checkouts; the guarded property \
                 is pinnable on committed bytes"
            );
        }
    }

    // ── F-IPC5-REV-4 (n): test-count drift ─────────────────────────
    // Fixed shape: the lane doc + the TRACK-U lane row name the
    // pin's real test count (13). Expected-red: both say 11.
    #[test]
    fn defect_n_ipc5_rev4_lane_test_count_drift() {
        let pin = read_anchor(LANEPIN);
        let tests = pin.matches("#[test]").count();
        assert_eq!(tests, 13, "r_ipc_fase5 test-count re-derived drifted");
        let doc = flat(&read_anchor(LANEDOC));
        assert!(
            doc.contains("13testes") && !doc.contains("11testes"),
            "F-IPC5-REV-4: docs/tracku/IPC_FASE5.md still says \"11 \
             testes\" — r_ipc_fase5.rs carries 13 #[test]s"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| ipc-fase5-absolute-deadline |"))
            .expect("the ipc-fase5 lane row");
        assert!(
            row.contains("13 tests") && !row.contains("11 tests"),
            "F-IPC5-REV-4: the TRACK-U lane row still says \"11 tests\""
        );
    }

    // ── Verified-sound legs (green on this head) ───────────────────

    /// The clock is honest: `local_ticks` mutates at one site and the
    /// publish is adjoined under `cpu == 0` inside the same `q` hold;
    /// the reader/writer pair + init order + idle-BSP heartbeat all
    /// re-derive. `deadline_remaining` partitions the clock face
    /// functionally (real mounted `sched/timer_rearm.rs`).
    #[test]
    fn rev_ipc5_clock_publish_and_deadline_remaining_honest() {
        // Functional legs on the real mounted module (verbatim via
        // #[path] in lib.rs — same mount the lane pins drive).
        assert_eq!(deadline_remaining(0, 0), None);
        assert_eq!(deadline_remaining(100, 100), None); // d == now lapses
        assert_eq!(deadline_remaining(99, 100), None);
        assert_eq!(deadline_remaining(101, 100), Some(1));
        assert_eq!(deadline_remaining(u64::MAX, 0), Some(u64::MAX));
        assert_eq!(IDLE_CLOCK_HEARTBEAT_US, 1_000);

        let sched = flat(&read_anchor(SCHED));
        // Single mutation point + adjoined publish under cpu == 0.
        assert_eq!(
            sched.matches("local_ticks+=").count(),
            1,
            "local_ticks must have exactly one mutation site"
        );
        assert!(
            sched.contains("ifcpu==0{crate::syscall::publish_sched_now_us(q.local_ticks);}"),
            "the publish must ride the mutation inside the cpu==0 gate"
        );
        // The idle-BSP heartbeat.
        assert!(
            sched.contains(
                "ifdelay==0&&crate::mm::tlb::current_cpu_index()==0{delay=timer_rearm::IDLE_CLOCK_HEARTBEAT_US;}"
            ),
            "idle heartbeat rearm lost"
        );

        let tel = flat(&read_anchor(TELEMETRY));
        for anchor in [
            "pubfninit_telemetry_page(",
            "sched_now_us:core::sync::atomic::AtomicU64::new(0)",
            "publish_sched_now_us",
            "Ordering::Release",
            "pubfnsched_now_us(",
            "TELEMETRY_PHYS_FRAME==0",
            "Ordering::Acquire",
        ] {
            assert!(tel.contains(anchor), "telemetry.rs lost {anchor}");
        }

        // Init order: the page exists before the first domain spawn.
        let main = flat(&read_anchor(MAIN));
        let init_at = main
            .find("syscall::init_telemetry_page()")
            .expect("telemetry init gone");
        let spawn_at = main
            .find("loader::spawn_user_process(initrd_data")
            .expect("first user spawn gone");
        assert!(
            init_at < spawn_at,
            "telemetry init must precede every spawn"
        );

        // RO to userland.
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader
                .contains("letpte_flags=PageFlags::PRESENT|PageFlags::USER|PageFlags::NO_EXECUTE;"),
            "the telemetry page must map read-only to userland"
        );
    }

    /// Semantics clean: `r15 == 0` short-circuits before the arm, the
    /// LAPSED leg marks the caller and returns false before any
    /// TimerEvent/wait_seq stamp, and the error class is the
    /// unchanged `SYS_ERR_IPC_TIMEOUT = u64::MAX-1` — no second
    /// timeout class.
    #[test]
    fn rev_ipc5_semantics_forever_lapsed_error_class() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "fnarm_ipc_timeout_from_frame(", "");
        assert!(
            arm.contains("frame.r15==0||scheduler::arm_ipc_timeout(frame.r15"),
            "the r15==0 forever short-circuit must precede the arm"
        );

        let sched = flat(&read_anchor(SCHED));
        let body = hunk(&sched, "pubfnarm_ipc_timeout(", "");
        for anchor in [
            "letnow_us=crate::syscall::sched_now_us();",
            "timer_rearm::deadline_remaining(deadline_us,now_us)",
            "entry.tcb.ipc_timed_out=true",
            "IPC_TIMEOUT_LAPSED",
            "returnfalse",
            "local_ticks.saturating_add(remaining_us)",
            "entry.tcb.ipc_deadline=deadline",
        ] {
            assert!(body.contains(anchor), "arm lost {anchor}");
        }
        // The LAPSED leg precedes wait_seq — no TimerEvent can exist
        // for a lapsed deadline.
        let lapsed_at = body.find("IPC_TIMEOUT_LAPSED").expect("lapsed leg gone");
        let seq_at = body.find("letwait_seq").expect("wait_seq stamp gone");
        assert!(
            lapsed_at < seq_at,
            "the lapsed leg must return before the wait_seq stamp"
        );

        for path in [SHARED_ABI, KERNEL_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(
                abi.contains("SYS_ERR_IPC_TIMEOUT:u64=u64::MAX-1"),
                "{path}: SYS_ERR_IPC_TIMEOUT moved"
            );
            assert!(
                !abi.contains("SYS_ERR_IPC_LAPSED")
                    && !abi.contains("SYS_ERR_TIMEOUT_LAPSED")
                    && !abi.contains("SYS_ERR_IPC_TIMEOUT_LAPSED"),
                "{path}: a second timeout error class leaked in"
            );
        }
        assert_eq!(SYS_ERR_IPC_TIMEOUT, u64::MAX - 1);
        assert!(is_lapse_word(SYS_ERR_IPC_TIMEOUT));
    }

    /// Clean redefinition: zero `timeout_us` in the kernel IPC path,
    /// zero `now + r15` arithmetic, every tree-wide `inout("r15")`
    /// site is `0u64` or call-site-derived; NB doors never read
    /// `frame.r15`; SYS_WAIT refuses loudly; the fastpath diverts.
    #[test]
    fn rev_ipc5_no_relative_residue_and_r15_sweep() {
        for (path, what) in [
            (SYSCALL_MOD, "syscall/mod.rs"),
            (SCHED, "scheduler.rs"),
            (SPACE, "cap/space.rs"),
            (ENDPOINT, "ipc/endpoint.rs"),
        ] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("timeout_us")
                    && !src.contains("now_us+frame.r15")
                    && !src.contains("local_ticks+frame.r15")
                    && !src.contains("sched_now_us()+"),
                "{what}: relative-budget residue survived"
            );
        }

        // Every inout("r15") in the tree is 0u64 or derived.
        for path in [
            LIBVERIDIAN,
            USERLAND_RT,
            SPAWN_DOOR,
            PM_DELEGATION,
            GAUNTLET,
            IPC_COPYOUT,
            IPC_TIMEOUT,
            VFS,
            VIRTIO_BLK,
        ]
        .iter()
        .chain(PAYLOADS.iter())
        {
            let src = read_anchor(path);
            for line in src.lines().filter(|l| l.contains("inout(\"r15\")")) {
                assert!(
                    line.contains("0u64")
                        || line.contains("ipc_deadline_after")
                        || line.contains("deadline_after")
                        || line.contains("sched_now_us"),
                    "{path}: raw R15 budget survived: {}",
                    line.trim()
                );
            }
        }

        let m = flat(&read_anchor(SYSCALL_MOD));
        // NB doors never consult R15.
        let nbsend = hunk(&m, "SYS_NBSEND=>{", "SYS_NBRECV=>{");
        let nbrecv = hunk(&m, "SYS_NBRECV=>{", "SYS_RETYPE=>{");
        for (name, arm) in [("SYS_NBSEND", nbsend), ("SYS_NBRECV", nbrecv)] {
            assert!(
                !arm.contains("frame.r15"),
                "{name} consults r15 — the row itself is the zero-timeout"
            );
        }
        // SYS_WAIT refuses r15 != 0 loudly.
        let wait = hunk(&m, "SYS_WAIT=>{", "SYS_TCB_SET_FAULT_HANDLER=>{");
        assert!(
            wait.contains("frame.r15!=0")
                && wait.contains("r15deadlineunsupported")
                && wait.contains("returnu64::MAX"),
            "SYS_WAIT lost its loud r15 refusal"
        );
        // The fastpath diverts r15 != 0 to the slowpath on both legs.
        let arch = flat(&read_anchor(FASTPATH));
        assert!(
            arch.matches("ifframe.r15!=0{return0;}").count() >= 2,
            "the fastpath lost its r15!=0 slowpath divert"
        );
    }

    /// Waiter instants are uniform (local-domain `ipc_deadline`
    /// everywhere) and the timeout consume purges flags + queue links
    /// + `blocked_on` honestly (the defect is only the missing
    /// `state` revert — F-IPC5-REV-2).
    #[test]
    fn rev_ipc5_uniform_deadline_domain_and_consume() {
        let sched = flat(&read_anchor(SCHED));
        let consume = hunk(
            &sched,
            "pubfntake_ipc_timeout(",
            "pubfntake_ipc_object_destroyed(",
        );
        for anchor in [
            "entry.tcb.ipc_timed_out=false",
            "entry.tcb.ipc_deadline=0",
            "entry.tcb.pending_ipc=None",
            "entry.tcb.reply_thread=None",
            "entry.tcb.ipc_object_destroyed=false",
            "entry.tcb.ipc_wait_cancelled=false",
            "entry.tcb.ipc_reply_lost=false",
            "remove_thread_from_ipc_queues",
        ] {
            assert!(consume.contains(anchor), "consume lost {anchor}");
        }
        // TimerEvent liveness keys on the (deadline, wait_seq)
        // identity — a disarmed or re-armed waiter never matches a
        // stale event.
        let live = hunk(&sched, "fntimer_event_live(", "");
        assert!(
            live.contains("ipc_deadline") && live.contains("ipc_wait_seq"),
            "timer_event_live lost its deadline identity"
        );
        // The armed field is the same local-domain shape pre/post
        // fase 5 — `ipc_deadline = local_ticks + remaining`, where
        // `remaining` is a duration the r15 absolute instant was
        // converted through; no stored wire instant survives.
        let body = hunk(&sched, "pubfnarm_ipc_timeout(", "");
        assert!(body.contains("letdeadline=q.local_ticks.saturating_add(remaining_us);"));
    }

    /// The model carries the absolute-deadline surface — Model.now,
    /// Tick, Wait.deadline, the lapsed-at-bind event, the `d <= now`
    /// gates, I10/I11 invariants, the directed retry-loop-skew pin,
    /// and both twins.
    #[test]
    fn rev_ipc5_model_absolute_surface_complete() {
        let model = flat(&read_anchor(MODEL));
        for anchor in [
            "pubnow:u64",
            "Tick{now:u64}",
            "pubdeadline:Option<u64>",
            "deadline_domain",
            "BindLapsed{",
            "call_deadline",
        ] {
            assert!(model.contains(anchor), "model lost {anchor}");
        }
        assert!(
            model.matches("d<=self.now").count() >= 3,
            "the d <= now lapsed gates thinned"
        );
        let explore = flat(&read_anchor(EXPLORE));
        for anchor in [
            "I10timer-fired-early",
            "I11lapsed-wait-armed",
            "I11lapsed-owner-blocked",
        ] {
            assert!(explore.contains(anchor), "explore lost {anchor}");
        }
        for anchor in [
            "directed_retry_loop_skew_absolute_bounds_span",
            "reply_wait_shares_caller_instant",
            "directed_wait_door_refuses_deadline",
        ] {
            assert!(model.contains(anchor), "directed leg lost: {anchor}");
        }
        let loom = read_anchor(LOOM);
        assert!(
            loom.contains("loom_timeout_fires_only_at_or_after_deadline"),
            "loom twin leg lost"
        );
        let kani = flat(&read_anchor(KANI));
        assert!(
            kani.contains("deadline.is_some_and(|d|d<=m.now)"),
            "kani gate lost the deadline term"
        );
    }

    /// Contract + freeze + manifest carry the redefinition: the R15
    /// register cell, the §3.6 item, the MAX-1 row (unchanged value),
    /// the NB "R15 unused" dispositions, the Fase-5 record, and the
    /// §13 manifest row.
    #[test]
    fn rev_ipc5_contract_freeze_manifest_rows() {
        let contract = flat(&read_anchor(CONTRACT));
        for anchor in [
            "absoluteinstant",
            "sched_now_us",
            "SYS_ERR_IPC_TIMEOUT",
            "u64::MAX-1",
            "R15**unused**",
        ] {
            assert!(contract.contains(anchor), "contract lost {anchor}");
        }
        assert!(
            !contract.contains("SYS_ERR_IPC_LAPSED"),
            "contract admitted a second timeout class"
        );
        let freeze = flat(&read_anchor(FREEZE));
        assert!(
            freeze.contains("sched_now_us") || freeze.contains("ipc-fase5"),
            "freeze doc lost the fase-5 record"
        );
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(
            manifest.contains("ipc-fase5") && manifest.contains("sched_now_us"),
            "manifest §13 row lost the amendment"
        );
    }

    /// Bookkeeping: the lane's own artifacts land (13-test pin,
    /// sidecar, ADR/decision/contract anchors), this review's
    /// artifacts exist, the TRACK-U row count and END position are
    /// right, and the lib.rs admits sit sorted with the END decl.
    #[test]
    fn rev_ipc5_bookkeeping_and_census() {
        let pin = read_anchor(LANEPIN);
        let tests = pin.matches("#[test]").count();
        assert_eq!(tests, 13, "r_ipc_fase5 test-count drifted");
        let lane_sidecar = read_anchor("kernel/logs/solo-integration/ipc-fase5.cmd.txt");
        assert!(
            lane_sidecar.contains("r_ipc_fase5"),
            "lane sidecar lost its module record"
        );
        let adr = read_anchor(ADR);
        for needle in ["sched_now_us", "IPC_TIMEOUT_LAPSED", "ipc_deadline_after"] {
            assert!(adr.contains(needle), "ADR lost {needle}");
        }
        let decision = read_anchor(DECISION);
        assert!(decision.contains("sched_now_us"));

        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 574 -> 625 (+1 sweep END row) */
            /* Re-aim (rev-ipc-fase5): +1 this review's END row */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_ipc_fase5::rev_ipc5_bookkeeping_and_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| ipc-fase5-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_ipc_fase5\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| ipc-fase5-rev |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_ipc_fase5;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
