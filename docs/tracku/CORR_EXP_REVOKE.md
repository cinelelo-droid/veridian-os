# CORR_EXP_REVOKE — corrective for `REVIEW_EXP_REVOKE.md`

- **Lane:** `exp-revoke` (A-EXP-REV-1), branch `exp/cdt-revoke-cascade`,
  base `wave1/integration` @ `73a3bcedf`.
- **Review verdict:** REVISE (0 C / 1 M / 1 m / 4 n).
- **Result:** every finding **Closed**. Post-corrective verdict: SOUND.

| id | grade | status | change | pin |
|---|---|---|---|---|
| F-EXP-REV-1 | M | **Closed** (fixed) | `kernel/src/sched/tcb.rs` — `WaitAuth::frame_resume: bool`. `kernel/src/cap/space.rs` — `stamp_wait_auth(.., frame_resume)`; both dispatcher doors pass `false`. `kernel/src/arch/x86_64/syscall.rs` — the REPLY_RECV fastpath re-park passes `true`. `cancel_revoked_waits` — the `cancellable` pre-check and re-check require `!frame_resume \|\| parked_frame_present(tcb)`; on arm, a frame-resume wait gets `deliver_parked_frame_rax(tcb, SYS_ERR_IPC_REVOKED)` and NO flag, a slowpath wait gets `ipc_cap_revoked = true`. `kernel/src/sched/scheduler.rs` — `parked_frame_present` + `deliver_parked_frame_rax` (one `unsafe` write into the parked thread's saved frame, the same class of write the slowpath receiver-leg commit makes on a peer's `syscall_frame`). Host shim mirrors both helpers and the `syscall_frame` / `parked_frame_rax` fields. | `r_exp_revoke::fastpath_parked_wait_gets_frame_word` (red before, green after: word in the frame, flag not armed, frameless wait left linked); census legs in `wait_doors_stamp_authority`, `bind_resets_and_front_requeue_restores`, `cancel_discipline_anchors` |
| F-EXP-REV-2 | m | **Closed** (fixed) | `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — `MAX-19 SYS_ERR_IPC_CANCELLED` and `MAX-20 SYS_ERR_IPC_REVOKED` rows; an amendment note under the pinned Phase-36 sentence states the free band now starts at `u64::MAX-21`; the lifecycle paragraph names `Revoked`. The pinned sentence is kept verbatim (`r36_7`). | `r36_7` stays green; ABI gate |
| F-EXP-REV-3 | n | **Closed** (fixed) | `kernel/tests/r01a-host/src/r_shared_audit1.rs` — alphabet census `[u64; 20]` → `[u64; 21]` with the MAX-20 anchor and the kernel-twin needle. | `r_shared_audit1` (v) |
| F-EXP-REV-4 | n | **Closed** (recorded sound) | No change: the pre-block-window wake matches the destroy-wake and peer-delivery shape. | `revoke_cancels_descendant_authorized_wait` |
| F-EXP-REV-5 | n | **Closed** (recorded, by design) | No change: queue-less CALL reply waits stay out of scope (ADR §3). | `committed_install_refuses_before_unlink` (reply-link refusal) |
| F-EXP-REV-6 | n | **Closed** (recorded sound) | No change: every auth writer and queue bind runs under the caller's `CAP_SPACE`; the identity check covers the rest. | `revoke_walk_order`, `rebind_clears_authority` |

## Bookkeeping re-aims

- R0_14 cells re-counted after the corrective (live recount at lane
  head): `arch/` 17,825, `syscall/` 10,033, `sched/` 8,002 (unsafe
  20 → 21, `scheduler` 20/13), `cap/` 17,174, `ipc/` 1,703,
  `**total**` 156,848. lib.rs `recount:kernel_loc` tip arm `156_848`.
- Manifest body-hash pins re-aimed in place (`Re-aim (exp-revoke)`):
  `r_class2_corr_rev1::f22_abi_amendment_correctly_classed` and
  `r_class_rev1::abi_row_matches_manifest_drift` now pin
  `body SYS_SEND sha256:bdbf057f34b87958` and
  `body SYS_CALL sha256:c514718392f46703` (was `275c3d56f262acd4` /
  `ed8d8892c3a996ef`).
- Manifest rebaked through `tools/freeze_manifest.py --amend` after the
  §13 row and decision file were written.

## Out of scope (surfaced)

The pre-existing destroy wake on a fastpath-parked REPLY_RECV server
has the same resume gap (see the review). It is not fixed here.
