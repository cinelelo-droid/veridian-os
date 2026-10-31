//! Lane-06 round-4 — llm_worker CPU-flood remedy (console starvation wedge).
//!
//! The `-smp 4` stallwatch evidence plus the instrumented dump counters
//! established the real mechanism: the console (pri 144) was dispatched
//! every bounded-poll cycle even under the flood — it was never starved
//! in the scheduler sense.  What the flood actually did was saturate
//! every runqueue with *yield-spin* churn: llm workers busy-looped on
//! JOB_GENERATION between jobs, and the post-start `set_affinity` call
//! silently failed because the kernel refuses to migrate a
//! BlockedOnNotification thread — so the spinners stayed wherever
//! spawn placement put them, including cpu0 next to the console.
//!
//! The remedy lives in `llm_agent/src/main.rs`:
//!
//!   1. Workers park on the per-job doorbell (`wait(start_notif)`)
//!      inside the job loop instead of yield-spinning on JOB_GENERATION.
//!      `run_smp_*` already signals that notification once per published
//!      job, so the doorbell is the natural wake edge and the flood
//!      collapses to real job bursts only.
//!   2. Worker affinity is applied while the TCB is still `Inactive`
//!      (before `tcb_start`), where `set_affinity` takes the
//!      direct-assignment path — and it is a *per-worker* bit drawn from
//!      `AP_CPU_MASK`, so the three workers spread 1:1 across APs rather
//!      than all landing on the mask's lowest cpu.
//!
//! These tests are source pins: they lock the invariants so a future
//! refactor cannot silently restore the spin or the dead affinity call.

fn tree_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn llm_src() -> String {
    tree_src("llm_agent/src/main.rs")
}

/// Extract a function body by brace counting from `fn name(`.
fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let marker = format!("fn {name}(");
    let start = src.find(&marker).unwrap_or_else(|| panic!("missing {name}"));
    let after = &src[start..];
    let open = after.find('{').expect("function has a body");
    let mut depth = 0usize;
    for (i, c) in after.char_indices().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &after[open..=i];
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced braces in {name}")
}

#[test]
fn worker_parks_on_doorbell_between_jobs() {
    let src = llm_src();
    let body = fn_body(&src, "microtensor_worker_entry");
    // The job loop must block on the doorbell notification — the
    // notification that signal_workers already raises once per job.
    assert!(
        body.contains("wait(start_notif)"),
        "worker must park on start_notif between jobs"
    );
    // The yield-spin on JOB_GENERATION must be gone — that loop was the
    // CPU flood (100%-busy workers on every runqueue between jobs).
    assert!(
        !body.contains("while generation == seen_generation"),
        "JOB_GENERATION yield-spin must not come back"
    );
    let wait_pos = body.find("wait(start_notif)").unwrap();
    let window = &body[wait_pos..];
    assert!(
        !window.contains("yield_now()"),
        "worker must not yield-spin after the doorbell wait"
    );
    // The generation re-check after the wait is the spurious-signal
    // filter — it must stay (a signal without a new generation re-parks).
    assert!(
        body.contains("JOB_GENERATION.load"),
        "worker must re-read JOB_GENERATION after the wake"
    );
    // IDLE accounting still surrounds the parked window: set before the
    // wait so wait_for_worker_idle observes a parked worker as idle.
    assert!(
        body.contains("WORKER_IDLE_BITS.fetch_or(worker_bit"),
        "IDLE bit must be set while parked"
    );
    assert!(
        body.contains("WORKER_IDLE_BITS.fetch_and(!worker_bit"),
        "IDLE bit must clear while the job runs"
    );
}

#[test]
fn doorbell_is_signaled_once_per_published_job() {
    let src = llm_src();
    // The wake edge must follow the publish — a worker that wakes before
    // JOB_GENERATION bumps would see the stale generation and re-park.
    for name in ["run_smp_f32", "run_smp_int4"] {
        let body = fn_body(&src, name);
        let publish = body
            .find("publish_job_common")
            .unwrap_or_else(|| panic!("{name} must publish the job"));
        let signal = body
            .find("signal_workers")
            .unwrap_or_else(|| panic!("{name} must ring the doorbell"));
        assert!(
            publish < signal,
            "{name}: publish_job_common must precede signal_workers"
        );
    }
    // And the doorbell target is the per-worker start notification — the
    // same object the worker waits on.
    let sig = fn_body(&src, "signal_workers");
    assert!(
        sig.contains("CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT"),
        "signal_workers must signal the worker start notification"
    );
}

#[test]
fn affinity_is_applied_while_inactive_per_worker_bit() {
    let src = llm_src();
    let body = fn_body(&src, "init_smp_workers");
    // Anchor on the real call site, not prose — the lane comment above
    // the call mentions set_affinity by name.
    let aff = body
        .find("set_affinity(tcb_slot")
        .expect("init_smp_workers must set worker affinity");
    let start = body
        .find("tcb_start(tcb_slot)")
        .expect("init_smp_workers must start the worker");
    assert!(
        aff < start,
        "set_affinity must run BEFORE tcb_start — post-start the worker \
         is BlockedOnNotification and the kernel refuses the migration \
         (the original silent no-op)"
    );
    // The pin must be a per-worker bit spread across AP_CPU_MASK, not the
    // whole mask — the whole-mask form lands every worker on the lowest
    // set cpu (the kernel picks the first allowed bit).
    let pre = &body[..aff];
    assert!(
        pre.contains("worker_cpu_mask"),
        "affinity must take a per-worker mask"
    );
    assert!(
        pre.contains("AP_CPU_MASK"),
        "the per-worker bit must be drawn from AP_CPU_MASK"
    );
    assert!(
        !body[aff..].contains("set_affinity(tcb_slot, AP_CPU_MASK)"),
        "the one-bit-per-worker spread replaces the shared-mask call"
    );
}

#[test]
fn registry_probe_retries_timeouts_boundedly() {
    // require_registry previously gave up on the FIRST
    // SYS_ERR_IPC_TIMEOUT — under -smp 4 TCG a still-initialising
    // registry answers just past the 1 s bound and the dependent agent
    // (llm_agent — the flood source this lane's evidence needs) was
    // permanently skipped on a lie. Pin the bounded retry: timeout arm
    // counts a retry budget, still fails closed at 3.
    let src = tree_src("init/src/main.rs");
    let body = fn_body(&src, "require_registry");
    let to = body
        .find("SYS_ERR_IPC_TIMEOUT")
        .expect("timeout arm must exist");
    let arm = &body[to..];
    assert!(
        arm.contains("timeouts += 1"),
        "timeout arm must count retries, not bail immediately"
    );
    // The merged tree converged on a larger bound than lane-06's 3
    // (integration: 8 × 1 s, yield-paced); pin the bounded shape, not
    // the constant.
    assert!(
        arm.contains("timeouts >="),
        "timeout retry must stay bounded"
    );
    assert!(
        arm.contains("return Err(\"registry lookup timed out\")"),
        "exhausted timeout budget still fails closed"
    );
}

#[test]
fn shell_gets_explicit_multi_page_stack() {
    // Lane-06 evidence fix: the scripted -smp 4 stallwatch gate died at
    // step 43 with the shell parked on a guard-page #PF — RSP ==
    // fault_addr one byte past the single auto-provisioned 4 KiB stack
    // page (rip inside `shell_syscall`, 0x38 into the guard). The
    // lane-01 single-array `dmesg` fix shrank the footprint but left a
    // ~56-byte margin that the trailer-write call chain still exceeded.
    // Pin the explicit multi-page shell stack so a refactor cannot
    // silently put the shell back on the one-page auto-provision.
    let src = tree_src("init/src/main.rs");
    assert!(
        src.contains("CPTR_SHELL_STACK_FRAME_BASE"),
        "shell stack frame slot base must exist"
    );
    assert!(
        src.contains("SHELL_STACK_PAGES"),
        "shell stack page count must exist"
    );
    // Anchor on the entry arg (CRLF-safe) — tcb_configure(CPTR_SHELL_TCB,
    // shell_entry_addr(), <stack_top>, shell_vspace, CPTR_SHELL_CSPACE_ROOT).
    let cfg = src
        .find("shell_entry_addr(),")
        .expect("shell tcb_configure call must exist");
    // Window = the tcb_configure call up to its closing `);` — slicing
    // on `find`-returned byte offsets only, so no mid-char panic.
    let tail = &src[cfg..];
    let end = tail.find(");").expect("tcb_configure call must close") + 2;
    let window = &tail[..end];
    assert!(
        window.contains("SHELL_STACK_VADDR + SHELL_STACK_PAGES * 4096"),
        "shell tcb_configure must pass an explicit multi-page stack top"
    );
    assert!(
        !window.contains("0,\r\n        shell_vspace,")
            && !window.contains("0,\n        shell_vspace,"),
        "shell must not fall back to the auto-provisioned 4 KiB stack"
    );
    // The frames must land in shell_vspace — a stack the shell cannot
    // reach would fault on first entry. Anchor inside the map loop:
    // the merged tree (lane-02 r5 canonical form) computes
    // `let vaddr = SHELL_STACK_VADDR + shell_spi * 4096` then maps it.
    let vaddr = src
        .find("SHELL_STACK_VADDR + shell_spi * 4096")
        .expect("shell stack frames must be addressed off SHELL_STACK_VADDR");
    let after = &src[vaddr..];
    let call = after
        .find("vspace_map_frame(")
        .expect("stack map must go through vspace_map_frame");
    let call_tail = &after[call..];
    let call_end = call_tail.find(");").expect("map call must close") + 2;
    let call_window = &call_tail[..call_end];
    assert!(
        call_window.contains("shell_vspace"),
        "shell stack frames must map into shell_vspace"
    );
    assert!(
        call_window.contains("FRAME_MAP_WRITE"),
        "shell stack must be writable"
    );
}

#[test]
fn doomed_fixture_settles_on_either_outcome() {
    // The 11.4 reply-failure fixture starves the registry to force a
    // mid-call IPC timeout — a UP-only premise. Under -smp 4 the server
    // answers on its own core, the doomed CALL returns early, and the
    // old TIMED_OUT-only latch left init burning the full 2M-yield poll
    // (enough to blow the scripted gate's 120 s marker window under
    // loaded TCG). Pin the SETTLED latch: init's spin must exit on
    // either terminal state while the PASS verdict still keys on the
    // real timeout.
    let src = tree_src("init/src/main.rs");
    assert!(
        src.contains("REG_DOOMED_SETTLED"),
        "the settled latch must exist"
    );
    let entry = fn_body(&src, "reg_doomed_client_entry");
    let early = entry
        .find("call returned before the deadline")
        .expect("early-return arm must exist");
    let settled = entry
        .find("REG_DOOMED_SETTLED.store(true")
        .expect("fixture must latch SETTLED on either outcome");
    assert!(
        settled > early,
        "SETTLED must latch after the verdict print, before self-suspend"
    );
    // init's release spin polls SETTLED, not TIMED_OUT — a fixture that
    // can never time out must not spin for one. The verdict read after
    // the spin still keys on TIMED_OUT only.
    let spin = src
        .find("while !REG_DOOMED_SETTLED.load")
        .expect("init spin must poll the SETTLED latch");
    let after = &src[spin..];
    let verdict = after
        .find("REG_DOOMED_TIMED_OUT.load")
        .expect("the PASS verdict must still read the TIMED_OUT latch");
    assert!(
        verdict < 4000,
        "verdict read must follow the spin closely"
    );
    // Lane-06 follow-through: the early release made the first
    // `tcb_delete` race the doomed thread's own self-suspend — the
    // kernel refuses the delete while the target still owns a core
    // switch slot (AUD-055) and the fixture left a parked survivor on
    // an AP (observed: `SYS_TCB_DELETE: thread owns a core switch
    // slot`, then a `run hello` FRAME_MAP shootdown to that cpu timed
    // out). Pin the bounded retry so the delete re-issues until the
    // switch-out clears.
    let retry = after
        .find("let mut doomed_deleted = false")
        .expect("the delete must retry boundedly, not one-shot");
    let retry_tail = &after[retry..];
    assert!(
        retry_tail.contains("tcb_delete(REG_DOOMED_TCB_SLOT) != u64::MAX"),
        "retry must test the delete's success, not discard it"
    );
    assert!(
        retry_tail.contains("yield_now()"),
        "retry must yield between attempts to let the switch complete"
    );
}

#[test]
fn reply_recv_rearm_drains_wait_residue() {
    // Lane-06 stallwatch evidence (-smp 4): the registry parked
    // `BlockedOnReceive` with pb=- nb=- — an INVISIBLE receiver. Every
    // wait-queue park must drain wait-instance residue
    // (`begin_ipc_wait`) before the state write + `push_recv`, or a
    // stale link/timeout remnant makes `push_recv` silently refuse and
    // the endpoint wedges for every later sender (init LOOKUP polls and
    // l07-svc REGISTERs all expired in BlockedOnSend while the server
    // sat state-parked but queue-absent). The SYS_REPLY_RECV re-arm was
    // the one site missing the drain — pin it so a refactor cannot
    // drop it again.
    let src = tree_src("kernel/src/syscall/mod.rs");
    let push = src
        .find("ep.push_recv(server_idx)")
        .expect("SYS_REPLY_RECV re-arm must push the server");
    let window_start = push.saturating_sub(4000);
    let window = &src[window_start..push];
    let drain = window
        .rfind("tcb.begin_ipc_wait()")
        .expect("re-arm must drain wait-instance residue");
    let state_write = window
        .rfind("tcb.state = ThreadState::BlockedOnReceive")
        .expect("re-arm must write BlockedOnReceive");
    assert!(
        drain < state_write,
        "begin_ipc_wait must precede the BlockedOnReceive write"
    );
}

#[test]
fn cpu0_stays_clear_of_worker_pins() {
    let src = llm_src();
    // cpu0 hosts the console + init plumbing; every worker pin must come
    // out of AP_CPU_MASK, whose bit 0 is unset.  Pin the literal so a
    // mask edit that reintroduces cpu0 fails loudly.
    assert!(src.contains("const AP_CPU_MASK: u64 = 0b1110;"));
    assert!(
        !src.contains("set_affinity(tcb_slot, 1)"),
        "no worker may be pinned to cpu0"
    );
}
