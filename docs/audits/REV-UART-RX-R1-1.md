# REV-UART-RX-R1-1 — hostile review of merged `corr/uart-rx-r1`

**Lane:** `rev/uart-rx-r1-1` off `hoplite/parion-f1e092d0` (tip `b115732c`; merge `3f990620` bringing `3903dc65` `uart-rx-r1: ×1`). Review-only — zero production bytes moved. Reviewed: the merged diff over `bootcheck/src/gauntlet.rs`, the lane's pin file `r_uart_rx_r1.rs`, the re-aimed prior pins (`r_uart_rx.rs`, `r_rev_uart_rx_1.rs`, `r_audit_merge4.rs`, `r_class_audit2.rs`, `r_class3_r3_rev1.rs`), sidecar `kernel/logs/solo-integration/uart-rx-r1.cmd.txt`, and ledger row `| uart-rx-r1 |`.

**Verdict: SOUND — 0c/0M/0m/2n.** Every claim re-verified at mechanism level: the bounded push retry is adequately sized and fails legibly, the ambient demote precedes every elevated consumer of the kb ring, both removed settles were provably dead (their real syncs verified in kernel semantics), the demote-failure arms are loud and terminal, and the tree-wide elevated yield-wait census is 0. Two notes recorded, both outside the wedge class.

## Attack-vector disposition

### CON_PUSH_TRIES=64 — adequate; lapse is legible; no residual wedge

The kb ring is depth-128 (`ShmemQueue.data: [u64; 128]`, `payload_common.rs`). Scripted input totals ≤9 bytes (`"help\n"`, `"mem\n"`), so `shmem_push` can only refuse when ≥128 keys are pending — i.e. real keyboard-driver input already signaled the console (`gauntlet.rs:2995` pushes then signals `KB_SIGNAL_NOTIF`). In that case the console payload (`payload_console.rs` ambient-128 server loop) has been woken and drains the **whole** ring in one pass (`while let Some(key) = con_shmem_pop(kb_queue)`), so at ambient priority each of the 64 retry yields hands it a real turn — 64 is orders above the ~O(#ambient-runnable) turns needed. The second order case — ring full *because* this very push loop filled it — cannot occur (the consumer is only signaled after the pushes, but ≤9 bytes never fill 128). On lapse the caller `con_fail!`s with the literal `[init] console kb push retry lapsed` — legible, cleans the console/shell caps, returns false, and `park_at_ambient` parks at ambient. A real-but-slow console cannot wedge: post-demote the retry yields are ambient FIFO turns, and a dead consumer produces a bounded fail, not a spin. **Sound.**

### Demote ordering — covers every elevated kb-ring producer

Producer census of the kb ring (`(*kb_shmem).queue` / `KbSharedBuffer` `.queue` writes): exactly two sites — `con_simulate_type` (gauntlet thread, both call sites `:4122`/`:4152` sit after the failure-checked demote at `:4110`) and `keyboard_driver_thread_entry` (`:2995`, own TCB at default ambient priority, and its push is the checked `if shmem_push` drop-on-full form — not a yield-wait). The sole consumer is the ambient console payload. No other thread elevates (elevation sites tree-wide: `CPTR_AUX_TCB`→140 here, `REG_DOOMED_TCB_SLOT`→200 in `validate_registry_reply_failure` — ambient caller, bounded IPC-deadline wait, self-demote+suspend to 60; init/pm stamp spawned threads at 128). After the `:4110` demote the gauntlet thread touches no ambient-drained queue while elevated — subsequent code runs ambient until Phase-9, whose demote is now a belt-and-suspenders no-op. **Sound.**

### Removed settles (R-URX-2) — provably not load-bearing

- **`validate_multi_process` pre-lookup `for _ in 0..10 { yield_now() }`:** superseded by the bounded lookup retry, which is a real rendezvous — `send_words_with_caps` blocks `BlockedOnSend`/`recv_word` parks `BlockedOnReceive`, releasing the CPU to the ambient twins every iteration until the registry answers (≤64 tries then `fail!` → `park_at_ambient`). Removing the dead yield opened no window: the very first send already parks.
- **`validate_shared_memory_ipc` pre-verify `for _ in 0..5 { yield_now() }`:** the three `shmem_push(q_p2c, …)` into a fresh depth-128 ring cannot refuse; the parent's `sys_wait(CPTR_SHMEM_NOTIF_C2P)` blocks, and `SYS_SIGNAL` **latches** — `signal_and_consume` does `self.word |= bits` (`kernel/src/ipc/notification.rs:321`), and `wait` returns a latched word even when signaled before the child's first wait (`:332-337`). A child that hasn't run yet cannot miss the signal, so no race was opened. **Sound.**

### `park_at_ambient` / Phase-9 failure arms — loud and terminal

`suspend_thread` (`scheduler.rs:3140`) on the running current thread hits the `ThreadState::Running` arm: marks `Suspended`, `do_switch_inner`s away — off the ready queue, terminal; the trailing `loop { yield_now() }` becomes unreachable. If `tcb_suspend` itself fails (see n-URX-R1-1b) the park degrades to a *loud* elevated spin rather than the silent one R-URX-4 flagged. The Phase-9 demote failure routes to `park_at_ambient`, which retries the demote and applies the same suspend fallback — correct, no path soaks at 140. Park census re-derived: 43 `park_at_ambient();` sites verified by independent count (`census:gauntlet_park_at_ambient_sites` = "43"). **Sound.**

### Class census — zero unbounded yield-waits reachable at elevation

Whole-tree scan for `yield_now` inside a loop reachable above ambient: every `for`/`while`/`loop` carrying `yield_now()` in `gauntlet.rs` was attributed to its containing function and its caller's priority. Elevated-window remainder after the merge: only `park_at_ambient`'s post-demote/post-suspend tail. All other sites are ambient — spawned payload/test threads (default 128), the `r01c2-runtime` cfg paths (never elevate), `spawn_role_twins`/`validate_registry_reply_failure` (pre-elevation callsites), the bounded doomed-spin (2M cap, ambient), and the now-ambient console settles + `con_simulate_type`. `census:gauntlet_elevated_settle_yields` re-derived 6→0 — independent scan of the two still-elevated bodies confirms 0. No closures hide yield loops; no `#[cfg]` site in the elevated window other than `r01c2-runtime` (ambient). **Census: 0. Sound** — modulo the two ambient survivors noted below.

### Defect pins and shifted censuses — re-derived at merged truth

- `r_uart_rx_r1.rs` asserts the post-fix shape (bounded `for _ in 0..CON_PUSH_TRIES`, `-> bool`, both callers `con_fail!`, demote-before-first-settle ordering, demote failure `con_fail!`) — verified against the merged source.
- `r_rev_uart_rx_1.rs::defect_con_simulate_type_unbounded_elevated_wait` was re-derived in place to assert `!sim.contains("while !shmem_push(")` + the bounded/checked/demoted shape — now passes at merged truth, still fails if the fix regresses.
- Central-table cells re-derived and independently verified: park sites 42→43 (counted 43), elevated settle yields 6→0 (scanned 0), `u64::MAX` census 1263→1266 (+3 = exactly the three new demote checks: park, Phase-9, console pre-interaction), central-table users 76→77 at the merge (78 at current tip — a later merge added `r_door_3_l1`; verified against live count).
- Zero `||` disjunct shapes added anywhere in the diff — disjunct census stays at 17.

## Findings

### n-URX-R1-1a (nit) — the same `while !push { yield }` shape survives in two ambient payloads

`payload_shell.rs:124` (`while !shell_shmem_push(shell_c2p, …) { shell_yield_now(); }`) and `payload_shmem.rs:90` (`while !shmem_push(q_c2p, reply) { shmem_srv_yield_now(); }`) carry the identical unbounded push-wait shape R-URX-1 closed in `con_simulate_type`. **Not the wedge class**: both producers run at ambient-128 in spawned payload threads, so each yield requeues behind every equal-priority peer — the ambient consumer still gets its turn; the mechanism (strict-priority re-pick over a lower band) does not apply. Residual blast radius is a single ambient thread burning its slice if its consumer is dead (which only happens post-`con_fail!` teardown, where the sibling threads are already error-looping). Recorded so a hardening lane can apply the same bounded-retry pattern; census-pinned at 2 (`census:bootcheck_ambient_push_yield_waits`).

### n-URX-R1-1b (nit) — `park_at_ambient`'s fallback-of-the-fallback still yields at 140

If `tcb_set_priority` fails **and** the `tcb_suspend` fallback also fails, the helper lands in `loop { yield_now() }` still elevated — a loud wedge (WARNING precedes it) instead of a silent one. Unreachable in current kernel semantics: self-suspending a `Running`+`current` thread always succeeds in `suspend_thread` (the `is_migrating`/pre-block/generation refusals cannot apply to the running caller, and `q.current == Some(idx)` holds for self). A `loop { core::hint::spin_loop() }`-style no-reschedule tail would close even the theoretical arm; recorded as a note only.

## What verified clean (no findings)

- Both `con_simulate_type` call sites check the bool; lapse message is literal and site-distinguishing.
- `sys_wait`/`SYS_WAIT` parks `BlockedOnNotification`; the console's `wait` consumes the latched signal word — the post-push `SYS_SIGNAL` cannot be lost even if delivered before the console's first wait.
- `r01c2_sender_loop` and all `#[cfg(feature = "r01c2-runtime")]` bodies never elevate.
- `reg_doomed_client_entry` at pri 200 does a deadline-bounded SYS_CALL then self-demotes to 60 and suspends; its tail yield-loop is unreachable-if-suspended and at 60 if reached.
- Ledger row `| uart-rx-r1 |` at END; sidecar carries TIMESTAMP/BASE/BRANCH/VERDICT/GATES with verbatim tails; MODS/ROWS/END inserts sorted; Re-aim markers present on every touched cell.

## Pins

`kernel/tests/r01a-host/src/r_rev_uart_rx_r1_1.rs` — 7 tests: bounded-retry + legible-lapse pins; kb-ring producer census + demote-covers-producers ordering; removed-settle non-load-bearing proof via notification-latch kernel needles (`signal_and_consume` `word |= bits`, `wait` consume-latched) and the surviving blocking syncs; loud+terminal demote-failure arms (gauntlet shape + `suspend_thread` Running-arm kernel needle); elevated yield-wait class census (gauntlet unbounded-push `while` = 0, ambient payload survivors = `census:bootcheck_ambient_push_yield_waits`); defect-pin post-fix re-derivation check; lane bookkeeping.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`; `bash tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel --target x86_64-unknown-none` ×4 profiles (default, virtio, bringup-self-tests, iommu-program); `cargo check` for veridian-shared, shell, userland_rt, assistant, init, registry, bootcheck; crate tests `crates/veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`. Verbatim tails in `kernel/logs/solo-integration/rev-uart-rx-r1-1.cmd.txt`. Branch only — no base merge.
