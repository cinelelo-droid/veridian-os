# Lane-09 — Kernel heap / Rust `alloc` error path audit

**Scope.** Earlier lane-09 rounds closed the PMM boundary (order>0
contract + predictor, `None` propagation, shootdown refusal). This
round covers the *Rust allocation* path: `#[alloc_error_handler]`,
Box/Vec/String failure behaviour, and the kernel's bounded-collection
analogues — anywhere a resource admission failure could panic or wedge.

## Heap model

**The kernel links no `alloc` crate.** `extern crate alloc` is
commented out in `kernel/src/main.rs:8`; `mm::heap` is removed
(`kernel/src/mm/mod.rs`). Every runtime structure is a fixed-capacity
`heapless` collection or a static array; PMM frames back page tables
and stacks but are *not* a Rust heap. There is therefore no kernel
`#[global_allocator]` and no `#[alloc_error_handler]` — a kernel
`Vec::push` OOM cannot exist; the honest analogue is bounded-collection
admission refusal.

**The only Rust `alloc` heap is userland** — `libveridian::allocator`
(`linked_list_allocator::LockedHeap`) over a fixed arena the loader
maps once at spawn (`AGENT_HEAP_BASE`, zeroed RW, out of the system
manager's dedicated untyped slots — ADR-0005). Sizes are build
constants (`shared/src/syscall_abi.rs`): `LLM_HEAP_SIZE` = 16 MiB,
`VISION_HEAP_SIZE` = 2 MiB. The arena **never grows** — a Layout the
free list cannot satisfy calls `#[alloc_error_handler]`, a per-TASK
panic (the kernel is untouched). `init` links libveridian but declares
no `alloc` and never allocates; `bootloader` has its own UEFI-side
allocator (different failure domain, out of scope).

## `#[alloc_error_handler]` hardening

`libveridian/src/allocator.rs`: Box/Vec/String failure panics *in the
task*, and the task `#[panic_handler]`s print a fixed banner and drop
`PanicInfo` — so the handler now emits
`[MM] heap alloc error size=.. align=..` through `SYS_PRINT`
(`syscalls::print`, no allocation, no task lock) **before** panicking.
The digits come from the allocation-free `libveridian::dec::u64_to_dec`
(its own module so the host harness can mount it without the
`#[global_allocator]` attributes).

## Hardened surfaces (runtime, typed refusal)

* **`scheduler::arm_ipc_timeout` -> `bool`** (`sched/scheduler.rs`):
  the per-core `timer_queue` (`heapless::BinaryHeap`,
  `MAX_TIMERS = 256`) is the kernel's bounded deadline book. A full
  queue used to degrade a requested bounded IPC wait into a silent
  *unbounded* block. Now: push failure runs `purge_stale_timer_events`
  (drops every event the `ipc_deadline` authority calls dead —
  delivered/consumed/re-armed/migrated/dying — via the pure predicate
  `placement::timer_event_is_live_for_purge`, host-mountable), prints
  `[MM] timer queue full on cpu=N — purged stale events (kept=K)`, and
  retries. Residual refusal stamps `ipc_timed_out` (making the
  already-committed queue link stale to every `is_live_waiter` gate),
  prints `[MM] timer queue exhausted`, returns `false`.
* **`arm_ipc_timeout_from_frame` -> `bool`** (`syscall/mod.rs`): on
  refusal it unlinks the waiter with the generation-pinned
  `remove_timed_out_thread_from_ipc_queues` sweep, then **consumes**
  the mark via `take_ipc_timeout` (same dead-wait drain as a real
  timeout resume — raced `pending_ipc`/`reply_thread`/bit stores die
  with the wait) so a later unbounded wait cannot misread the leftover
  flag. All **10** bounded-wait arm sites refuse with the new typed
  `SYS_ERR_TIMER_EXHAUSTED` (`u64::MAX - 11`, both ABI twins documented
  identically); SYS_CALL arms additionally roll back the published
  `reply_thread` pairing; the reply-recv re-pin arm keeps the pin (a
  retrying SYS_REPLY_RECV can still complete).

## Pinned surfaces (bounded by construction, not heap)

* `endpoint.rs` woken-drain `push` — `heapless::Vec<PoppedPeer,
  MAX_THREADS>` filled by a loop bounded `0..MAX_THREADS`: overflow is
  unreachable by bound equality; the `let _ =` receipt now carries the
  invariant comment (widen the loop bound only with `woken`).
* Boot-critical paths stay honest panics; feature-gated self-test
  `.unwrap()`/`assert_eq!` are diagnostics, not runtime surfaces.

## Probes (feature-gated, default off)

* `lane09-timer-queue-probe` (`sched/timer_queue_probe.rs`, QEMU
  profile `lane09-timer-queue`): runs once after `sched::init`; arms a
  live deadline on the BSP idle slot through the real path, saturates
  the queue with stale events to a clean refusal, re-arms
  (refusal→purge→retry succeeds, `len=2`), drains, prints ordered
  `[LANE09] timer-queue:*` markers ending `verdict=PASS`.
* `lane09-heap-oom-probe` (`llm_agent`, forwarded by
  `create-disk.ps1`; kernel declares an empty same-named feature so the
  shared `-KernelFeatures` token validates): inside the real task right
  after heap-init (before the >120s smoke/bench stages, so the
  evidence stays inside the QEMU marker window) — `try_reserve_exact(LLM_HEAP_SIZE+1)` must
  return `Err` (typed refusal, no panic), then an infallible `vec!`
  past the arena reaches the handler → `[MM] heap alloc error
  size=.. align=..` → task `PANIC!`. QEMU profile `lane09-heap-oom`.

## Evidence

* Host: `kernel/tests/r01a-host/src/lane09_heap_alloc.rs` — 11 tests
  (purge predicate truth table, drain model, full-queue-always-purgeable
  structural bound, `u64_to_dec` digits incl. `u64::MAX`, and source
  pins: marker-before-panic ordering, no-`alloc` kernel, typed arm +
  all-10-sites refusal + flag consumption, ABI `-11` twin pin, woken
  bound pin, probe wiring). Suite total: 1997 passed / 0 failed
  (19 ignored) + 19 compile-fail doctests.
* QEMU (`lane09-timer-queue`, lane09 worktree, debug build): serial
  showed the ordered chain `begin cpu=0 cap=256` → `live-arm
  ok=true deadline=1000000` → `stale-fill filled=255 refused=true` →
  `[MM] timer queue full on cpu=0 — purged stale events (kept=1)` →
  `re-arm-after-purge ok=true len=2` → `cleanup drained=true
  deadline-clear=true` → `verdict=PASS`, then full boot to the
  interactive shell — post-exhaustion liveness proof. Formal gate:
  `ci-boot-smoke.ps1 -Markers lane09-timer-queue -KernelFeatures
  lane09-timer-queue-probe` → PASS, 18/18 ordered markers.
* QEMU (`lane09-heap-oom`): `try_reserve refused=yes` →
  `forcing infallible alloc past arena size` → `[MM] heap alloc error
  size=` → `[llm_agent] PANIC!` — gate PASS, 17/17 ordered markers.
* `cargo check -p veridian-kernel -Z build-std` (nightly-2026-09-02):
  clean default and with `--features lane09-timer-queue-probe` /
  `lane09-frame-exhaustion-probe` / `lane09-heap-oom-probe`.
* `llm_agent` check: clean default and with `--features
  lane09-heap-oom-probe`.

## Residual

The post-purge refusal is unreachable in the current model
(`MAX_TIMERS >= MAX_THREADS`, one armed deadline per thread ⇒ a full
queue always holds a purgeable entry — pinned by
`full_queue_always_contains_a_purgeable_entry`); it stays as the honest
typed refusal for any future bound relaxation. The userspace panic
banner still drops `PanicInfo` — acceptable: the `[MM]` marker carries
the OOM identity before it.
