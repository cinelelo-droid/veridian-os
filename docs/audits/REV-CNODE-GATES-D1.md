# REV-CNODE-GATES-D1 — hostile review of the merged d-CG-1 corrective

Date: 2026-09-28. Branch `rev/cnode-gates-d1-1` off
`hoplite/parion-f1e092d0` tip `8813e2f7` (the corrective under review
is merged: `corr/cnode-gates-d1` squash `3bb2feb4`, merges `d5901b7b`/
`8813e2f7`; it answers the `docs/audits/CNODE-GATES.md` §10 defect
d-CG-1 via the ABI-FREEZE-1.0 §13/§8 amendment `cnode-gates-d1`).
Review lane — read-only on production files: findings filed, no code
fixed (pin module + this report + ledger row + sidecar only). Commit
style `rev-cnode-gates-d1-1: ×N`; pins module `r_rev_cnode_gates_d1`
(`kernel/tests/r01a-host/src/r_rev_cnode_gates_d1.rs`).

Under review: `SYS_POLICY_INJECT` (35) and `SYS_TCB_MIGRATE` (37)
previously gated `Policy`+`WRITE` on rdi but named the target thread by
a raw TID (`thread_idx_by_tid` on `rules.target_tid` / `rsi`) — a
Policy-WRITE holder could reprioritize or migrate *any* thread
cross-root. The fix takes a `Tcb`+`WRITE` cptr in previously spare
register words (RDX arg-3 for 35, R10 arg-4 for 37), resolves the
target `(idx, generation)` through `bound_tcb_thread_idx`, applies
`ensure_tcb_target_isolation` verbatim, and demotes the wire tid
fields to fail-closed consistency checks that must equal the
cap-bound tid. Callers threaded: libveridian `policy_inject` /
`tcb_migrate`, init + bootcheck `tcb_migrate` wrappers, gauntlet
self-migration legs on the twins' own bound caps
(`BOOTCHECK_RX_TWIN_TCB_SLOT` 44 / `BOOTCHECK_WORKER_TWIN_TCB_SLOT`
45, same shared CSpace root).

Verdict: **SOUND** — `0c/0M/0m/3n`. Every attack angle in the lane
brief resolves clean at mechanism level: both registers are provably
unread pre-amendment on their paths, the cap is the sole target
authority and every degenerate input class refuses before any effect,
the isolation gate is the sibling doors' verbatim predicate, the
amendment drift is bounded exactly to the two named dispatch bodies +
rows 35/37 under one marker, the twin caps are full-rights retype
mints that satisfy WRITE, `thread_idx_by_tid` survives only inside
`SYS_TCB_BIND_THREAD` where tid→thread resolution is the verb's own
semantics (still behind Tcb+WRITE + isolation), and every asserted
needle the corr lane pins is absent at the parent commit. Three nits
filed — none reachable to a wrong effect.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-CGD1-1 | n | `kernel/src/syscall/mod.rs:5331-5339` vs `7769-7776` | **Asymmetric dead-slot handling in the two consistency checks.** `SYS_TCB_MIGRATE` reads `with_tcb_mut(target_idx, \|tcb\| tcb.tid).unwrap_or(u64::MAX)` — if the bound slot empties between `bound_tcb_thread_idx`'s occupancy revalidation and the check, a wire `target_tid == u64::MAX` clears it; `sys_policy_inject` instead uses `.ok_or("TCB object bound thread no longer exists")?` and refuses. Unreachable to a bad effect: `migrate_thread_core`/`request_current_thread_migration` re-check the probed generation under the `THREADS[idx]` lock and an emptied slot refuses `"thread not found"` (`scheduler.rs:3516-3520` / `3590-3592`). A fail-open-in-check-only asymmetry, never a fail-open door — but the sibling's `ok_or` shape is the honest one. | mirror the `ok_or` shape in the 37 arm (or read the bound tid once and carry it) |
| R-CGD1-2 | n | `kernel/src/syscall/mod.rs:7778-7801` | **Silent no-op success on a death window.** `sys_policy_inject` locks `THREADS[target_idx]` and applies under `if let Some(ref mut entry)` — a slot emptied between the `cap_tid` read and the lock falls through to `Ok(())` with no mutation and no error. Pre-existing shape: the raw-TID path had the identical fall-through after `thread_idx_by_tid`; the cap-bound probe narrows the window (occupancy revalidated at probe) but does not close it. No wrong thread can be hit — the in-lock arm re-checks `generation != target_gen` — so the only residual is `Ok` on a target that ceased to exist mid-call. | `entry.as_mut().ok_or(...)` if an honest refuse is wanted; else record the semantic |
| R-CGD1-3 | n | `kernel/src/cap/capability.rs:318-324` + `kernel/src/syscall/helpers.rs:252-264` | **Parity property, recorded not defected: the cross-root arm is mint-reachable.** `ensure_tcb_target_isolation` passes a foreign root iff the presented cap carries `REVOKE`; `created_cap_rights` unions `family ∩ REVOKE` unconditionally and `Tcb.family_mask()` is `ALL`, so every retype-minted Tcb cap (slots 44/45 included) carries `REVOKE`. Any domain holding Untyped authority can therefore mint a Tcb cap, `SYS_TCB_BIND_THREAD` it onto a foreign TID (same REVOKE arm), and then inject/migrate it — i.e. the fix's cross-root gate is exactly as strong as every sibling TCB door's, no stronger. This is the designed domain-manager semantic (init's spawn-time binds/migrations rely on it); it matters only because the matrix rows' word "isolation" reads stronger than the delivered property. | doc-precision: the audit's `isolation` notation could name the mint-reachability, or a future least-privilege pass could split REVOKE-minted vs delegated authority |

## Attack (1): the spare-register claim — VERIFIED

Pre-amendment shapes (`git show 3bb2feb4^`):

- `SYS_POLICY_INJECT` arm: `sys_policy_inject(frame.rdi, frame.rsi,
  caller_idx)` — `frame.rdx` never enters the arm; the callee's
  signature was `(policy_cptr, rules_ptr, caller_idx)` with no path to
  rdx. RDX was a true spare: carried into `SyscallFrame` by the entry
  trampoline (`arch/x86_64/syscall.rs` `push rdx`) but consumed by
  nothing on this path.
- `SYS_TCB_MIGRATE` arm: read `frame.rdi` (Policy cap), `frame.rsi`
  (tid), `frame.rdx` (cpu) — `frame.r10` never appears. R10 was a
  true spare.

Arg decode order post-fix is also clean: for 35 the cap lookups and
isolation run *before* `copy_from_user(rules_ptr, …)` — no user memory
is touched on a refused cap; for 37 the whole cap chain precedes the
cpu bounds checks and the mutator call. The frame fields are read-only
copies of entry-time registers, so no decode aliasing exists between
`rdx`-as-cptr (35) / `r10`-as-cptr (37) and any other consumer on
these arms. The userland ABI matches: `syscall()` maps `arg3→rdx`,
`arg4→r10` (`libveridian/src/syscalls.rs:8-34`), and both updated
wrappers place `tcb_cptr` in the right slot. Compat edge: a stale
caller passing garbage in the newly-meaningful register now fails
closed at `lookup_typed_cptr` — the intended amendment semantics;
every in-tree call site was threaded.

## Attack (2): cap→tid consistency is fail-closed in every direction — VERIFIED

Enumerate the refusal lattice on both doors:

- **missing cap** — `lookup_cptr` → `"invalid capability pointer"`;
- **wrong type** — `"capability has unexpected type"`;
- **missing WRITE** — `"capability rights check failed"`;
- **unbound Tcb object** — `bound_tcb_thread_idx` → `"TCB object is
  not bound to any thread"`;
- **dead bound thread** — the occupancy revalidation
  (`with_tcb_mut(idx, |tcb| tcb.generation == generation)`) →
  `"TCB object bound thread no longer exists"`;
- **wire tid ≠ cap-bound tid** — `rules.target_tid != cap_tid` (35) /
  `target_tid != <cap tid>` (37) → refuse, and the wire value is never
  a lookup key anywhere on either path;
- **foreign root without REVOKE** — isolation refuse.

The two directions both hold: a cap resolving to thread A refuses a
wire tid naming B, and the effect always lands on the cap-bound
`(idx, gen)` pair — `set_thread_priority` / `migrate_thread_core` /
`request_current_thread_migration` each re-check the generation inside
their own holds (`scheduler.rs:3103`, `3519`, `3590`), so a probe→effect
recycle can never land on a stale incarnation. Residual asymmetry
filed as R-CGD1-1 (the 37 arm's `unwrap_or(u64::MAX)` admits a cleared
check on an emptied slot — still refused at the mutator) and
R-CGD1-2 (the 35 arm's `None` fall-through returns `Ok`).

## Attack (3): `ensure_tcb_target_isolation` coverage — VERIFIED, with the parity note

The predicate is `caller_root == target_root || tcb_cap.has_right(REVOKE)`
on generation-exact `ObjectHandle`s — three classes: **self** (the
thread's own root *is* the caller root — first arm), **same-root**
(managed threads sharing the domain CSpace — first arm; this is how
the gauntlet twins' self-migrations pass without REVOKE), **foreign
root** (second arm: the cap must carry `REVOKE`). It is the verbatim
sibling predicate applied identically by BIND_THREAD/DELETE/
SET_PRIORITY/CONFIGURE/etc. The one property the word "isolation"
understates — fresh Tcb mints always carry REVOKE, so the foreign arm
is reachable by any Untyped-authority domain — is sibling-verbatim and
deliberate (the manager-bind pattern); recorded as R-CGD1-3.

## Attack (4): §13 amendment shape — VERIFIED

The manifest delta is exactly four drifted rows — the `body
SYS_POLICY_INJECT` and `body SYS_TCB_MIGRATE` sha256 cells plus doc
`row 35`/`row 37` text — plus one appended amendment line; nothing
else moved. The amendment row sits at the END of the freeze doc's
amendment table (append-only), names the drift it covers, and was
baked through the gated `--amend` regen (`tools/freeze_manifest.py`
refuses uncovered drift). `check-abi-freeze.sh` re-derives identical
output and replays provenance (gate tail in the sidecar). The doc's
own `syscall_abi.rs` register-map and `R0_E1` contract rows are marked
doc-hygiene with no manifest rows — consistent with how previous
doc-only rows were handled.

## Attack (5): gauntlet twin caps satisfy the WRITE gate — VERIFIED

`spawn_role_twins` (`bootcheck/src/gauntlet.rs:4259-4276`) installs the
twin Tcb caps via `retype_tcb(44|45)` → `SYS_RETYPE` →
`created_cap_rights(Tcb, authority)`: `Tcb.family_mask()` is `ALL`
(`capability.rs:277-287`) so the mint is `R|W|G ∩ authority | REVOKE`
— and the bootcheck domain's untyped authorities carry the full mask,
so slots 44/45 hold Tcb caps with `WRITE` (and `REVOKE`) present.
`tcb_create(44|45, arg0)` then binds each object to its spawned
thread, so `bound_tcb_thread_idx` resolves. All five gauntlet
self-migration legs and both ai_daemon legs (`SYS_TCB_MIGRATE` +
`SYS_POLICY_INJECT` on slot 44 with `rx_tid`) run in the same shared
CSpace → same-root arm, no REVOKE consult. Escape clause genuinely
not exercised.

## Attack (6): no other raw-tid resolution remains for these verbs — VERIFIED

`thread_idx_by_tid` has exactly one surviving call site in the kernel:
`SYS_TCB_BIND_THREAD` (`mod.rs:1662`), where the tid is the *thing
being bound* — the cap names the TCB object, not the target, so
tid→thread resolution is the verb's own semantics, and it still sits
behind `Tcb`+`WRITE` + `ensure_tcb_target_isolation`. No call site of
`migrate_thread_core` / `request_current_thread_migration` /
`set_thread_priority` / `sys_policy_inject` exists outside the gated
dispatch arms; the fastpath handles only SYS_CALL/SYS_REPLY_RECV. No
userland call site for either verb remains outside the updated
libveridian/init/bootcheck wrappers (tree-wide grep clean — registry,
shell, llm_agent, pm, vmm_smoke untouched).

## Attack (7): defect pins fail pre-fix — VERIFIED

Every needle `r_cnode_gates_d1.rs` asserts is absent at the parent
commit (`git show 3bb2feb4^:kernel/src/syscall/mod.rs`):
`sys_policy_inject(frame.rdi, frame.rsi, frame.rdx, caller_idx)` — 0
hits; `lookup_typed_cptr(frame.r10, CapType::Tcb, CapRights::WRITE)` —
0 hits; `tcb_cptr` — 0 hits anywhere in the file; `bound_tcb_thread_idx`
inside the MIGRATE arm or `sys_policy_inject` — 0 hits (its 11
pre-existing hits all live in sibling doors); the `rules.target_tid !=
cap_tid` / "does not match the Tcb cap binding" checks — absent. The
doc-side pins (register-map rows, freeze rows 35/37, contract rows,
manifest marker, matrix disposition) name text introduced by the fix
commit itself. The pins are fix-binding by construction, not
presence-only.

## Deliverables

- This report: `docs/audits/REV-CNODE-GATES-D1.md`.
- Pins: `kernel/tests/r01a-host/src/r_rev_cnode_gates_d1.rs` —
  spare-register provenance pins, fail-closed lattice pins, isolation
  predicate pin, amendment drift bound, twin-cap rights pin,
  single-`thread_idx_by_tid` census pin, the three nit shapes pinned
  at current truth (so a future corrective flips them), defect-pin
  pre-fix-failure evidence pin, deliverables + `successor_admits`.
- Ledger row `| cnode-gates-d1-rev-1 |` at the end of
  `TRACK-U-NATIVE-USERLAND.md`; sidecar
  `kernel/logs/solo-integration/rev-cnode-gates-d1-1.cmd.txt` with all
  gate tails.
