# W16-HARNESS-M2 -- closes REVIEW-REVISAO1's **M-2**: "the gate command
as documented does not compile". The review's documented invocation —
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
<repo>/kernel/tests/r01a-host/Cargo.toml` with no `--lib` — compiles
the harness's **non-test** lib target, where dev-dependencies do not
exist and `cfg(test)` code is absent. At the review's base it failed
five ways; at this lane's head it failed **six**. The command now
compiles and runs the same suite `--lib` runs (plus any workspace
targets Cargo adds on top), and CONTRIBUTING documents the
lane-recorded `--lib` invocation explicitly.

## 1. The six errors at this tip

```
error[E0432]: unresolved import `veridian_ipc_model`          (r_corr_ipc_fase0.rs:59)
error[E0432]: unresolved import `super::super::r31_2::host`   (r_w15_net_bind.rs, post-review)
error[E0425]: cannot find `clear_last_switched_out` in `crate::sched::scheduler`
error[E0425]: cannot find `block_current_unless`   in `crate::sched::scheduler`
error[E0425]: cannot find `create_kernel_thread`   in `crate::sched::scheduler`
error[E0599]: no variant `BlockedOnReclaim` on `ThreadState`
```

## 2. Cause A -- a dev-dependency reached by a non-test module

`veridian-ipc-model` sat under `[dev-dependencies]`, but
`pub mod r_corr_ipc_fase0;` is declared at lib.rs END with **no**
`#[cfg(test)]`, and that module imports the crate. Options weighed:

- `#[cfg(test)]` on the decl -- **rejected**: sibling pins assert
  `m.trim() == "pub mod r_corr_ipc_fase0;"` verbatim on every module
  line (r_u22 / r_u23 / r_g17 / r_lo_rev1 census text); the line is
  frozen by four pins.
- `#[cfg(test)]` *inside* `r_corr_ipc_fase0.rs` -- **rejected**: edits
  a committed corr file to hide a real dependency; the module is
  compiled by the lib target either way.
- Promote the crate to `[dependencies]` -- **chosen**: the non-cfg
  module makes `veridian-ipc-model` a *genuine* lib dependency; the
  manifest now says so. `Cargo.lock` already listed the crate, so the
  move leaves the lockfile consistent.

## 3. The post-review sixth error

`r_w15_net_bind.rs` declared `mod tests {` bare while every sibling
pin file wraps its tests in `#[cfg(test)]`; the mod's imports reach
`super::super::r31_2::host`, which only exists under cfg(test). The
non-test lib build hit E0432. Fixed by restoring the one-line gate
(with the lane's Re-aim tag) -- the file's frozen defect pins
(10 `#[test]`s, verbatim needles) are untouched.

## 4. Cause B -- the shadow scheduler behind the kernel

`w1-reclaim-thread` (`0e9384d5a`) added the capability-space reclaim
thread: `kernel/src/cap/space.rs` (mounted into the harness via
`#[path]`) calls, inside its `#[cfg(not(test))]` reclaim code, four
symbols the host shadow `crate::sched::scheduler` never grew. The
mirrors added beside `unblock_thread`:

| mirror | production contract it models |
| --- | --- |
| `ThreadState::BlockedOnReclaim` | `sched/tcb.rs` = 9; kernel-internal block, never door-published; `unblock_thread` gained the production-parity arm. |
| `clear_last_switched_out()` + `CLEAR_LAST_SWITCHED_OUT_CALLS` | the post-save hook that retires the per-cpu deferred-save record; the host keeps no switch bookkeeping, so the mirror is the observable call itself. |
| `block_current_unless(flag, state) -> bool` | `sched/scheduler.rs:2602+`; the flag consult rides the same `THREADS` hold that publishes the blocked state -- a producer that stores the flag then unblocks cannot slip between check and mark, so the lost-wakeup window stays closed. Returns whether the caller parked. |
| `create_kernel_thread(name, priority, entry) -> usize` | `sched/scheduler.rs:1797`; production allocates a TCB slot + hands it a kernel entry frame; the host mirror does the slot-alloc + Ready publish and records `(name, priority, entry)` in `KERNEL_THREAD_SPAWNS`. |

## 5. CONTRIBUTING reconciled

`## Run` now documents `cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
-- the invocation every lane's gates line records -- beside the note
that the bare command compiles + runs the same suite. The
`r_contrib::documented_commands_verbatim` substring
(`RUST_MIN_STACK=16777216 cargo test --manifest-path`) is untouched.

## 6. What the pins re-derive

`kernel/tests/r01a-host/src/r_w16_harness_m2.rs` (6 tests, all
`#[cfg(test)]`-gated, TEST_LOCK-serialized where they touch global
state):

1. `ipc_model_is_a_lib_dependency` -- manifest re-derivation: the dep
   line sits under `[dependencies]`, before any `[dev-dependencies]`.
2. `net_bind_tests_mod_is_cfg_gated` -- `#[cfg(test)]` precedes
   `mod tests` in the sibling pin file.
3. `shadow_scheduler_defines_the_four_symbols` -- lib.rs surface +
   the mounted `cap/space.rs` call sites still calling them.
4. `shadow_scheduler_mirror_behaviour` -- spawn publishes a Ready
   slot + records the args; park-under-flag-clear marks
   `BlockedOnReclaim`; `unblock_thread` wakes it; flag-set refuses the
   park; the post-save counter bumps; no-runner refuses to fabricate.
5. `documented_command_reconciled` -- the `--lib` block documented,
   the verbatim substring intact, the review's addendum row present.
6. `m2_bookkeeping` -- END row / END decl / sorted MODS+ROWS admits /
   lane doc / sidecar.

## 7. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml` -- **bare**, no flag: the
  M-2 command itself, compiles + runs.
- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- the lane-recorded serial suite.
- `bash tools/check-abi-freeze.sh` -- zero `shared/` bytes touched.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt +nightly-2026-09-02 --edition 2021` on touched files only.

Verbatim tails + expected-red classification:
`kernel/logs/solo-integration/w16-harness-m2.cmd.txt`.

## 8. Frontier / parked

The other REVIEW-REVISAO1 findings stay carried -- **C-1** (root
causes A and B), **M-1**, **M-3**, **m-1..m-4** -- named verbatim in
the review's corrective addendum. The bare command also builds a
`lib test` target (the suite under `--lib`) and any workspace targets;
those pass where `--lib` passes and carry the suite's standing
expected-red fails verbatim.
