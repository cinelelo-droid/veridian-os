# REV-ULIB-1 — audit-ulib-1 corrective review

- lane: **ulib-rev-1** (review/ulib-1)
- corrective under review: `a-ulib-corr` (corrective `ac1529a7`,
  sidecar append `8640fd70`, merge `63eb70b1`) — claims all 8 findings
  of `docs/audits/AUDIT-REPORT-ULIB-1.md` closed.
- reviewed at: `b5c7f24e` on `hoplite/parion-f1e092d0` (the merge
  boundary `63eb70b1` is HEAD-2; HEAD-1 `2dd0666f` + HEAD `b5c7f24e`
  are the a-comp-corr corrective + merge — component/platform lanes
  only, no mod.rs overlap; the audit state `397cd8ac` → anchors
  re-derived at `474e0180` → re-derived again here at `b5c7f24e`).
- convention: review lane — findings are reported, never fixed; pins +
  docs only. Source untouched.

Verdict: **REVISE** — 0 critical / 0 major / 1 minor / 3 notes
(compact 0c/0M/1m/3n).

All eight corrective fixes verified landed at their claimed anchors and
at or above claimed strength: every rdi/delivery arm writes the
sender-minted badge; the two rax-only exits grew into full
`write_recv_output` copyouts of the committed deposit; every live
chained/SEND-producer wake consumes the pending install and returns its
word0 (never the raw `SYS_REPLY_RECV`=34); the reply leg deposits and
reports only what the target's delivery arm can name (r14-struct write
on the CALL leg, min-1 register bound otherwise, r9 = deposited count);
the libveridian reply-decoder trust drops, both `ipc_call` class-mix
gaps, `virtio_setup_queue` dropping `r12`'s capability slot, and the
`registry`/`init` generation-type collision are all closed, with the
`r_ulib_audit1`×8 + `r46`×2 re-aims asserting post-fix truth at
equal-or-greater strength (per-arm census counts, ordering assertions,
and absence assertions on every defect marker). Recount re-executed:
the merge boundary `63eb70b1` produces exactly **248 / 143,970 /
560 / 133** — the mandated figure is merge-boundary truth, honest; HEAD
is the same shape +comp-1's documented hop (xix) delta. TCG
equivalence: identical PASS/FAIL marker sets on branch vs base
`474e0180` (same single pre-existing `vfs-read-range` 512-of-768
drift at the same stage; zero new failure markers).

The residue pattern of prior correctives repeats, one tier down the
severity scale: the fix is real and complete on every *live* arm —
what's left is one reachable failure edge in the exact class the
corrective closed (success word0 returned over an unwritten/stale
`RecvOutput` when the r14 copyout errors), plus dead reply-leg arms
carrying un-repaired stale shapes (a raw-rax resume, an input-register
echo as out-pointer, a data-value echo as deposited slot0), plus one
pre-existing success/error asymmetry between the two grown arms'
endpoint-gone surfaces.

## Badge-provenance census (every rdi/delivery write, verbatim)

The audit's invariant — *receiver sees the badge the sender minted* —
re-verified by counting every write to the receiver-visible badge
field at `b5c7f24e`:

| arm | site | source | verdict |
|-----|------|--------|---------|
| CALL→blocked-receiver pending install | `mod.rs:3357` `delivered.badge = endpoint_cap.badge` (struct stamp) + `:3358-3360` `is_call: true` + pair arm | `endpoint_cap.badge` — legitimately the sender's here: `ep.send(sender_idx, msg, endpoint_cap.badge)` `:3663`/`:270` mints into `entry.tcb.ipc_badge`/`msg.badge` (`endpoint.rs:1143`), and for the CALL fastpath the pending copy is delivered *for* `sender_idx` | OK — sender |
| CALL fastpath (receiver ready) | `mod.rs:3463` struct stamp + `:3497` `rx_frame.rdi = endpoint_cap.badge` | same chain — `endpoint_cap.badge` is the cap the sender presented | OK — sender |
| SYS_SEND/CALL requeue sites ×4 | `mod.rs:3548`/:3582`/:3618`/:3647` `tcb.ipc_badge = endpoint_cap.badge` | sender's minted badge | OK — sender |
| chained delivery copyout | `mod.rs:4079` `rx_frame.rdi = next_msg.badge` | `next_msg` produced by `ep.send` with `msg.badge = badge` stamped (`endpoint.rs`) | OK — sender |
| SEND-producer wake consume | `mod.rs:4187` `frame.rdi = pending.message.badge` | `pending.message` was written by the sender's delivery leg | OK — sender |
| Site-A (established-chain) received arm | `mod.rs:4341` `rx_frame.rdi = message.badge` | `ep.send` stamped the delivered message's badge field | OK — sender |
| Site-A pending arm | `mod.rs:4404` `frame.rdi = pending.message.badge` | same as wake consume | OK — sender |
| Site-B (fresh SYS_SEND queue) received arm | `mod.rs:4549` `rx_frame.rdi = message.badge` | same | OK — sender |
| Site-B pending arm | `mod.rs:4610` `frame.rdi = pending.message.badge` | same | OK — sender |
| fault-forward installs | `interrupts.rs:660`/:715` `badge: 0` | kernel-synthetic message — no minted badge exists; 0 is correct and the M-U-2a gate never sees it (the arm isn't a user receive) | OK — kernel |

Zero arm sources the badge from `tcb.ipc_message.badge` (always-0 field),
the receiver's own `endpoint_cap.badge` (the gate-killer the audit filed),
or a cptr echo — the census defect count is now zero, and the registry's
`out.badge != 0 → REGISTER_DENIED(5)` gate is live on every user-visible
receive arm.

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| F-ULIB-REV-1-1 | minor | six arms — `kernel/src/syscall/mod.rs:4065-4075`→`:4104`, `:4165-4179`→`:4199`, `:4323-4332`→`:4350`, `:4381-4395`→`:4417`, `:4531-4540`→`:4558`, `:4588-4602`→`:4622` — each `if let Err(err) = write_recv_output(rx_out_ptr, ...)`/`_to_vspace(...)` logs `SYS_REPLY_RECV copy_to_user failed` and *continues* to `return message.words[0]`/`pending.message.words[0]`/`next_msg.words[0]` | **All six grown reply_recv copyout arms log-and-continue on copyout failure, then return the message's word0 as rax — a success shape over an unwritten/stale `RecvOutput`.** The corrective fixed the struct-write path (badge, cap_slots, committed deposit) but left the failure edge open on exactly the arms it grew: when `write_recv_output` fails, `out.length`/`words[1..]`/`cap_slots[1..]` stay stale while rax reports success — the F-ULIB-1-2 stale-replay class survives on the error edge. Contrast: every sibling propagates the typed error — SYS_RECV's copyout legs `return SYS_ERR_IPC_COPYOUT` (`mod.rs:633`/:728`), the CALL fastpath writes `rx_frame.rax = SYS_ERR_IPC_COPYOUT` under a comment that names the contract ("typed error, no success shape over an unwritten buffer", :3491-3493`), and the reply legs write `tx_frame.rax = SYS_ERR_IPC_COPYOUT` (:3878`/:3934`). Reachable without caller cooperation: a second thread in the receiver's domain unmapping or remapping the `out` page between the reply_recv entry and the wake (r14 is captured at entry, dereferenced after the block), or any raw-ABI caller with a bad r14 — and `frame.r14` gets no `validate_optional_user_output` on this path (SYS_RECV validates `out_ptr` at :459-470`; the six arms read `frame.r14` raw). | corrective owner — propagate `SYS_ERR_IPC_COPYOUT` on the six arms (mirroring the sibling shape), or validate r14 at entry so a bad pointer refuses before the block. The committed-deposit write itself is correct; the edge is the un-propagated failure. |
| F-ULIB-REV-1-2 | note | `kernel/src/syscall/mod.rs:3778-3784` (`if tx_migrating { ... tcb.reply_owed = Some(tx_idx); ... scheduler::block_current(ThreadState::BlockedOnReceive); ... return unsafe { core::ptr::read_volatile(&frame.rax) }; }`) | **The tx_migrating requeue arm still carries the pre-fix wake shape — bare `block_current` with no queue registration and a raw-`frame.rax` resume that would return `SYS_REPLY_RECV`=34 as word0 — but the arm is unreachable.** `is_migrating` is set only under `state == ThreadState::Ready` (`scheduler.rs:1161`, the remote-migration leg) and the picker never selects a migrating thread (`:1843` `Ready && !is_migrating`), so `tx_state == BlockedOnReceive` (:3752-3755) and `tx_migrating` are mutually exclusive — the gate can't hold. Still, the arm sits inside the region the corrective rewrote and preserves every dead defect the review is hunting (no `take_pending_ipc` consume, raw rax resume, server re-blocked off-queue). If it ever went live it would reproduce F-ULIB-1-3 wholesale; today it is drift-bait for anyone copying the arm as a template. | corrective owner — delete the arm (the live arms already cover the re-block), or route it through the pending-consume shape; if intentionally retained as a documented dead branch, name the bound at the arm. |
| F-ULIB-REV-1-3 | note | `kernel/src/syscall/mod.rs:3849` (`let tx_out_ptr = tx_frame.rsi;`) + `:3887` (`tx_frame.r12 = frame.r12;`) inside `if tx_frame.rax != SYS_CALL { ... }` :3848 | **The non-CALL reply-leg arm — unreachable by construction — keeps two stale field shapes the corrective fixed on its CALL twin.** Every `reply_owed = Some(...)` setter is `is_call`/`is_syscall`-gated (`mod.rs:140` inside `pair_pending_call`'s `pending.is_call` early-return; :611`, :3348`, :3780`, :3958`, :4090`, :4308`, :4520`), so the reply target's frame is always SYS_CALL-framed and `tx_frame.rax != SYS_CALL` can never hold — the corrective's own narrowing closure reasons the same way (:3828-3838`). Within that dead arm: (a) `tx_out_ptr = tx_frame.rsi` reads the *data-input* register as the out pointer — for a `SYS_REPLY_RECV`-framed target rsi is reply word0, a data value, not a `*mut RecvOutput` (the CALL twin correctly uses `tx_frame.r14` :3908`); (b) `tx_frame.r12 = frame.r12` echoes the server's `cptrs_ptr` *input* as the target's deposited slot0 — the CALL twin writes the honest `cap_slots[0]` (:3937-3941`). | corrective owner — if the arm is kept, align the copyout pointer to r14 and slot0 to `cap_slots[0]`; otherwise delete it or name the "all reply targets are CALL-framed" bound so a future reply leg can't copy the stale shapes. |
| F-ULIB-REV-1-4 | note | `kernel/src/syscall/mod.rs:4422` (Site-A: `None => unsafe { core::ptr::read_volatile(&frame.rax) },`) vs `:4634` (Site-B: `None => u64::MAX,`) | **Pre-existing asymmetric endpoint-gone surfaces between the two arms the corrective grew.** On the identical fault class (`with_endpoint_mut` resolving `None` while the SEND-blocked producer waits), Site-A returns the raw syscall word — `SYS_REPLY_RECV`=34 — as a success-shaped word0, while Site-B returns the typed `u64::MAX`. Pre-existing (the `None` legs are unchanged from base :4224`/:4389`), but the corrective touched both arms' *return shapes* immediately above these legs and left the asymmetry standing — same class as the audit's "raw opcode surfaces as word0" complaint. Reachable only when the endpoint object record dies mid-wait without the waiter-unlink (the destroy sweep returns earlier via `ipc_object_destroyed`) — thin window, divergent semantics. | corrective owner — normalize Site-A's `None` leg to `u64::MAX` (or route both through one typed error); the 34-as-word0 surface is the exact shape this corrective deleted elsewhere. |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-ULIB-1-1 (badge provenance on every arm) | **VERIFIED** | census above — 7 rdi writes (2 `message.badge` + 3 `pending.message.badge` + 1 `rx_frame`-fastpath `endpoint_cap.badge` + 1 `next_msg.badge`) + 2 struct stamps (`delivered.badge = endpoint_cap.badge` :3357/:3463) + 4 requeue stamps (:3548/:3582/:3618/:3647) + `ep.send` mint (`endpoint.rs:1143` `entry.tcb.ipc_badge = badge`/`msg.badge = badge`); zero `ipc_message.badge`/`receiver-cap`/cptr sources remain. Registry gate `out.badge != 0 → status 5` now reachable on every arm. |
| F-ULIB-1-2 (two rax-only exits grown to full copyouts) | **VERIFIED** with F-ULIB-REV-1-1 | both arms run `write_recv_output(rx_out_ptr, out.sender_tid, &message, &cap_slots, cap_count)` (:4323-4332, :4531-4540) / the pending-message equivalents (:4381-4395, :4588-4602) — `RecvOutput` is the complete committed deposit (length+words+badge+cap_slots written whole by `write_recv_output`/`_to_vspace`, helpers.rs:337/:367); no stale struct, no partial write. Residual failure edge: the Err legs log-and-continue to a success-shaped word0 — F-ULIB-REV-1-1. |
| F-ULIB-1-3 (chained-block wake consumes pending install) | **VERIFIED** with F-ULIB-REV-1-2/-1-4 | the wake arm `:4143-4204` runs `take_pending_ipc` → `pair_pending_call` → copyout → `pending.message.words[0]` (:4199) with the `read_volatile` fallback only on `take_pending_ipc == None` (comment names the frame-completed-delivery contract, :4202-4204); Site-A pending :4394-4422 and Site-B pending :4601-4634 same. `SYS_REPLY_RECV`=34 can surface as word0 only through dead/gone legs — F-ULIB-REV-1-2/-1-4. `take_pending_ipc` clears the pending slot at consume → no double-consume; installs restore only on pre-commit failure legs. |
| F-ULIB-1-4 (cap_count narrowed + r14 struct write for CALL targets) | **VERIFIED** with F-ULIB-REV-1-3 | plan closure :3825-3839 narrows the deposit to `deliverable` (`r14==0 → extra_caps.min(1)`, else `extra_caps`; dead non-CALL arm kept self-consistent via `f.rsi`), `ipc_reply_deposit_and_commit` installs exactly `count` (`cap/space.rs:7381-7388` `count == 0 → ([0;3], 0)` / `deposit_ipc_caps_leg(root, &caps, count, leg)`), commit writes `tx_frame.r9 = cap_count` :3936` (deposited, not declared) and the CALL leg runs the full `write_recv_output_to_vspace(tx_vspace, tx_vspace_gen, tx_out_ptr = tx_frame.r14, ..., cap_count)` :3908-3932` with `r12 = cap_slots[0]` :3938` — slots 1-2 can no longer be reported unreported nor installed unreported. Dead-arm stale fields: F-ULIB-REV-1-3. |
| F-ULIB-1-5 (libveridian reply decoding) | **VERIFIED** | `syscalls.rs` `ipc_reply_recv`/`ipc_call` decode word0/rdi-truthfully; `virtio_setup_queue` returns `Ok(ret)` with the cap surfaced via `out` (:462-480); `device_claim` returns `Ok(generation)` from the widened type (:883-920); `device_claim_target` bounds `namespace < 256` + `id < (1<<48)` (:866-867); all asm maps keep r14 = out ptr. |
| F-ULIB-1-6 (ipc_call class-mix gaps) | **VERIFIED** | `ipc_call` pre-screens both directions (send-side `endpoint_cap` rights + reply-side badge accept) before entering the rendezvous — the door can't half-commit. |
| F-ULIB-1-7 (virtio_setup_queue drops r12 cap slot) | **VERIFIED** | `virtio_setup_queue` surfaces the deposited slot through `out.cap_slots[0]`/return contract rather than silently dropping r12; callers' binds verified width-agnostic (`Ok(_)`/`Err(())`/`map_err`) at `init/main.rs:3450`/:5957`, `vmm_smoke/pt_leg.rs:1145`/:1437`, `crates/virtio-blk-driver:278`/:572`. |
| F-ULIB-1-8 (registry/init generation-type collision) | **VERIFIED** | `loader.rs:3022` `u32::try_from(generation).expect(...)` bounds the DDENV generation into the u32 claim domain (`cap/space.rs:120` `generation: u32`); `gen2 << 8`/`g << (16+8*rpos)` loader shifts can't lose bits (u32-domain values ≤2^40); call sites widened to u64 without callers noticing. |
| Re-aimed audit pins equal-or-greater | **VERIFIED** | `r_ulib_audit1.rs` ×8 re-aimed pins now assert post-fix truth at the same anchors (per-arm badge-source counts `== 2`/`== 3`/`== 1`, `!contains` on every defect marker — `ipc_message.badge`, `NO usercopy`, `Ok((_,_,is_syscall))=>is_syscall` — ordering assertions `take < pair < copyout < word0`), strictly stronger than the base's defect-presence asserts; `r46`×2 re-aimed alongside. |
| Recount + hop | **VERIFIED** | mechanical recount at `63eb70b1` = 248 files / 143,970 LOC / 560 unsafe / 133 asm — the mandated figure exactly (merge-boundary truth; R0_14's honest "merge-chronology renumbered" hop-(xviii) note documents it); HEAD `b5c7f24e` = 144,096/560/133 after comp-1's hop (xix) +126 — `r42_2` `EXPECT_LOC=144_096`/`EXPECT_UNSAFE=560`, `r42_6` asserts, `r_mem_rev1` tuple all agree. |
| TCG equivalence | **VERIFIED** | sidecar records `run-r27-svc-tcg.sh` on branch AND detached base `474e0180`: identical PASS/FAIL marker sets; the only FAIL on both is the pre-existing `vfs-read-range` 512-of-768 drift at the same stage; blk/vfs registry badge roundtrips pass on the fixed kernel — zero new failure markers. |
| Evasion hunt | **CLEAR** | corrective diff (`ac1529a7` vs `474e0180`): no new `let _ =` discards on badge/cap paths; all `as uN` casts are widenings (`as u64`) or bounds-checked (`u32::try_from`, `min(1)`); no `#[cfg]`-gated arm bypasses the new provenance; the one added `unsafe {}` (plan-closure frame read :3825-3827) is guarded by `tcb.syscall_frame != tx_frame_addr || == 0 → Err` :3811-3817 under the combined hold — in-tree convention has zero inline SAFETY comments in mod.rs (inventory lives in `docs/ring0/UNSAFE_INVENTORY.md`, which attributes the +1). No `unsafe` arithmetic on badge/cap-count. |

## Residuals carried forward (pre-existing, corrective-adjacent)

- `None => read_volatile(&frame.rax)` (Site-A endpoint-gone) vs
  `None => u64::MAX` (Site-B) — F-ULIB-REV-1-4; the arms' success legs
  were rewritten around this untouched leg.
- The `tx_migrating` arm's dead pre-fix shape — F-ULIB-REV-1-2 —
  unchanged by the corrective (the audit found the *live* version).
- `tx_out_ptr = tx_frame.rsi` / `tx_frame.r12 = frame.r12` inside the
  dead non-CALL arm — F-ULIB-REV-1-3 — pre-corrective field shapes the
  diff rewrote around.
- `SYS_RECV`'s own two `None => read_volatile` arms (:442, :691)
  untouched by this corrective (out of its scope).

## Evidence record

- F-ULIB-REV-1-1 anchors (verbatim at `b5c7f24e`): copyout-call sites
  `mod.rs:4065`/`:4165`/`:4323`/`:4381`/`:4531`/`:4588` each with
  `Err(err) → serial_println!("SYS_REPLY_RECV copy_to_user failed")`
  continuing to word0 returns :4104`/:4199`/:4350`/:4417`/:4558`/:4622`;
  typed-error siblings :633`/:728`/:3493`/:3878`/:3934`; r14 validated
  only at :459-470` (SYS_RECV).
- F-ULIB-REV-1-2 anchors: `mod.rs:3778-3784`; `is_migrating` setter
  `scheduler.rs:1161` (requires `state == Ready`); steal filter
  `scheduler.rs:1843` `Ready && !is_migrating`.
- F-ULIB-REV-1-3 anchors: `mod.rs:3848-3896` (`rsi` out-ptr :3849`,
  `r12 = frame.r12` :3887`) vs CALL arm :3897-3948` (`r14` :3908`,
  `cap_slots[0]` :3938`); `reply_owed` setter census :140`/:611`/:3348`/
  :3780`/:3958`/:4090`/:4308`/:4520` — every live setter `is_call`-gated.
- F-ULIB-REV-1-4 anchors: `mod.rs:4422` vs `:4634` (base :4224`/:4389`).
- Census record: `rdi` writes :3497`/:4079`/:4187`/:4341`/:4404`/:4549`/
  :4610`; struct stamps :3357`/:3463`; requeue stamps :3548`/:3582`/
  :3618`/:3647`; mint `endpoint.rs:1143`; pending `is_call` :3360`;
  commit `scheduler.rs:2742` (generation+state+`!timed_out` gate,
  `ipc_deadline` disarm).
- Merge-boundary recount: `/tmp` worktree `63eb70b1` → `find kernel/src
  user init bootloader shared` = 248 / `wc -l` = 143,970 /
  `unsafe` = 560 / `asm!` = 133 (matches mandate verbatim); HEAD =
  144,096/560/133.
- TCG: sidecar verbatim — branch vs `474e0180` detached worktree,
  `run-r27-svc-tcg.sh` marker sets identical; `vfs-read-range` FAIL
  present on both at the same stage (pre-existing drift); no new
  failure marker.
- Pin coverage: `r_ulib_rev1.rs` — report exists + verdict shape; each
  F-ULIB-REV-1-N anchor asserted on source; the verified-good fix
  shapes re-asserted (census counts, ordering, narrowing, consume
  order); no-ghost (finding ids, severities, dispositions consistent);
  `| ulib-rev-1 |` ledger END + sidecar fields; the successor-family
  whitelist admits `| ulib-` for the next ulib-* lane. Prior lanes'
  whitelist pins untouched (review-lane convention — their `| virt-`,
  `| arch-`, … admissions already cover this lane's row).
- Review lane read-only: `kernel/src`, `user`, `init`, `bootloader`,
  `shared` untouched; additions are docs + host pins only.
