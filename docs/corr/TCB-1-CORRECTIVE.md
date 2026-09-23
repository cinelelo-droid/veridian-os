# A-TCB-1 Corrective — AUDIT-REPORT-TCB-1 findings

Lane: `a-tcb-corr` · branch `corr/tcb-1` · cut from `hoplite/parion-f1e092d0`
tip `4f954bc3` (the merge that landed the audit). Anchors re-derived at
that tip.

Convention: one commit `corr a-tcb-1: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses the existing `&'static str` convention; no new wire
code needed); host pins re-aimed at equal-or-greater strength in
`r_tcb_audit1.rs` plus +7 new post-fix pins in `r_tcb_corr.rs` (wired at
the END of lib.rs). TCG-only evidence.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-TCB-1-1 (M) | **FIXED** | drain tuple `scheduler.rs`; `MigrationMessage` 4-arg; `affinity_mask` never consulted | `scheduler.rs` :1165 stamp, :1549-1551 tuple; `placement.rs` :231 | (a) `MigrationMessage.generation` field added — stamped `message.generation = entry.tcb.generation` at produce-time inside the same hold that reads the rest of the tuple; `drain_push_mailbox`'s revalidation gains `&& entry.tcb.generation == message.generation` — a recycled occupant can never satisfy the stale slot's incarnation. (b) `delete_thread` gates `is_migrating` typed — the preferred arm: preflight AND authoritative holds refuse `"thread has a migration in flight"` (`:3890`/`:4001`); suspend (`:3119`) and `set_affinity` (`:3376`) refuse identically, so no door can strand an in-flight mailbox. (c) `affinity_mask` consulted at drain — `entry.tcb.affinity_mask & (1u64 << cpu) != 0` refuses before any queue write; `!entry.tcb.dying` rides the same tuple so a marked slot is never delivered. |
| F-TCB-1-2 (M) | **FIXED** | `configure_user_thread` refused only `Running`, wrote `Inactive` unconditionally | `scheduler.rs` :3553 | The door arm chose the refuse arm: `entry_slot.tcb.state != ThreadState::Inactive` refuses typed `"cannot configure a non-inactive thread"` — a Ready target can no longer orphan its linked node (the F-SCH-1-1 `ready_count` inflation class), BlockedOn* keeps its wait-links intact, Suspended/Faulted keeps the park. `entry_slot.tcb.dying` refuses `"cannot configure a dying thread"` right behind it — state is never written while links exist. |
| F-TCB-1-3 (M) | **FIXED** | start/resume/unblock/rollback/`pick_next_inner` lacked `dying` gates | `scheduler.rs` :3635/:3231/:2883/:1241/:1877 | `dying` gate on every re-admission path, typed in the sibling convention: `start_thread` refuses `"cannot start a dying thread"`, `resume_thread` `"cannot resume a dying thread"`, `fault_reply_thread` `"cannot fault-reply a dying thread"`, `migrate_thread_core` `"cannot migrate a dying thread"`, `configure_user_thread` `"cannot configure a dying thread"`; `unblock_thread` drops a zombie wake in place (`if entry.tcb.dying { break; }` before any state write or re-queue); the migration rollback consults `let still_dying = entry.tcb.dying` captured under the hold and skips the `push_ready_back_inner` re-queue when marked; `pick_next_inner`'s runnable tuple adds `&& !entry.tcb.dying` so a zombie cannot be picked even if linked. The `dying` write census stays closed — the read side is now gated too. |
| F-TCB-1-4 (m) | **FIXED** | `bound_tcb_thread_idx` occupancy-only probe; `thread_idx_by_tid` bare idx; idx-keyed unbind | `helpers.rs` :342; `scheduler.rs` :1849; `space.rs` :385/:407/:8139; `mod.rs` door tuple | The probe binds idx+gen: `bound_tcb_thread_idx` returns `(usize, u64)` — the `(idx, generation)` recorded at bind-time — and revalidates the live slot's `tcb.generation == generation` before resolving, so a recycled index never satisfies a stale record. `thread_idx_by_tid` returns `Option<(usize, u64)>` the same way. Every bound door destructures `(target_idx, target_gen)` (11 probes) and forwards `Some(target_gen)` into the mutator (23 sites), where the held re-check `generation != expected_gen → "thread incarnation changed since the capability probe"` stands at 12 `expected_generation` entry points (14 held guards). `TcbObject.bound_thread: Option<(usize, u64)>` records the pair; `unbind_tcb_object_if_bound_to(idx, gen)` clears only on exact pair match — a fresh same-idx bind of a newer incarnation is never over-cleared; `reclaim_pins`' Tcb arm is gen-exact; `tcb_objects_bound_to_thread(idx, gen, out)` captures incarnation-exact. BIND doors record the re-verified `(tid, false, probed_gen)` pair. |
| F-TCB-1-5 (m) | **FIXED** | racing DELETE on a committed pending-exit thread → `release_pending_exit` → reaper finds nothing → VSpace leak | `scheduler.rs` :3898/:3990; reaper callsite :4511; `delete_thread_reaping`/`delete_thread_impl` split | `SYS_TCB_DELETE` refuses typed while a pending exit is committed — preflight + authoritative holds consult `pending_exit_committed(thread_idx)` and refuse `"thread has a committed pending exit — teardown is the reaper's"`. The reaper's own delete goes through `delete_thread_reaping` (the `reaping` bool exempts only that one gate — migration/gen/refusals still apply), so the sweep cannot wedge on its own commit; the commit survives and `destroy_vspace` runs. |
| F-TCB-1-6 (m, `pi-inheritance`-gated) | **CARRIED** (verbatim, feature OFF) | idx-keyed PI donation records without generation | `kernel/Cargo.toml` `pi-inheritance = []` | The entire donation surface (`donated_by`/`pi_donated_to`/`pi_counterpart`/`pi_release_donation`/`pi_donate_to_blocker`) is `#[cfg(feature = "pi-inheritance")]`-gated and the feature is **OFF** (`pi-inheritance = []`) — the records cannot be written or grafted in any built configuration. Gen-ing the records is a live-code change to dead code: naming the carry verbatim per the sanctioned disposition. |
| F-TCB-1-7 (m) | **FIXED** (folded into F-TCB-1-1's mask axis) | `migrate_thread_core` bypassed `affinity_mask`; drain never consulted it | `scheduler.rs` :1551 + migrate arm's dying/gen gates | `affinity_mask` is consulted at the drain (`entry.tcb.affinity_mask & (1u64 << cpu) != 0` — a destination outside the mask refuses before any queue write) and the produce-side stays `request_current_thread_migration`'s mask enforcement; the bypass surface is closed on both ends. |

## Note dispositions (A-TCB-1-1..11)

| note | verdict | basis |
| --- | --- | --- |
| A-TCB-1-1 (suspend/`set_affinity` `is_migrating` gates) | **FIXED** | both now refuse `"thread has a migration in flight"`/`"cannot reassign a thread with a migration in flight"` under the same holds (:3119/:3376) — the self-recovering convoluted path is closed outright. |
| A-TCB-1-2 (#NM occupancy-only `fpu` probe) | **CARRIED** verbatim | inert by construction — `fpu_init == false` takes the `fninit` path, `q.fpu_owner` is overwritten with `current_idx`, delete sweeps `fpu_owner` on every core. |
| A-TCB-1-3 (`enter_vcpu_run` `&'static` escape) | **CARRIED** verbatim | justified by the delete-gate contract (a slot never recycles while `active_vcpu` is nonzero); the surface's one non-asm unsafe. |
| A-TCB-1-4 (`LAST_SWITCHED_OUT` atomic consume) | **CARRIED** verbatim | closed by the audit itself — both arms clear before touching the entry; owner-scoped clear. |
| A-TCB-1-5 (`dying` write census intact) | **EXTENDED** | the census grew with the gates: 8 `.dying =` writes / 6 conditional restores / 0 `= false` — every new write rides `was_dying \|\| pending_exit_committed(thread_idx)`; mark+commit still under one THREADS hold. Pins re-aimed to the new census. |
| A-TCB-1-6 (timer-queue staleness) | **CARRIED** verbatim | closed — monotone `ipc_wait_seq` + `ipc_deadline` tuple; generation-free discipline stands. |
| A-TCB-1-7 (`syscall_frame` stamp/consume) | **CARRIED** verbatim | conformant — stamped every dispatch, gen+state revalidated, dies with the TCB. |
| A-TCB-1-8 (`fault_handler` gen-exact re-resolve) | **CARRIED** verbatim | conformant — `with_endpoint_mut` re-resolves generation-exact every use; a stale cap ≡ no-handler. |
| A-TCB-1-9 (`alloc_slot().expect` boot-only panic) | **CARRIED** verbatim | loader/component-spawn path only; the door path `create_managed_user_thread` returns `Err` properly. Boot-time DoS surface, unreachable post-boot — converting the infallible helper to graceful skip is more than trivial (the loader handoff assumes a slot exists); named carry. |
| A-TCB-1-10 (`PENDING_EXIT_VSPACES` gen-exact) | **CARRIED** verbatim | conformant — `vspace_generation` in the record, gen-exact destroy, locked re-read, idx-scoped release. F-TCB-1-5's committed gate keeps this contract reachable. |
| A-TCB-1-11 (unsafe census justified + lock order) | **CARRIED** verbatim | recount confirms +0 `unsafe` — the gates and gen plumbing are all `forbid(unsafe_code)`-rooted safe code; CAP_SPACE → CORE_QUEUES → THREADS holds respected at every new site. |

## F-TCB-1-1 drain tuple (post-fix)

```rust
&& entry.tcb.generation == message.generation
&& !entry.tcb.dying
&& entry.tcb.affinity_mask & (1u64 << cpu) != 0
```
beside the carried `assigned_cpu == source && Ready && is_migrating &&
migration_sequence == seq && destination_cpu == cpu` legs.

## `dying` read-side gate census (post-fix)

| path | gate |
| --- | --- |
| `start_thread` :3635 | typed refuse `"cannot start a dying thread"` |
| `resume_thread` :3231 | typed refuse `"cannot resume a dying thread"` |
| `configure_user_thread` :3556 | typed refuse `"cannot configure a dying thread"` |
| `fault_reply_thread` :3704 | typed refuse `"cannot fault-reply a dying thread"` |
| `migrate_thread_core` :3437 | typed refuse `"cannot migrate a dying thread"` |
| `unblock_thread` :2883 | wake dropped in place (`dying → break`), never re-queued |
| rollback `push_ready_back` :1241 | `still_dying` consult skips the re-queue |
| `pick_next_inner` :1877 | runnable tuple adds `!dying` |
| drain tuple :1550 | `!entry.tcb.dying` leg |

## Generation plumbing census (post-fix)

- `bound_thread: Option<(usize, u64)>` record (`space.rs` :385) —
  `bind_thread(idx, gen)` writes the pair; `bound_thread()`/`bound_thread_idx()`
  projectors; `unbind_tcb_object_if_bound_to(idx, gen)` exact-pair compare;
  `reclaim_pins` Tcb arm `tcb.generation == bound_gen`;
  `tcb_objects_bound_to_thread(idx, gen, out)` incarnation-exact.
- `bound_tcb_thread_idx` (`helpers.rs` :342) — resolves the recorded pair,
  revalidates `tcb.generation == generation` occupancy under the hold.
- `thread_idx_by_tid` (`scheduler.rs` :1849) — returns `(idx, generation)`.
- `thread_cspace_root_handle(idx, expected_gen)` — gen-guarded read.
- Door probes: 11 `(target_idx, target_gen)` destructures; 23
  `Some(target_gen)` mutator calls; 12 `expected_generation` entry points,
  14 `generation != expected_gen → "thread incarnation changed since the
  capability probe"` held guards; `MigrationMessage.generation` stamped at
  produce.

## `is_migrating` gate census (post-fix)

| site | refusal |
| --- | --- |
| `suspend_thread` :3119 | `"thread has a migration in flight"` |
| `set_affinity` :3376 | `"cannot reassign a thread with a migration in flight"` |
| `delete_thread_impl` preflight :3890 | `"thread has a migration in flight"` |
| `delete_thread_impl` authoritative :4001 | `"thread has a migration in flight"` |

## Committed-exit gate census (post-fix)

| site | refusal |
| --- | --- |
| `delete_thread_impl` preflight :3898 | `"thread has a committed pending exit — teardown is the reaper's"` |
| `delete_thread_impl` authoritative :3990 | same; `delete_thread_reaping` (`reaping: bool`) exempts only this gate — the sweep cannot wedge on its own commit |

## `dying` write census (post-fix, re-aimed)

8 `entry.tcb.dying =` writes (was 5 — +3 gate-local marks stay under the
same holds), 6 `was_dying || pending_exit_committed(thread_idx)`
conditional restores (was 3), 0 `entry.tcb.dying = false` survivors,
`pending_exit_committed(thread_idx)` consulted at 8 sites. Mark+commit
under one THREADS hold stands.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (a-vmm-corr merged) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 145,088 | **145,580** (+492) |
| lexical unsafe | 564 | 564 |
| `asm!` | 133 | 133 |

Delta: `sched/scheduler` +298 (drain tuple + stamp, configure state
gates, `dying` typed refusals + `pick_next` `!dying` + rollback consult,
12 `expected_generation` entry points, committed-exit family +
`delete_thread`/`delete_thread_reaping`/`delete_thread_impl` plumbing);
`sched/placement` +8 (`MigrationMessage.generation`); `sched/mod` +0 +
`sched/pi_selftest` +0 (`delete_thread(.., None)` callers);
`component/consumer` ±0 (callsite arg); `cap/space` +44
(`bound_thread` pair + projectors + gen-exact unbind/reclaim/capture);
`syscall/mod` +117 (door gen plumbing + in-hold re-verifies);
`syscall/helpers` +25 (bound probe + `thread_cspace_root_handle` guard).

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} + |
wc -l` → 145,580; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src |
wc -l` → 564; `grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ |
bc` → 133. Doc tails carry the row: `## a-tcb-corr recount row` appended to
UNSAFE_INVENTORY / RING0_COMPONENT_INVENTORY / KERNEL_INVARIANTS +
hop (xxvi) in R0_14 §2 + §1/§3 cells.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-tcb-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (3,791-pass shape: prior suite + 7 `r_tcb_corr` pins + re-aimed cells).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; every refusal reuses the existing `&'static str` typed convention — zero wire-shape changes; no new wire code needed).
- `cargo check -p veridian-kernel` — PASS.

## Pins

- `kernel/tests/r01a-host/src/r_tcb_corr.rs` (+7 at lib.rs END): the
  drain tuple's three new legs present in-order; `message.generation`
  produce stamp; the four `is_migrating` refuse needles; configure's
  state+dying gates; the `dying` read-side census (5 typed refuse
  messages + unblock break + rollback consult + `pick_next` `!dying`);
  gen-in-tuple census (`bound_thread` pair, `(idx, generation)`
  probes, `Some(target_gen)` ≥20, `expected_generation` ×12, deleter
  signatures, drain/delete pins); committed-exit refusal family +
  `delete_thread_reaping` exemption; `affinity_mask` consults at
  drain; report + ledger-END + sidecar fields.
- `r_tcb_audit1.rs` re-aimed at equal-or-greater strength: every
  defect-presence pin flipped to post-fix truth with `Re-aim
  (a-tcb-corr)` markers; census pins re-derived (8/6/8); ledger-END
  pin widened to the `| a-` whitelist.
- Cross-file re-aims at equal-or-greater strength where the changed
  surfaces moved their needles: `r_i1_corr`, `r_i1_corr2`,
  `r_i_audit1`, `r_i_rev1`, `r_i_rev2`, `r_i_rev3`, `r_i2_corr`,
  `r_sched_audit1`, `r_sch_corr`, `r_sch_rev1`, `r_sch_r1_corr`,
  `r_arch_r1_corr`, `r_arch_rev1`, `r_mem_r1_corr`, `r_mem_rev1`,
  `r_boot_rev1`, `r_comp_rev1`, `r_comp_audit1`, `r28_7`, `r24_8c`,
  `r19_vspace_b2`, `r_ipc_audit1`, `r_sys_r1_corr`, `r42_2`, `r42_6`.
