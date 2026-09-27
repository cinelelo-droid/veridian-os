# CLASS3-R3-CORRECTIVE — `corr/class-3-r3`

Corrective for `docs/reviews/REVIEW-CLASS3-R2.md` (`rev/class-3-r2`
@`935d5b73` reviewing merged `class3-r2-corr` on base `7a5712d4`,
verdict **REVISE 0c/0M/1m/2n**). Production edits are marked
`class3-r3-corr`; re-derived cells are marked `Re-aim
(class3-r3-corr)`. All three findings sit in
`kernel/src/sched/scheduler.rs`'s pending-exit machinery
(`PENDING_EXIT_VSPACES`: `(idx, vspace, vspace_gen, committed)` ×8)
and all three are **closed in-kernel** — nothing deferred, so no
Wave C hook is needed.

## R-CLASS3-R2-1 (m) — ungated `dying && Inactive` sweep arm — CLOSED

The sweep arm
`Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive =>`
never consulted `*committed`. A door/internal delete marks the exiting
thread `dying` (T2) inside the record→commit window, and the victim's
own timer tick parks the marked-Running current `Inactive` before the
mark→erase span closes — manufacturing exactly that probe shape over a
still-SPECULATIVE record, the same speculative-destroy class as
R-CLASS3-R1-1 through the wider mark→erase window (IPC-queue purge +
CAP_SPACE bound-object scan sit inside it).

**Fix chosen: gate the arm on `*committed`** —
`Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive && *committed =>`.
Skipping is always correct there: uncommitted + dying + Inactive only
arises from the deleter-mark transient, and the deleter's own
erase+release (or a refusal's occupant-keyed restore) drains the
speculative row — the sweep is not needed for it. The `!dying &&
*committed` drain arm, the `None if *committed` erased-incumbent arm,
and the `_ => None` conservative skip are untouched.

## R-CLASS3-R2-2 (n) — idx-scoped unconditional `release_pending_exit` — CLOSED

The post-erase door release cleared every row naming the index
unconditionally, so a recycled occupant's fresh speculative record
minted inside the erase→release gap could be eaten by the stale drain
(committed exit → record-less wedge + VSpace leak). Practically
unreachable and pre-existing, but fixable in-kernel.

**Fix chosen: key the release on the occupant triple** —
`release_pending_exit(thread_idx, vspace, vspace_generation)` now
clears only rows matching the full `(idx, vspace, vspace_generation)`
identity, the same triple the reaper's consume
(`slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen`)
and the fail-closed restores key on. Callers pass the identity they
recorded:

- the door erase captures `let erased_vspace = entry.tcb.vspace_root;`
  / `let erased_vspace_gen = entry.tcb.vspace_generation;` inside the
  hold BEFORE `*thread = None` and releases on that captured identity;
- the SYS_PROCESS_EXIT `destroy_cspace`-failure rollback passes the
  exit's own `(self_idx, own_vspace, own_vspace_generation)` — the
  identity `record_pending_exit` minted with.

A recycled index still inherits no stale `committed` flag (the row
clears to `false`). The host mock in `kernel/tests/r01a-host/src/
lib.rs` mirrors the keyed predicate; mock call sites in `r21_2.rs`
and `r19_reclaim_a1.rs` pass the identity they recorded.

## R-CLASS3-R2-3 (n) — reaper erase skips the KILLED stamp — CLOSED

A reaper erase winning the R2-1 race skipped the door tail's KILLED
stamp while the victim's own EXITED never ran → the victim went
exit-status-silent.

**Fix chosen: stamp on the reaper path inside the same erase hold** —
`match reaping`'s `true` arm now stamps
`record_exit_status(thread_idx, dead_generation, (EXIT_CLASS_KILLED
<< 32) | EXIT_REASON_KERNEL_TEARDOWN)` where the `false` arm stamps
`KILLED | kill_reason`. The stamp-then-erase shape is intact: both
arms run inside the CQ+THREADS hold ahead of `*thread = None`, so no
observer can see the index erased with the record absent.

The mechanism admits it because `record_exit_status` is
first-terminal-wins keyed on `(idx, generation)`: when the victim's
own EXITED/FAULTED record already stands (it committed its exit and
was reaped the normal way), the reaper stamp is a no-op; it lands only
in exactly the commit→stamp window where a reaper erase wins — which
is the finding's defect window. The alternative (stamping post-erase
in `reap_exited_thread` on the committed consume) was rejected: it
reopens the dead-without-record observer window that
`stamp-then-erase` closed (exit-status-r2-corr / F-ES1R1-1) — a
take_exit_status reader between `*thread = None` and the post-hoc
stamp would still find nothing.

`delete_thread_reaping` still calls
`delete_thread_impl(thread_idx, expected_generation, true, 0)` — its
`kill_reason` argument stays unused; the `true` arm's own
KERNEL_TEARDOWN reason is correct for a reaper-driven erase.

## Re-aims

All marked `Re-aim (class3-r3-corr)`:

- `r_class3_r2_rev1.rs` — the three defect pins flip to fixed truth
  (gated arm present / ungated gone; triple-keyed release body +
  keyed door call; `true => record_exit_status(` arm stamped in-hold).
- `r_i_rev2.rs`, `r_i2_corr.rs`, `r_tcb_audit1.rs` — flat
  `release_pending_exit` signature/body needles re-derived to the
  triple-keyed form; `self_idx`/`thread_idx` call-site needles
  re-pointed at the multi-arg call.
- `r_i_rev1.rs`, `r_i_rev3.rs`, `r_i1_corr2.rs`, `r_class3_rev1.rs`,
  `r_arch_r1_corr.rs`, `r_arch_rev1.rs`, `r_class3_r1_corr.rs`,
  `r_class3_r1_rev1.rs`, `r_class3_r2_corr.rs` — call-site/position/
  census needles re-derived for `release_pending_exit(thread_idx,
  erased_vspace, erased_vspace_gen)`; ordering asserts unchanged.
- `r_exit_status_r2_corr.rs` — `true => {}` reaper-exempt pin
  re-derived to the stamping arm; `record_exit_status(` census
  8→9 (scheduler) / 11→12 (total); `KILLED<<32` writer census 3→4.
- `r_exit_status_r1_corr.rs` — reaper-stamp comment/assert-message
  re-derived (the `true,0` call shape still binds).
- `r19_reclaim_a1.rs`, `r21_2.rs` — mock release call sites re-keyed.
- `lib.rs` — mock `release_pending_exit` re-keyed; MODS/ROWS sorted
  inserts; END decl appended; `recount:kernel_loc` cells and ~120
  pin-file `(246, 149_520, 574, 138)` recount asserts re-derived to
  `149_582` (+62).
- Disjunct-admission census held at exactly 17 (zero new `||` joins);
  central-table users census held at 60 (the new pin file uses none
  of `current_value`/`expected_count`/`expected_str_len`/
  `SUCCESSORS_SIZES`).

## Gates

1. `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<worktree>
   cargo test --manifest-path <worktree>/kernel/tests/r01a-host/
   Cargo.toml --lib`
2. `bash tools/check-abi-freeze.sh`
3. `cargo check -p veridian-kernel --target x86_64-unknown-none`
   (default + `--features virtio` + `--features bringup-self-tests`
   + `--features iommu-program`) + `cargo check` for veridian-shared,
   shell, userland_rt, assistant, init, registry, bootcheck
4. `cargo test` for crates/veridian-vfs-core, microtensor-core,
   microtensor-kv-cache (from /tmp, same env)

Verbatim tails: `kernel/logs/solo-integration/class3-r3-corr.cmd.txt`.
