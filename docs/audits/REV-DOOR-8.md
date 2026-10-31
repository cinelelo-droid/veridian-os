# REV-DOOR-8 — hostile review of corr/door-8

Date: 2026-09-27. Branch `rev/door-8-1` off `hoplite/parion-f1e092d0`
tip `c62f3172` (the reviewed work is merged: `door-8` commit
`44fb5089`; report of record `docs/tracku/DOOR-8.md`, closing
AUDIT-DOOR-1 finding F-DOOR-8). Review lane — read-only on production
files: findings filed, no code fixed (pin module + this report +
ledger row + sidecar only). Commit style `rev/door-8-1: ×N`; pins
module `r_rev_door_8` (`kernel/tests/r01a-host/src/r_rev_door_8.rs`).

Under review: the claim that each of the six sync notifications
(tcg/svc/pt i2d+d2i) has exactly 3 caps (init retype original, domain
spawn mint `ALL`/badge-0 at step 7.5, bootcheck deliver-time copy)
plus the doorbell pair 498→50; that `pm_loader` refuses sync-carrying
specs; that no IPC deposit path exists; plus two shipped fixes
(gauntlet `cnode_copy(0,…)` → `cnode_copy(X,X,0)`; `PT_IRQ_BADGE`
0x32→`1<<45`).

Verdict: **REVISE — `0c/1M/2m/2n`**. The producing-code enumeration is
genuinely complete and both shipped fixes verify at mechanism level —
but the doc's delivered-state claims are falsified on the assistant
profile class by a still-live slot-498 dual-claim that was already
pinned broken by `rev/pm-domain-r1-1` (M-498-1) when this lane wrote
its census, and "exactly 3 caps" is asserted unconditionally where the
code makes it profile-conditional.

## Findings

### M-DOOR-8-1 (major) — `CHOREO_DOORBELL_SLOT` 498 collides with `GRANT_STORE_CNODE_SLOTS[0]` 498; the choreo program is silently dropped on grant profiles

init-root slot 498 is claimed twice in `init/src/loader.rs`:

- `const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];`
  (line 90) — `provision_domain_grant` retypes a radix-12 store CNode
  into `GRANT_STORE_CNODE_SLOTS[parked >> 12]`; `parked` counts minted
  objects, so any non-empty `mem_grant` parks store 0 at 498.
- `const CHOREO_DOORBELL_SLOT: u64 = 498;` (line 3850) —
  `deliver_bootcheck_choreo` calls
  `retype_notification(CHOREO_DOORBELL_SLOT)` and early-returns on
  `u64::MAX` ("doorbell retype failed").

Ordering is fatal: assistant is the only `mem_grant` carrier
(`init/src/loader.rs:2515`; `ASSISTANT_WEIGHT_BYTES` = 96 MiB → ~48
huge objects → store 0 only), its grant is provisioned inside the
`DRIVER_DOMAINS` spawn loop, and `deliver_bootcheck_choreo` runs
strictly later inside `provision_bootcheck_authority`
(`init/src/main.rs`, after the spawn loop). `retype_into_slot` rejects
occupied destinations ("destination slot already occupied",
`kernel/src/cap/space.rs:1597` et al.) → early return before any
bundle copy → no caps land in bootcheck's root → bootcheck's
`cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)` gate
(`bootcheck/src/choreo.rs:957`) returns without launching any choreo
thread → armed domains block forever in their i2d `SYS_WAIT`
(fail-deadly, not a crash — the failure prints once and everything
else keeps running).

Reachability is real, not hypothetical: `tools/run-g4-staging-tcg.sh`,
`run-g5-realmodel-tcg.sh`, `run-g7-instruct-tcg.sh` all stage
`assistant.elf` + `tcg_driver.elf` + `bootcheck.elf` under
`blk-conf-profile`; `blk-conf` suppresses only `service.is_some()`
arms (`init/src/loader.rs:3926`), so the TCG arm is recorded,
`CHOREO_PENDING != 0`, and the doorbell retype is attempted and fails.
This exact shape was already filed as **M-498-1** by
`rev/pm-domain-r1-1` (`docs/audits/REV-PM-DOMAIN-R1.md`, pinned broken
in `r_rev_pm_domain_r1.rs`) and merged before this lane — door-8's
census table itself lists "choreo doorbell | 498
(`CHOREO_DOORBELL_SLOT`)" while `GRANT_STORE_CNODE_SLOTS[0] = 498`
sits ~50 lines from the producing site it enumerated.

What it falsifies in DOOR-8.md: "doorbell copied 498 → 50 then rung
once", "the doorbell rings once, pre-READY", the "bootcheck root
(sweep copy)" census column — on the assistant class every armed pair
has 2 caps (init + domain), the doorbell has 0, and the census's
bootcheck column never exists. F-DOOR-8's cap-graph claim survives
only on non-grant profiles.

Fix direction: move `CHOREO_DOORBELL_SLOT` off the store band (or the
band off the choreo slots) and pin init-root slot uniqueness — the
census exists precisely to catch this class.

### m-DOOR-8-1 (minor) — "exactly 3 caps" is profile-conditional, stated unconditionally

Under `blk-conf-profile` the svc arm early-returns in
`start_domain_choreo` (`init/src/loader.rs:3926`, "svc choreo
suppressed") — the svc pair is still minted at spawn step 7.5 (init +
domain = 2 caps) but is never swept to bootcheck, so svc i2d/d2i have
2 caps, not 3. On the M-DOOR-8-1 path every armed pair has 2. The
doc's census table and "exactly three capabilities" claim state one
number for a value that is 2 or 3 depending on build features — and
blk-conf is the profile every assistant run uses. The claim should
state its conditions (or the sweep should deliver the suppressed
pair's record differently).

### m-DOOR-8-2 (minor) — the census is a code-path census, not an authority bound

"Exactly 3" and "no other cspace can name the objects" are true of the
loader-authored state only — the caps carry the authority to break
both:

- step-7.5 mints request `CapRights::ALL` — including GRANT — and IPC
  cap deposit requires only GRANT on the resident cap
  (`resolve_ipc_send_caps`, "source capability missing GRANT right").
  A domain can deposit its sync notification caps into a foreign
  cspace today (the registry `register_service` cap_transfer window is
  the obvious vehicle; `userland_rt/src/lib.rs:684` +
  `registry/src/main.rs:625`). No loader path does it — but the
  doc's closure claim is enforced by unexercised restraint, not by
  rights.
- Each domain also mints its own root CNode cap at slot 0 with `ALL`
  (`spawn_driver_domain` step 3), so it can mint further copies of its
  sync caps intra-cspace: "exactly 3" is not a runtime invariant even
  without IPC.

The domain's needed rights are READ (SYS_WAIT on i2d) + WRITE
(SYS_SIGNAL on d2i; IRQ binds gate on WRITE only — `SYS_INTERRUPT_BIND`
and `interrupt_msi_bind` both require `CapRights::WRITE`, no GRANT) —
dropping GRANT from the step-7.5 mint makes the closure
authority-real. Worth a corrective; the doc should at least scope the
claim honestly.

### n-DOOR-8-1 (nit) — ptvblk `vgen2` has no wire field

In the ptvblk re-claim arm (`bootcheck/src/choreo.rs` ~736), `vgen2`
is computed and printed but never OR'd into `reclaim_bits` — the pt
i2d field map (protocol 0..7, gen2 8..15, ptgpu gens 16..39, MSI
40..44, INTx 45) leaves no free 8-bit field below the badge band.
Pre-existing; the doc's field map is accurate, but the vblk reclaim
generation is unverifiable on the wire it was recovered on.

### n-DOOR-8-2 (nit) — dormant overlap: `GRANT_STORE_CNODE_SLOTS[1..]` (892..896) vs console service tail (892..897)

Already documented in REV-PM-DOMAIN-R1's slot census, still live.
Unreachable at current grant shapes (store index counts minted
objects; ~48 huge objects → only store 0) but the band was laid over
live staging slots — same defect class as M-DOOR-8-1.

## Verified sound

- **Census completeness of producing code**: every
  retype/mint/copy/move site that can touch a choreo notification is
  in `init/src/loader.rs` (step 7.5 mints, `deliver_bootcheck_choreo`
  copies + anchor moves + doorbell, `spawn_unwind` revokes);
  `pm/src/pm_loader.rs:288` refuses `spec.sync.is_some()`; the only
  `cap_transfer` deposits carry test/registry endpoints — the
  enumeration itself is complete. Transitive holders: bootcheck root
  gains domain cnode caps (intended member); domains hold own-root
  self caps only; nothing holds init's root; the gauntlet fixtures no
  longer hold bootcheck's root (see below).
- **Gauntlet fix**: zero `cnode_copy(0, <foreign cnode>, …)` sites
  remain tree-wide; the four corrected sites
  (`cnode_copy(X, X, CHILD_CSPACE_SELF_SLOT)` shape, echo/registry/
  shmem/console fixtures) install each child's own root — the child
  can descend only into its own cspace, so no authority leak remains
  (the pre-fix shape did reach every bootcheck-root cap via
  multi-level cptr descent).
- **`PT_IRQ_BADGE` disjointness**: `1 << 45` is disjoint from the
  protocol band (0..7), gen2 (8..15), ptgpu gens (16..39), and the MSI
  badges (40..44) on the pt i2d word. Same-class sweep: every other
  `*_BADGE` constant binds a dedicated non-shared notification (tcg
  `IRQ_BADGE 0x246B` → its own slot-40 IRQ notif; vblk `0x2476` →
  slot-102 service notif; console `IRQ4_BADGE` → own notif; the
  registry/door endpoint badges ride endpoints, not choreo notifs) —
  no second collision found.
- **`SYS_WAIT` authority**: `seen |= got` OR-accumulate is reachable
  only by WRITE holders of each notification; post-fix the holder set
  is the loader-authored census. An early bit-set by a census member
  remains possible — the doc records this residual honestly — but it
  is cap-scoped as claimed (with the m-DOOR-8-2 caveat that the
  boundary is restraint, not rights).
- **Pins bind the code, not the doc**: `r_door_8.rs` asserts real
  source shapes (mint/copy sites, `cap_present` gate, badge values,
  slot constants) — the pin-vs-doc gap is that nothing pins the 498
  dual-claim or the profile-conditional count; `r_rev_door_8.rs` now
  does.

## Severity summary

`0c/1M/2m/2n` — verdict **REVISE**: fix the slot-498 dual-claim
(or scope the doc's claims to the profiles where it holds) and tighten
the census claims (profile conditions; authority-vs-code scoping).

## Dispositions (corr/door-8-r1)

- **M-DOOR-8-1 — closed** (pre-existing, healed on base before this
  review landed): `corr/slot-498` (merge `3a7695c0`) moved
  `CHOREO_DOORBELL_SLOT` to 499, made both doorbell failure arms
  FATAL, and made bootcheck's absent-doorbell skip print its reason.
  `r_rev_door_8::slot_498_dual_claim_repaired` binds the fixed shape.
- **m-DOOR-8-1 — closed (doc)**: DOOR-8.md's census now states counts
  per profile class — an armed pair has 3 caps; the svc pair stays at
  2 under `blk-conf-profile` (suppressed at record time before
  `CHOREO_PENDING`).
- **m-DOOR-8-2 — closed (code)**: step-7.5 sync mints narrowed from
  `CapRights::ALL` to `CapRights::RW` in `init/src/loader.rs` —
  provably sufficient (wait gates READ, signal gates WRITE, both IRQ
  bind paths gate the notification on WRITE). With GRANT dropped, a
  domain can neither re-mint nor IPC-deposit its sync caps (both
  doors gate GRANT on the source cap), so the census's closure over
  domain authority is now enforced by rights. Residual (documented):
  init's retype originals and bootcheck's sweep copies retain full
  rights — TCB holders by construction.
- **n-DOOR-8-1 — closed (doc)**: `vgen2` documented as dormant wire
  evidence — printed on serial, deliberately not packed into
  `reclaim_bits` (no free field below the badge band).
- **n-DOOR-8-2 — closed (doc + comment)**: the 892..896 grant-store
  band vs console tail overlap is dormant — store index counts minted
  objects (~48 at the current 96 MiB grant, store 0 only); if reached
  it fails closed at retype, never silently aliases. The stale
  "free run" comment at the array decl is corrected.

Verdict on the corrective: the doc now states profile-conditional
counts, the authority residual is a real fix rather than a documented
exception, and both dormant-surface nits are recorded.
