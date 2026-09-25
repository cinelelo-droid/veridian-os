# a-fp-corr — the audit-fp-1 corrective

Lane: `a-fp-corr` · branch `corr/fp-1` · cut from `hoplite/parion-f1e092d0`.
The three findings + eleven notes of `docs/audit-fp-1.md` (verdict
`findings-filed` 0c/1M/2m/11n — the FASTPATH↔SLOWPATH semantic-parity
class) are discharged here, inside `kernel/src/` — the corrective class.
`tools/check-abi-freeze.sh` PASS under a new §13 row
(`docs/ring0/ABI-FREEZE-1.0.md`); the manifest regenerated.

## Dispositions

| finding | verdict | site | what landed |
| --- | --- | --- | --- |
| F-FP-1-1 (major) | **FIXED** | `kernel/src/arch/x86_64/syscall.rs` — new `fn fastpath_reply_commit` + both reply arms; `"20:"` resume asm; CALL arm; chained server leg | The reply leg is now the verbatim slowpath twin. `fastpath_reply_commit(frame, tx_frame, tx_vspace, tx_vspace_gen)` runs in BOTH reply arms (the no-next arm before `state → Running`, and the chained arm before the server state write): it binds `let tx_out_ptr = tx_frame.r14`, runs the same `write_recv_output_to_vspace` copyout the slowpath performs when `tx_out_ptr != 0 && tx_vspace != PhysAddr::ZERO` (identical failure strings modulo the `[FASTPATH]` tag), writes `tx_frame.rax = SYS_ERR_IPC_COPYOUT` alone on `copyout_failed`, else deposits `r9=cap_count`/`r12=cap_slots[0]|0`/`rdx=frame.rdx`/`rax=frame.rsi`/`r8=frame.r8`/`r10=frame.r10`/`r13=0`/`r14=0` — the reply door refuses caps so the deposited set is structurally empty. The dead gate `tx_frame.rax != 33 && tx_frame.rsi != 0` is REMOVED, not repaired: `reply_owed` binds only CALL-framed clients (rax==33 ⇒ the `!= 33` sub-gate was `false && _`), and the probe read `rsi` where the ABI out-ptr field is `r14` — refusing on a non-null out-ptr would dead-code the whole leg since libveridian `ipc_call` always passes `inout("r14")` non-null. The `"20:"` resume asm now pops `r8`/`r9`/`r10` from `[rsp+48]/[rsp+56]/[rsp+64]` matching `fastpath_resume_trampoline`'s full-pop — they are contract registers, not scratch. The CALL arm's receiver frame carries the same contract (`rx_frame.{rdx, rsi=sender_tid, rdi=badge, rax, r8=frame.r8, r9=cap_count, r10, r12=slot0|0, r13=0, r14=0}`). The chained server leg refuses `next_client.ipc_message.info.length > 1` (words beyond word0 ride only the server's r14 out-struct, which the door already refused non-zero) and deposits `frame.{r8,r9,r12} = 0` for the server. |
| F-FP-1-2 (minor) | **FIXED** | `kernel/src/sched/scheduler.rs` `drain_expired_timer_events` | The mutation leg now carries the `q.current == Some(thread_idx)` consult every sibling carries (suspend :3188, delete :4092). An event naming the still-current thread is deferred through `let mut deferred: Option<TimerEvent> = None` and re-pushed after the drain loop (`let _ = q.timer_queue.push(evt);` — a free slot is guaranteed since we popped it) instead of being marked `ipc_timed_out`/`Ready`/`push_ready_back_inner` on a running thread. At most one live wait can match (only a single `q.current` thread can be in its pre-block window), so a single deferred slot suffices. |
| F-FP-1-3 (minor) | **FIXED** | `kernel/src/syscall/helpers.rs` `parse_cap_type`; `kernel/src/syscall/mod.rs` SYS_MINT arm | `match raw as u8` → `let raw = u8::try_from(raw).ok()?;` (a ≥2⁸ type id now misses every arm instead of truncating); `CapRights::from_bits(frame.r10 as u32)` → `match u32::try_from(frame.r10) { Ok(bits) => CapRights::from_bits(bits), Err(_) => { serial_println!(…); return u64::MAX } }` (a ≥2³² rights word refuses typed instead of aliasing through the mask). The sys-corr 20-site try_from convention applied verbatim; §13 row landed for the `mod.rs` dispatch-body hash drift. |

## Register-parity table (post-fix write-set census, verbatim)

`tx_frame.<reg> =` occurrences — fastpath file vs one slowpath reply
leg (mod.rs carries two identical legs):

| register | fastpath (commit) | slowpath (per leg) | contract |
| --- | --- | --- | --- |
| rax | 2 (`SYS_ERR_IPC_COPYOUT` copyout-failed / `frame.rsi` word0) | 2 (same pair) | equal |
| rdx | 1 (`frame.rdx` label) | 1 | equal |
| r9 | 1 (`cap_count as u64`) | 1 | equal |
| r12 | 2 (`cap_slots[0]` / `0`) | 2 | equal |
| r8 | 1 (`frame.r8`) | 1 | equal |
| r10 | 1 (`frame.r10`) | 1 | equal |
| r13 | 1 (`0`) | 1 | equal |
| r14 | 1 (`0`) | 1 | equal |
| rsi | **0** | 0 | equal — CPU_LOCAL delivers the saved input |
| rdi | **0** | 0 | equal — same |
| r15/r11/rbx/rcx | 0 | 0 | equal — never reply-leg writes |

Copyout path: fastpath `write_recv_output_to_vspace(` — 1 site (the
commit helper, r14 bind + `tx_vspace != PhysAddr::ZERO` gate); slowpath
— the same call per leg. Typed error: `tx_frame.rax = SYS_ERR_IPC_COPYOUT`
— 1 site fastpath / 2 sites slowpath (one per leg). The invariant the
audit demanded: a cap-carrying slowpath caller and a fastpath caller
observe the SAME register contract — now literal.

## Note dispositions — all eleven leave-inert, verbatim proofs

| note | disposition | verbatim proof |
| --- | --- | --- |
| A-FP-1-1 | leave-inert | Audit's own proof: "the stale `Some` suppresses cancel-arming on future waits (gate refuses) — but the refused arm produces the same Suspended outcome; raw-33 return identical on both park paths. Residue only." — plus the pinned De Morgan parity (`pending_ipc.is_none() && reply_thread.is_none()` ↔ `.is_some() || .is_some()`). |
| A-FP-1-2 | leave-inert | "the drain re-checks state+deadline+`wait_seq`; per-cpu `wait_seq` is monotone so residue can't match a future arm's event; next arm overwrites." F-FP-1-2's deferred-consult fix does not disturb this — the residue still can't match. |
| A-FP-1-3 | leave-inert | "its queued TimerEvent drains dead (state filter); the residue field clears at the receiver's next consume or next arm." |
| A-FP-1-4 | leave-inert | "every consumed flag is provably unarmed on a fastpath-parked caller: no deadline (r15 gated at the door), not queue-bound (no destroy wake), `reply_thread=Some` (no cancel arm), no pending_ipc install." |
| A-FP-1-5 | leave-inert | "a migrated-mid-copy thread leaves a stale armed window on the vacated cpu — any RIP inside the window's code range re-arms the current cpu's slots first." |
| A-FP-1-6 | leave-inert | "proven closed: delete erases regardless; exit's own `block_current` overwrites Suspended→Inactive; a dying thread's reachable states all fail safe." |
| A-FP-1-7 | leave-inert | "cosmetic writes on a marked thread; the migrate arm re-gates" — the Ready-migrate arm :3369 and `migrate_thread_core` :3509 carry `dying`. |
| A-FP-1-8 | leave-inert | "unreachable — a running thread's only dying mark is its own exit path, which never calls it; `begin_remote_migration` re-gates anyway." |
| A-FP-1-9 | leave-inert | "zero call sites (def census: exactly 1 occurrence, the `pub fn` itself)" — dead code, no reach. |
| A-FP-1-10 | leave-inert | "divergent 'user-writable' semantics at mid-levels; kernel-side write safety unaffected (direct-map store is the leaf check's job)." |
| A-FP-1-11 | leave-inert | "same typed contract, different failure timing — design shape, recorded." |

## Pins

`kernel/tests/r01a-host/src/r_fp1_corr.rs` (`pub mod r_fp1_corr;` at
lib.rs END) — 12 pins: the reply-commit verbatim twin (helper body
needles + both call sites), the per-register parity census on both
paths, the dead-gate absence + r14 bind + kept door refuses, the
`"20:"` contract-register pops, the drain deferred-consult shape
(consult/ordering/re-push), both try_from decoders + absent
truncations, the chained-arm `length > 1` refuse + zeroed server
contract, the CALL-arm receiver contract, report+§13 amendment cells,
`| a-fp-corr |` at ledger END, sidecar + `pub mod r_fp1_corr;` LAST,
the re-aim census, and the merged recount 246/147,824.

## Re-aim inventory (every flipped predecessor pin, equal-or-greater)

`Re-aim (a-fp-corr)` markers carried:

- **r_fp1.rs** — the audit lane's own observing pins upgraded to the
  post-fix shape: `fastpath_reply_leg_writes_register_only_set` →
  `fastpath_reply_leg_writes_full_register_set` (the 4-write census is
  now the full-set census + copyout presence + rsi/rdi absent);
  `fastpath_reply_gate_is_dead_for_call_clients` →
  `fastpath_reply_dead_gate_removed_r14_read` (gate text absent +
  `tx_frame.r14` bind/clear census + rx twin kept);
  `timer_drain_lacks_qcurrent_gate` → `timer_drain_carries_qcurrent_gate`
  (consult present + deferred re-push + sibling anchors kept);
  `decode_arm_as_cast_survivors` → `decode_arm_try_from_convention`
  (truncations absent + try_from present + 20-site census kept).
- **r_ipc_audit1.rs** — `f_ipc_1_6`: the dead-gate existence assert →
  absence + `lettx_out_ptr=tx_frame.r14;` + `SYS_ERR_IPC_COPYOUT`.
- **r_ipc_rev1.rs** — `rev1_f_ipc_1_1` q.current refuse census 3 → 4
  (the drain consult joined the set).
- **r28_3.rs** — `sole_enqueue_path_is_push_timer_event`: `total ==
  inside` → `total == inside + in_drain` — the drain's deferred
  re-push is the single sanctioned site outside the helper.
- **r_sys_corr1.rs / r_sys_rev1.rs ×2** — the `from_bits(frame.r10 as
  u32)` presence asserts → absence + `u32::try_from(frame.r10)` +
  `from_bits(bits)` (the `frame.rsiasu8` sole-survivor census
  unchanged — `ipc_test::arm` stays the sole `as u8`, noted-covered).
- **r_sys_r1_corr.rs** — the line-exact `:2240` anchor now lands on the
  a-fp-corr decode block; the mod.rs decode line asserts
  `u32::try_from(frame.r10)`; the report/ledger `:2174` history
  asserts stay (immutable committed text).
- **15 SUCCESSORS/LAST_OK arrays** — each `[&str; N]` → N+1 with
  `"pub mod r_fp1_corr;"` appended.
- **22 last-mod disjunctions** — all shapes (`last.trim()`,
  `last == Some`, `mods.last().map`, `lib[..].starts_with`,
  `m.trim()`, `*last_mod`) gain the `r_fp1_corr` alternative.
- **13 last-row disjunctions** — `| a-fp-corr |` admitted (incl.
  r_g21's strict assert_eq → disjunction; r_llm_r1_corr + r_g17's
  `| a-` prefix admissions made explicit).
- **9-file size-census tables** — `[50usize, 43, 41, 38, 37, 34, 44,
  46, 33]` → `[51usize, 44, 42, 39, 38, 35, 45, 47, 34]` (literal
  mirrors + r_plat_wire2_rev's per-file table, each +1).
- **55 recount files** — `147_636`/`147636`/`147,636` → `147_824`/
  `147824`/`147,824` cells re-derived (historical transition text
  untouched; r_plat_wire2_rev's `//!` narrative restored to its
  historical figure).
- kernel/src: **no** union — the corrective edits are authored
  changes, not merges.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-fp-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — GREEN, see sidecar tail.
- `tools/check-abi-freeze.sh` — PASS (§13 row landed; manifest
  regenerated; `kernel/src/syscall/mod.rs` dispatch-body hash + this
  doc's doc-hash row are the drift the row names).
- `cargo check -p veridian-kernel` — clean.
- TCG legs not run — host-side surfaces (audit-evid-1/audit-fp-1
  precedent); host-pinned evidence class (lane convention).

## Recount

Mechanical recount at this lane's tree (r42_6 convention — re-executed,
byte-counted): **246 files / 147,824 LoC / 570 lexical `unsafe` / 135
`asm!`** — the corrective added +188 net kernel/src LoC (the
`fastpath_reply_commit` helper, the `"20:"` pops + comments, the drain
consult+defer, the decoder conversions) with zero unsafe/asm delta
(the asm operands are string literals inside existing `asm!` blocks).
