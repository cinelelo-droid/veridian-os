# FIX-W25-SYS2-ATOMICITY -- commit-then-fallible-effect ordering in the syscall dispatcher

Lane `fix/w25-sys2-atomicity`, branched off `origin/wave1/integration`
tip `b3b345ca58d44aac761fa067275672a172ae05f4` (BASE pinned in
`r_fix_w25_sys2_atomicity.rs`). Scoped grant: `kernel/src/syscall/mod.rs`
+ `kernel/src/sched/scheduler.rs` only. Three P1 findings, all the same
defect class -- an index-only effect ordered wrong against the
generation-checked commit it names, so a thread slot recycled inside
the commit->effect window takes (or loses) the stale effect.

## F-SYS2-1 -- TCB_SUSPEND unlinked IPC queues before the fallible suspend

Defect: `SYS_TCB_SUSPEND` ran
`crate::cap::space::remove_thread_from_ipc_queues(target_idx)` BEFORE
`scheduler::suspend_thread(target_idx, Some(target_gen))`. A
stale-generation refusal still destroyed the waiter's queue position
(orphaned waiter class), and the unlink was index-only -- an idx-reuse
between the caller's generation validation and the sweep raced a
re-incarnated thread's queue membership.

Fix applied (`kernel/src/syscall/mod.rs` SYS_TCB_SUSPEND arm +
`kernel/src/sched/scheduler.rs`):

- The arm now calls `scheduler::suspend_thread(target_idx,
  Some(target_gen))` FIRST; only on `Ok(())` does it unlink, through the
  new `remove_thread_from_ipc_queues_if_generation(target_idx,
  target_gen)`.
- `remove_thread_from_ipc_queues_if_generation` (sched/scheduler.rs)
  re-verifies `entry.tcb.generation == generation` under
  `THREADS[thread_idx].lock()` and only then delegates to the cap-space
  sweep post-hold. A recycled slot names a different incarnation and
  the sweep skips.
- Same-class hardening inside suspend/delete themselves
  (in-grant): `suspend_thread`'s own post-hold unlink now captures the
  incumbent generation beside `unlink_ipc_waiter`
  (`unlink_ipc_gen = entry.tcb.generation;` in the Blocked arm) and
  re-checks `entry.tcb.generation == unlink_ipc_gen` before sweeping;
  `delete_thread_impl`'s unconditional purge and its loop backstop now
  run only while `entry.tcb.generation == dead_generation`.

Needle anchors (flat): `scheduler::suspend_thread(target_idx,Some(target_gen))`
precedes `remove_thread_from_ipc_queues_if_generation(target_idx,target_gen`
inside the `SYS_TCB_SUSPEND=>{` arm; the arm no longer contains
`cap::space::remove_thread_from_ipc_queues(target_idx)`; sched carries
`pubfnremove_thread_from_ipc_queues_if_generation(thread_idx:usize,generation:u64)`
with `entry.tcb.generation==generation` + the sweep delegate;
`unlink_ipc_gen=entry.tcb.generation;` + `entry.tcb.generation==unlink_ipc_gen`;
`entry.tcb.generation==dead_generation` census 8.

Residual disclosure: the generation re-check and the cap-space sweep
are split-lock by necessity -- `CAP_SPACE` must never nest under
`THREADS`/`CORE_QUEUES`, so the sweep runs post-hold. A slot recycled
between the two loses only the (by then no-op) sweep for the old
incarnation; the pinned door cannot itself see the sweep under the
same hold. This is the strongest pin available in-grant.

## F-SYS2-5 -- index-only `unblock_thread(idx)` after generation-checked commits

Defect: ~25 IPC sites committed a generation-checked install (deposit,
reply pairing, refused-sender stamp) and then called index-only
`scheduler::unblock_thread(idx)` -- between commit and wake the slot
can be recycled, landing the stale wake on the wrong incarnation.
`unblock_thread_if_generation(idx, gen)` already existed (the
w25-ipc-signal-gen door); these sites just did not use it.

Site table (enumerated via `rg 'unblock_thread\('`, all converted):

| class | sites | fix |
|---|---|---|
| receiver wake (`receiver.idx`) | 2 | `unblock_thread_if_generation(receiver.idx, receiver.generation)` |
| sender wake (`sender_idx`, PoppedPeer in scope) | 8 | `unblock_thread_if_generation(sender_idx, sender.generation)` |
| reply-leg `tx_idx` wakes | 7 | `unblock_thread_if_generation(tx_idx, tx_gen)` -- `ReplyLeg::Delivered(usize)` widened to `Delivered(usize, u64)` so the committed generation rides out of `reply_leg`; SYS_REPLY's settle arm and the REPLY_RECV `Some((tx_idx, tx_gen))` destructures pin every wake under them |
| chained `next_idx` wake | 1 | `unblock_thread_if_generation(next_idx, next_gen)` |
| `sender_idx` wake with standalone `sender_gen` | 1 | `unblock_thread_if_generation(sender_idx, sender_gen)` |
| `rx_idx` wakes | 2 | `unblock_thread_if_generation(rx_idx, rx_gen)` |
| `refused_senders` sweep wakes | 4 | `unblock_thread_if_pending_send_error(refused_idx, SYS_ERR_IPC_NO_RECV_SLOTS)` -- the sweep dequeues by index and holds no generation, so the new door pins the per-incarnation `pending_send_error` stamp the sweep itself installed, re-verified in-hold by the new `unblock_thread_inner_pred` `admit` gate (ordered between the generation re-check and the dying gate) |

Total: 25 sites; `scheduler::unblock_thread(` count in
syscall/mod.rs is now 0.

Out-of-grant remainder (disclosed, not converted): kernel/src/abi.rs
carries two index-only `unblock_thread` wakes on its notification-door
paths -- sibling lanes own that file; they are listed here so the site
table is complete for the census.

Needle anchors (flat): `scheduler::unblock_thread(` census 0; the
per-class census table above; `Delivered(usize,u64),`;
`ReplyLeg::Delivered(tx_idx,tx_gen)` census 3;
`pubfnunblock_thread_if_pending_send_error(thread_idx:usize,expected_error:u64)`;
`fnunblock_thread_inner_pred(` with
`if!admit(&entry.tcb){break;}` between
`entry.tcb.generation!=expected_gen` and `ifentry.tcb.dying{break;}`;
`unblock_thread_inner_pred(thread_idx,expected_generation,|_|true)`.

## F-SYS2-6 -- VSPACE_MAP_ANON freed the frame on ANY map_page error

Defect: the arm freed the just-allocated data frame on every
`map_page` error. But `"map shootdown failed; mapping rolled back"`
leaves a possibly-live stale remote TLB leaf to `phys` -- freeing hands
a still-translatable page to the next owner. The VM analog of the
fixed F-DMA residual.

Fix applied (`kernel/src/syscall/mod.rs` only): the Err arm now
classifies via `map_page_err_unproven_shootdown(map_err)` --
`err == MAP_ERR_SHOOTDOWN_UNPROVEN || !MAP_ERR_PROVEN_SAFE.contains(&err)`
-- where `MAP_ERR_PROVEN_SAFE` is the six pre-leaf-publish errors the
full map_page vocabulary was verified to produce (argument/shape
gates, table OOM before the install journal commits). The uncertain
arm retains the frame and tombstones the vspace through
`crate::mm::vmm::note_vspace_destroyed(caller_root, caller_gen)` (the
existing `pub(crate)` poisoned-state door, already consulted by
usercopy/`VSpaceNotLive` paths -- the minimal idiomatic quarantine the
grant asked for, since VSpace carries no dedicated quarantine flag);
the proven-safe arm logs and frees as before. Unrecognized errors
classify uncertain by construction -- fail-closed.

Needle anchors (flat): inside `SYS_VSPACE_MAP_ANON=>{`,
`ifletErr(map_err)=vmm.map_page(VirtAddr::new(v),phys,pte_flags)` then
`map_page_err_unproven_shootdown(map_err)` <
`note_vspace_destroyed(caller_root,caller_gen)` < `PMM.lock().free(phys,0)` <
`rollback(mapped,&mutvmm)`; `fnmap_page_err_unproven_shootdown(err:&'staticstr)->bool`;
`"mapshootdownfailed;mappingrolledback"`; the fail-closed body.

## Sibling pin re-aims

Seven sibling structure pins documented the pre-fix shapes; each was
re-aimed in place with a `Re-aim (w25-sys2-atomicity)` tag:

- `r_sched_audit1::a_sch_1_1_suspend_resume_untyped_return` -- ordering
  flip: suspend < gen-pinned unlink.
- `r_ipc_audit1::f_ipc_1_1_suspend_window_chain_anchors` -- same flip;
  plus the chained-client wake needle at the `next_idx` site.
- `r_ipc_rev1::rev1_f_ipc_1_1_suspend_window_all_edges` -- sched
  post-hold `remove_thread_from_ipc_queues(thread_idx);` census 4->5
  (the pinned door's sweep delegate); the SYS_TCB_SUSPEND door census
  now counts the gen-pinned call.
- `r_rev_ipc_fase3`, `r_ipc_fase3`, `r_ulib_r1_corr` -- `ReplyLeg`
  carries the generation; the settle wake is
  `unblock_thread_if_generation(tx_idx,tx_gen)`.
- `r_w1_reclaim_thread` -- the `BlockedOnReclaim` window widened
  (+3200 -> +5000) to clear the new unblock-door family.

Ambient expected-red (head-only, frozen-literal class -- red at base,
not lane-caused): the `TRACK-U` `| ` census pins frozen at 625
(`r_w1_reclaim_thread`, `r_corr_w1_reclaim_thread`,
`r_rev_ipc_fase3` at 463) and `r_ipc_fase3`'s END-decl enumeration
(pre-w25-integrator-union decl list).

## Evidence ceiling

Pins assert fixed sequencing on source; gates run are the full-crate
`cargo check -p veridian-kernel --target x86_64-unknown-none`
(clean), `tools/check-abi-freeze.sh` (PASS), US-ASCII authored
surfaces, and rustfmt on the authored pin file. No QEMU leg is in this
lane's grant. Whole-file rustfmt of `kernel/src/{syscall/mod.rs,
sched/scheduler.rs}` is intentionally not applied -- the files predate
rustfmt-clean (a whole-file format would churn ~1500 lines and
descend into `#[path]`-included children); authored hunks follow the
surrounding style, matching the lane contract.
