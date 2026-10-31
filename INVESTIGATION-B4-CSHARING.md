# INVESTIGATION B-4 — use-after-free via a shared `cspace_root`

**Read-only investigation, report only.** No source file is modified by this
engagement; this document is the sole artifact.

| Field | Value |
|---|---|
| Base commit | `36c9ab3` (phase19 19.0 architect verdict), branch `hoplite/parion-f1e092d0` — confirmed with `git log --oneline -1` before starting |
| Question | Appendix B item B-4 of `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md`: can a second thread sharing one `cspace_root` turn the `vcpu_run_prepare` raw-pointer window into a use-after-free? |
| Method | Source reading only. No Rust toolchain exists in this environment (`which cargo rustc rustup` is empty), so **nothing here was compiled, booted, or executed.** Every claim is a source citation plus a stated interleaving or impossibility argument; the distinction between "the code permits this" and "this was observed" is maintained throughout. |
| Verdict | **B-4 REAL** — see §7 |

---

## 1. The window, restated with evidence

`SYS_VCPU_RUN` (`kernel/src/syscall/mod.rs:4356-4407`):

1. `:4374` — `enter_vcpu_run(runner)` writes `VM_ACTIVE_VCPU_ENTERING = u64::MAX`
   into the runner's `tcb.active_vcpu`, under that thread's own `THREADS` lock
   (`sched/scheduler.rs:1715-1724`, `vm.rs:354`, `vm.rs:362-368`). This happens
   **before** `CAP_SPACE`.
2. `:4383` — `CAP_SPACE.lock()`.
3. `:4384` — `vcpu_run_prepare` (`cap/space.rs:2153-2186`) resolves the `Vcpu`
   cap, updates the marker to the real vCPU id (`:2179`), and returns three raw
   pointers into the registry arrays (`:2181-2185`).
4. `:4391` — the `CAP_SPACE` guard is dropped (comment at `:4392`).
5. `:4393` — `VcpuObject::run(ctx.vcpu, …)` dereferences `ctx.vcpu` immediately:
   `let mut latch = latch_ptr.lock();` at `vm.rs:884`, and only then reads
   `dying` at `:889` and writes `run_state = Entered` at `:900`.

Between 4 and 5 the runner holds a `*mut VcpuObject` into
`CapabilitySpace::vcpus` with no lock held and the object still reading
`run_state == Parked`. `park_preflight` gates on `run_state` only
(`cap/space.rs:3292`, `:3320`); it never consults `active_vcpu`. If a
`destroy_cspace` completes ranks 1 during that window, `free_vcpu` executes
`self.vcpus[(vcpu_id - 1) as usize] = None` (`cap/space.rs:3378`), dropping the
object and freeing the slot for reuse, and step 5 dereferences it.

So the whole question is whether a *second* thread can reach
`destroy_cspace(R)` while a first thread using root `R` is inside that window.

## 2. Q1 — Can two threads share one `cspace_root`? **Yes.**

`Tcb::cspace_root` is `Option<Capability>` (`sched/tcb.rs:192`), initialised
`None` (`:398`), written only through `Tcb::set_cspace` (`:476-478`). Four
writers, all traced to an entry point:

| # | Writer | Reached from | What it writes |
|---|---|---|---|
| 1 | `sched/scheduler.rs:1628` in `create_user_thread` (`:1602`) | `loader/mod.rs:205` and `component/consumer.rs:519` — boot only | the freshly created root cap from `create_root_cspace` (`loader/mod.rs:181`, `consumer.rs:539`) |
| 2 | `sched/scheduler.rs:1680` in `create_managed_user_thread` (`:1661`) | **`syscall/mod.rs:1006`, the `SYS_TCB_CREATE` arm**; also `:4794` (self-test) | `cspace_root` resolved at `syscall/mod.rs:973` as **`current_cspace_root()` — the caller's own root, cloned** |
| 3 | `sched/scheduler.rs:2753` in `configure_user_thread` (`:2729`) | **`syscall/mod.rs:1609`, the `SYS_TCB_CONFIGURE` arm** | `cspace_root_override`, resolved at `syscall/mod.rs:1534-1541` from `R8` as **any `CapType::CNode` cap the caller holds with `READ`** |
| 4 | `syscall/mod.rs:5072`, restored at `:5168` | `cspace_dispatch_self_test`, inside `run_bringup_self_tests` (`main.rs:117`, `#[cfg(feature = "bringup-self-tests")]`, enabled by nothing) | test-only |

Writer 2 is decisive on its own: `SYS_TCB_CREATE` is the ordinary way a process
gets a second thread, and it *always* hands the child the parent's root.
`Capability` is `Clone` (`cap/capability.rs:227`) and `current_cspace_root`
clones it (`syscall/helpers.rs:13-17`), so both TCBs end up holding a capability
with the same `object_ref`.

Writer 3 is what makes sharing *arbitrary*: the override needs only `READ` on a
`CNode` cap (`syscall/mod.rs:1537`), and the only isolation check is
`ensure_tcb_target_isolation` (`syscall/helpers.rs:234-246`), which admits the
call when `caller_root == target_root` **or** the `Tcb` cap carries `REVOKE`. A
process configuring *its own* thread always satisfies the first clause,
whatever CNode cap it names in `R8`.

**There is no check anywhere that a CSpace root is used by at most one thread.**
`rg -n 'cspace_root' kernel/src` returns 40 lines; none of them counts, refuses,
or records sharers.

## 3. Q2 — What does `SYS_PROCESS_EXIT` destroy? A **CSpace**, gated on a **VSpace**.

`SYS_PROCESS_EXIT` (`syscall/mod.rs:1044-1115`):

- `:1053-1056` — `own_vspace = current_vspace_root()`
- `:1057-1060` — `own_cspace = current_cspace_root()?.object_ref`
- `:1066-1084` — the sibling gate: for every thread index other than self, read
  `(tcb.vspace_root, tcb.state)` (`:1072-1074`) and treat it as a sibling **iff
  `vs == own_vspace`** (`:1075`). Each sibling is passed to
  `scheduler::delete_thread(idx)` (`:1080`); any failure sets `sibling_running`.
- `:1085-1090` — if any sibling refused deletion, the exit is refused fail-closed.
- `:1094` — `record_pending_exit(self_idx, own_vspace)`.
- `:1103` — **`destroy_cspace(own_cspace)`**.

`destroy_cspace` (`cap/space.rs:2867-3164`) then walks the CNode tree rooted at
`own_cspace` (`:2874-2894`), collects every capability in it as a teardown
candidate (`:2896-2915`), and frees the referenced objects. Its gates are:

- the A3 refusal if any candidate is a `Tcb` **capability** (`:2908-2914`);
- `dma_domain_teardown_preflight` (`:2949`);
- `park_preflight` (`:2954`), which gates on vCPU `run_state`.

None of them asks whether another *thread* is currently using this CSpace root.

**This is the mismatch.** The unit of destruction is the CSpace; the unit of the
liveness gate is the VSpace. The gate is therefore correct only while
"one CSpace ⇔ one VSpace" holds, and §2 shows nothing enforces that
correspondence.

## 4. What genuinely protects the common case

Credit where due: when the sharer *is* on the same VSpace — the plain
`SYS_TCB_CREATE` case, which is by far the likeliest configuration — the
protection is real and it is structural, not a state-race:

`delete_thread` (`sched/scheduler.rs:2942-3020`) refuses twice on the runner
marker:

- preflight, `:2957-2959`: `if entry.tcb.active_vcpu.load(Acquire) != 0 { return
  Err("thread is inside a vCPU run") }`
- authoritative gate under both scheduler locks, `:3013-3019`: same test, with
  the `dying` mark undone before returning.

Because `enter_vcpu_run` writes the marker at `syscall/mod.rs:4374` **before**
`CAP_SPACE` is taken and the `ActiveVcpuGuard` clears it only on drop at
`:4406` (`vm.rs:376-380`), the marker is non-zero across the entire window of
§1 — including step 4→5. So a same-VSpace sibling's exit hits
`delete_thread(...) = Err` at `syscall/mod.rs:1080`, sets `sibling_running`, and
is refused at `:1085-1089`. The vCPU is never freed.

The design proposal's Appendix B called this "unprovable from source"; it is now
provable, and the answer for the same-VSpace case is that B-4 does **not**
apply. The problem is entirely that `active_vcpu` is consulted only through
`delete_thread`, and `delete_thread` is only ever reached for threads selected
by a **VSpace** comparison.

## 5. Q3 — The interleaving

Two constructions. Both use only documented syscalls, and every step cites the
check it satisfies.

### 5.1 Variant A — two cooperating processes, CSpace donated over IPC (primary)

Preconditions: two processes P1 (thread A, root `R1`, vspace `V1`) and P2
(thread B, root `R2`, vspace `V2`), an IPC endpoint between them, and at least
two CPUs actually scheduling threads (see §6).

| Step | Actor | Syscall | Check satisfied |
|---|---|---|---|
| 1 | P1 | IPC-send its root CNode self-cap to P2 | the self-cap is inserted with `CapRights::ALL` (`cap/space.rs:644-646`), so it has `GRANT`, which is what `resolve_ipc_send_caps` requires (`cap/space.rs:564-566`). `deposit_ipc_caps_transactional` excludes only `SharedFrame` (`:2383-2385`) and imposes an extra `REVOKE` rule only on `Frame` (`:2386-2393`). **`CNode` caps transfer freely.** |
| 2 | P2 (B) | `SYS_RETYPE` → a `Tcb` object; `SYS_TCB_CREATE` → thread C | C gets `cspace_root = R2`, `vspace_root = V2` (`syscall/mod.rs:973-986`, `:1006-1012`) |
| 3 | P2 (B) | `SYS_TCB_CONFIGURE` on C with `R8` = the donated `R1` CNode cap, `R10 = 0` | `ensure_tcb_target_isolation(caller_root = R2, target_root = R2, …)` passes on the first clause (`syscall/helpers.rs:239`). `R10 = 0` keeps C's own VSpace (`syscall/mod.rs:1510-1523`). `R8` needs only `READ` (`:1537`). C is `Inactive`, so `configure_user_thread`'s `Running` refusal (`scheduler.rs:2740-2742`) does not fire. **C now has `cspace_root = R1`, `vspace_root = V2`.** |
| 4 | P2 (B) | `SYS_TCB_START` on C | same isolation clause (`syscall/mod.rs` `SYS_TCB_START` arm), `start_thread` (`scheduler.rs:2761`) |
| 5 | P2 (B) | block on IPC receive | so the §3 sibling gate can delete B rather than refuse |
| 6 | P1 (A) | `SYS_VCPU_RUN` | enters the §1 window on CPU 0 |
| 7 | P2 (C) | `SYS_PROCESS_EXIT` on CPU 1 | `own_vspace = V2`, `own_cspace = R1`. The sibling scan (`syscall/mod.rs:1067-1084`) compares `vspace_root` against `V2`: it finds B (blocked → `delete_thread` succeeds) and **never examines A, whose VSpace is `V1`.** `sibling_running` stays false. |
| 8 | kernel | `destroy_cspace(R1)` at `syscall/mod.rs:1103` | `R1`'s tree holds no `Tcb` capability (P1 never retyped one), so the A3 refusal at `cap/space.rs:2908-2914` does not fire. `park_preflight` reads A's vCPU as `Parked` (A has not reached `vm.rs:900`) → sets `dying` (`:3300`) and returns `Ok`. |
| 9 | kernel | rank 1 → `free_vcpu` (`cap/space.rs:3347-3381`) | `object_referenced_valid(Vcpu, …)` is false — A's `Vcpu` cap lived in `R1`'s tree and was cleared in phase 2b (`:2956-2970`). `detach()` succeeds because `dying` is set (`vm.rs:1032-1036`). `self.vcpus[(id-1)] = None` at `:3378`. |
| 10 | P1 (A) | `VcpuObject::run` → `latch_ptr.lock()` at `vm.rs:884` | **dereference of a freed registry slot.** |

Step 10 is a use-after-free on kernel static memory. It escalates from
"read/write a `None`-tagged `Option<VcpuObject>`" to full type confusion as soon
as any thread allocates a new `Vcpu` into the same slot: `alloc_object` is
first-fit into the first `None` (`cap/space.rs:256-264`) and, at this commit,
carries no generation — which is exactly what R-19-1 exists to fix, and is why
the two findings compound.

### 5.2 Variant B — one process, second VSpace (no IPC needed)

If P1 would rather not involve a second process:

1. A calls `SYS_VSPACE_CREATE` → `V2`, registered with
   `owner_cspace_root = R1` (`syscall/mod.rs:2228-2246`, `helpers.rs:173-189`).
2. A maps code and stack into `V2` with `SYS_VSPACE_MAP_FRAME`.
3. A creates thread C with `SYS_TCB_CREATE` (`cspace_root = R1`), then
   `SYS_TCB_CONFIGURE` with `R10 = V2`, accepted because
   `caller_can_use_vspace` finds the registry entry
   (`helpers.rs:191-205`, `:207-224`).
4. A revokes the `Tcb` cap it retyped in step 3, so `R1`'s tree carries no `Tcb`
   candidate: `SYS_CNODE_REVOKE` (`syscall/mod.rs:1841`) →
   `revoke_cap_in_slot` (`cap/space.rs:2292-2343`) revokes the cap's own CDT
   node at `:2322` and the sweep at `:2325-2339` removes the cap from its slot,
   because retyped caps get a *root* CDT node from `ensure_root_cdt_node`
   (`:430`, `:358-367`). Thread C survives — the `TcbObject` registry entry and
   its `bound_thread_idx` are untouched by a cap revoke.
5. Steps 6-10 of Variant A.

Variant B needs more plumbing (a working second address space) but no second
process and no IPC. Variant A needs no page-table work at all.

## 6. Preconditions, stated honestly

- **Two CPUs actually running threads.** The window of §1 executes with
  `RFLAGS.IF = 0` — `IA32_FMASK = 0x200` is written at
  `arch/x86_64/syscall.rs:46-48` and `syscall_entry` (`:66-135`) never issues
  `sti` — so thread A cannot be preempted inside it. The interleaving therefore
  requires a genuinely concurrent CPU. This tree supports and exercises that:
  APs enter `ap_idle_loop` (`arch/x86_64/smp.rs:1983`, `:2320`,
  `sched/scheduler.rs:3135`) and pull ready work via `yield_now` (`:3164`),
  and `docs/ring0/KERNEL_INVARIANTS.md:174` records a QEMU `-smp 4` boot with
  APs 1, 2 and 3 online. Threads are created with `assigned_cpu = 0`
  (`scheduler.rs:1631`, `:1682`), so the two threads must end up on different
  CPUs via work stealing (`handle_pull_task_ipi`, `scheduler.rs:3566`) or
  placement. On a single-CPU boot B-4 is not reachable.
- **A `Vm`/`Vcpu` must exist in the donated CSpace.** `SYS_VCPU_RUN` is the only
  path that lets a raw kernel-object pointer outlive the `CAP_SPACE` guard, so
  B-4 is specific to the Vm family.
- **Not executed.** No boot, no test, no PoC. Every step above is justified by a
  source citation of the check it passes, and the report says so rather than
  claiming an observed exploit.

## 7. Verdict

**B-4 REAL.**

The barrier that stops the same-VSpace case is structural and sound — the
`active_vcpu` marker, set before `CAP_SPACE` and checked twice in
`delete_thread` (`scheduler.rs:2957-2959`, `:3013-3019`). But it is reachable
only through `delete_thread`, and `SYS_PROCESS_EXIT` selects the threads it
passes to `delete_thread` by comparing **`vspace_root`**
(`syscall/mod.rs:1071-1078`) while destroying a **CSpace**
(`:1057-1060`, `:1103`). Two threads can share a `cspace_root` and hold
different `vspace_root`s using only `SYS_TCB_CREATE`, `SYS_TCB_CONFIGURE`,
`SYS_VSPACE_CREATE` and ordinary IPC, none of which restricts the pairing
(§2). Nothing else in `destroy_cspace` examines thread state.

This is not a "conventional" verdict. A conventional barrier would be a policy
that current callers happen to respect; here the ABI *offers* the configuration
that breaks the gate, to an unprivileged caller, through documented syscalls
whose own checks all pass.

Severity: **critical if a multi-CPU profile is in scope** — an unprivileged ring-3
pair frees a live kernel object and then dereferences it, with slot reuse
available immediately (no generation at this commit). It is unreachable on a
uniprocessor boot.

## 8. Minimal fix direction

In order of cost, smallest first. The first is sufficient on its own.

1. **Gate the destroy on the CSpace, not the VSpace.** In `SYS_PROCESS_EXIT`,
   select siblings by `thread_cspace_root_id(idx) == own_cspace`
   (`syscall/helpers.rs:226-232`) **in addition to** the existing
   `vspace_root == own_vspace` test (`syscall/mod.rs:1075`). Both resources are
   being torn down — the VSpace by the post-switch reaper, the CSpace by
   `destroy_cspace` — so both deserve a sibling gate. One extra comparison in a
   loop that already reads the TCB. This makes every sharer flow through
   `delete_thread` and therefore through the `active_vcpu` gate.
2. **Gate `park_preflight` on `active_vcpu` too, not only `run_state`.**
   Defence in depth, and it closes the same window against any *future*
   `destroy_cspace` trigger rather than just this one. The marker is per-thread
   and the vCPU id is what the runner stores (`cap/space.rs:2179`), so the check
   is "is any thread's `active_vcpu` equal to this vCPU id" — a bounded scan of
   `MAX_THREADS`, executed only for `Vm`/`Vcpu` candidates. Refuse the teardown
   if so, exactly as the `Entered` check does at `:3296-3298`.
3. **Make the invariant explicit.** Either record the sharer count on the root
   CNode object and refuse `destroy_cspace` while it exceeds one, or state in
   `docs/ring0/` that a CSpace root may be shared and that every teardown gate
   must therefore be CSpace-keyed. The bug is that the code assumed the
   correspondence without writing it down anywhere.

Fix 1 is a two-line change and I would land it first, independently of Phase 19.

## 9. Q5 — The same window versus other concurrent mutations

Only pursued because B-4 resolved cleanly; same evidence standard.

**`SYS_VCPU_PAUSE` — safe.** `vcpu_pause` (`cap/space.rs:2190-2216`) runs
entirely under `CAP_SPACE` and takes the vCPU latch at `:2211` before reading
`dying` at `:2212`. The runner takes the same latch at `vm.rs:884`. The two are
latch-serialised, and pause never frees the object — it sets a marker. No UAF,
and no torn read: `VcpuLatch` is a plain `bool` + enum behind a `spin::Mutex`
(`vm.rs:277-281`), so the mutex supplies the ordering.

**Cap revoke mid-run — safe today, and *only* because revoke reclaims nothing.**
`SYS_CNODE_REVOKE` → `revoke_cap_in_slot` (`cap/space.rs:2292-2343`) removes the
`Vcpu` capability and stops there. The `VcpuObject` stays in the registry, so
the runner's raw pointer stays valid and the run completes. This is finding F-3
of the external audit acting as an accidental safety property.

**This is a live hazard for R-19-3.** The ratified proposal makes
`CNode::revoke` run the reclaim pass (`DESIGN-PROPOSAL-FOUNDATION-REPAIR.md`
§3.3), which is exactly what closes F-3 — and which turns `SYS_CNODE_REVOKE`
into a *second* trigger for the §1 window. Worse, that trigger needs no VSpace
trick and no second process at all: **a thread can revoke its own `Vcpu` cap
from another thread in the same CSpace and the same VSpace**, because the
reclaim pass has no sibling gate whatsoever — the VSpace scan lives in
`SYS_PROCESS_EXIT` (`syscall/mod.rs:1066-1090`), not in `destroy_cspace` or in
any shared pass. Fix 2 of §8 is therefore not optional for Phase 19: the
`active_vcpu` check must live inside `park_preflight`, where both triggers
reach it, before the revoke trigger is wired up.

**Other `CAP_SPACE`-escaping pointers — none found.** `vcpu_run_prepare`
(`cap/space.rs:2181-2185`) is the only function in `kernel/src/cap/` that
returns raw pointers to registry objects; every other accessor
(`with_frame_mut`, `with_endpoint_mut`, `with_notification_mut`,
`with_tcb_object_mut`, `cap/space.rs:2673-2780`) executes its closure with the
guard held. The `run_cpu_mask` atomic on `VmObject` (`vm.rs`, read at
`cap/space.rs:3391`) is read under `CAP_SPACE` on the teardown side and is not a
pointer. So the Vm-family run path is the sole instance of this shape.

## 10. Summary for the phase plan

| Item | Status |
|---|---|
| Two threads may share one `cspace_root` | **Yes** — `SYS_TCB_CREATE` always does it (`syscall/mod.rs:973`, `:1006`); `SYS_TCB_CONFIGURE` allows any `READ`-held CNode cap (`:1534-1541`) |
| A shared root may pair with different VSpaces | **Yes** — `SYS_TCB_CONFIGURE` `R10` (`:1510-1532`) or a donated CNode cap over IPC (§5.1) |
| `SYS_PROCESS_EXIT`'s sibling gate covers them | **No** — it compares `vspace_root` (`:1075`) while destroying a CSpace (`:1103`) |
| `destroy_cspace` has its own thread gate | **No** — `cap/space.rs:2867-3164` gates on `Tcb` caps, DMA quiescence and vCPU `run_state` only |
| The same-VSpace case is protected | **Yes, structurally** — `active_vcpu` checked in `delete_thread` (`scheduler.rs:2957`, `:3013`) |
| Verdict | **B-4 REAL**, critical on multi-CPU, unreachable on `-smp 1` |
| Minimal fix | CSpace-keyed sibling gate (§8.1), plus `active_vcpu` inside `park_preflight` (§8.2) |
| Blocking for Phase 19 | **Yes** — R-19-3 wires the reclaim pass into `CNode::revoke`, creating a second trigger that needs no VSpace mismatch (§9) |
