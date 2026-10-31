# REV-REGISTRY-LEASE-R1 — hostile re-review of the merged registry-lease corrective

Date: 2026-09-27. Branch `rev/registry-lease-r1` off
`hoplite/parion-f1e092d0` tip `851ab2b1` (the corrective under review is
merged: `corr/registry-lease-r1` commit `fdde986e`, merge `851ab2b1`;
report of record `docs/tracku/REGISTRY-LEASE-R1-CORR.md`; upstream review
`docs/audits/REV-REGISTRY-LEASE.md`, verdict REVISE — 1c/0M/1m/3n, merged
at `ea89b81e`). Review lane — read-only on production files: findings
filed, no code fixed (pin module + this report + ledger row + sidecar
only). Commit `registry-lease-r1-rev: ×N`; pins module
`r_rev_registry_lease_r1`
(`kernel/tests/r01a-host/src/r_rev_registry_lease_r1.rs`).

Under review: the corrective's three claims — (a) R-RL-2 FIXED: REGISTER's
tombstone consult + `TOMBSTONE_SCOPE` refusal moved before the capacity
leg's `sweep_dead`; in-place reclaim consumes no slot so the drain fires
only on fresh names; (b) R-RL-3/4 documented unreachable/precise +
pinned; (c) R-RL-5 documented bound: `sweep_dead_domains` rides exactly
RUN/KILL/STATUS, worst-case door stall ≤16 sequential deadline-armed
CALLs ≈ 6.4s per triggering op.

Verdict: **REVISE** — `0c/0M/1m/1n`. The R-RL-2 reorder is genuinely
load-bearing (not coincidental): `release` — the only tombstone-eviction
path — is reachable solely inside `sweep_dead`, whose single call site
now sits strictly after the single `tombstone_index` consult, so no
op-shape can drop the name's scope word before it binds. The wider-scope
attack refuses correctly, the in-place reclaim provably consumes no
slot, and the R-RL-3/4 documentation is honest. **But the R-RL-5 stall
bound is understated — the published arithmetic omits the band-reap
notifies and the kill's own report that ride the same triggering ops.**

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-RL2-R1 | m | `init/src/spawn_door.rs:583-597,646-653,859-860,905-911,936-940,1191,1226-1227,1249`; `docs/tracku/REGISTRY-LEASE.md` residual; `docs/tracku/REGISTRY-LEASE-R1-CORR.md` | **The ≤16×400ms ≈ 6.4s bound counts only the domain sweep.** With a dead registry every `notify_registry_exit` burns its full 400ms deadline, and the triggering ops carry more than the 16 domain calls: `reap_dead_bands` notifies per reaped band (≤ `MAX_SPAWNED_PROGRAMS` = 4) and runs at `spawn_named` head (RUN), `op_kill` head (KILL), and the STATUS dispatch arm; `op_kill` adds one more report on its own kill/stale-binding path. Honest per-op worst case: KILL = 16+4+1 = **21 calls ≈ 8.4s**; RUN/STATUS = 20 calls ≈ 8.0s. Worse for the claim's phrasing: ARG is listed among the ops that "do not trigger it", yet its commit leg calls `spawn_named` → `reap_dead_bands` — up to 4 notifies ≈ 1.6s on an op the doc implies never stalls. Still bounded, never a wedge — but the number the lane documented *and pinned* (`6.4s` in both docs, `sweep_dead_domains` census 3) is falsifiably wrong by ~31% and the doc's trigger list misleads on ARG. | docs + pins — restate the bound as ≤21×400ms ≈ 8.4s per triggering op (or scope the 16×400ms figure explicitly to the domain-sweep pass and list the band-reap notifies separately); note ARG's commit-leg reap |
| R-RL2-R2 | n | `registry/src/main.rs:181-199`, doc header :25-30 | **"Standing tombstones evict first, then live rows probe" describes outcome, not order.** `sweep_dead` walks one index and interleaves: a live row at index i is probed (and tombstoned if dead) *before* a tombstone at index j>i is evicted. The net effect is as documented — every standing tombstone drains in the pass (swap-remove pulls survivors into the re-examined slot) — but the phrasing invites a wrong two-phase reading. Cosmetic. | none — precision nit only |

## Verified sound (mechanism level — pins bind these shapes)

**Consult-before-drain is load-bearing (angle 1).** The attack the
upstream review filed is reproduced in the arm's new order and fails:
a scoped tombstone's name REGISTERed under a *wider* (unscoped) claim
meets `services[tomb].3 && !boot_class_only → TOMBSTONE_SCOPE` at any
fill level — including the full table that used to drain the tombstone
first. Sufficiency rests on a real structural fact, not placement luck:
`release` — the only row-removing path — appears exactly once, inside
`sweep_dead`'s tombstone leg; `sweep_bounded` only tombstones (never
evicts) and `lookup`'s consult tombstones a dead-owner same-name row in
place. So nothing reachable before the consult can destroy the name's
preserved scope, and the single `sweep_dead` call sits strictly after
the single `tombstone_index` consult (both censuses == 1 — no shadow
drain, no duplicated consult). The decode hoisting is required and
present: `boot_class_only` is bound before the refusal consults it.

**In-place reclaim consumes no slot (angle 2).** `claim_tombstone`
rewrites `services[i]` wholesale — `.0` name kept, `.1` fresh deposit,
`.2` new owner, `.3 = preserved || claimed` — and never touches
`self.count`. The capacity gate `count >= MAX_SERVICES` is therefore
irrelevant to a matched tombstone, and the drain's skip on a matched
name is honest: the table census is provably unchanged by the reclaim.
Deposit hygiene is preserved — status stays 0, `cap_slots[0]` takes the
kept path; a refused (TOMBSTONE_SCOPE) claim leaves `status != 0` and
the deposit is revoked like every non-kept surface.

**Adversarial orderings hold (angle 3).** Tombstone-at-scope-boundary +
full table + racing REGISTER: (i) scoped tombstone + unscoped claim,
table full → refuse 8, tombstone survives, drain never runs; (ii)
scoped tombstone + scoped claim → in-place reclaim, scope stays tight,
count unchanged; (iii) fresh name + full table → drain evicts all
tombstones (the documented "bounded, not eternal" scope bound — a
design residual, honestly stated, not a defect); (iv) probe unarmed +
full table + tombstone → the consult still binds (it spends no probe)
while the drain correctly stays off — the append-only posture stands;
(v) capless REGISTER on a tombstoned name → MISSING_CAPABILITY (4), the
claim never reaches the consult — no scope check needed since nothing
is claimed.

**R-RL-3 unreachability is honest (angle 4).** The spawned-program mint
at `init/src/loader.rs:3664-3675` is exactly as documented:
`cnode_mint(CPTR_REGISTRY_ENDPOINT, …, DOMAIN_SERVICE_REGISTRY_SLOT,
WRITE, DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE)` — badge 1, WRITE-only, no
GRANT (so the badge can't be reminted away), and REGISTER's
`out.badge != 0 → status 5` gate leads the arm. A `pool.band_tid` owner
can never own a registry row; the reap/kill report legs are
forward-proofing as claimed. Domain services get a badge-0 mint — they
can REGISTER and their tids are swept via `BOOT_DOMAIN_TIDS` — coherent.

**R-RL-4 precision is honest (angle 5).** `helpers.rs:232-247`
(`thread_cspace_root_handle`) fails on `with_tcb_mut → None` (dead/absent
thread) and on `cspace_root → None` ("target thread has no CSpace root")
— the documented "dead OR live-without-root" condition is verbatim true.
The unreachability argument holds: an unconfigured thread never ran, so
it owns no registration for a NOTIFY to tombstone. The generation-check
leg ("incarnation changed") is a third failure mode but collapses into
"the tid has no live thread" — covered by the documented phrasing.

## Gate results on the merged tip (verbatim tails in sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` → PASS (count in sidecar).
- `bash tools/check-abi-freeze.sh` → PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (+ virtio, bringup-self-tests, iommu-program) → PASS ×4.
- `cargo check` veridian-shared, shell, userland_rt, assistant, init, registry, bootcheck → PASS (init compiles — R-RL-1's repair holds at this tip).
- Crate tests (veridian-vfs-core, microtensor-core, microtensor-kv-cache) → PASS.
