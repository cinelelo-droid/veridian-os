# PLAN-TRACKU-NEXT — the post-close Track-U implementation waves

Lane: `plan/tracku-next` — **docs only**, no production/pin edits.
Base: `hoplite/parion-f1e092d0` @ `3d440f82` (wave4-r2-rev-1 merge;
host suite floor 5649/0/19). Reads: `TRACK-U-NATIVE-USERLAND.md`
(survey + U-ledger through close), `docs/ring0/R0_14_DIRECTION_1.X.md`,
`origin/plan/arch2:PLAN-ARCH2-WAVES.md` (wave-4 ordered list),
`kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` (R-U-1..7 ratified),
and the tree at HEAD.

## 1. Current-state inventory — every roadmap item, with code evidence

The Track-U spine (U1..U10) **closed** at `fbb68be`/`e8ae3eb` — the
"recognizable OS" milestone ran scripted on TCG. Post-close the
u11..u40 verb lanes and the wave-4 residual lanes kept landing. The
table below re-baselines each item against HEAD so the next waves
build on truth, not on the survey's snapshot.

| item | state | code evidence (symbols, not lines) |
|------|-------|-------------------------------------|
| `console.elf` as its own process | **done** | `console/` workspace member on `userland_rt`; `DriverDomainSpec` `elf_name: "console.elf"` with `platform_claim` (IoPort 0x3F8..0x400 + IRQ-4 `aux_tcb` rx worker); serves `shared/src/console_contract.rs` ops 0x60..0x68 (HELLO/WRITE/READ/FLUSH/CLOSE). Scripted COM1-pipe input drives real commands on TCG. |
| `shell.elf` as its own process | **done** | `shell/` workspace member (`shell/src/main.rs`, 207 `cmd_*`/`u*` handlers); registers `shell`, binds the console epoch; the u13..u40 lanes landed real file verbs, vars, `$(…)` substitution, glob, history, `sed`/`diff`/`comm`/`join`, `[[tool:sysinfo/search]]` tool surface. |
| spawn / process-manager service | **done (in-init)** | `init/src/spawn_door.rs` — the `pm` door thread inside init (R-U-3 door-variant); `shared/src/spawn_contract.rs` v2 ops `SPAWN_OP_HELLO/RUN/LIST/STATUS/NEXT/CLOSE/KILL/BUDGET` (0x70..0x7A) with `spawn_negotiate_version`; `init/src/loader/spawn_pool.rs` `MAX_SPAWNED_PROGRAMS = 4` (U11 raise — measured bound is band territory, not CDT arena, ~484/2048 live nodes sustained); `init/src/proc_table.rs` `PROC_TABLE_MAX = 20`; liveness via probe-TCB `SYS_TCB_BIND_THREAD`; caller-class gate by kernel-delivered `sender_tid`. |
| ordinary service-domain contracts | **mostly done** | Frozen wire families in `shared/src/`: `d3_contract` (v2: LS/STAT/SEEK/CREATE/WRITE/DELETE + `d3_session::D3SessionTable` ≤4 per-tid sessions), `console_contract`, `assist_contract` (v2, `ASSIST_SID_EPOCH_SHIFT` sid epoch tag), `spawn_contract`, `ddenv`, `inventory`. Server-side epoch/pull discipline is **hand-rolled per domain** — `userland_rt` factors only the *client* pull kit (`call_words`, `pull_bounded`, `d3_pull_bounded`, `vfs_read_bulk`). |
| init slimmed to boot+spawn+bookkeeping | **not started** (the open residual) | `init/src/main.rs` is still ~6156 lines + `loader.rs` ~4216 + `spawn_door.rs` 882 + `proc_table.rs` 199 + `registry_srv.rs` 344 + `runtime.rs` 585. Non-boot/spawn/bookkeeping weight: the `validate_*` phase chains, `echo_server_*`/`shmem_server_*`/`registry_srv` in-init fixtures, and the fb+PS/2 `keyboard_driver`/`console_server_*`/`shell_*` twin stack (`validate_console_and_shell`, ~1.6k lines) kept as the display-profile fixture. |
| fs write policy | **done** | R-U-4 stands: `tmpfs/` provider (claims-free, `TMPFS_ARENA_BYTES`/`TMPFS_MAX_FILES`/`TMPFS_FILE_CAP` bounded arena) serves the same D3_VFS wire; VRD1FS-on-blk stays RO with typed `read-only` refusals; shell `tmp:`/`blk:` namespaces. |
| registry sweep (U-2 residual) | **done** | `sweep_bounded` + `SWEEP_BUDGET = 4` + persistent `sweep_cursor`, `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)` probes; death-blind-door reclaim landed in U-corr2 (`bound_tid` probe on session-full admission). |
| UART-claim kernel prints (U-4 residual) | **done** | `serial.rs`: `UART_CLAIMED` re-derived at the restored 7-site `uart_claim_poll` census (wave4-r2 restoration); gated writes land in `UART_HELD` 8192B overwrite-oldest ring + `UART_HELD_SEQ` + `dump_held_ring()` on panic. |
| ASSIST sid epoch tag (U-5 residual) | **done** | `sid = (epoch << ASSIST_SID_EPOCH_SHIFT) | (slot+1)`, `SLOT_EPOCH`, direct-index `find_sid`, `TurnOut::drain_lapsed` + `ASK_STALE_MAX` + one ABORT; wave4 + wave4-r2 corrective + reviews closed. |
| multi-requester fabric | **done (D3 family)** | `D3SessionTable` per-tid bind/release; pm epoch reclaims dead `bound_tid` on probe. Registry/pm stay single-epoch by design. |
| program model (`run`) | **partial** | `SPAWN_OP_RUN` resolves `user-<name>.elf` in the still-mapped initramfs (M-U-1a manifest bound); spawned programs get `registry_door`-only mints, `grant_untyped: false`, zero-corroborate DDENV, **no argv** (RUN wire is name-only), exit state is only `live`/`exited`/`killed` (`SYS_PROCESS_EXIT` takes no args — exit codes don't exist). |
| composition/packaging | **done** | `manifest/userland.toml` (schema `userland-1`, 18 members: init + 7 services + 10 `user-*` programs) consumed by `tools/manifest.py`; `tools/run-userland-tcg.sh` is the single evidence entry; `docs/QUICKSTART.md`. |
| K-parked rows | **parked** | U9 (LDD-mediated oracle legs), D-2 multi-vCPU, D-3 audio, D-4 second LDD, R0.3/R0.4/R0.7 hardware legs — all user-owned silicon gates, never evidence shortcuts. |
| 1.x amendment candidates | **not started** | D-1 SharedFrame (cap type 12 frozen-reserved, §8 gate when consumed); m-38-2 DDENV re-disposition *landed* at wave-4 (`f4260c71`, `ddenv::CLAIM_IOMEM_MINT_BUDGET`). |

## 2. Next waves — scope, deps, ABI, invariants, sizing

### Wave A — init slim (the U-3 residual; the track's open center of gravity)

Goal: `init` becomes boot + spawn + bookkeeping, per R-U-1's
disposition. The removable weight is *fixtures and validation*, never
mechanism.

- **A1 — fixture extraction (feature-gate, not delete).** Move/gate the
  in-init evidence stack: `validate_*` phase chains, `echo_server_*`,
  `shmem_server_*`, `registry_srv`, `cross_root_frame_worker`,
  `validate_multi_process`, `validate_r01b3_runtime_ipc`, the vm-pager
  leg (`u22`/`u24` evidence), and the fb+PS/2
  `keyboard_driver`/`console_server_*`/`shell_*` twin
  (`validate_console_and_shell`). Mechanism: a `boot-evidence` init
  feature — legs compile+run under the legacy evidence profile; the
  `userland` manifest profile omits them. Marker chains the pins grep
  must still emit on the gated profile (pins bind the runner, not the
  default image). Files: `init/src/main.rs` (split into
  `boot.rs`/`evidence.rs`/`fixtures.rs`), `init/Cargo.toml`,
  `tools/manifest.py` + `tools/run-userland-tcg.sh` feature wiring.
  ABI: none (init-internal). Pins: re-aim the marker-census pins that
  assert in-init symbol presence onto the feature-gated module paths;
  expect the largest pin-conflict surface of the wave (recount +
  symbol-cite pins in `r_u*`/`r28_*`/`r01b*` files). **2–3 sessions.**
- **A2 — bookkeeping surface consolidation.** `proc_table` +
  `spawn_door` + `record_boot_domain` stay (they ARE the bookkeeping).
  Optional: fold `ps`/`domains`/`mounts` reporting so the shell reads
  one pm LIST shape for both spawned and boot domains (today boot
  domains ride `record_boot_domain`; make it uniform). Files:
  `init/src/proc_table.rs`, `init/src/spawn_door.rs`,
  `shell/src/main.rs` `cmd_ps`/`cmd_domains`. ABI: none (pm v2 wire
  unchanged — same rows). **~1 session; stacks on A1 (same files).**

### Wave B — program-model growth (the `run` contract's honest gaps)

- **B1 — argv/env for spawned programs (SPAWN v3, additive).**
  `SPAWN_OP_RUN` is name-only; `user/*` programs can't take arguments
  (`run fetch path` fetches a hardcoded/compiled path). Additive op
  `SPAWN_OP_RUNV` (carries an arg block staged via NEXT pulls) plus a
  program-visible arg surface — either DDENV-for-programs (a real,
  non-zero DDENV page) or arg0-word packing with a read-back door
  convention. Files: `shared/src/spawn_contract.rs` (v3 append —
  `SPAWN_REQUEST_OPS_V3`/`ERR` adjoins, `SPAWN_VERSION_MAX=3`),
  `init/src/spawn_door.rs` (`op_runv`), `userland_rt` (`args()` read
  helper), `shell/src/main.rs` (`run <name> [args…]`). ABI:
  **§13 body-only** — no frozen syscall body changes; the *contract*
  change is an additive wire amendment per the standing
  "amendments append, never rewrite" rule (A-U6-VFS precedent: v1 rows
  byte-stable). Invariants: badged-registry rule stays (argv never
  smuggles a mint authority); arg bytes bounds-checked like names
  (≤32B/arg, small count cap). **1–2 sessions.**
- **B2 — spawn from tmpfs (runtime-installed programs).** Today RUN
  resolves only the still-mapped initramfs `user-*` class — a program
  written to `tmp:` can't be executed. `SPAWN_OP_RUNV`-adjacent arm or
  `run tmp:<file>`: pm OPENs the file through the shell-visible tmpfs
  door, stages PT_LOAD the same way. Invariants: executable-content
  provenance — who may stage an ELF into tmpfs is a *write* authority
  question (R-U-4 keeps tmpfs the only write venue; a
  `write tmp:x` + `run tmp:x` chain IS the current authority shape —
  record the posture, never claim a signature scheme exists). Deps:
  B1 (shares the RUNV wire) or stands alone on a name-prefix arm.
  ABI: none beyond the shared contract append — plus the ruled
  exec-permission grant (§4 ruling 5: an explicit exec permission from
  an authorized principal, not write-implies-exec; the pm verifies the
  grant before staging PT_LOAD from tmpfs). **1 session + the grant
  plumbing.**
- **B3 — exit status channel — RULED (§4 ruling 3): kernel-carried.**
  `SYS_PROCESS_EXIT` gains a status argument via a formal §8
  amendment (the track's one planned frozen-surface move): the kernel
  records the status on the exiting TCB; `pm` surfaces it through a
  `wait()`/STATUS door read. Files: `shared/src/syscall_abi.rs` +
  `kernel/src/syscall` PROCESS_EXIT arm + `init/src/proc_table.rs`
  (+status word) + `init/src/spawn_door.rs` (wait op) +
  `userland_rt` (`exit(code)` / `waitpid()` helpers) +
  `docs/ring0/ABI-FREEZE-1.0.md` §8 record + gated manifest regen.
  ABI: **§8 amendment** — dedicated lane, lands after B1. **1
  session.**

### Wave C — service-fabric consolidation

- **C-pm — `pm.elf` extraction (RULED, §4 rulings 4+8).** Spawn
  authority delegates from init to a dedicated process-manager
  domain: `spawn_door`/`proc_table`/`spawn_pool` move to `pm/src`,
  init keeps the bootstrap spawns and hands pm a delegated mint chain
  (untyped + CNode bands, bounded by the existing band budget
  machinery). Ordering: after Wave A's A-c3 (gauntlet extraction
  settles `init/src/main.rs` first). ABI: none if the door keeps its
  spawn_contract wire (pm answers the same endpoint, same protocol —
  the endpoint's *owner* changes, not the bytes). **1–2 sessions.**
- **C-reg — process-death name reclamation (RULED, §4 ruling 6).**
  Registry names carry a lease bound to the owner's lifetime: a
  process-death notification (pm-issued, or the registry's existing
  probe machinery upgraded to a death event) drops the name; the lazy
  sweep stays as backstop. Files: `registry/src`, `init/src/spawn_door.rs`
  (death notify), `shared` (lease word on the name record —
  registry-internal, not the frozen wire). **1 session.**
- **C1 — the service-door discipline as one named contract.** Today
  `d3`, `console`, `spawn`, `assist` each re-implement HELLO-epoch +
  deadline-armed reply-bound + NEXT-pull + typed-ERR + probe-liveness
  reclaim + deposit-revoke. `userland_rt` factors the *client* side
  only. Deliverable: `shared/src/door_contract.rs` (or a doc + macro
  set) naming the common shape — epoch bind, pull arm, ERR alphabet
  convention, `*_PROBE_TCB_SLOT` liveness pattern — so the *next*
  service lands on the pattern instead of re-deriving it, and so pins
  can cite one surface. Files: `shared/src/door_contract.rs`,
  `userland_rt/src/lib.rs` (server-side helpers:
  `door_epoch`/`door_pull`/`door_err`), docs page.
  ABI: none (factoring + doc). **1 session.**
- **C2 — fabric hygiene tail.** tmpfs bounds (`TMPFS_MAX_FILES=8`,
  arena 64KiB) on measured need; pm BUDGET surfacing real untyped
  pressure once an init-readable watermark exists (named impossible
  today — R-U-6); registry row-count growth beyond 32 under the
  death-lease shape (the lease is C-reg). Files: per item.
  **~1 session, deferrable.**

### Explicitly out of scope (parked rows — say so, don't drift)

SharedFrame (D-1), multi-vCPU (D-2), audio (D-3), second LDD (D-4),
R0.3/R0.4/R0.7 silicon legs — all K/HW-gated, user-owned; U-6
`MAX_CDT_NODES=2048` stands (measured: not the binding bound — the
spawn band territory is).

## 3. Lane decomposition — minimizing pin/ledger merge conflicts

The conflict surface is known and narrow: `lib.rs` END decl, TRACKER
END row, `successor_admits` whitelists, and any recount/symbol-cite
pins touching the same files. Production-file-disjoint lanes still
collide at those two END append points — serial integration with the
`Re-aim (merge …)` marker convention absorbs it; the second lander
redoes.

| wave | lanes | parallel-safe with | serializes against |
|------|-------|--------------------|--------------------|
| A-c1..c6 bootcheck extraction | `init/src/**` + new `bootcheck/` + initramfs wiring | C1 (shared/userland_rt), B-any | any other `init/` or pin-recount lane; strictly serial inside A |
| B1 argv/RUNV (SPAWN v3) | `shared/spawn_contract` + `init/spawn_door` + `userland_rt` + shell | — | C1 if C1 touches spawn helpers (sequence: C1 first, or keep C1 client-side-only) |
| B2 tmpfs-run (exec permission) | `init/spawn_door` + `tmpfs` + permission machinery + shell | A-lanes, C1 | B1 (same fn) — stack B2 on B1 |
| B3 exit status (§8 amendment) | `shared/syscall_abi` + `kernel/src/syscall` PROCESS_EXIT arm + `init/proc_table+spawn_door` (pm wait) + §8 record + manifest regen | A-c lanes disjoint (kernel surface) | B1/B2 (same contract file); the only planned frozen-surface move |
| C-pm `pm.elf` split | `init/spawn_door` + `proc_table` + new `pm/` + spawn-authority delegation | B-any once spawn contract stable | A-c (init file churn) — run after A-c3 at earliest |
| C-reg death-lease cleanup | `registry/` + notification path + `proc_table` hooks | A-c | C-pm (proc_table handoff ordering) |
| C1 door contract | `shared/door_contract` + `userland_rt` + docs | A-c, B-any when kept contract-file-disjoint from B1's spawn_contract edits | nothing structurally |

Recommended serial spine for the smallest redo cost: **A-c1 → A-c6**
(init churn settles first — strictly serial inside A per the map),
then **B1 → B2** (v3 additive surface before permission gating), **B3**
as its own §8 amendment lane after B1, **C-pm** after A-c3 (spawn-door
stability) and before/with C-reg.

## 4. Rulings — decided 2026-09-27

*Ruled 2026-09-27 by architect under user directive* — principle:
"don't simplify just because it's easier — the goal is a real
operating system."

1. **In-init evidence stack disposition → (c) extract to a
   `bootcheck` domain.** init keeps only init duties. Design map +
   lane plan: `docs/plans/WAVE-A-INIT-SLIM-MAP.md`.
2. **Argv surface → `SPAWN_OP_RUNV`** with a staged argv+envp block —
   additive SPAWN contract v3.
3. **Exit status → kernel-carried** via a formal §8 amendment of
   `SYS_PROCESS_EXIT` (status arg on the syscall); `pm` provides
   `wait()`. This is a dedicated ABI lane, not a bundle.
4. **Spawn authority → `pm.elf` domain** — a separate process-manager
   ELF; init delegates spawn authority to it (paired with #8).
5. **tmpfs execution** only for files with an explicit exec
   permission granted by an authorized principal — not merely tmpfs
   write. New permission concept; B2 carries it.
6. **Registry names** cleaned on process-death notification — lease
   bound to owner lifetime; the lazy sweep stays as backstop.
7. **CI ships** — `.github/workflows/host.yml` (the `ci/host-1`
   lane).
8. **pm domain split → extract to `pm.elf`** (ruled with #4).

### Re-sequenced waves under the rulings

- **Wave A — init slim via `bootcheck` extraction** (unchanged slot,
  ruling 1c): the six-step map in WAVE-A-INIT-SLIM-MAP.md (skeleton →
  twins → gauntlet → choreo → probes → pin sweep), serial on
  `init/src/main.rs`. ~3–4 sessions.
- **Wave B — program model**: B1 `SPAWN_OP_RUNV` argv+envp (SPAWN v3,
  additive) → B2 tmpfs-exec under the exec-permission grant (ruling 5
  — new principal-granted permission, *not* write-implies-exec) →
  B3 **§8 amendment lane**: `SYS_PROCESS_EXIT` status arg + pm
  `wait()` readback. B3 is a standalone ABI lane (amendment + regen +
  pins) ordered after B1 so RUNV lands first.
- **Wave C — service fabric**: C-pm `pm.elf` extraction with
  delegated spawn authority (rulings 4+8 — init keeps a thin door or
  hands the door itself to pm; untyped/CNode mint chain delegated,
  bounded) → C-reg process-death name reclamation (lease tied to
  owner lifetime; lazy sweep kept as backstop). C-pm depends on the
  spawn-door contract staying stable through Wave A — order it after
  A-c3 at earliest.
- **ci/host-1** lands under ruling 7 (docs/CI lane, already built).

*This doc commits to nothing beyond the rulings: every item still
lands only when its lane exists. TCG evidence is never hardware
evidence; K-parked legs stay parked; frozen surfaces move only
through the §8 gate — ruling 3 is the one planned §8 amendment.*
