# SWE-17 Ring 3 Syscall/IPC Lifetime & Authority Hardening — Implementation Plan

**Worktree:** `C:\Users\leo1l\veridian-swe17-ring3-wt`  
**Branch:** `swe17-ring3-hardening` based on hardening-B `a32f29d`  
**Baseline issue:** `kernel/tests/r01a-host` is crashing at baseline from a neutral CWD (exit 101). This is a known gate issue to report back; **do not fix** as part of this plan.

All references below are anchored by function/constant/match-arm names. Original line numbers are stale and should not be used.

---

## Lock order reminder

`CAP_SPACE` -> `THREADS`. Never call anything that takes `CAP_SPACE` while holding a `THREADS` or `CORE_QUEUES` lock.

---

## Execution order table

| Step | Task | Commit | Dependencies | Verification |
|------|------|--------|--------------|--------------|
| 1 | T1 bringup proof | `T1-proof: multi-AP alloc_slot reservation storm` | T1 already landed | `cargo check -p veridian-kernel --target x86_64-unknown-none --features bringup-self-tests` |
| 2 | T2 | `T2: delete_thread dying-mark and queue invisibility` | — | `cargo check -p veridian-kernel --target x86_64-unknown-none` |
| 3 | T3 | `T3: SYS_TCB_SUSPEND purges IPC wait queues` | T2 | same |
| 4 | T4a | `T4a: add tcb.generation field` | — | same |
| 5 | T4b | `T4b: pop_send/pop_recv return peer generation` | T4a | same |
| 6 | T4c.1 | `T4c.1: SYS_SEND generation revalidation` | T4b | same |
| 7 | T4c.2 | `T4c.2: SYS_CALL generation revalidation` | T4b | same |
| 8 | T4c.3 | `T4c.3: SYS_REPLY_RECV generation revalidation` | T4b | same |
| 9 | T4c.4 | `T4c.4: SYS_RECV generation revalidation` | T4b | same |
| 10 | T4d | `T4d: SYS_CALL stale/no-frame branches requeue receiver before sender` | T4c.1–4 | same |
| 11 | T5 | `T5: SyscallFrame writes under peer's THREADS lock` | T4 | same |
| 12 | T6 | `T6: DMA window contiguous mapping validation` | — | `cargo check -p veridian-kernel --target x86_64-unknown-none --features "virtio,iommu-program"` |
| 13 | T7 | `T7: SYS_SET_AFFINITY TCB WRITE + isolation + online-CPU gate` | — | same |
| 14 | T8a | `T8a: feature-gate SYS_VSPACE_MAP_ANON with dev-map-anon` | — | same, also check without feature |
| 15 | T8b | `T8b: IoPort cap revocation recompute allowed_io_ranges` | — | same |
| 16 | T9 | `T9: REPLY_RECV extra_words ABI and chained cap deposit` | T4, T5 | same |
| 17 | Report | `Report: sweep, notes, and r01a-host baseline finding` | all | N/A |

---

## T1 — Bringup proof: multi-AP `alloc_slot` reservation storm

**Goal:** Prove that the `alloc_slot` T1 reservation is atomic and unique under concurrent AP contention.

**Files to modify:**
- `kernel/src/sched/mod.rs` (`self_test` and a `#[cfg(feature = "bringup-self-tests")]` helper)
- `kernel/src/sched/scheduler.rs` (expose `alloc_slot` and a hook in `ap_idle_loop`)
- `kernel/Cargo.toml` (feature already exists: `bringup-self-tests`)

**Exact code changes:**
1. In `kernel/src/sched/scheduler.rs`:
   - Change `fn alloc_slot()` to `pub(crate) fn alloc_slot() -> Option<usize>` so `sched::self_test` can call it.
   - Add a `#[cfg(feature = "bringup-self-tests")]` hook at the top of `ap_idle_loop` that drains a per-AP reservation request mailbox.
2. In `kernel/src/sched/mod.rs`:
   - Extend `self_test()` to call a new `reservation_storm()` helper gated behind `#[cfg(feature = "bringup-self-tests")]`.
   - `reservation_storm()`:
     - Determine the number of online APs (use the available online CPU mask, e.g. `mm::tlb::ONLINE_TLB_CPUS` read-only, or `placement::CORE_QUEUE_COUNT` as a conservative fallback; do **not** modify `mm/`).
     - For each online AP `cpu > 0`, publish `N` reservation slots to a per-AP static array and send the existing preemption IPI to wake the AP.
     - The AP hook calls `alloc_slot()` `N` times and stores each returned index into a static `RESERVATION_RESULTS[cpu][i]`.
     - BSP spins on `RESERVATION_DONE` until all APs report completion.
     - Collect every non-sentinel result, assert they are all `> 3` and pairwise distinct.
     - Assert the number of distinct returned indices equals `online_aps * N`.
     - Release the reserved slots by writing `*THREADS[idx].lock() = None` so the test does not permanently consume slots.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none --features bringup-self-tests`

**Commit message:** `T1-proof: multi-AP alloc_slot reservation storm`

**Notes/dependencies:** T1 (slot reservation) and T1b (placeholder invisibility) are already committed. This step only adds the bringup self-test.

---

## T2 — `delete_thread` dying-mark

**Goal:** Prevent a thread that is being deleted from being observed or re-queued in endpoint/notification wait queues.

**Files to modify:**
- `kernel/src/sched/tcb.rs`
- `kernel/src/ipc/endpoint.rs`
- `kernel/src/sched/scheduler.rs`

**Exact code changes:**
1. `kernel/src/sched/tcb.rs`: add `pub dying: bool` to `Tcb` and initialize it to `false` in `Tcb::new_internal`.
2. `kernel/src/ipc/endpoint.rs`:
   - `push_send`, `push_recv`, `push_send_already_locked`, and `push_recv_already_locked` must lock (or already hold) `THREADS[thread_idx]` and, if `entry.tcb.dying`, clear any existing `prev_blocked`/`next_blocked` and return immediately without modifying `send_*`/`recv_*` queue heads/tails.
3. `kernel/src/sched/scheduler.rs`:
   - In `delete_thread`, in the first `THREADS[thread_idx].lock()` block, set `entry.tcb.dying = true` and copy the old `state`/`cpu`.
   - Release the `THREADS` lock, then call `crate::cap::space::remove_thread_from_ipc_queues(thread_idx)` (this takes `CAP_SPACE` while no `THREADS` lock is held).
   - Re-acquire `CORE_QUEUES` and `THREADS` to finish the delete.
   - Clear `dying` is unnecessary because the slot is erased with `*thread = None`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T2: delete_thread dying-mark and endpoint invisibility`

**Notes/dependencies:** None. Foundation for T3/T4.

---

## T3 — `SYS_TCB_SUSPEND` purges wait queues

**Goal:** A suspended thread is removed from every IPC wait queue; on resume its interrupted blocking syscall returns the sentinel syscall number with no delivery.

**Files to modify:**
- `kernel/src/syscall/mod.rs`
- `docs/ring0/decisions/ADR-0004-D5a.md` (create if missing)

**Exact code changes:**
1. In `kernel/src/syscall/mod.rs`, in the `SYS_TCB_SUSPEND` match arm, after the `ensure_tcb_target_isolation` check and before `scheduler::suspend_thread(target_idx)`, add:
   ```rust
   crate::cap::space::remove_thread_from_ipc_queues(target_idx);
   ```
   This is safe because no `THREADS` or `CORE_QUEUES` lock is held.
2. In `docs/ring0/decisions/ADR-0004-D5a.md` (create the file if it does not yet exist), append exactly:
   ```
   ADR-0004-D5a (ABI): SYS_TCB_SUSPEND cancels in-flight blocking IPC — a blocked target is removed from endpoint/notification queues and, on resume, its interrupted syscall returns the preserved-frame sentinel (its own syscall number) with no delivery.
   ```

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T3: SYS_TCB_SUSPEND purges IPC wait queues`

**Notes/dependencies:** Run after T2 because the `dying` field is needed by the queue skip logic, but T3 itself does not use `dying`.

---

## T4 — Rendezvous generation revalidation

### T4a — `generation` field

**Goal:** Give every thread slot a monotonic generation counter so late pops can detect slot reuse.

**Files to modify:**
- `kernel/src/sched/tcb.rs`
- `kernel/src/sched/scheduler.rs`

**Exact code changes:**
1. `kernel/src/sched/tcb.rs`: add `pub generation: u64` to `Tcb`; initialize to `0` in `new_internal` and `reserved_placeholder`.
2. `kernel/src/sched/scheduler.rs`:
   - In `create_user_thread`, before installing the new `ThreadEntry`, take the existing `THREADS[idx]` lock, read `entry.tcb.generation`, then construct `Tcb::new(...)` with `tcb.generation = old_generation.wrapping_add(1)`.
   - Do the same in `create_managed_user_thread`.
   - `init_ap_idle` can leave the idle TCB at generation `0`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T4a: add tcb.generation field`

### T4b — `pop_send`/`pop_recv` return generation

**Goal:** Every pop captures the peer's generation at the moment it was removed from the queue.

**Files to modify:**
- `kernel/src/ipc/endpoint.rs`

**Exact code changes:**
1. Add a `PoppedPeer` struct:
   ```rust
   pub struct PoppedPeer {
       pub idx: usize,
       pub generation: u64,
   }
   ```
2. Change `pop_send` and `pop_recv` to return `Option<PoppedPeer>`.
3. In both, while the popped thread is still locked, read `entry.tcb.generation` and include it in the return value.
4. Change `pop_send_already_locked` and `pop_recv_already_locked` to take `&ThreadEntry` and also return `Option<PoppedPeer>`, reading the already-locked TCB's `generation`.
5. Update every call site that currently expects `Option<usize>`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T4b: pop_send/pop_recv return peer generation`

### T4c — Per-syscall revalidation

**Goal:** Before writing to a peer's frame or depositing capabilities, verify the popped peer is still the same TCB and still in the expected state.

**Files to modify:**
- `kernel/src/syscall/mod.rs`
- `kernel/src/ipc/endpoint.rs` (for re-queue helpers)

**Exact code changes (one commit per syscall):**

In each of `SYS_SEND`, `SYS_CALL`, `SYS_REPLY_RECV`, and `SYS_RECV`:

1. Where the code calls `pop_recv()` or `pop_send()`, capture the returned `PoppedPeer { idx, generation }`.
2. Before any of the following:
   - calling `try_deposit_received_caps`,
   - calling `tcb.set_pending_ipc`,
   - writing the peer's `SyscallFrame`,
   - setting `tcb.reply_thread`,
   - returning the reply/message words,
   call `scheduler::with_tcb_mut(peer_idx, |tcb| (tcb.generation, tcb.state))` and confirm:
   - `generation == captured.generation`, and
   - `tcb.state == ThreadState::BlockedOnReceive` (for `SYS_SEND`/`SYS_CALL`) or `ThreadState::BlockedOnSend` (for `SYS_RECV`/`SYS_REPLY_RECV`).
3. On mismatch:
   - For `SYS_CALL`: restore the popped receiver's `reply_thread` to its previous value (do not leave `Some(sender_idx)` if it was set).
   - Return `u64::MAX` from the dispatch arm.

Note: `SYS_CALL` should set `reply_thread = Some(sender_idx)` only **after** the generation/state revalidation succeeds.

**Verification per commit:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit messages:**
- `T4c.1: SYS_SEND generation revalidation`
- `T4c.2: SYS_CALL generation revalidation`
- `T4c.3: SYS_REPLY_RECV generation revalidation`
- `T4c.4: SYS_RECV generation revalidation`

### T4d — Error requeue

**Goal:** If `SYS_CALL` pops a receiver but the receiver's saved frame is not `SYS_RECV` or `SYS_REPLY_RECV`, put the receiver back on the receive queue before re-queueing the sender.

**Files to modify:**
- `kernel/src/syscall/mod.rs`

**Exact code changes:**
1. In `SYS_CALL`, in the two branches that currently requeue the sender after a stale-frame or no-frame failure:
   - First call `ep.push_recv(rx_idx)` (or `ep.push_recv(receiver_idx)` depending on binding name) to put the popped receiver back on the receive queue.
   - Then set the sender's `ipc_message`, `ipc_badge`, and `state = BlockedOnSend` and call `ep.push_send(sender_idx)`.
   - Then `scheduler::block_current(ThreadState::BlockedOnSend)` and return the preserved `frame.rax`.
2. Ensure the same ordering for the `rx_frame_addr == 0` (no saved frame) branch.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T4d: SYS_CALL stale/no-frame branches requeue receiver before sender`

---

## T5 — Frame writes under the peer's `THREADS` lock

**Goal:** Never mutate a peer's `SyscallFrame` without holding that peer's `THREADS` slot lock and re-verifying generation and state.

**Files to modify:**
- `kernel/src/syscall/helpers.rs`
- `kernel/src/syscall/mod.rs`

**Exact code changes:**
1. In `kernel/src/syscall/helpers.rs`, add:
   ```rust
   pub(super) fn with_blocked_peer_frame<F, R>(
       peer_idx: usize,
       expected_generation: u64,
       f: F,
   ) -> Result<R, &'static str>
   where
       F: FnOnce(&mut SyscallFrame) -> R,
   {
       use crate::sched::scheduler::THREADS;
       use crate::sched::tcb::{ThreadState, SyscallFrame}; // SyscallFrame is in abi.rs, re-export as needed

       let mut guard = THREADS[peer_idx].lock();
       let entry = guard.as_mut().ok_or("peer TCB missing")?;
       if entry.tcb.generation != expected_generation {
           return Err("stale peer generation");
       }
       if entry.tcb.state != ThreadState::BlockedOnReceive {
           return Err("peer is not blocked on receive");
       }
       let frame_ptr = entry.tcb.syscall_frame as *mut SyscallFrame;
       if frame_ptr.is_null() {
           return Err("peer has no saved syscall frame");
       }
       let frame = unsafe { &mut *frame_ptr };
       Ok(f(frame))
   }
   ```
2. In `kernel/src/syscall/mod.rs`:
   - Replace the raw `let rx_frame = unsafe { &mut *(rx_frame_addr as *mut SyscallFrame) }` patterns in `SYS_CALL`, `SYS_REPLY_RECV` (direct reply), and the `SYS_REPLY_RECV` chained fastpath with `helpers::with_blocked_peer_frame(...)`.
   - On `Err`, re-queue/reject as appropriate for the syscall's error path.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T5: SyscallFrame writes under peer's THREADS lock`

**Notes/dependencies:** Run after T4a/T4b so `generation` and `PoppedPeer` exist.

---

## T6 — DMA window validation

**Goal:** `SYS_VIRTIO_DMA_MAP` must only map contiguous, fully-translated, page-aligned user buffers.

**Files to modify:**
- `kernel/src/syscall/mod.rs`

**Exact code changes:**
1. In the `SYS_VIRTIO_DMA_MAP` match arm, **before** calling `dma_map_and_record`:
   - Reject if `vaddr % PAGE_SIZE != 0` or `len % PAGE_SIZE != 0` or `len == 0`.
   - `let vspace_root = current_vspace_root()?;`
   - `let vmm = PageTableManager::new_for_process(vspace_root);`
   - Translate `vaddr` once to get `first_phys`.
   - For each page `i` from `1` to `len / PAGE_SIZE - 1`:
     - Translate `vaddr + i * PAGE_SIZE`.
     - If any page is unmapped, return `u64::MAX`.
     - If `phys != first_phys + i * PAGE_SIZE`, return `u64::MAX` (reject non-contiguous physical backing).
2. Call `dma_map_and_record(cap.object_ref, vaddr, first_phys.as_u64(), len, iommu_perms)` using the validated first physical page and the original `len`.

**Verification:**
- `cargo check -p veridian-kernel --target x86_64-unknown-none --features "virtio,iommu-program"`
- The `IommuManager::map_iova` / `map_domain_range` paths were read and are confirmed to map a contiguous physical range `hpa..hpa+len` page-by-page.

**Commit message:** `T6: validate contiguous translated pages for VirtIO DMA`

---

## T7 — `SYS_SET_AFFINITY` capability gate

**Goal:** Affinity changes require a `WRITE`-right TCB capability on the target and respect inter-CSpace isolation and online-CPU constraints.

**Files to modify:**
- `kernel/src/syscall/mod.rs`

**Exact code changes:**
1. In the `SYS_SET_AFFINITY` match arm, replace the `thread_idx_by_tid` lookup with:
   ```rust
   let tcb_cap = lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)?;
   let target_idx = bound_tcb_thread_idx(&tcb_cap)?;
   let caller_root = current_cspace_root()?.object_ref;
   let target_root = thread_cspace_root_id(target_idx)?;
   ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)?;
   ```
2. `frame.rsi` remains the new affinity mask.
3. Compute an `online_mask` (read-only; do not modify `mm/`) and reject if `affinity_mask & online_mask == 0`.
4. Then call `scheduler::set_affinity(target_idx, affinity_mask)`.
5. Update the inline comment to reflect the new ABI: `RDI = TCB CPtr (WRITE), RSI = affinity mask`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T7: gate SYS_SET_AFFINITY on TCB WRITE + isolation + online CPU`

---

## T8a — `SYS_VSPACE_MAP_ANON` feature gate

**Goal:** Hide the anonymous-mapping syscall behind a development-only feature.

**Files to modify:**
- `kernel/src/syscall/mod.rs`
- `kernel/Cargo.toml`

**Exact code changes:**
1. In `kernel/Cargo.toml` `[features]` section, add:
   ```toml
   dev-map-anon = []
   ```
   Keep it off by default.
2. In `kernel/src/syscall/mod.rs`, wrap the entire `SYS_VSPACE_MAP_ANON` match arm in `#[cfg(feature = "dev-map-anon")]`.
3. In the fall-through `_ =>` arm, the unsupported syscall number already returns `u64::MAX`; `SYS_VSPACE_MAP_ANON` (39) should now hit that path when the feature is off.

**Verification:**
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
- `cargo check -p veridian-kernel --target x86_64-unknown-none --features dev-map-anon`

**Commit message:** `T8a: feature-gate SYS_VSPACE_MAP_ANON as dev-map-anon`

---

## T8b — IoPort revocation recompute

**Goal:** After `SYS_CNODE_REVOKE` removes one or more `IoPort` capabilities, recompute every affected thread's `allowed_io_ranges` from the remaining `IoPort` capabilities in that CSpace.

**Files to modify:**
- `kernel/src/cap/space.rs`

**Exact code changes:**
1. In `CapabilitySpace::revoke_cap_in_slot`:
   - While iterating `self.cnodes` and removing slots whose `cdt_node` is now invalid, record each removed `CapType::IoPort` capability's `(start, end)` range in a local `heapless::Vec`.
2. Release `CDT` and `self` (the `CAP_SPACE` guard).
3. **Phase 1 — collect affected roots:**
   - For `thread_idx` in `0..MAX_THREADS`, lock `THREADS[thread_idx]`, and if the TCB's `cspace_root` is some CNode and any `allowed_io_ranges` slot matches a removed range, record `(thread_idx, root_cnode_id)` in a local list. Release each `THREADS` lock before moving on.
4. **Phase 2 — compute remaining ranges per root:**
   - Acquire `CAP_SPACE`.
   - For each distinct `root_cnode_id`, traverse that CSpace (starting from the root CNode and recursing through `CapType::CNode` slots) and collect all still-present `CapType::IoPort` `(start, end)` ranges into a per-root `Vec`.
   - Release `CAP_SPACE`.
5. **Phase 3 — rewrite TCBs:**
   - For each affected `(thread_idx, root_cnode_id)`, lock `THREADS[thread_idx]` and set `tcb.allowed_io_ranges` to the first four ranges from the computed per-root list; any unused slots become `(0, 0)`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T8b: recompute allowed_io_ranges after IoPort cap revocation`

**Notes/dependencies:** The only entry is `SYS_CNODE_REVOKE` -> `crate::cap::space::revoke_cap_in_slot`; the dispatch arm does not change.

---

## T9 — `REPLY_RECV` ABI + chained handoff

**Goal:** Reject `extra_words > 0` in `SYS_REPLY_RECV` and correctly deposit capabilities in the chained-receive fastpath.

**Files to modify:**
- `kernel/src/syscall/mod.rs`

**Exact code changes:**
1. In `SYS_REPLY_RECV`, after reading `extra_words = frame.r10 as usize` and validating `<= 7`, add:
   ```rust
   if extra_words > 0 {
       crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: extra_words > 0 is not supported in this ABI");
       return u64::MAX;
   }
   ```
   (The current body ignores `extra_words`; this makes the unsupported case explicit.)
2. In the `SYS_REPLY_RECV` chained fastpath (`reply_idx` is `Some`, receiver is `BlockedOnReceive`, but a next client is also waiting):
   - After `pop_send()` returns the next client `next_idx`, read the full message from `scheduler::with_tcb_mut(next_idx, |tcb| (tcb.ipc_message.clone(), tcb.ipc_badge))`.
   - Call `try_deposit_received_caps(next_idx, server_idx, &next_message)` to deposit the next client's transferred capabilities into the server's CSpace.
   - On deposit error, re-queue the popped client with `ep.push_send(next_idx)`, log, and return `u64::MAX`.
   - On success, use `next_message` (and `next_message.badge`) for `write_recv_output` and for populating the server's `frame` return registers (`frame.rdx`, `frame.rsi`, `frame.rdi`, `frame.r8`, `frame.r9`, `frame.r10`, `frame.r12`, `frame.r13`, `frame.r14`).
   - Set the server's `reply_thread = Some(next_idx)` and the next client's `state = ThreadState::BlockedOnReceive`.

**Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none`

**Commit message:** `T9: REPLY_RECV extra_words rejection and chained cap deposit`

**Notes/dependencies:** Uses T4 generation revalidation and T5 `with_blocked_peer_frame` where the next client's frame is accessed.

---

## Final report-back step

**Goal:** Close the cycle, verify the branch state, and report the baseline `r01a-host` failure without attempting a fix.

**Actions:**
1. Run `cargo check -p veridian-kernel --target x86_64-unknown-none` one final time.
2. Confirm `git status --short` shows only the intended changes and that each task is its own commit.
3. Reproduce and note the neutral-CWD `kernel/tests/r01a-host` crash (exit 101).
4. Append the ADR-0004-D5a line if it was not already present.

**Commit message:** `T9-report: sweep and r01a-host baseline finding`

**Deliverable:** Push the `swe17-ring3-hardening` branch and report back that:
- T2–T9 and the T1 bringup proof are planned in this `PLAN.md` only (no code was changed during this step);
- `r01a-host` is failing at baseline (exit 101) and is a gate issue to be handled separately.
