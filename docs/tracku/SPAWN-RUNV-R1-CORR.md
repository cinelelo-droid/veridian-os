# SPAWN-RUNV-R1-CORR — corrective closing REV-SPAWN-RUNV

Lane `corr/spawn-runv-r1` · commits `spawn-runv-r1-corr: ×N` · base
`hoplite/parion-f1e092d0` tip `ff205c3d` (review merge). Closes
`docs/audits/REV-SPAWN-RUNV.md` (verdict REVISE — 0c/1M/2m/1n).
Scope: `init/src/spawn_door.rs` + `docs/tracku/SPAWN-RUNV.md` +
pins. No wire-shape change — the frozen surface is untouched, so no
§13 amendment / manifest rebake was needed (`spawn_contract.rs` and
`ddenv.rs` byte-identical).

## R-RUNV-1 (M) — foreign-sender stage lapse — FIXED

**Defect.** The armed `ArgStage` is bound-epoch state, but its lapse
discipline was applied at the wrong level: the pre-dispatch
`if op != SPAWN_OP_ARG { stage.lapse(); }` ran BEFORE the
sender-binding checks, and the post-dispatch `reply low32 == ERR →
stage.lapse()` caught the `busy` a foreign ARG earned. Every foreign
op — refused or not — aborted a bound holder's in-flight RUNV. A
spawned program (the weakest caller class: it holds only the
lookup-scoped registry door) could deny every `run` retry by
send-pinging `pm`, strictly cheaper than the documented A-I1-6
epoch-hold residual. The Pull was immune because every
`pull.lapse()` sits inside a bound-sender arm — that asymmetry was
the placement defect.

**Fix — the Pull's discipline applied to the push direction.** The
stage's lifecycle is now bound to the epoch/bound sender exactly the
way the pull's is:

* `let owned_epoch = bound_tid != 0 && bound_tid == sender;` is
  snapshotted after `revoke_deposits`, before dispatch (the arms may
  rebind or clear the epoch mid-dispatch).
* The non-ARG abandon moved inside the bound-sender `else` arm —
  a foreign sender's frame never reaches a `stage.lapse()`. Bounds
  checks still precede mutation; only ordering of the lapse moved.
* The post-dispatch ERR lapse is gated on `owned_epoch`: an ERR
  reply to the bound holder still lapses the stage (the owner's own
  bad frame keeps the ERR-lapses rule); a foreign sender's typed
  refusal (`busy`, `no-hello`) is effect-free — no lapse, no
  observe, no advance.
* Epoch ends lapse the stage in place: the dead-tid HELLO reclaim
  (`bound_tid = 0`), the successful HELLO bind, and the CLOSE arm
  each carry `stage.lapse()` beside the existing `pull.lapse()`.
  A stage can never outlive its epoch, so it can never be inherited
  by a reclaimer.

Preserved verbatim: ERR on the owner's own frame still lapses,
`revoke_deposits` still precedes all dispatch, `op_arg` is still
reachable only inside the bound-sender arm (content stays
epoch-scoped — a foreign ARG earns `busy` before touching
`stage.args`), and the final ARG still commits through
`spawn_named`. Reachable-behavior delta for a foreign sender: its
ops are now truly effect-free; a stage held across holder death dies
at epoch reclaim (HELLO) rather than on any next message.

## R-RUNV-2 (m) — zero-entry commit claim — FIXED (doc aligned)

The doc claimed `argc == envc == 0` commits immediately at RUNV; the
wire refuses `argc < 1` as `malformed` (argv[0] is the program name,
POSIX). **Ruling: the wire wins.** `argc ∈ 1..=8` stands, the doc's
claim is corrected — every RUNV has ≥1 ARG push and the commit
always rides the final ARG. The alternative (a zero-entry commit
path) was rejected: it would create a second argv-less spawn shape
that duplicates RUN verbatim for zero benefit.

## R-RUNV-3 (m) — `decode_name` interior-NUL — FIXED (tightened)

`decode_name` now enforces a zero post-NUL tail —
`field[len..].iter().any(|&b| b != 0)` refuses — so `fetch\0PAD`
earns `malformed` instead of silently truncating onto `fetch`'s
member. This is `d3_wire_name_ok`'s dirty-tail rule (A-V1-6) applied
to the identical 4-word `ServiceName`-layout field, restoring
wire-hygiene parity between the pm and vfs doors. The decoder is
shared by RUN and RUNV, so both paths inherit the check; blast
radius is the decoder body only (charset, length, and budget gates
unchanged).

## R-RUNV-4 (n) — argv[0] + empty entries — recorded deliberate

Pinned as admitted behavior, not tightened:

* **`argv[0]` is caller-authored** — the door never corroborates
  `argv[0] == name`. That is execve-latitude, not a defect: argv[0]
  is by definition a convention the parent supplies, and a child
  must never self-identify (or be identified by the door) from it.
  The pm-class gate, not argv, is the authority boundary.
* **Empty entries are admissible** — an all-zero field decodes
  `Some(0)`. envp carries the `=`≥1 shape rule because envp entries
  are `NAME=value`; argv entries are free text with no shape
  invariant to enforce, so an empty argv entry is honest data.

## Pins

`r_spawn_runv_r1_corr.rs` pins the post-fix truths: the seven
`stage.lapse()` sites are each named and sender-scoped (census exact
— a new site must re-justify its scope), the owner-ERR lapse and
commit-leg re-entry are preserved, doc↔wire agree on `argc ≥ 1`,
`decode_name` carries the tail check (one decoder, both legs), and
the R-RUNV-4 ruling is deliberate. The `r_rev_spawn_runv` defect
pins are re-derived at post-fix truth in place (`Re-aim
(spawn-runv-r1-corr)`), and `r_spawn_runv`/`r_audit_door1` lapse and
LoC needles are re-derived likewise.
