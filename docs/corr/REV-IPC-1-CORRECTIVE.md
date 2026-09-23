# REV-IPC-1 Corrective — ipc-rev-1 findings discharge

Lane: `ipc-r1-corr` · branch `corr/ipc-r1` · cut from `hoplite/parion-f1e092d0`
tip `eba6d913`. The three findings of `docs/reviews/REV-IPC-1.md` (verdict
REVISE 0c/0M/1m/2n) are discharged here — one latent-parity kernel fix +
two report-shape dispositions. `shared/src/syscall_abi.rs` byte-identical
(`tools/check-abi-freeze.sh` PASS); the fix is an internal gate with zero
wire change.

Committed history is immutable: `fcc31080`'s subject keeps its "+14
r_ipc_corr" claim as history — the subject stands as history while every
restated field (the sidecar PINS field + GATES tail, the `| a-ipc-corr |`
ledger row) carries the true count.

## Dispositions

| finding | verdict | stale/missing cell | discharged cell | what landed |
| --- | --- | --- | --- | --- |
| F-IPC-REV-1-1 (minor, latent) | **FIXED** | fastpath chained pick lacked the popped peer's `gen + state == BlockedOnSend` revalidation | callsite `.filter` arm at `arch/x86_64/syscall.rs` (post-pop, same shape as the slowpath's `mod.rs:4189` gate) | The chained pick now runs `next_client.filter(|peer| peer.generation == next_client_entry.tcb.generation && next_client_entry.tcb.state == ThreadState::BlockedOnSend)` immediately after `pop_send_already_locked`, then refuses on `is_none` — drops both holds, restores `reply_owed = Some(reply_idx)`, `return 0` — deferring delivery to the slowpath, which re-picks the new queue head. Placement note: the instruction named `kernel/src/syscall/mod.rs`; the slowpath gate already lives there — the gap the review measured was the FASTPATH leg, so the fix landed in `arch/x86_64/syscall.rs` at the callsite (mirroring the slowpath's consume-site placement exactly — `pop_send_already_locked` keeps bound+dying only, just as `mod.rs`'s pop keeps the filter at its own callsite). The generation arm is structurally vacuous under the held THREADS guard (a locked slot cannot recycle); both arms ride anyway for shape parity with the slowpath — the carried comment says so. Latency honesty: the review judged the class unreachable today (suspend pre-unlinks, `prepare_waiter` refuses Suspended/cancelled at bind, delete marks `dying` — all gated); this is defense-in-depth parity, the same class the corrective fixed elsewhere. |
| F-IPC-REV-1-2 (nit) | **FIXED** | `docs/corr/A-IPC-1-CORRECTIVE.md` absent | the report now exists | `docs/corr/A-IPC-1-CORRECTIVE.md` written in the A-SYS-1 shape — the 13 fix claims dispositions table (pre anchor at the audit tree `da02cc07` ↔ post anchor at the merge `ddb04d5a`, review-verified `0d03d14f`), the merge-note censuses (2↔9 `pending_send_error`, 10-site `reply_thread`, 4+4+1 gated head-advances, 7 `push_send_front` restores, the F-IPC-1-11 2/2/2/1 + endpoint-gone-MAX 2 cells), the documented-dead-arm disposition, the mechanical recount (lane 144,512/561 → merged 144,751/559), the gates record, and the pre-existing observations. |
| F-IPC-REV-1-3 (nit) | **FIXED** | "+14" `r_ipc_corr` count cells | `+16` everywhere restatable | `r_ipc_corr.rs` really carries 16 `#[test]` fns. Restated: `a-ipc-corr.cmd.txt` PINS field `+14 → +16`, the GATES tail equation `+ 14 → + 16`, the `| a-ipc-corr |` ledger row `(+14 → +16 at lib.rs END)`. Disposition on the third "+14" claim: the `fcc31080` subject/body stands as committed history — immutable — while the restated fields carry truth (same class as F-SYS-REV-1-1). |

## Pins

`kernel/tests/r01a-host/src/r_ipc_r1_corr.rs` (`pub mod r_ipc_r1_corr;`
at lib.rs END): the F-IPC-REV-1-1 parity needle census (callsite
gen+state filter + is_none refusal + the slowpath :4189 twin + the
helper still bound+dying only — no second gate inside), report-file
needles (both `A-IPC-1-CORRECTIVE.md` and this file present, key cells),
and the count-cell restatement census (16-test counter-evidence +
`+16` across sidecar/ledger, no surviving `+14 r_ipc_corr`).

Re-aims this lane (equal-or-greater, markers carried): `r_ipc_rev1.rs`
`rev1_findings_anchors` — the defect anchor `!state==BlockedOnSend` flips
to the callsite parity asserts (`next_client_entry.tcb.state ==
ThreadState::BlockedOnSend` + `if next_client.is_none()`), the
absent-report assert flips to `exists()`; the recount constants in
`r42_6`/`r42_2`/`r_boot_rev1`/`r_mem_rev1`/`r_comp_rev1` +
`r_sys_rev1`'s cross-pin recount needle re-aimed 144,751 → 144,763 with
`Re-aim (ipc-r1-corr)` markers.

## Gates (recorded verbatim in `kernel/logs/solo-integration/ipc-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS (the gate is an internal `.filter` arm; `shared/src/syscall_abi.rs` byte-identical, zero wire change).
- `cargo check -p veridian-kernel` — clean (warnings pre-existing baseline).

## Recount

Mechanical recount at this lane's tree (r42_6 convention — re-executed,
not copied): **248 .rs / 144,763 LoC / 559 lexical unsafe / 133 `asm!`**
— the F-IPC-REV-1-1 fix carries `arch/x86_64/syscall` +12, +0 unsafe
+0 `asm!`. Waterfall landed: R0_14 hop (xxv) + §2/§3 cells + the three
inventory doc tails (`UNSAFE_INVENTORY`, `RING0_COMPONENT_INVENTORY`,
`KERNEL_INVARIANTS`) each gained an `ipc-r1-corr` recount row.
