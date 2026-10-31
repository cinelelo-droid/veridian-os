# REV-PROBE-DEATH-SIBLINGS — hostile review of `corr/probe-death-siblings`

Lane: `rev/probe-death-siblings` — review-only (docs + host pins; zero production bytes).
Subject: `corr/probe-death-siblings`, lane tip `dbde5781`, merged at `cdaca26a` on
`hoplite/parion-f1e092d0`. The corr lane retired every R|W|G-scratch-TCB
probe-is-death reap in tmpfs + pm/spawn_door/spawn_pool (refuse-to-reap: leak
safer than reaping the living), kept pm's real oracle `band_dead_status`, and
kept registry's WRITE|REVOKE probe.

Merge fidelity: `git diff dbde5781 cdaca26a -- <lane files>` is empty — the merge
carried the lane verbatim.

## Verdict: SOUND — 0c/0M/3m/3n

No critical or major defect found. Three minors (one expected-red defect pin,
one re-aimed hatchless pin, one documented trade-off bound) and three nits.

## Attack-vector results

### (a) Retired surface — zero binders, zero callers

- Slot 944 names only its retired reservation `SPAWN_DOOR_PROBE_TCB_SLOT`
  (`pm/src/spawn_pool.rs:114`). The only other `944` is init-root's
  `cnode_slot: 944` inside the bootcheck `DriverDomainSpec` — a different
  CSpace (init's own root), not the retired provider probe.
- Slot 103 names only `DOMAIN_SERVICE_PROBE_TCB_SLOT`
  (`shared/src/slot_layout.rs:142`), doc-retired.
- No `tcb_bind_thread(` call form survives in `tmpfs/src/main.rs`,
  `pm/src/spawn_door.rs`, `vfs_server/src/main.rs`, `pm/src/spawn_pool.rs`,
  `pm/src/pm_loader.rs`, `pm/src/main.rs`, `pm/src/pack.rs`, or
  `pm/src/proc_table.rs` (flattened text; comments naming the symbol carry no
  `(`-call form). pm's `tcb_bind_thread` runtime wrapper is defined in
  `pm/src/runtime.rs` and called by no pm module.
- Deleted legs absent: `probe_tcb_armed`, `fn sweep_dead_domains` /
  `sweep_dead_domains(`, `retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)`,
  `tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT`, `kill: stale-binding`,
  `pm epoch reclaimed dead-tid` — absent in both raw and flattened source
  (bare names ride retirement comments only).

### (b) Leak bound — terminal-but-bounded, not a DoS

Every refuse-to-reap site is backed by a fixed-size table; a hostile domain
cannot amplify past the table size because tids never reuse:

- tmpfs: `D3_VFS_MAX_SESSIONS = 4` (`shared/src/d3_contract.rs:319`), fixed
  array in `d3_session.rs`; `sess.release(idx)` appears once, inside the
  tid-matched `D3_OP_CLOSE` arm. Dead holder leaks at most 1 of 4 slots.
- spawn_door: HELLO bound/busy gate wedges at most 1 parked epoch per tid; a
  dead tid parks once forever (no tid reuse ⇒ no repeated-die amplification).
- spawn_pool: `MAX_SPAWNED_PROGRAMS = 4` bands (`pm/src/spawn_pool.rs:137`) and
  `BOOT_DOMAIN_TIDS` 16 names (`pm/src/spawn_door.rs:203`) bound the whole
  envelope.
- Delta vs pre-corr shape: a dead holder now behaves exactly like a live
  holder who never CLOSEs — the pre-existing live-park wedge. The change is
  persistence past death, not a new exhaustion vector. **Bounded.**

### (c) `band_dead_status` pop-on-read — single consumer, sound

- `take_exit_status` pops with `*slot = (usize::MAX, 0, 0); return Some(word);`
  (`kernel/src/sched/scheduler.rs` ~4678) — one read consumes the status.
- `SYS_TCB_EXIT_STATUS` auth: `tcb_obj.bound_thread().or(tcb_obj.dead_thread())`
  plus `take_exit_status(idx, tcb_gen)` generation match; a popped slot reads
  generation `usize::MAX`, which cannot alias a live generation — no
  double-consumption, no stale replay.
- `record_exit_status` is first-terminal-wins (`kernel/src/sched/scheduler.rs`
  ~4649).
- `reap_dead_bands(` appears exactly 4× (def + RUN/KILL/STATUS arms) — the
  sweep rides the real oracle.

### (d) Reserved constants not reused

`SPAWN_DOOR_PROBE_TCB_SLOT = 944` (spawn_pool.rs:114) and
`DOMAIN_SERVICE_PROBE_TCB_SLOT = 103` (slot_layout.rs:142) are the only
users of their numbers; both stay reserved-as-retired, not free.

### (e) Dormant helpers — zero callers

`door_tid_dead`, `door_probe_armed`, `admit_hello`, `DoorGate`, `DoorEpoch`
(userland_rt/src/lib.rs + shared/src/door_contract.rs) have zero production
callers across tmpfs / spawn_door / spawn_pool / vfs_server / registry / init.
Exempt probes verified: registry's `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT`
×6 minted `WRITE|REVOKE` at init/src/loader.rs ~1169; kernel gate
`caller_root == target_root || tcb_cap.has_right(REVOKE)` in
kernel/src/syscall/helpers.rs:257.

## Findings

- **m-PDS-1 (minor)**: the refuse-to-reap trade-off is real — a dead holder's
  tmpfs session / door epoch / band / name leaks permanently with no wire
  recovery path. Bounded by fixed tables (4/1-per-tid/4/16), and identical to
  the pre-existing live-park wedge, but operator restart is the only recovery.
  Pinned as mechanism, not a bug.
- **m-PDS-2 (minor)**: dormant-helper docs keep the conflation's false
  premise — `door_tid_dead`'s doc window and `door_contract`'s probe-reclaim
  section still narrate probe-CLOSE-as-reclaim with no `REVOKE` precondition.
  The corr lane retired call sites, not docs. Defect pin
  `defect_dormant_helper_docs_carry_revoke_precondition` is red-by-design.
- **m-PDS-3 (minor)**: corr pin `r_probe_death_siblings` carried a hatchless
  END-row assert (`row_end == tracker.trim_end().len()`) — breaks under any
  successor row. Re-aimed to the `successor_admits` hatch every sibling
  carries (m-TS2R2-1 precedent: hatched, not weakened).
- **n-PDS-1 (nit)**: `band_dead_status` drops the read for bands it cannot
  reap — bound-terminal coverage gap inherited from the pre-corr shape.
- **n-PDS-2 (nit)**: cross-CSpace numeric coexistence — init-root `cnode_slot
  944` and spawn-pool's reserved `944` share a number in different CSpaces;
  same for claim-bound `103`. No collision; noted for readers.
- **n-PDS-3 (nit)**: stale doc cells — `d3_session.bound_tid` still says "the
  sweep's read surface", `door_contract` keeps the reclaim-as-live-design
  section, spawn_pool's header still narrates probe arming.

## Pins added

`kernel/tests/r01a-host/src/r_rev_probe_death_siblings.rs` (7 tests) +
`pub mod r_rev_probe_death_siblings;` at lib.rs END, MODS/ROWS sorted
inserts, TRACK-U `| rev-probe-death-siblings |` END row, sidecar
`kernel/logs/solo-integration/rev-probe-death-siblings.cmd.txt`.

## Re-aims (all `// Re-aim (rev-probe-death-siblings)` marked)

- lib.rs ×3: MODS + ROWS sorted inserts + END decl block.
- users 98→99: r_audit_merge4/10/11/12/13 asserts, r_rev_door_3_l1_1 needle,
  r_audit_merge10/11/12/13 rd3 needles, r_rev_ts2_r3 tuple.
- rows 427→428: r_audit_merge10/11/12/13 + r_rev_ts2_r3 + r_rev_vfs_reap.
- r_probe_death_siblings END-row assert → `successor_admits` hatch.
- Absorbed literals (`users, 98`, `rows, 427`) kept in comments.
- Zero `||` disjuncts added (disjunct census held at 17).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check` matrix — verbatim tails in the sidecar.
