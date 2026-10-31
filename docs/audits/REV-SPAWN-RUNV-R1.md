# REV-SPAWN-RUNV-R1 — adversarial re-review of the merged spawn-runv-r1 corrective

Date: 2026-09-27. Branch `rev/spawn-runv-r1` off `hoplite/parion-f1e092d0`
tip `8a63ead1` (the corrective under review is merged: `corr/spawn-runv-r1`
commit `6c311f5c`, merge `66e50121`; re-aim merge `901e0bdb`; wave-a-c5
merges `c822c173`, `7365f223`, `8a63ead1` sit on top). Review lane —
read-only on production files: findings filed, no code fixed (pin
module + this report + ledger row + sidecar only). Commit
`spawn-runv-r1-rev: ×N`; pins module `r_rev_spawn_runv_r1`
(`kernel/tests/r01a-host/src/r_rev_spawn_runv_r1.rs`).

Under review: `docs/tracku/SPAWN-RUNV-R1-CORR.md` — the corrective
closing REV-SPAWN-RUNV (`docs/audits/REV-SPAWN-RUNV.md`, verdict
REVISE — 0c/1M/2m/1n): the ArgStage lapse bound to epoch/sender
(`owned_epoch` snapshot + sender-scoped non-ARG/ERR lapses + epoch-end
lapses), the `decode_name` dirty-tail refusal, and the doc's argc floor.

Verdict: **REVISE** — `1c/0M/1m/2n` (1 critical / 0 major / 1 minor /
2 notes). The corrective's *logic* is sound — every claim verifies on
the tree's text — but the merged artifact is broken: `init` does not
compile at the reviewed tip, because an earlier merge-resolution
(registry-lease, `807036ff`) spliced new functions inside
`program_preflight`'s open body and the corr merge propagated it.
Separately, the census re-aim at `901e0bdb` rationalized the corrupt
text instead of flagging it: the `decode_name(` count-4 pin's "+1
registry-lease notify leg" justification is false — the fourth
occurrence is a dead duplicate `op_run` block, not a call site.

| id | class | file:line | summary — evidence / reach |
|----|-------|-----------|----------------------------|
| REV-RUNV-R1-1 | c | `init/src/spawn_door.rs:534`, splice `:535-648`, dup `:602`/`:746`, EOF `:1300` | **The merged tree does not build `init`.** `cargo check -p init --target x86_64-unknown-none` fails: `error: this file contains an unclosed delimiter` — `fn program_preflight` opened at `:534` never closes; `notify_registry_exit` (`:547`), `sweep_dead_domains` (`:584`), a stale duplicated `fn op_run` (`:602` — carrying program_preflight's intended member-resolve body yet declared `-> u64` while returning `Err`/`Ok(program)`), `spawn_named` (`:654`), the real `op_run` (`:746`), `op_runv`, `op_arg`, `op_kill`, and the entire serve loop (`:957-1300`) are all nested inside it. Brace-depth census: corr branch file (`6c311f5c`) depth 0; base pre-merge (`66e50121^1`) already depth 1 — the defect entered at merge `807036ff` (registry-lease: both parents balanced, merge output unbalanced) and `66e50121` propagated it; every tip since (`901e0bdb`, `7365f223`, `8a63ead1`) is broken. Not the corrective's diff — but the merged corrective is what was asked to review, and on it the pm door cannot build: gate 3 (`cargo check -p init`) cannot pass, so every runtime claim of the corrective is unverifiable *as merged*. Corrective scope: repair the merge (close `program_preflight` before `notify_registry_exit`, delete the duplicate `op_run` body splice) — one mechanical edit restores the corr branch's intended shape. |
| REV-RUNV-R1-2 | m | `kernel/tests/r01a-host/src/r_spawn_runv_r1_corr.rs` (`decode_name_refuses_dirty_tail`) vs `init/src/spawn_door.rs:547-573` | The re-aimed pin asserts `door.matches("decode_name(").count() == 4` with the justification `+1 registry-lease notify leg` — but `notify_registry_exit` carries no `decode_name` call (its body is an `OP_NOTIFY_EXIT` CALL + `revoke_deposits`, `:547-573`). The fourth occurrence is the dead `op_run` duplicate inside the unclosed `program_preflight` (`:606`). The `901e0bdb` re-aim saw the count drift 3→4 and wrote a false provenance for it, pinning the corruption rather than detecting it. Counted-pin behavior is still failsafe (a repair that removes the dead copy drops the count to 3 and flips the pin — forcing a fresh re-aim), but the recorded reason is wrong and misleads any reader auditing call-site coverage. |
| REV-RUNV-R1-3 | n | `init/src/spawn_door.rs:344-346` vs `:784-791` | `ArgStage::lapse()` clears `armed` only — a lapsed stage's argv/name bytes persist in door memory until the next arm. Verified unreachable: `op_arg` refuses without `armed` (`:809`), and `op_runv` overwrites `args`/`name`/`name_len`/`next_seq` wholesale on re-arm (`:784-791`), so no stale seq position or argv residue is observable to any holder or reclaimer. Same shape as `Pull::lapse` (`:248-250`). Recorded, not a defect. |
| REV-RUNV-R1-4 | n (pre-existing, surfaced while mapping lapse scope) | `init/src/spawn_door.rs:1207-1225` vs `:1118-1119` comment | The pull's own ERR-lapse asymmetry the corrective did not touch: `STATUS` on an absent pid replies `ERR no-such-pid` WITHOUT lapsing an armed pull — the `:1118` comment ("a non-NEXT op lapses any armed pull before dispatching") is not literally true on this arm. Reachable only by the bound holder and leaks nothing it cannot re-LIST, but the stage got a post-dispatch ERR lapse (`:1284`) that the pull never had — a pull held across an ERR survives, so an owner racing its own STATUS misread sees stale rows on NEXT. Pre-existing (the corrective changed no pull logic); filed for the record. |

## Answers to the review questions (verified on the merged tree's text)

**1. R-RUNV-1 closure — VERIFIED (semantics), BLOCKED (build).**
`owned_epoch` is snapshotted after `revoke_deposits` and before dispatch
(`:1034-1040`), so epoch mutations inside HELLO/CLOSE arms cannot
confuse the post-dispatch ERR lapse. Every `stage.lapse()` site is
either inside the bound-sender `else` arm or an epoch end — the
seven-site census holds: reclaim `:1069`, HELLO bind `:1081`, CLOSE
`:1098`, bound non-ARG abandon `:1116`, `op_arg` malformed `:806`,
`op_arg` commit-consume `:846`, owned-ERR `:1285`. Foreign-sender
enumeration is closed: HELLO vs live holder → `busy` `:1072`; CLOSE →
`busy` `:1093`; any other op → `no-hello` `:1104`/`busy` `:1106` — all
typed refusals with zero stage touch, and `revoke_deposits(&out)`
(`:1034`) runs ahead of every dispatch, so the foreign path carries no
door-side deposit leak either (each message's ≤3 minted-pair deposits
die unconditionally, `:524-528`). KILL/BUDGET/STATUS/RUN arms all sit
inside `bound_tid == sender`; there is no timeout path that touches the
stage. The only foreign-reachable stage mutation is the dead-tid HELLO
reclaim — the epoch's own end, not a lapse of a live epoch (the probe
must prove the holder erased; a parked-but-alive holder keeps `busy`).

**2. Epoch-end lapse — VERIFIED.** HELLO reclaim (`:1069`), successful
bind (`:1081`), CLOSE (`:1098`) each lapse in place; a re-bound holder's
next RUNV re-arms wholesale (`args`/`name`/`name_len`/`next_seq=0`,
`:784-791`) — no zombie seq position is reachable (`op_arg` refuses
`!armed`, `:809`). One asymmetry worth a footnote (not a defect): the
reclaim lapses the stage but the pull only lapses on successful bind
(`:1080`) — a reclaim followed by a failed version negotiate leaves the
dead holder's pull armed-but-unreachable (`bound_tid == 0` refuses all
non-HELLO ops) until the next bind lapses it. Residue per
REV-RUNV-R1-3.

**3. `decode_name` dirty-tail — VERIFIED on text.** The refusal is a
single `return None` covering len==0, len>28 (`SPAWN_MAX_NAME_BYTES`),
and any nonzero post-NUL byte (`:399-405`) — interior-NUL, trailing
garbage, and over-length refuse identically; the charset loop is
unchanged. Effective call sites on the intended shape: RUN (`op_run`)
and RUNV (`op_runv`) — the shared decoder means no fork exists. On the
merged tree a third textual call site exists inside the dead duplicate
`op_run` (REV-RUNV-R1-1); it is not live code. The task's "notify leg"
call site does not exist — `notify_registry_exit` sends a bare tid, no
name field (see REV-RUNV-R1-2).

**4. Regression — VERIFIED.** The owner's own mid-stage bad frame still
lapses: bound non-ARG → `:1116`; bound malformed ARG → `malformed()`
`:805-807`; bound ERR reply → `owned_epoch && ERR` `:1284` (BUSY/NO_HELLO
ERRs to foreigners are `owned_epoch == false` and never reach it).
Deposit revocation is a single unconditional point ahead of dispatch —
every refusal arm, foreign or owned, is covered identically.

**5. Pin honesty — MOSTLY HONEST, one misattribution.** The corr pins
assert post-fix truth exactly (seven named lapse sites, owner-ERR
preserved, doc↔wire `argc ≥ 1`, tail check present); the re-aimed
`r_rev_spawn_runv` defect pins were flipped to real post-fix
assertions, not weakened to tautologies — `defect_foreign_sender_lapses_armed_stage`
now requires `busy_arm < lapse` ordering and `snap < dispatch`, and
`defect_decode_name_accepts_dirty_tail` requires the tail check's
presence. The exception is REV-RUNV-R1-2: the decode_name census was
re-aimed to the corrupt count with a false provenance note.

## Verified clean beyond the corrective's claims

Reply packing: `spawn_reply(class, payload) = class | payload<<32`
(`shared/src/spawn_contract.rs:295`) so `reply & 0xffff_ffff ==
SPAWN_OP_ERR` tests exactly the class — and the only raw-word reply
(NEXT's pulled word) can collide in `low32` but NEXT is non-ARG so the
stage is already dead; harmless. Class gates: RUNV/ARG are behind the
same `tid_is_spawned(sender) || !is_pm_spawn_client(bound_name)`
forbidden gate as RUN/KILL/BUDGET (`:1168-1174`), so no spawned-program
or unrecorded-class holder can ever arm a stage — the stage's authority
boundary is the pm-class epoch. `spawn_negotiate_version` can bind v2
(`:135-144`); a v2 holder's RUNV/ARG get `unsupported-version` ERRs
which lapse a (never-armable) stage — consistent.

## What this review could NOT verify

Because REV-RUNV-R1-1 leaves `init` unbuildable, nothing in the
corrective was exercised at runtime: no spawn door behavior was
observed, and the corr lane's sidecar gate tails
(`kernel/logs/solo-integration/spawn-runv-r1-corr.cmd.txt`) reflect its
own pre-merge branch (base `ff205c3d`, which predates the corrupting
merge — its file was balanced) rather than the merged artifact. The
corrective itself, reviewed as text, is a faithful fix; the merged base
needs the repair above before any of it is real.
