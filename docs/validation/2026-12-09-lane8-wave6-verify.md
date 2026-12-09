# Lane 8 Wave-6 verification — integrated tip `7635120f6`

Fresh verification (this lane changed no L1/L3/L7 production code):
test-only additions plus this report, on branch `orch2/lane8-verify6`
from `7635120f6` in worktree `/home/leonardo/wt/lane8w3`. Worktree was
clean at start (`orch2/lane8-verify5` at `163f14fae`, checked out to the
new branch from `7635120f6`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host gate
commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
unless quoted otherwise.

Scope: the three Wave-6 changes named in the lane task — Lane 3
`SYS_TCB_CONFIGURE` entry-window admission (merge `39ebbc0d2`, commit
`a77b4a101`), Lane 1 VFS B1 heap-once construction (merge `e589b2842`,
commit `50656faa8`), Lane 7 stored-plan usercopy (merge `e8a213cb5`,
commit `35a97f618`). New pins live in
`kernel/tests/r01a-host/src/lane8_wave6_pins.rs` (6 tests), registered
in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) CONFIGURE admission admitted-path + guard balance | **APPROVE** (documented walk-to-commit residual stands) |
| (2) Heap-once guard race + construction-failure state | **APPROVE** (guest runtime of the construction step unverified: no QEMU) |
| (3) Stored-plan capacity coverage | **APPROVE** (one plan-size doc nit, non-blocking) |

## (1) CONFIGURE admission — APPROVE

Wave-6 change: at the `SYS_TCB_CONFIGURE` door, before any stack
allocation and before `configure_user_thread_identity` commits the
entry, the kernel walks the resolved target VSpace under
`vspace_thread_admission_begin`, derives the entry page's
`ExecWindow` via `exec_window_for_pte_walk` (every walked level
present, user, executable), and runs `validate_entry_mapped`
(`kernel/src/syscall/mod.rs:1830-1887`, `kernel/src/sched/spawn.rs:238-271`).

### Admitted path for the guest init entry `0x400000`

| Link | Site | Fact |
|---|---|---|
| Linker base | `init/linker.ld:10`, `:4` | `. = 0x400000`; `text PT_LOAD FLAGS(5)` (R+E); `.text` emits first at the base |
| Linked ELF | release `init` ELF built from this tip (shared target cache, `301176` B) | `PT_LOAD 0x400000 R E` (filesz=memsz `0x324ae`); `__init_image_start = 0x400000`; entry `_start = 0x40e9d0` inside that segment; `INIT_HEAP` at `0x43d728` in the `RW` PT_LOAD (memsz `0x200210`) |
| Loader leaf flags | `kernel/src/loader/elf.rs:54-60` | `segment_page_flags`: always `USER|PRESENT|ACCESSED`; `NO_EXECUTE` only when `PF_X` absent — text leaf is user+executable, data leaf is NX |
| Intermediate levels | `kernel/src/mm/vmm.rs:51-52`, `map_page_no_flush` | `TABLE_FLAGS = PRESENT|WRITABLE|USER|ACCESSED` (no NX) for every created PML4E/PDPT/PDE/PT entry |
| Aux entry | `init/src/main.rs:2331` | `tcb_configure(CPTR_AUX_TCB_MANAGED, 0x400000, ..., 0, 0)` expects success in the init vspace (the `0x400000` page of the just-mapped text segment) |
| Walk derivation | `spawn.rs:238-253` | `exec_window_for_pte_walk(0x400000, [TABLE,TABLE,TABLE,USER_EXEC])` → window `[0x400000, +0x1000)`; `validate_entry_mapped` admits (shape: nonzero, canonical user range) |

Behavioral pin `wave6_guest_init_entry_0x400000_admitted_pin` drives
the production helpers over `TABLE_FLAGS`-shaped levels for both
`0x400000` and the linked `_start` `0x40e9d0`. Huge-leaf walks
(2-level 1 GiB / 3-level 2 MiB) admit through the same per-level
rule and are pinned by Lane 3's `tcb_configure_door_huge_leaf_walk_admitted`.

Caller sweep (no entry mapped after configure): every production
`SYS_TCB_CONFIGURE` caller in `init` was checked — `vspace_root == 0`
sites configure init-image entries in the inherit (init) vspace;
explicit-vspace sites map code pages with `FRAME_MAP_EXEC` before
configure (`init/src/loader.rs:168-207,517-640` agent/driver ELFs,
kernel clears NX for `FRAME_MAP_EXEC` at `syscall/mod.rs:2725-2734`;
`main.rs` registry/echo/shmem/console/shell loaders, EXEC loops at
`5565`/`5601` precede configures at `5685`/`5704`;
`map_init_image_into_vspace` at `3289`/`3706` precedes `3309`/`3726`).

### Guard balance on all exits from the arm segment

`vspace_thread_admission_begin` (`vmm.rs:963-975`) counts only on
success (destroying → `false`, no increment; unregistered root →
`true`, no count — kernel/active-PML4 path). In the CONFIGURE arm
(`mod.rs:1843-1849`) the segment between successful begin and end
contains exactly one statement, the read-only `inspect_page` walk:
no `return`, no `?`. The arm's only `u64::MAX` return inside the
segment is the `!begin` refusal itself, where no count was taken.
Every post-end refusal (entry validation `1886`, cspace lookup,
stack provisioning, identity commit) runs with the guard already
released; `scheduler::configure_user_thread_identity` takes its own
balanced begin/end pair on every exit (`scheduler.rs:3162-3200`:
stale-generation, not-found, active/dying, and success paths each
end exactly once; same shape in `create_user_thread` /
`create_managed_user_thread`). Pinned by
`wave6_configure_guard_balanced_no_leak_exit_pin` (exactly one
begin/end pair in the arm; no `return` between walk and end; guard
released before pure validation).

Caveats, both non-blocking and unchanged from Lane 3's documentation:
a panic/fault inside `inspect_page` (trusted kernel page-table walk
over a cap-decoded root) would skip the `end` — a kernel panic path,
not a reachable syscall return; and a concurrent owner unmap/remap
between walk and identity commit is serialised only against VSpace
teardown, not page-table edits (`sched/spawn.rs` module docs).

## (2) Heap-once — APPROVE

Wave-6 change: `init_heap_once()` (`init/src/main.rs:2120-2126`)
guards `libveridian::allocator::init_heap(INIT_HEAP, INIT_HEAP_SIZE)`
behind `INIT_HEAP_READY.swap(true, AcqRel)`; `boot_vfs_server` calls
it before `VfsServer::new()` and the configure closure
(`main.rs:2135-2200`); `init/Cargo.toml` links `veridian-vfs-proto`;
`GUEST_SERVER_CONSTRUCTIBLE = true`, `GUEST_TRANSPORT_PRESENT`
unchanged `false` (`init/src/vfs_boot.rs:101,103`).

### Race analysis: no concurrent caller can exist today

Enumeration (pinned by `wave6_heap_once_has_single_call_site_pin`):
`boot_vfs_server();` occurs exactly once in `init/src/main.rs` (in
`sender_loop`, after console/shell validation, `main.rs:2479`);
`init_heap_once();` exactly once (inside the executor, `:2148`);
`libveridian::allocator::init_heap(` exactly once in the init
binary. `llm_agent`/`vision_agent` are separate ELFs spawned into
child vspaces with their own allocator globals — they never touch
init's `INIT_HEAP_READY` or `INIT_HEAP`. So the swap-before-init
window has no second caller at the boot moment.

Even hypothetically, the window is benign for allocations:
`init_heap` takes the `LockedHeap` mutex across the init
(`libveridian/src/allocator.rs:7-11`), so a concurrent allocation
blocks until init completes; and the swap guarantees `init` itself
runs at most once (a second `Heap::init` would panic — linked-list
allocator asserts against double init). Alignment is not a defect:
the linked `INIT_HEAP` symbol sits at `0x43d728` (8-aligned) inside
the `RW` PT_LOAD, and `HoleList::new` aligns the hole bottom up
internally, truncating the usable size accordingly.

### Construction failure leaves no partial Ready

The configure closure runs namespace → bind → register → mount →
bind-credentials (`main.rs:2168-2190`); any `VfsError` short-circuits
to `StepOutcome::Failed` → `advance` yields `Fallback(ConstructServer)`
→ executor prints and returns. The partially configured `VfsServer`
is a local value that drops at arm end — no statics, no caps, no
published state are mutated (the heap stays initialized by design;
re-init would panic). `SpawnTask`/`GrantShellCap`/`MarkReady` are
hard-wired `SeamBlocked` in the guest executor, `Fallback` is
terminal in `advance`, and `guest_route` additionally requires the
false transport flag — `Ready`/`Route::Server` is unreachable on
this build. Pinned by `wave6_vfs_construction_failure_stays_conditional_pin`.

Not verified: the construction step's guest runtime (compile/link
evidence only — init release build succeeds, `301176` B ELF; no
QEMU). `VfsServer::new()` OOM would hit the alloc-error handler
panic, not the `Failed` outcome; measured construction footprint
(`198440` B boxed pointees at `new()`, per Lane 1) vs the 2 MiB
window leaves headroom for the configure sequence's allocations.

## (3) Stored-plan capacity — APPROVE

Wave-6 change: `copy_to_user_in_vspace` pass 1 freezes chunks into a
bounded `VSpaceCopyPlan` (`MAX_VSPACE_PLAN_CHUNKS = 8`,
`kernel/src/mm/usercopy.rs:266`), pass 2a re-validates stored
destinations, pass 2b writes verbatim with no re-translation
(`usercopy.rs:427-468`). Capacity overflow reuses
`UserCopyError::BufferOverrun` — there is no distinct `PlanOverflow`
variant (by design, keeping downstream matches exhaustive).

Producer enumeration (whole tree, production + tests): the only
production call site of `copy_to_user_in_vspace` is
`write_recv_output_to_vspace` (`kernel/src/syscall/helpers.rs:359`),
called from exactly two sites (`syscall/mod.rs:3221` SYS_CALL,
`:3586` SYS_REPLY_RECV, both inside `with_tcb_mut(peer)`). It passes
`size_of::<RecvOutput>()`: `#[repr(C)]` struct at
`kernel/src/syscall/abi.rs:170-180` = 5 scalar `u64` fields +
`words: [u64; 8]` + `cap_slots: [u64; 3]` = 16×8 = **128 bytes**
(re-derived in `wave6_stored_plan_capacity_covers_sole_caller_pin`).
Worst case (offset 4095) spans 2 chunks; capacity 8 covers any
128-byte copy with 4× headroom (max reachable copy ≈ 28 KiB at a
straddle). **The capacity `BufferOverrun` is unreachable from any
production caller** — `src.len()` is a compile-time constant 128 at
the sole site; only host tests drive `build_vspace_plan` directly
past capacity, where it fails closed before any write (Lane 7 pin
`plan_capacity_exact_fit_copies_and_one_chunk_over_fails_closed`).
Even if reached, both callers log the error and wake the receiver
anyway, with the destination untouched. Pass-2a-before-write
ordering is pinned positionally by the new pin (tightening the
Wave-5 source pin).

Nit (non-blocking, doc only): the `MAX_VSPACE_PLAN_CHUNKS` comment
calls the plan a "192-byte stack value" — the chunk array is 192 B;
the struct with `user_ptr` + `chunk_count` is 208 B.

## Wave-4 sweep caveat (integrator update `9923f06fb`) — closed

The production-only `VfsError` sweep stops at `#[cfg(test)] mod tests`
with the caveat that production code after a test module would escape
it. Verified: in all 17 `crates/veridian-vfs-core/src/*.rs` files that
have a `mod tests`, it is terminal (only its closing brace follows at
column 0); `lib.rs` has none and is scanned in full. Pinned by
`wave6_vfs_sweep_test_mod_is_terminal_pin`; the sweep itself passes
(`wave4_no_vfs_error_match_arms_outside_error_rs_pin`).

## Gates run (exact commands, all from `/tmp` unless noted)

Environment for all cargo runs:
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`.

```text
cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml --lib tcb_configure_door
  -> 7 passed
cargo test --manifest-path ... --lib usercopy_plan
  -> 14 passed
cargo test --manifest-path ... --lib vfs_boot_wiring
  -> 14 passed
cargo test --manifest-path ... --lib lane8_wave5_pins
  -> 9 passed
cargo test --manifest-path ... --lib wave4_no_vfs_error
  -> 1 passed
cargo test --manifest-path ... --lib lane8_wave6_pins
  -> 6 passed (new)
cargo test --manifest-path ... --lib lane8_
  -> 38 passed (all Lane 8 pin modules)
```

Also, from the worktree: init release link with the
`tools/run-phase4-virtio.sh` RUSTFLAGS (`-Tinit/linker.ld`, entry
`_start`, static) — `cargo build -p init --target x86_64-unknown-none
--release` **OK** (301176 B ELF; readelf evidence quoted above);
`bash tools/check-cspace-slots.sh` **PASS**;
`rustfmt --edition 2024 --check` clean on the new pin file.

Full `r01a` suite not run (Lane 9 matrix owns it; filtered runs per
lane instructions). Test-binary total is consistent with the wave-6
baseline: 1470 pre-existing tests (1451 passed / 19 ignored at the
tip) + 6 new pins = 1476; no foreign-count drift observed.

## Bottom line

**APPROVE x3.** All three Wave-6 production changes hold under fresh
inspection: the CONFIGURE guard is balanced on every non-panic exit
and the `0x400000` init entry is admitted through the full chain
(linker → ELF loader flags → intermediate TABLE_FLAGS → walk);
heap-once has a single call site at the single-threaded boot moment
and construction failure cannot publish partial readiness; stored-plan
capacity (8 chunks) covers the sole production caller (fixed 128 B,
≤2 chunks) with the capacity overflow unreachable in production.
Residuals are the previously documented ones (walk-to-commit
remap race; guest boot runtime unverified without QEMU) plus one
doc-size nit. New pins: `lane8_wave6_pins` (6 tests).
