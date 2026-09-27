# C-pm — the `pm` process-manager domain (rulings §4.4 + §4.8)

Wave C's largest lane: the spawn authority extracted from `init` into a
dedicated ELF domain. This is a **move lane** — the door's wire, op
band, reply shapes, error alphabet, and corrective fixes (door9-corr,
spawn-runv-r1-corr) survive byte-identical; only the endpoint's *owner*
changed.

## What moved, what stayed

| Piece | From | To |
|---|---|---|
| `spawn_door.rs` (door server, op dispatch, KILL lattice, `notify_registry_exit`, `sweep_dead_domains`, RUNV/ARG stage, program preflight) | `init/src/` | `pm/src/` |
| `proc_table.rs` (U.5 process census — LIST/STATUS rows) | `init/src/` | `pm/src/` (byte-identical) |
| `spawn_pool.rs` (4-band slot allocator, tid classes, probe TCB) | `init/src/loader/` | `pm/src/` (byte-identical) |
| `elf_demand_pages` + the door's `spawn_driver_domain` leg | `init/src/loader.rs` | `pm/src/pm_loader.rs` (claims-free spine) |
| `TarArchive` | `init/src/tar.rs` | `pm/src/tar.rs` (+ `visit_members` iterator on init's side) |
| Bootstrap spawns, `DRIVER_DOMAINS` table, claim/mem-grant machinery, bootcheck provisioning | `init/` | stays in `init/` |

`init/src/main.rs` slims to ~460 LoC (`mod pm_delegation;` is the only
new module); `init/src/loader.rs` keeps the full claims-bearing spawn
spine for boot domains and drops the two door-only legs.

## The delegation problem

pm needs the `user-*.elf` program members to answer `run <prog>`, but
the kernel mapped the initramfs into **init's** vspace by physical
address — init holds *no frame caps* for it and therefore cannot mint,
move, or grant a view. The only delegation primitive that works is a
**copy into pm-owned frames**:

1. **`spawn_pm(&archive)`** (init, `init/src/pm_delegation.rs`) spawns
   `pm.elf` claims-free via the normal `spawn_driver_domain` path —
   `PM_DOMAIN_SPEC` sets `grant_untyped: true` (the delegated mint
   chain: pm's bootstrap untyped, bounded by the same band-budget
   machinery every domain gets) and `registry_door: false` (pm mints
   its own registry copies from the delegated cap).
2. **`build_delegation_pack`** streams a mini-ustar of every
   `user-*.elf` member plus a header page of proc/tid **seed rows**
   into fresh 4 KiB frames retyped off init's bootstrap untyped at the
   `PM_PACK_SCRATCH_SLOT` scratch, then `cnode_move`s each frame into
   pm's root at `PM_PACK_FRAME_BASE + i`. Moved (not copied) caps mean
   the pack dies with pm — a pm restart gets a fresh pack.
3. **The registry endpoint mint lands LAST** — an unbadged WRITE copy
   of init's `CPTR_REGISTRY_ENDPOINT` at pm-root slot
   `PM_REGISTRY_ENDPOINT_SLOT` (5). pm's entry thread spins on that
   slot (`pack::mount`'s provisioning wait — the bootcheck idiom)
   before touching the pack, so the sentinel mint is the
   happens-before edge that publishes the whole delegation: seeds +
   tar + registry access, all delivered before pm's first pack read.

`shared/src/pm_pack.rs` is the single contract both sides agree on:
frame band, header word layout, seed row shape, member-name filter
(`user-*.elf`).

## pm's own spawn

`pm/src/main.rs` — `userland_rt::domain_entry!()` → DDENV corroborate
→ `pack::mount()` → `spawn_door::serve()`. **pm's entry thread IS the
door server**: init's `arm_spawn_door` door-thread machinery (stack
staging, dedicated TCB) did not survive the move — the domain's
staged stack carries the spawn path's frame, and the door's endpoint +
probe TCB are retyped by the serving thread in pm's root. The
`[SPAWN] door thread armed` serial marker prints verbatim (the TCG
evidence greps still find it).

`pm/src/pm_loader.rs` is a claims-free `spawn_driver_domain`: same
PT_LOAD staging → child CNode → DDENV v3 stamping → stack → vspace map
→ TCB spine, but any spec carrying claims/sync/service/membrane
requests is refused up front (`pm spawn spec carries init-authority
surface; spawn denied`) — pm has no claim machinery by construction.

## Boot ordering

`spawn_pm` runs inside init's `initramfs_size > 0` block, after the
`DRIVER_DOMAINS` loop and the vfs fallback — the **last** bootstrap
spawn, because every proc/tid seed must already be collected. The
registry endpoint sentinel mint is the final delegation write; pm's
spin releases, the pack mounts, the door registers `pm` with the
registry — all before `signal_bootcheck_ready()` fires, so bootcheck's
gauntlet (which exercises the door) never outruns it.

## Registry-lease interplay

`notify_registry_exit` + `sweep_dead_domains` moved with the door —
OP_NOTIFY_EXIT reports issue from pm on its delegated endpoint copy.
The swept-tid set is exactly the pre-move set: pm-spawned bands (live
pool) **plus** the bootstrap domains, whose entry tids arrive in the
pack's tid seed rows (init recorded them during its spawn loop; pm
replays them into `BOOT_DOMAIN_TIDS` at mount). Post-split ownership:
init sweeps nothing; pm sweeps everything the door owns.

## The wire

Unchanged — no §13 amendment, no manifest rebake. Ops `0x70..=0x7C`
(HELLO/RUN/LIST/STATUS/NEXT/CLOSE/ACK/ERR/DONE/KILL/BUDGET/RUNV/ARG),
`SPAWN_VERSION 3`, service name `pm`, epoch-lease + caller-class gate +
proc census semantics all intact. `shell` resolves `pm` via the
registry as before; only the endpoint's owner changed.

## Slot plan

| Object | init-root slot | pm-root slot |
|---|---|---|
| pm root CNode cap | 1059 (ex door-EP) | — |
| pm entry TCB | 1060 (ex door-TCB) | — |
| pm anchor band | 1061 (ex door-stack) | — |
| pm stage span | 3760..3888 (ex pool+stage) | — |
| pack frames | scratch 944 → moved | 64..256 |
| registry EP sentinel | `CPTR_REGISTRY_ENDPOINT` src | 5 |
| door EP / probe TCB | — | 1059 / 944 (same numbers, pm root) |
| pool bands | — | 3760+ (same numbers, pm root) |

init keeps no forwarder and no door remnant — the pack + sentinel are
the whole delegation.

## Corrective survival

door9-corr (HELLO `w[3..8]` reserved-zero) and spawn-runv-r1-corr
(owner-scoped `ArgStage` lapse, `owned_epoch`) moved verbatim — the
host pins re-derived against `pm/src/spawn_door.rs` with
`/* Re-aim (pm-domain) */` marks on every relocated census.
