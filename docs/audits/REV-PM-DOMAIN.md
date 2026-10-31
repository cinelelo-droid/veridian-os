# REV-PM-DOMAIN — hostile re-review of merged feat/pm-domain

Date: 2026-09-27. Branch `rev/pm-domain-1` off `hoplite/parion-f1e092d0`
tip `98e7aa38` (the reviewed work is merged: `feat/pm-domain` commit
`8fcc9a46`, merge `92b1b537`, re-aim `98e7aa38`; report of record
`docs/tracku/PM-DOMAIN.md`). Review lane — read-only on production
files: findings filed, no code fixed (pin module + this report + ledger
row + sidecar only). Commit style `pm-domain-rev-1: ×N`; pins module
`r_rev_pm_domain` (`kernel/tests/r01a-host/src/r_rev_pm_domain.rs`).

Under review: the claim that `spawn_door`/`proc_table`/`spawn_pool`
moved init→pm verbatim (door9-corr + spawn-runv-r1 internals
untouched), init keeps bootstrap spawns only, pm gets a delegation
pack (proc/tid seeds + `user-*.elf` member frames) with the registry
endpoint minted LAST as the ready sentinel, wire unchanged
(`spawn_contract` 0x70..0x7C, `SPAWN_VERSION`=3).

Verdict: **REVISE — `2c/0M/1m/4n`**. The move itself is faithful —
`proc_table.rs` and `spawn_pool.rs` cross the boundary byte-identical,
`spawn_door.rs`'s delta is exactly the documented set (import
re-points, `INITRAMFS_*`→`PACK_*`, `CPTR_REGISTRY_ENDPOINT`→
`PM_REGISTRY_ENDPOINT_SLOT`, `arm_spawn_door`/door-thread machinery
removal, `serve()`), and the wire is untouched. **But the delegation
plumbing is dead-on-arrival: two independent defects — an init-root
slot collision and a GRANT-less sentinel cap — each alone guarantee pm
can never serve a single successful RUN on any profile.** The lane's
own sidecar records "No TCG evidence claimed" — nothing ever executed
`run`, so the failure was invisible to its gates.

## Findings

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| C-PM-1 | critical | `shared/src/pm_pack.rs:70` (`PM_PACK_SCRATCH_SLOT: u64 = 944`); `init/src/loader.rs` bootcheck spec (`elf_name: "bootcheck.elf"` → `cnode_slot: 944`); `init/src/pm_delegation.rs` `pack_frame_begin` (`retype_frame_4k_into(PM_PACK_SCRATCH_SLOT)`); `kernel/src/cap/space.rs` `retype_into_slot` → `"destination slot already occupied"` | **The pack scratch slot collides with bootcheck's root-CNode cap in init's root.** Every TCG runner (`run-u5-spawn-tcg.sh` included) stages `bootcheck.elf`; bootcheck is the last `DRIVER_DOMAINS` entry and spawns BEFORE `spawn_pm`, so init-root slot 944 is occupied when `build_delegation_pack` runs → the FIRST `pack_frame_begin` retype fails → the build aborts → `let _ = build_delegation_pack(archive)` swallows it → no pack is ever delivered. The `pm_pack.rs` comment ("944 is the freed `SPAWN_DOOR_PROBE_TCB_SLOT` territory") is stale history: u-corr2's probe claimed init-root 944 on Sep 22 and wave-a-c1's bootcheck spec took the same slot Sep 27 on a "surveyed free" claim that was already wrong — pre-move the probe TCB retype silently failed on bootcheck profiles (sweeps and dead-epoch HELLO reclaim dead, door still serving). The move inherits the collision and escalates it from silent sweep-loss to total pack loss. | corr lane: move `PM_PACK_SCRATCH_SLOT` to a surveyed-free init-root slot (or revoke-then-reuse a genuinely vacated one); fix the stale comment; re-pin. |
| C-PM-2 | critical | `init/src/pm_delegation.rs` `spawn_pm` tail (`cnode_mint(CPTR_REGISTRY_ENDPOINT, PM_CNODE_SLOT, PM_REGISTRY_ENDPOINT_SLOT, CapRights::WRITE.0, 0)`); `pm/src/pack.rs` `mount` (`cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)`); `pm/src/pm_loader.rs` registry-door leg (`cnode_mint(PM_REGISTRY_ENDPOINT_SLOT, spec.cnode_slot, DOMAIN_SERVICE_REGISTRY_SLOT, WRITE, CLIENT_BADGE)`); `kernel/src/cap/space.rs` `resolve_source_grantable` (`"source capability missing GRANT right"` — gates BOTH `SYS_CNODE_COPY` and `SYS_CNODE_MINT`); `kernel/src/cap/capability.rs` `mint` (`!self.rights.contains(CapRights::GRANT)` → `None`) | **The delegated registry cap is minted WRITE-only — GRANT-less — which breaks the delegation twice over.** (a) The ready sentinel is unobservable: `pack::mount` probes it with `cnode_copy`, and `resolve_source_grantable` rejects a GRANT-less source → the copy returns `u64::MAX` on all 1M spins → `provisioned` never sets → mount ALWAYS returns early → pack frames are never mapped, seed rows never replay, `PACK_BASE`/`PACK_LEN` stay zero — even if a pack was delivered. The bootcheck provisioning idiom this copies mints its sentinels `CapRights::ALL`; the WRITE downgrade removed the bit the probe needs. (b) Even past the sentinel, `pm_loader`'s `registry_door: true` leg mints the child's badged lookup copy FROM the same GRANT-less cap → `mint` rejects → `spawn_unwind` → `SPAWN_ERR_SPAWN_FAILED` on every RUN/RUNV. Net on the merged tree: `RUN`/`RUNV` can never succeed — `program_preflight` reads an empty archive (`SPAWN_ERR_NO_SUCH_PROGRAM`) AND `BOOT_DOMAIN_TIDS` never seeds so the caller-class gate fails closed (`domain_name_of` → `None` → not the pm class). The door still answers HELLO/LIST/STATUS — a permanently empty census — so `ps` shows nothing and `run`/`kill` are dead while the wire bytes are "unchanged". | corr lane: mint the delegation with at least `WRITE|GRANT` (bootcheck sentinels use `ALL`); pm needs GRANT both to be probed and to mint the badged child copies the door contract requires. Re-pin. |
| M-PM-1 | minor | `pm/src/pack.rs` `mount` (`for _ in 0..1_000_000u32` spin → `provisioned=false` early return); `init/src/pm_delegation.rs` `spawn_pm` (pm's TCB is `tcb_start`ed inside `spawn_driver_domain` BEFORE the pack exists) | **The provisioning fence is a single bounded spin with a terminal timeout and no re-probe.** pm is a live runnable thread while init synchronously retypes/maps/moves every pack frame; if init's build outlasts the 1M-yield spin under scheduling contention, pm serves unprovisioned forever — `serve()` never re-checks the sentinel. Low reachability (the build is hundreds of syscalls; the spin is far longer), but non-recoverable by construction and silent after the one-shot print. | corr lane: either re-probe inside the serve loop / a lazier mount, or make init complete the pack + sentinel before `tcb_start` (split the spawn's start leg) so the fence is causal, not timed. |
| N-PM-1 | note | `shared/src/pm_pack.rs` header ("A member that would overflow the cap is skipped at pack build — `RUN` on it resolves `no-such-program`") vs `init/src/pm_delegation.rs` (`if frame_count > PM_PACK_MAX_FRAMES { … "pm spawn denied"; return false }`) | **Doc/code drift:** the doc promises a per-member skip; the code denies the WHOLE pack when `frame_count` exceeds the cap. One oversized `user-*.elf` removes the entire program manifest, not just itself. | doc lane or corr: fix the comment (or implement the skip). |
| N-PM-2 | note | `pm/src/spawn_door.rs` header ("served … inside init's own VSpace/CSpace"; `program_preflight` comment "against the still-mapped initramfs") | Stale doc text survived the move — the header still describes the door as living inside init, and preflight says it reads the initramfs (it reads the delegation pack). Cosmetic; misleading to the next lane. | corr lane: re-point the comments. |
| N-PM-3 | note | `pm/src/main.rs` panic handler (`[PM] PANIC` → `halt`); `docs/tracku/PM-DOMAIN.md` | **Failure domain is undocumented.** pm's entry thread IS the door: a panic/halt or thread death leaves `SPAWN_DOOR_EP_SLOT` extant-but-unserved — clients' `ipc_call` wedges forever (the shell's `run`/`ps`/`kill` block, no timeout). Nobody reaps or restarts pm; the doc's "a pm restart gets a fresh pack" describes a property of moved caps, not an implemented restart path. Severity parity with pre-move door-thread death (init then idled forever anyway), but pm is now a discrete failure domain and the doc never says so. | doc lane: name the failure domain (pm death = permanent spawn-surface wedge, no reaper). |
| N-PM-4 | note | `init/src/loader.rs` `spawn_driver_domain` (`grant_untyped` → `cnode_mint(CPTR_BOOTSTRAP_UNTYPED, …, CapRights::ALL, …)`); `pm/src/runtime.rs` `CPTR_BOOTSTRAP_UNTYPED` | **"Bounded by band-budget machinery" overstates the bound.** pm's bootstrap untyped is a full-rights mint of INIT's root untyped — a shared watermark, not a partitioned band. pm can mint arbitrary objects into any free slot of its own radix-12 root drawing down init's remaining untyped — beyond anything the pack implies. Same authority every `grant_untyped` domain holds (shell, bootcheck, …) — model parity, not a regression — but the delegation is narrower in story than in mechanism. | doc lane: state the shared-watermark shape honestly. |

## Verified sound (mechanism level — pins bind these shapes)

1. **Verbatim move — VERIFIED.** `init/src/proc_table.rs` (251 LoC) →
   `pm/src/proc_table.rs` and `init/src/loader/spawn_pool.rs` (318 LoC) →
   `pm/src/spawn_pool.rs` are byte-identical (`diff` clean at
   `9d4c5b67`→`8fcc9a46`). `spawn_door.rs` 1314→1295 LoC: nine hunks,
   all accounted for — import re-points (`crate::loader::spawn_pool` →
   `crate::spawn_pool`, `crate::loader::*` → `crate::pm_loader::*`,
   `CPTR_REGISTRY_ENDPOINT` → `PM_REGISTRY_ENDPOINT_SLOT`), the
   `INITRAMFS_*`→`PACK_*` program-source switch, `arm_spawn_door` +
   door-stack/door-TCB machinery removal → `pub fn serve() -> !`, the
   endpoint retype hoisted out of `spawn_door_server_entry` (now `fn`,
   not `extern "C"`), and doc rewrites. No semantic smuggle found;
   door9-corr (`w[3..8]` reserved-zero) and spawn-runv-r1-corr
   (`owned_epoch`, owner-scoped `ArgStage` lapse) survive byte-for-byte.
   `tar.rs` +`visit_members` is the documented delta.
2. **Wire — VERIFIED.** Ops `0x70..=0x7C`, `SPAWN_VERSION 3`, service
   name `pm`, reply codec — all unchanged. No stale callers exist:
   every door client is registry-mediated (`shell` resolves `pm` via
   `lookup_service`, `libveridian::spawn_runv` consumes the resolved
   cap) — the endpoint's owner changed under a stable name.
3. **Caller-class gate — VERIFIED.** `PM_SPAWN_CLIENTS = &["shell"]`;
   caller identity is `out.sender_tid` (kernel-stamped, unforgeable);
   `domain_name_of` fails closed on unrecorded tids. Seed exhaustiveness
   holds: every boot spawn path (agents in `loader.rs`, the
   `DRIVER_DOMAINS` loop in `main.rs`) records proc + tid seeds in the
   pre-move call order, replayed in order pm-side (`PROC_SEED_CAP` 20 =
   `PROC_TABLE_MAX`, `TID_SEED_CAP` 16 = `BOOT_DOMAIN_TIDS` bound,
   drop-on-full fail-closed — parity).
4. **Ordering — VERIFIED (design).** `spawn_pm` sits exactly where
   `arm_spawn_door` sat (post-`DRIVER_DOMAINS`, pre-
   `provision_bootcheck_authority`, pre-`signal_bootcheck_ready`); the
   sentinel mint is textually after the pack build (`pack_pos <
   mint_pos` — pinned). Load-bearing in intent; moot under C-PM-2.
5. **pm's claims-free bound — VERIFIED.** `pm_loader` refuses
   `requests`/`claim_span`/`reserved_slot`/`sync`/`service`/`mem_grant`/
   `platform_claim`/`aux_tcb` before the first retype; the door's
   `spawn_named` spec keeps `grant_untyped: false` (spawned programs
   never inherit pm's untyped — M-U-2b survives).
6. **init's remnant — VERIFIED clean.** No door thread, no forwarder,
   no stale door endpoint; init-root slots 1059/1060/1061/3760..3888
   (ex door-EP/TCB/stack/pool) are genuinely vacated and legitimately
   reused for pm's own spawn. `member_name` filter (`user-*.elf`, min
   len 10) matches the door's resolve class exactly.
7. **`PROBE_SLOT` reuse — VERIFIED sound.** `cnode_revoke` on the copied
   scratch cap invalidates its own CDT edge; the sweep removes it →
   slot 6 is reusable across the sentinel and pack-frame probes
   (unreachable today under C-PM-2a, correct in design).

## Reachability note

No TCG evidence was claimed by the lane, and none is claimed here: the
two critical findings are proven by code inspection of the kernel's own
cap semantics (`retype_into_slot` rejects an occupied destination;
`resolve_source_grantable` rejects a GRANT-less source for COPY and
MINT). On the merged tree, the first `run` on any profile that stages
`bootcheck.elf` — i.e. every `run-*-tcg.sh` — would print
`[SPAWN] delegation pack header staging failed`, and on every profile
the sentinel spin would print `delegation sentinel absent; door
unprovisioned` after pm burns its 1M yields. A TCG run post-corrective
is the honest verification gate.
