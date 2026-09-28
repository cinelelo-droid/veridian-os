# REV-UART-RX-1 — hostile review of merged `corr/uart-rx`

**Lane:** `rev/uart-rx-1` off `hoplite/parion-f1e092d0` (tip `4a81f5eb` — merge `c95b5c18` + splice commit). Review-only — zero production bytes moved. Reviewed: `daf86649` (`uart-rx: ×1`) as merged, plus the corr lane's own pin file `r_uart_rx.rs`, sidecar `kernel/logs/solo-integration/uart-rx.cmd.txt`, and the `TCG-GATE.md` resolution section.

**Verdict: REVISE — 0c/0M/1L/1m/2n.** The claimed mechanism is kernel-verified and all three fix arms hold under hostile reading; the root cause is real and the regression risk is nil. One latent same-class defect survives *outside* the fix's pin coverage (`con_simulate_type`'s unbounded elevated yield-wait), one minor test-validity gap (elevated settle yields are dead waiting — the console/shell checks they precede are vacuous while elevated), two nits.

## Mechanism verification — the root cause is real

The strict-priority claim is exact, not metaphor. `pick_next_inner` (`kernel/src/sched/scheduler.rs:1881`) walks `q.ready[pri]` descending — `for pri in (0..NUM_PRIORITIES).rev()` — and returns the first runnable thread at the highest non-empty level. `yield_now` → `reschedule_current_inner` requeues the incumbent at **its own level's tail** (`push_ready_back_inner(q, pri, cur_idx)`, `:1985`) and re-picks. A `loop { yield_now() }` at pri 140 therefore re-wins its own re-pick forever; every 128-band thread — including the console IRQ4/RX drain — gets zero CPU. The injected-FIFO-starves story is the only consistent reading of `probes-unanswered` + live `irq4`-silent TX-live evidence, and the claimed gdb demote (140→128 un-wedges instantly) is exactly what the mechanism predicts. The wedge is NOT "the IRQ drain itself" — the drain was a starvation victim, proven by the demote un-wedging without touching the UART path.

Alternative explanations checked and excluded:

- **IRQ-drain intrinsic wedge** — excluded by the live-gdb demote claim: lowering one thread's priority cannot fix a broken IRQ path, yet the byte completed irq4→drain→echo→answer immediately after.
- **Lookup protocol defect** — the registry's UNKNOWN reply to an unregistered name is correct behavior; the artifact was scheduling, not the registry.
- **`u4` claim gate / class-rrc as cause** — correctly dispositioned by the lane: the claim gate masks prints, doesn't create the wedge; class-rrc touched cap-mutation epochs, not select.

## Fix-arm verification

**`park_at_ambient` — all 42 sites, census correct.** `body.matches("park_at_ambient();")` over `sender_loop`'s body counts **42** (matches `census:gauntlet_park_at_ambient_sites = "42"`); zero `loop {`-immediate-`yield_now()` survives inside that body (independent scan, same shape as the corr pin). Sites before the `set 140` line park at ambient anyway (demote is a harmless `let _ =`-ignored no-op on an unbound/ambient TCB); every post-elevation park demotes first. **No park must stay elevated** — all 42 are terminal parks; the only non-park elevation consumer is the measured battery itself.

**64-try rendezvous — a real blocking recv.** `recv_word` → `ipc_receive` → `SYS_RECV` → kernel parks the caller `BlockedOnReceive` (`syscall.rs:543`). Each retry is send → block-on-reply → check; every iteration guarantees the ambient band runs at least until the registry answers, so the echo twin's OP_REGISTER lands inside the window. 64 is a *safe* bound rather than a tuned one: if it lapses, the failure path is now `park_at_ambient()` — the box stays live and the gate observes the failure line instead of a wedge. Acceptable; the empirical TCG PASS is consistent with this.

**Phase-9 demote — correct ordering and load-bearing, not cosmetic.** The soak loop's send-error arm is `yield_now(); continue;` — at 140 that *is* the wedge shape, so the demote before `sender online` is required for correctness of the soak itself, not just hygiene. Nothing pins or needs the soak at 140 (the "measured" phases are complete); no foreign contract weakens — the ambient-128 spawn contract (`tcb.rs` default `priority: 128`; loader stamps `tcb_set_priority(tcb_slot, 128)`) is the documented norm.

**No scheduler-side regression.** Demote-before-park can leave a thread at the wrong priority permanently only if `tcb_set_priority` fails — and if it fails on `CPTR_AUX_TCB` the thread was never bound/elevated, so it parks at ambient anyway (R-URX-4 covers the residual silent-failure nit). The only other priority mutations in the file (`REG_DOOMED_TCB_SLOT` → 200→60 self-demote+suspend; `REG_AGENT_TCB_SLOT` 60→128 restore) run in `validate_registry_reply_failure`, invoked from `main` *before* the gauntlet dispatch — ambient caller, priority restored unconditionally before return.

**Pin derivations assert post-fix truth.** r_u22/r_u24 park-arm pins re-derived to `park_at_ambient();` (correct — the raw shape is gone); r_tcg_gate END-decl moved to the successor_admits hatch (correct); r_audit_merge4 census 74→75 matches the new current_value reader (recount verified). Census key `census:gauntlet_park_at_ambient_sites` = 42 verified by independent count. Zero `||` disjuncts added; the disjunct census held at 17.

## Findings

### R-URX-1 (latent) — `con_simulate_type` carries an unbounded yield-wait at elevation, outside the fix's pin coverage

`bootcheck/src/gauntlet.rs:3673` — `while !shmem_push(q, c as u64) { yield_now(); }` is reached from `validate_console_and_shell` (calls at `:4091`, `:4119`) while the caller holds `GAUNTLET_PRIORITY`. The queue it waits on drains **only** inside the ambient-128 console payload (`payload_console.rs:383` pops `kb_queue`) — the exact starvation topology the lane closed: a Ready-state elevated wait on ambient progress. If `shmem_push` ever refused (depth-128 ring `data: [u64; 128]`, `payload_common.rs`), the spin re-wedges the machine identically — FIFO starves, `probes-unanswered`.

Unreachable **today**: total scripted input is ≤9 bytes (`"help\n"`, `"mem\n"`) into a fresh depth-128 queue, so push cannot refuse. That makes it an *armed trap*, not a live bug — but it escapes both the fix's edits and its pin (r_uart_rx's no-raw-yield-park scan covers only `sender_loop`'s own body, and only the `loop {`-immediate-yield shape). The defect pin in `r_rev_uart_rx_1.rs::defect_con_simulate_type_unbounded_elevated_wait` asserts the wait's removal and **fails on the current tree** by design. Fix direction: bound it (`tries < N` → `fail!`), demote before it, or make it a real rendezvous (the console already signals — wait on a notif instead of spinning on the ring).

### R-URX-2 (minor) — the bounded elevated settles are dead waiting; the console/shell checks they precede are vacuous at 140

Six `for _ in 0..N { yield_now(); }` settles execute under elevation: `:1794` (pre-lookup, superseded by the retry rendezvous — now dead code), `:3513` (pre-shmem-verify; the real sync is the `sys_wait` after it), `:3680` (`con_simulate_type` tail), `:4083`, `:4094`, `:4121` (console/shell spawn + inter-command settles). Under strict priority each hands the ambient band **zero** CPU — `validate_console_and_shell` starts the console/shell TCBs and then *never blocks again*, so `received_help`/`received_mem` cannot observe shell output while elevated and always take the tolerated WARNING path. Not a wedge (bounded), but the checks are vacuous and the "Yielding to process" comments are false at the priority they run at. This shape predates the lane — the fix didn't create it — but the lane's own mechanism write-up ("a yield-settle at 140 gives the ambient band zero CPU") covers it, and the fix left all six in place. Census-pinned at current truth (`census:gauntlet_elevated_settle_yields = "6"`) so a corrective flips it.

### R-URX-3 (nit) — `phase9_soak_runs_at_ambient` pin is weaker than its claim

r_uart_rx's pin `rfind`s `tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY);` — the same literal exists inside `park_at_ambient` (`:1884`). If the Phase-9 demote were deleted, `rfind` lands on the helper's occurrence, which is *also* before `sender online` → the pin still passes while the soak runs elevated. The review pin (`phase9_demote_scoped_to_soak`) scopes the search to after the `// -- Phase 9` anchor; recommend the corr pin adopt the scoped form on its next touch.

### R-URX-4 (nit) — `park_at_ambient` swallows a demote failure

`let _ = tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY);` — if the demote syscall ever failed on an elevated bound TCB (revocation, cap invalidation), the helper falls into `loop { yield_now() }` at 140 and silently re-wedges — the exact defect, one indirection deeper. Unreachable under the current cap lifecycle (the cap outlives the thread), but a `block_current`-style terminal block (or even `loop { sys_wait(u64::MAX) }`-equivalent) on demote failure would make the mechanism airtight rather than assert-and-hope.

## What verified clean (no findings)

- Site census: 42 `park_at_ambient();` call sites in `sender_loop` — independent count matches the central-table value.
- No remaining `loop { yield_now() }` inside `sender_loop`; the Phase-9 `yield_now(); continue;` is a retry, not a park, and runs post-demote.
- All other yield sites in the file are ambient (spawned twins at 128, feature-gated r01c2 paths that never elevate, leaf test threads) or bounded (`REG_DOOMED_TIMED_OUT` wait caps at 2M spins at ambient).
- `r01c2_sender_loop` (feature `r01c2-runtime`, not the smoke-gate image) never elevates — its parks are ambient and unaffected.
- The retry loop's re-send of the reply-endpoint cap per iteration is idempotent; `send` blocking (`BlockedOnSend`) is equally CPU-releasing if the registry endpoint ever backs up.
- `send_words_with_caps`/`recv_word` failure arms inside the retry `fail!` — which now routes to `park_at_ambient` — consistent.
- Re-aims honest: r_u22/r_u24 re-derive in place at the new shape; r_tcg_gate/r_audit_merge4 re-aims verified against live counts; zero `||` disjuncts (census 17 held).

## Pins

`kernel/tests/r01a-host/src/r_rev_uart_rx_1.rs` (8 tests): strict-priority pick + same-level requeue mechanism needles (kernel truth, not symptom); demote-before-spin ordering inside `park_at_ambient`; recv→`BlockedOnReceive` rendezvous binding; Phase-9 demote scoped past the anchor (the strict form); the ambient-128 contract (kernel default + loader stamp + single elevation site); **R-URX-1 defect pin — fails on the current tree**; R-URX-2 settle-yield census via `census:gauntlet_elevated_settle_yields`; lane bookkeeping.
