# REV-REGISTRY-LEASE — adversarial review of the merged registry-lease feature

Date: 2026-09-27. Branch `rev/registry-lease-1` off `hoplite/parion-f1e092d0`
tip `c6e1dec3` (the feature under review is merged: `feat/registry-lease`
commit `84569c82`, merge `807036ff`; manifest/census bake commits `fe206e99`,
`c6e1dec3`). Review lane — read-only on production files: findings filed, no
code fixed (pin module + this report + ledger row + sidecar only; zero
kernel/init/registry/src bytes moved). Commit `registry-lease-rev-1: ×N`;
pins module `r_rev_registry_lease`
(`kernel/tests/r01a-host/src/r_rev_registry_lease.rs`).

Under review: `docs/tracku/REGISTRY-LEASE.md` — Track U wave C: registry
names die with their owner. Lease owner = the row's kernel-written
`sender_tid`; new wire op `OP_NOTIFY_EXIT` 4 (badge-0 janitor hint,
registry re-proves death with its own scratch-TCB probe); dead name =
TOMBSTONE (owner `u64::MAX`, deposit revoked + sentinel re-keyed, scope
preserved and binding the reclaim); init reports every reap path +
`sweep_dead_domains` over `BOOT_DOMAIN_TIDS` at RUN/KILL/STATUS.

Verdict: **REVISE** — `1c/0M/1m/3n` (1 critical / 0 major / 1 minor /
3 notes). The mechanism design survives every attack angle — tid-granular
lease identity, re-prove-before-mutate, tombstone scope binding, deadline-
armed reporting are all sound at mechanism level — **but the merge itself
is broken: `init` does not compile at the merged tip.** The lane's own
gate list includes `cargo check -p init`, so a green sidecar can only have
been produced on the lane branch, not the merged tree. The r01a-host pin
suite is text-needle based and cannot see brace structure — it passes
6037/0 on a tree where `init` fails to parse.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-RL-1 | c | `init/src/spawn_door.rs:524-638,736`, merge `807036ff` | **Merge break: unclosed delimiter + nested duplicate defs.** `fn program_preflight` (524, spawn-runv's refactor) opens and never closes: the lane's insertion block — `REGISTRY_NOTIFY_DEADLINE_US` (534), `fn notify_registry_exit` (537), `fn sweep_dead_domains` (574) — plus a stray `fn op_run` header (592) carrying preflight's body are all nested *inside* it (brace depth 1→2 at 524 and never returns; `fn op_run` appears twice: 592 nested, 736 top-level). `cargo check -p init` fails: `error: this file contains an unclosed delimiter --> init/src/spawn_door.rs:1275:3`, pointing at 524. Attribution is exact: lane tip `84569c82` is brace-balanced (`{`−`}` = 0, one `op_run`, no `program_preflight`); merge-base `ff205c3d` is balanced (one `op_run`, one `program_preflight`); only the merge result is malformed. Even with the missing `}` restored, the nested `notify_registry_exit`/`sweep_dead_domains` are invisible to their top-level callers (`reap_dead_band` :486, `op_kill` :908/:937, dispatch :1156/:1192/:1214) — name resolution would fail next. The lane's own pins pass anyway: they are text needles over a file the host crate never compiles. | the merge resolution itself — corrective must re-splice: `program_preflight` gets its own closed body, the notify/sweep items return to top level, the duplicate `op_run` header is dropped |
| R-RL-2 | m | `registry/src/main.rs:339-354` (register arm ordering) | **Same-op scope loss under capacity pressure.** REGISTER on a full table runs `sweep_dead()` (339-341) — which evicts *all* tombstones, including the tombstone for the very name being registered — *before* `tombstone_index(&req.name)` consults (354). The scoped-tombstone binding therefore evaporates exactly when it is most needed: a badge-0 caller can reclaim a previously scoped name with an unscoped claim once the table is full and the probe is armed. Deterministic, not probabilistic: every tombstone drains in that pass. The doc's "bounded, not eternal" residual covers eviction as a lifetime bound but does not name this ordering — the single-op loss. Bounded reach: requires a saturated 32-row table; the scope guarantee still holds whenever the tombstone stands. | feature lane — the consult could run before the capacity drain, or the drain could spare the consulted name |
| R-RL-3 | n | `init/src/spawn_door.rs:482-486,906-908,933-937` | **Band-tid reports are unreachable for real leases.** Spawned programs hold only badged registry client caps (lookup-scoped WRITE mint) — REGISTER badge-gates them out (`status=5`), so a `pool.band_tid` owner can never own a registry row. The reap-path `notify_registry_exit` calls in `reap_dead_band`/`op_kill` are belt-and-suspenders for a shape the wire cannot produce today. Harmless; also documents intent for future owner classes. | none — recorded coverage fact |
| R-RL-4 | n | `kernel/src/syscall/mod.rs:1642-1767`, `helpers.rs:228-240` | **The probe's "fails iff dead" is looser than stated.** `SYS_TCB_BIND_THREAD` also fails for a *live* thread with no CSpace root (`thread_cspace_root_handle` → "target thread has no CSpace root") — e.g. a just-retyped, not-yet-configured thread. A NOTIFY naming such a tid tombstones that tid's leases while it lives. Practically unreachable: an unconfigured thread has never run, so it cannot hold a registration. Also note the rebind gate (`:1722`) requires REVOKE for a different target — both probe slots satisfy it (registry's is minted WRITE\|REVOKE at `loader.rs:1150-1154`; the door's is a fresh retype carrying full rights). | none — recorded precision limit of the documented claim |
| R-RL-5 | n | `init/src/spawn_door.rs:574-588,1156,1192,1214` | **Domain sweep cadence + stall bound.** `sweep_dead_domains` rides only RUN/KILL/STATUS dispatch — RUNV/ARG (init-authority ops too) and LIST/BUDGET/NEXT do not trigger it; a dead domain's map entry persists until such traffic. Vacuous today (tids never recycle — `NEXT_TID.fetch_add`, `kernel/src/sched/tcb.rs:484` — so a stale entry can never be claimed by a new thread; `domain_name_of` is only read at HELLO from a live sender). Worst-case door stall when the registry is dead: up to 16 sequential deadline-armed CALLs = 16 × 400ms ≈ 6.4s per triggering op — bounded, never a wedge. | none — recorded bounded-residual detail |

## Verified clean (mechanism level — pins bind these shapes)

**Hint vs proof (angle 1) — sound.** The registry treats `words[1]` as a
claim and re-proves with `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,
dead_tid)` (registry/src/main.rs:419-428): only on bind failure does the
tombstone pass run. Tids are never recycled — the kernel allocates via
`NEXT_TID.fetch_add(1)` (kernel/src/sched/tcb.rs:484), and the bind
re-verifies `(tid, !dying, generation)` inside the CAP_SPACE hold
(syscall/mod.rs:1714-1719), so a recycled slot index carrying a *new*
tid cannot alias the dead one, and a dead tid can never resurrect to a
live owner. A live owner earns `LEASE_OWNER_LIVE` (7); an unarmed probe
earns the same — no proof, no clear. Squatter scenario killed: reporting
a *dead* tid only falls rows whose owner field equals it; a live new
owner is untouched.

**NOTIFY adversaries (angle 2) — sound.** Refusal lattice is ordered and
typed: `out.badge != 0` → `NOTIFY_DENIED` (9); `words[1] == 0 ||
TOMBSTONE_TID` → `BAD_REQUEST` (2); live/unprovable → `LEASE_OWNER_LIVE`
(7). A nonexistent-but-plausible tid probes dead, matches no rows, and
returns OK with zero mutation — idempotent. Badge-0 spam is bounded by
the rendezvous itself (one O(32) scan + one probe per call; the only
badge-0 callers are boot-image domains/init). Deposits on a NOTIFY are
revoked by the `kept` rule (status≠0 or non-REGISTER ⇒ revoked).

**Tombstone reclaim (angle 3) — sound except R-RL-2.** The consult gate
`registry.services[tomb].3 && !boot_class_only → 8` refuses a loosening
claim; `claim_tombstone` writes scope as `preserved || claimed`, so scope
monotonically tightens across death boundaries and cannot be erased or
rewritten through the row. Reclaim re-keys the cap slot to the *new*
deposit — the revoked cap is never resurrected (the old cptr was
overwritten by `u64::MAX` at tombstone time). Tombstone-of-tombstone is
coherent: the reclaimed row is live again with the tightened scope and
falls normally if its new owner dies.

**Cap revoke + re-key (angle 4) — sound.** `tombstone(i)` revokes the
row's deposit cptr *before* re-keying to the sentinel, so a later
eviction's unconditional `cnode_revoke(u64::MAX)` is an inert refusal.
The registry is single-threaded — a LOOKUP cannot interleave between the
revoke and the re-key; a client holding an already-minted SEND cap just
gets a dead door (R-U-7's typed-failure bound).

**pm report coverage (angle 5) — complete for reachable owners.** Every
lease-bearing death has a report path: domain/agent tids via
`sweep_dead_domains` (RUN/KILL/STATUS dispatch), band tids via
`reap_dead_band` (sweep + KILL-already-dead) and `op_kill` (live
teardown + stale-binding leg). The `!pool.is_used` leg correctly skips —
its band record was already released (tid cleared) by a reporting path.
`spawn_named` rollbacks release without reporting *before* `record_tid`
ran — nothing recorded, nothing to report. The deadline arm is real:
`SYS_CALL` takes r15 as the deadline (`arm_ipc_timeout_from_frame`),
timeout → `SYS_ERR_IPC_TIMEOUT`, `revoke_deposits(&out)` runs
unconditionally after — a timed-out notify leaves no deposit and does
not wedge the door. Registry-side lazy legs (`sweep_bounded`,
per-hit consult, capacity leg) backstop any missed report.

**Scope word (angle 6) — sound.** `tombstone` writes only `.1` (cap →
sentinel) and `.2` (owner → TOMBSTONE_TID); `.0` name and `.3` scope are
untouched. `claim_tombstone` preserves `.0` and ORs `.3`. No path erases
scope short of full eviction — which is R-RL-2's bound.

**door2-r1 interaction (angle 7) — sound.** A tombstone's LOOKUP answer
is `None → NOT_FOUND` before the badge consult, identical for badged
and unbadged callers — the scope word is never an oracle, and the
badge-0 resolution bound is preserved verbatim.

## Gate results on the merged tip (verbatim tails in sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` → **PASS** 6037/0/19 (+doctests) — note: passes *because* the host crate never compiles `init`; the break is invisible to it.
- `bash tools/check-abi-freeze.sh` → **PASS** (frozen surface identical, provenance verified).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`, `iommu-program`) → **PASS** ×4.
- `cargo check` veridian-shared, shell, userland_rt, assistant, registry, bootcheck → **PASS**.
- `cargo check -p init` → **FAIL** — `error: this file contains an unclosed delimiter --> init/src/spawn_door.rs:1275:3` (unclosed `fn program_preflight` at :524).
- Crate tests (`veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`) → **PASS**.
