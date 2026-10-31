# DOOR-9-CORR — close the audit-door-1 leftovers (Track U, corr/door-9)

Closes the last open findings of `docs/audits/AUDIT-DOOR-1.md` on the
spawn door, plus the stage-lapse ordering defect that the merged
`ArgStage` (spawn-runv, `eaded5ce`) re-surfaced. Scope:
`init/src/spawn_door.rs` (+ wire comments in
`shared/src/spawn_contract.rs`; no new ops, no layout change — no ABI
amendment).

## Merge repair — HEAD did not compile

Before any finding could be touched, the committed base carried a
mangled registry-lease × spawn-runv merge resolution:
`fn program_preflight` opened at the old line 524 and was never
closed; its real body was stranded inside a nested `fn op_run` while
`notify_registry_exit` / `sweep_dead_domains` sat inside the
preflight body, out of scope of their callers (`reap_dead_bands`,
`op_kill`). `cargo check -p init` failed with an unclosed delimiter.

Repaired by restoring the preflight body verbatim from `ff205c3d`
(member resolve `user-<name>.elf` → tar `find_file` → the
`elf_demand_pages` bound `demand + 5 > SPAWNED_STAGE_SLOTS`) and
deleting the stranded nested `op_run`. The registry-lease items are
back at file scope. This is pinned as structural singletons —
`fn program_preflight`, `fn op_run(`, `fn op_runv(`, `fn op_arg(`,
`fn op_kill(`, `fn notify_registry_exit`, `fn sweep_dead_domains`
each occur exactly once (`merge_mangle_repaired`).

## F-DOOR-9 — HELLO reserved words

The audit: the spawn door's HELLO checked `w[2]` and `length` but
ignored `w[3..8]`, where the assist door's arm is strict
(`w[4] | w[5] | w[6] | w[7] != 0` → `ASSIST_ERR_MALFORMED`). A
bounded field must be explicit: a HELLO carrying garbage in the
reserve is refused, so a future op reuse of those words can never
inherit pre-validated garbage.

The arm now folds `w[3..8]` into `reserved` and joins it to the
malformed gate:

```rust
let reserved = out.words[3]
    | out.words[4]
    | out.words[5]
    | out.words[6]
    | out.words[7];
if out.words[2] != 0 || out.length < 3 || reserved != 0 {
    sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)
}
```

The refusal is the typed `SPAWN_ERR_MALFORMED`, never a panic — the
same leg the length/word checks already take. The contract's HELLO
doc now names the reserved-zero rule.

## Claim-then-revoke — the real lapse was the stage, not the caps

The audit's worry: "the door must claim/use what the frame deposits
BEFORE revoking, and on refusal arms revoke what arrived in THIS
frame without touching deposits a subsequent stage still owns."

Read on the merged tree, two deposits exist and only one was wrong:

1. **Cap deposits** are already correct. No arm claims caps —
   `cap_slots` is read inside `revoke_deposits` only (census 1), and
   the loop revokes all of them once per frame ahead of the op
   decode. Revoking ahead of dispatch is the *claim* for a resource
   nobody owns: deposits die with their frame, and a refusal arm
   never needs a cap a later stage deposited (later frames bring
   their own). Pinned as `deposit_census_parity`.

2. **The `ArgStage` was the lapse.** RUNV's argv ride in message
   *words*, staged across frames — that is the deposit "a subsequent
   stage still owns." At review HEAD the ordering was inverted:

   - `if op != sc::SPAWN_OP_ARG { stage.lapse(); }` ran **before**
     the `bound_tid == 0` / `bound_tid != sender` checks — any tid
     that could reach pm at all (a spawned program, e.g. via the
     lookup-scoped registry door) could drop the bound owner's armed
     stage with a single `busy`-refused frame. This is R-RUNV-1 in
     `docs/audits/REV-SPAWN-RUNV.md`.
   - The post-dispatch `ERR ⇒ stage.lapse()` was unscoped — the
     foreign frame's own `busy`/`no-hello` reply was a second abort
     vector (busy is ERR class).

   Fixed — the lapse rules now mirror the pull's, owner-scoped in
   both directions:

   - The non-ARG lapse moved **inside** the bound-owner dispatch
     leg, past the no-hello/busy gate, right before the inner op
     match: `if op != sc::SPAWN_OP_ARG { stage.lapse(); }`.
   - The ERR lapse is `reply & 0xffff_ffff == sc::SPAWN_OP_ERR &&
     sender == bound_tid` — an ERR earned by a foreign refusal
     lapses nothing.
   - HELLO's two rebinding legs carry their own stage lapse now
     that the loop no longer does it for them: the dead-tid epoch
     reclaim lapses the dead holder's stage, and a successful
     HELLO (re)bind lapses the inbound stage exactly where it
     lapses the pull.
   - CLOSE carries the epoch-end lapse (it already carried the
     pull's).

`op_arg` itself was already right: it *claims* the frame
(`field.copy_from_slice(&out.words[2..6])` → decode →
`stage.args.*[..len].copy_from_slice`), commits through
`spawn_named` on the final seq, and `stage.lapse()` is the last
touch — pinned positionally. Cross-check of the other ops:
RUN/KILL/BUDGET/STATUS/NEXT/LIST ride the same gated `_` leg and
now get the owner-scoped lapse free; no arm ever needed a cap
deposit, so nothing else was wrong.

## Pins

`kernel/tests/r01a-host/src/r_door9_corr.rs` — 5 tests:

- `hello_reserved_words_refused` — fold + gate + typed
  `ERR|MALFORMED` leg inside the HELLO arm, no panic path, the
  contract doc line, the assist reference shape.
- `deposit_census_parity` — `cap_slots` census 1, `revoke_deposits`
  callsites 2, revoke precedes op decode precedes dispatch.
- `stage_lapse_owner_scoped` — no `stage.lapse()` between the
  sender read and dispatch; the gated lapse sits after the busy
  arm; the ERR lapse carries `sender == bound_tid`; op_arg's
  claim→commit→consume ordering; `stage.lapse()` census 7.
- `merge_mangle_repaired` — structural singletons + the restored
  preflight body needles.
- `lane_bookkeeping` / `reaim_marker_census` — END decl, sorted
  MODS/ROWS inserts, ledger END row, doc + sidecar, and the
  `Re-aim (door9-corr)` markers on the re-derived cells.

Re-aims (all marked): `r_audit_door1` — `SPAWN_ERR_` census 34→33
(the mangled merge had double-counted one arm's refusals), LoC
cells spawn_door 1275→1293 and spawn_contract 592→598;
`r_urt_audit1` — SPAWN 592→598; `r_spawn_runv` — the lapse-needle
pair re-derived at the owner-scoped text; `r_rev_spawn_runv` —
`defect_foreign_sender_lapses_armed_stage` re-derived at the closed
lattice (R-RUNV-1 is CLOSED here; R-RUNV-2/3/4 stand untouched —
doc claim, dirty-tail decode, and argv[0] provenance, none in this
door's ordering).

## Verdict

**SOUND** — both findings closed on the merged tree, the base's
compile-blocking merge damage repaired in scope, every re-aim
marked. Gates: host pin suite, `tools/check-abi-freeze.sh`,
`cargo check` across the kernel profiles and every userland crate,
crate tests — verbatim tails in
`kernel/logs/solo-integration/door-9-corr.cmd.txt`.
