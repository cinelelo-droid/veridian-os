# Lane 8 Wave-3 verification — integrated tip `d964dba47`

Fresh verification (this lane changed no L2/L3/L7 production code):
test-only additions plus this report, on branch `orch2/lane8-verify3`
from `d964dba47a77151e36f80a7e3880c7db932e5037` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start. No QEMU run
(QEMU absent); no BOOTED or INTERACTIVELY-VALIDATED claim anywhere in
this report. All gate commands ran from `/tmp` with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`
(shared target) unless quoted otherwise.

## Verdicts

| Item | Verdict |
|---|---|
| (1) L3 sweep wiring: lock order + sole-erase invariant | **APPROVE** (one wording observation, non-blocking) |
| (2) L7 `BOUND_INTERRUPTS` irqsave completeness | **APPROVE** (no missed site found) |
| (3) L2 root-clamp security review + escape matrix | **APPROVE** (contract notes, non-blocking) |

## (1) L3 sweep wiring — APPROVE

Wave-3 change under review: `4f9349193` (merge `d14ad2698`) wires the
guarded abandoned-waiter sweep into `delete_thread_identified_inner`
in `kernel/src/sched/scheduler.rs`.

### Lock-order audit (TCB → EXIT_NOTICES never nested-held)

`EXIT_NOTICES.lock()` has exactly five sites, all in
`kernel/src/sched/scheduler.rs` (grep over all of `kernel/` finds no
other holder):

| Site | Function | Lock discipline |
|---|---|---|
| 3929 | `note_thread_exit` | Lock in a block, `record_exit`, drop, then `unblock_thread_exact` outside the block — no TCB lock taken under the table lock |
| 3948 | `exit_wait_register` | Single tail-expression lock; table ops are pure (no scheduler callback) |
| 3957 | `exit_wait_claim` | Single tail-expression lock; pure table op |
| 3979 | `release_claimed_exit_notice` | Single tail-expression lock; pure table op |
| 4007 | `sweep_abandoned_exit_waiter` | TCB evidence captured first (below), table lock taken after |

The new sweep entry (`scheduler.rs:3995`) captures
`(slot_present, generation_matches, dying)` from `THREADS.get(..).lock()`
into a `Copy` tuple; that statement ends (releasing the TCB guard)
before `EXIT_NOTICES.lock()` is taken for
`sweep_abandoned_waiter_guarded`. Capture and table lock are sequential,
never nested — the same pattern as `note_thread_exit`. The
`SYS_EXIT_WAIT` door arm (`kernel/src/syscall/mod.rs:1264`) likewise
publishes wait state via `with_tcb_mut` closures that complete before
`exit_wait_register` is called. No site holds either lock while taking
the other, in either direction.

Capture-to-sweep window: if a concurrent deleter erases and recycles
the slot between capture and sweep, the guarded sweep matches on the
full waiter `TcbIdentity` (index + generation) inside the table, so a
recycled incarnation's records cannot be freed; if the concurrent
deleter already swept, this sweep frees 0. Fail-closed evidence shape
(`deleted_waiter_sweep_admissible` = `slot_present &&
generation_matches && dying`, `lifetime.rs:662`) refuses every other
shape. Ordering inside the funnel is pinned by the new host test:
phase-1 `dying = true` (3506) < `sweep_abandoned_exit_waiter(identity)`
(3525) < kill-stamp `note_thread_exit` (3538), so a self-waited death
stages `Unclaimed` instead of being freed as a met record.

### Sole-erase-site invariant — holds for post-publication erase

Grep of `kernel/src/sched/scheduler.rs` for slot clearing finds three
`= None` sites, of which exactly one erases a published thread:

- `scheduler.rs:3599` (`*thread = None`, delete-funnel phase 3,
  identity re-validated under the same lock): **the sole
  post-publication erase**. All delete callers funnel through
  `delete_thread_identified_inner` (`delete_thread`,
  `delete_thread_identified`, `delete_thread_identified_after_vspace_destroy`,
  reaper at 4072).
- `scheduler.rs:1805` (`*THREADS[idx].lock() = None`): create-path
  enqueue-failure rollback of a slot published moments earlier in the
  same function and never handed out (identity returns `Err`). No exit
  record can name it. Pre-publication rollback, not a delete bypass.
- `scheduler.rs:994` (`*THREADS[idxs[i]].lock() = None`):
  R01S alloc-storm self-test release of storm claims. Test slots, not
  published threads.

The raw `sweep_abandoned_waiter` has no production caller (only the
guarded form calls it, `lifetime.rs:905`; remaining callers are host
tests). Production can therefore only sweep with TCB-lock evidence.

### Observation (wording, non-blocking)

The commit message claims the funnel is the "sole `dying = true`"
site. Grep finds a second production writer:
`kernel/src/syscall/mod.rs:1241` in `SYS_PROCESS_EXIT`, where a thread
marks itself dying, stamps its orderly exit, and blocks permanently
`Inactive`. This is safe: `delete_admissible` explicitly allows the
already-dying retry (`lifetime.rs:271`), the reaper later deletes the
incarnation through the same funnel, and the funnel sweep then frees
any records where the self-exited thread was the waiter. The window is
process-exit teardown latency on a bounded table, not a leak. The
code is APPROVED; the "sole dying=true" phrasing should read "sole
delete-funnel dying publication". No code change requested from this
lane (L3 code out of scope).

## (2) L7 irqsave completeness — APPROVE

Wave-3 change under review: `1b6154e70` (merge `0e637e19d`) masks the
two thread-context `BOUND_INTERRUPTS` holders.

Grep over all of `kernel/src/` finds exactly three
`BOUND_INTERRUPTS.lock()` sites (declaration at `abi.rs:123` is not a
lock):

| Site | Context | Masking | Verdict |
|---|---|---|---|
| `syscall/mod.rs:2876` (SYS_INTERRUPT_BIND arm) | Thread/syscall | Whole registry section inside `without_interrupts` (2875); `bind_slot` + `configure_irq` under lock as before | Masked ✓ |
| `syscall/abi.rs:139` (`release_interrupts_for_thread`) | Thread (sole caller: delete funnel after slot erase, `scheduler.rs:3609` region) | Whole release inside `without_interrupts` (138) | Masked ✓ |
| `syscall/mod.rs:5186` (`trigger_hardware_interrupt`) | IRQ only: callers `idt.rs:172` (vectors 33–47) and `timer.rs:92` (tick, IRQ 1) | Lock-only, block-scoped copy-out; then notification/TCB locks taken sequentially after drop | Correctly unmasked ✓ |

Completeness checks beyond the Lane 7 pins (which count only
`mod.rs`+`abi.rs`):

- Whole-tree count is still 3 — no fourth holder exists in any other
  `kernel/src` file. Indirect helpers `irq_registry::bind_slot` /
  `release_for_thread` take `&mut` registry slices and have only the
  two masked production callers above; the single registry insert site
  is `irq_registry.rs:69`.
- `trigger_hardware_interrupt(` occurs exactly 3 times in the tree
  (definition + the two IRQ-context callers). No thread-context caller
  exists, so the lock-only path is never entered with interrupts
  enabled from thread context.
- `without_interrupts` (`arch/x86_64/interrupts.rs:620`) saves IF,
  `cli`s only if it was set, and restores only then — nesting-safe.
- Bind-arm lock ordering: owner resolution (`with_tcb_mut`) completes
  before the masked section; release call site runs after the funnel's
  queue/TCB lock block has dropped. Sequential in both cases.

No missed site found. Non-blocking observation: the bind arm keeps
`configure_irq` and `serial_println!` inside the masked+locked section
(pre-existing behavior, explicitly preserved by the fix); print
duration extends the masked window but cannot wedge, since the IRQ
handler spins only until the bounded section ends. Unrelated oddity
found by the whole-tree walk: `kernel/src/test.rs` is a 52-byte UTF-16
file (commit `29cb87987`); it holds no registry lock. The new pins read
the tree lossily so this file cannot masquerade as a violation.

## (3) L2 root-clamp security review — APPROVE

Engine under review: `normalize_inner`
(`crates/veridian-vfs-core/src/path.rs:384`), exposed as
`resolve_path_bytes` (`resolve.rs:42`, distinct error per fault class)
and `normalize_path_bytes` (legacy `InvalidPath` view).

Structural guarantees (read directly, not assumed):

- `NormalizedPath` fields are private; the only production constructor
  is `normalize_inner` itself (`path.rs:486`) plus the `EMPTY`
  sentinel. No caller can hand-build a path containing a `..`
  component.
- Only emitted components are pushed; `.` components are skipped and
  `..` components pop or refuse — never emitted. Output invariant:
  no `.` or `..` component (pinned by the new matrix).
- Absolute inputs (first byte `/`) clamp at the root: `..` at depth 0
  is a no-op. Relative inputs refuse with `PathEscapesRoot` at depth 0.
  First byte decides; there is no mixed mode.
- There is no percent-decoding, backslash-separator handling, or
  Unicode normalization anywhere in the crate (grep: the only
  `decode_*` is `decode_open_flags`, unrelated). `%2e`, `%2f`, `\`,
  and overlong UTF-8 slash bytes `0xC0 0xAF` are ordinary component
  bytes to this engine.
- Defense in depth: the client resolves on `open_bytes`
  (`client.rs:162`); create/mkdir/unlink/rename take raw `PathRef`
  descriptors, but every server handler re-runs the same engine on the
  raw bytes (`server.rs` handle_open 3876, handle_create 4320,
  handle_mkdir 4427, handle_unlink 4500, handle_rmdir 4586,
  handle_rename 4668+4672 for both paths). A client that skips the
  gate still cannot push an escaping path past the server.

### New escape-attempt matrix (7 tests, all pass)

Added to `resolve.rs` test module (test-only; production code byte-
identical in behavior — the diff is entirely inside `#[cfg(test)]`):

- Absolute clamp: `/..` → `/`, `/../../..` → `/`, `/../a` → `/a`,
  `/a/b/../../..` → `/`, `//..//a` → `/a`, `/./../../a` → `/a`,
  `/a/./b/../../c` → `/c`, `/a/../../../b` → `/b`.
- Relative reject (`PathEscapesRoot`): `..`, `../a`, `../`, `..//a`,
  `../../etc/passwd`, `a/../../b`, `a/../..`, `./../a`,
  `a/b/../../../c`, `a/./../../b`.
- Within-base relative: `a/../b` → `b`; exact-to-base climbs
  (`a/..`, `a/b/../..`, `./a/..`) → `EmptyPath`, a distinct error —
  never a clamp, never an escape.
- Dot look-alikes stay plain names: `...`, `..a`, `a..`, `.a`, `.. `
  (trailing space); `/..a/../b` → `/b` (the `..` pops the plain name
  `..a`, nothing more).
- Encoded forms stay literal: `/%2e%2e/a`, `/..%2fetc`,
  `/%2e%2e%2fetc`, `%2e%2e/%2e%2e/etc`, `..%2f..%2fetc`,
  `%2fetc%2fpasswd` all resolve to themselves as plain components.
- Backslash / overlong slash stay literal: `..\..\etc`, `a\..\b`,
  `/a\../b`, `/a<C0 AF>../b` are single literal components (a real
  `/` still splits; `/a<C0 AF>b/../c` → `/c`).
- Control bytes (`< 0x20`) reject as `InvalidPath` before any climbing,
  including `../a<0x01>` — the scan precedes the walk.

Every accepted output is additionally asserted to contain no `.` or
`..` component. Predictions were derived from the engine source
before running; all 7 passed on first run.

### Contract notes (non-blocking)

- Absolute clamp (vs reject) is the documented Wave-7 contract and is
  safe here because output stays absolute and component-clean; it is
  a semantics choice for L2 to keep owning, not a defect.
- Encoded-form safety rests on "no downstream decoding". That holds
  end to end today (server re-runs this engine on raw bytes). If any
  future layer percent-decodes or treats `\` as a separator, these
  pinned-literal tests will fail loudly at this layer — which is the
  intended tripwire. Recorded here so the assumption is explicit.

## Gates (exact commands and observed results)

From `/tmp`, shared target `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`CARGO_BUILD_JOBS=3`:

1. L2 matrix (after one `cargo clean -p veridian-vfs-proto` — removed
   1336 files / 671.7 MiB — because the shared-target binary predated
   the new tests and filtered them out; counts then matched baseline
   exactly):
   `cargo test --manifest-path /home/leonardo/wt/lane8w3/crates/veridian-vfs-core/Cargo.toml test_escape`
   → **7 passed; 0 failed** (1213 filtered out).
2. Full vfs-core:
   `cargo test --manifest-path /home/leonardo/wt/lane8w3/crates/veridian-vfs-core/Cargo.toml`
   → **1220 passed; 0 failed; 0 ignored** (= 1213 baseline + 7 new),
   plus a second binary with 1 passed. Exit 0.
3. New L3/L7 pins:
   `RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave3`
   → **5 passed; 0 failed** (1329 filtered out).
4. Existing targeted suites, same r01a command with filter:
   `exit_notify` → **23 passed**; `sec01_irq_lock` → **5 passed**;
   `exit_wait_door` → **11 passed**. 0 failed in each.
5. Full r01a-host:
   `RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml`
   → **1315 passed; 0 failed; 19 ignored** (= 1310 baseline + 5 new),
   doctests 19 passed / 1 ignored in the trailing binaries. Exit 0.
   Counts match the stated baseline relatively, so no foreign-count
   clean was needed for this package.
6. Kernel `cargo check --target x86_64-unknown-none`: **NOT RUN** —
   disk fell to 229 MiB free (100% used) during the shared-target
   rebuilds above, with no cached `veridian-kernel` none-target
   artifacts present. This lane's diff touches zero production sources
   (see Files), so the check would re-verify byte-identical production
   code already gated green at integration (`0e637e19d` merges record
   green gates). Recorded as a disk blocker for the orchestrator, not
   as a pass.

## Files changed (test-only + this report)

- `crates/veridian-vfs-core/src/resolve.rs` — 7 escape-matrix tests
  appended inside the existing `#[cfg(test)]` module; no production
  code change.
- `kernel/tests/r01a-host/src/lane8_wave3_pins.rs` — new: 3 L3
  wiring pins + 2 L7 whole-tree pins (source-grep style, std-only).
- `kernel/tests/r01a-host/src/lib.rs` — registers the new module.
- `docs/validation/2026-12-09-lane8-wave3-verify.md` — this report.

No L2/L3/L7 production code was modified. No push. No image built
(disk-critical host; nothing under any size budget was created outside
the shared cargo target).
