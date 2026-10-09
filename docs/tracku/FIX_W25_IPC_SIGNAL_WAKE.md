# FIX-W25-IPC-SIGNAL-WAKE -- F-IE-1: gen-exact wakes on the SignalDelivery / commit-consumer paths

Lane `w25-fix-ipc-signal-wake`, branched off `origin/wave1-integration`
tip `1f8316d0dee`. Heals **F-IE-1** (m) from the `w25-audit-ipc-endpoint`
review (`docs/tracku/reviews/w25-ipc-endpoint.md`), and re-checks the
F-IE-4 ruling honestly. The defect class is the merged
F-IPC-1 / F-SYS2-5 discipline applied to the residual surface: a delivery
arm resolves (thread_idx, generation) under the hold, then the post-hold
stamp + wake re-validate the same pair so a remote delete+spawn inside the
gap (`alloc_slot` is not CAP-serialized) drops the stamp and the wake
instead of landing them on a fresh incarnation. No CAP serialization is
added -- the generation check is what closes the window.

## Per-site heal

### 1. `kernel/src/syscall/abi.rs` -- IRQ-drain BoundWaiter arm (audit cite :1317)

Before: the match destructured
`SignalDelivery::BoundWaiter { thread_idx: bound_idx, word: bound_word, .. }`,
dropping the resolved `generation`; the stamp ran `with_tcb_mut(bound_idx, ..)`
and the wake was `crate::sched::scheduler::unblock_thread(bound_idx)` -- both
index-only.

After: the destructure binds `generation: bound_gen`; the 4-field stamp
(`notification_bits = bound_word`, `ipc_notified = true`, `ipc_deadline = 0`,
`ipc_timed_out = false`) runs
`with_tcb_mut_if_generation(bound_idx, bound_gen, ..)` and the wake is
`unblock_thread_if_generation(bound_idx, bound_gen)` gated on
`armed.is_some()`.

Why gen-exact: the binding's generation was already resolved by
`signal_notification_word_deliver` under `CAP_SPACE`; the heal threads it
through the enum's `generation` field (populated at delivery time) instead of
discarding it, so a slot recycled between delivery and wake drops both halves
of the effect.

### 2. `kernel/src/syscall/abi.rs` -- IRQ-drain QueueWaiter arm (audit cite :1327)

Before: `SignalDelivery::QueueWaiter { thread_idx, word, .. }` + bits stamp +
idx-only `unblock_thread(thread_idx)`.

After: `QueueWaiter { thread_idx, generation, word }`; the bits-only stamp runs
`with_tcb_mut_if_generation(thread_idx, generation, ..)` and the wake is
`unblock_thread_if_generation(thread_idx, generation)` on `armed.is_some()`.

Why gen-exact: the pop captured `peer.generation` under the same hold that
spliced the waiter; carrying it out makes stamp and wake conditional on the
same incarnation the pop proved.

### 3. `kernel/src/arch/x86_64/interrupts.rs` -- fault-forward committed arm (audit cite :852)

Before: `commit_pending_ipc(receiver_idx, p.generation, ..)` validated the
popped peer's generation in-hold, then the unconditional
`unblock_thread(receiver_idx)` woke by index alone.

After: the commit's success is turned into its proof value --
`.then_some(p.generation)` yields `committed: Option<u64>`, and
`if let Some(generation) = committed` drives
`unblock_thread_if_generation(receiver_idx, generation)`.

Why gen-exact: `commit_pending_ipc` re-checks the generation inside
`THREADS`; the wake now revalidates the very incarnation the commit just
proved, so a slot recycled between commit and wake drops the stale Ready
flip instead of resurrecting the wrong thread.

### 4-5. `kernel/src/cap/space.rs` -- domain-fault owner-signal arms (audit cites :6517, :6525)

Before: both arms in `signal_notification_word_deliver_id` destructured with
`..` and woke idx-only (`unblock_thread(thread_idx)`); the BoundWaiter arm
also stamped idx-only.

After: `SignalDelivery::BoundWaiter { thread_idx, generation, word }` and
`SignalDelivery::QueueWaiter { thread_idx, generation, word }`; the
BoundWaiter 4-field stamp and the QueueWaiter bits-only stamp both run
`with_tcb_mut_if_generation(thread_idx, generation, ..)`, and both wakes run
`unblock_thread_if_generation(thread_idx, generation)` on `armed.is_some()`.

Why gen-exact: identical shape to the door arms -- the bound consult /
queue pop resolved the generation under this same `CAP_SPACE` hold; the
heal binds it into the pattern instead of discarding it.

## F-IE-4 honest-check -- ruled (n), no heal

`cap/space.rs` `signal_reclaim_thread` keeps
`crate::sched::scheduler::unblock_thread(idx)` on
`RECLAIM_THREAD_IDX`. Re-derived the audit's safe-by-lifecycle ruling at
this head; it holds:

* The reclaim thread is spawned once on the internal path
  (`create_kernel_thread("reclaim", ..)`), and
  `RECLAIM_THREAD_IDX.store(idx, Ordering::Release)` is the slot's only
  non-test write -- nothing clears it back to `usize::MAX`.
* No delete path can name the slot: `SYS_TCB_DELETE`'s door
  (`delete_thread_door(target_idx, Some(target_gen))`) requires a bound
  TCB object, and none is ever minted for a kernel-spawned thread; the
  `SYS_TCB_CREATE` rollback `delete_thread(thread_idx, None)` deletes only
  the slot it just created; the remaining `scheduler::delete_thread`
  callsite sits in a host-test teardown. The generation can never cycle,
  so the kick cannot land on a recycled incarnation.
* The flag-first ordering (`RECLAIM_WAKEUP.store` before the kick) closes
  the check->park race: a park consults the flag under the queue hold, and
  a missed kick is recovered by the flag, not by the scheduler wake.
* Worst case absent a delete is a spurious unblock on the live reclaim
  thread, which simply re-parks -- benign by construction.

Ruling stands: idx-only survives only here; the kernel-wide
`crate::sched::scheduler::unblock_thread(` census is now 6 -> 1.

## Sibling-pin re-aims (all tagged `Re-aim (w25-fix-ipc-signal-wake)`)

Five pins asserted pre-fix text / pre-heal census values and are re-aimed
in-lane to the healed shapes:

| pin | file | change |
| --- | --- | --- |
| `defect_ie1_sites_verbatim` | `r_audit_ipc_endpoint.rs` | per-site needles now pin the healed text (resolved generation bound + gen-exact wake arg pairs); review citations unchanged (frozen record); healed-shape census appended |
| `site_table_wake_census` | `r_audit_ipc_endpoint.rs` | `IDX_ONLY_WAKE_CENSUS` 2/1/3 -> 0/0/1 and total 6 -> 1 (F-IE-4 reclaim wake is the lone survivor); gen-exact per-file census 2/1/2 added |
| `rev1_f_sch_rev_1_3_fault_forward_missed_disarm` | `r_sch_rev1.rs` | commit-gate needle re-aimed to `then_some(p.generation)` + `if let Some(generation) = committed` + `unblock_thread_if_generation(receiver_idx, generation);` |
| `fault_forward_commit_routed` | `r_sch_r1_corr.rs` | same needle re-aimed |
| `lexical_recount_matches_doc` | `r_audit_capspace.rs` | SCOPE lines 19_181 -> 19_210 (+29 space.rs), `generation` 393 -> 405 (+12) |

The audit's three `defect_ie1_*` pins assert the FIXED state, so they flip
green at this head on their own -- verified (15/16 on the audit module:
the only red is the ambient `bookkeeping`). `r_audit_ipc_endpoint::bookkeeping`'s
END-position assert (`| audit-ipc-endpoint |` as TRACK-U's last row, no
successor hatch) was already red at the base commit -- two lanes merged
after it -- and stays ambient/base-carried: it is not re-aimed here.

## Gates

* `cargo check -p veridian-kernel --target x86_64-unknown-none` -- clean.
* `cargo test --lib r_fix_w25_ipc_signal_wake` -- this lane's pins.
* `cargo test --lib r_audit_ipc_endpoint` -- audit module green (the
  `defect_ie1_*` x3 flip; `bookkeeping` red is base-carried ambient).
* Re-aimed sibling pins green at the new values.
* `bash tools/check-abi-freeze.sh` -- PASS (no syscall surface change).
* `rustfmt --edition 2021` on touched files; authored surfaces US-ASCII.

Verbatim gate tails live in the sidecar
`kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt`; evidence
under `kernel/logs/fix-w25-ipc-signal-wake/`.
