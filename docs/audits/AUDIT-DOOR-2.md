# AUDIT-DOOR-2 — second-pass hostile audit of userland IPC door handlers (post Wave-B/C surface)

**Lane:** audit-door-2 · **Branch:** `audit/door-2` (off `hoplite/parion-f1e092d0` = `06d74a97`) · **Read-only** on all production code. Second pass over `audit-door-1` (`docs/audits/AUDIT-DOOR-1.md`, findings F-DOOR-1..10 all closed or carried): this pass audits only the surface added or changed since — the RUNV/ARG push-decode arms, the lease/scope/member registry machinery, the tmpfs exec-bit, and the shell's RUNV transport.

## Method

Every handler whose wire shape changed after `audit-door-1` was read end-to-end: `pm/src/spawn_door.rs` (RUNV arm, ARG push decode, ARG-stage lapse lattice, KILL identity probe, NOTIFY_EXIT call-out, STATUS/LIST/NEXT pull), `registry/src/main.rs` (REGISTER scope word + member words[6..8] + tombstone rules, LOOKUP badge/member resolve gate, OP_NOTIFY_EXIT), `bootcheck/src/payload_registry.rs` (the frozen send-only twin), `tmpfs/src/main.rs` ATTR arm + exec-bit mint path, `shell/src/main.rs` run/RUNV staging + `spawn_wait`/`pm_ps`/`cmd_status` pull consumers, `shared/src/door_contract.rs` + `userland_rt` door helpers (adoption census), `libveridian/src/ipc.rs` + `syscalls.rs` (client codecs). Kernel delivery semantics re-verified at `kernel/src/ipc/message.rs` (`one_word` zero-inits all 8 words), `kernel/src/syscall/mod.rs` (SYS_SEND/SYS_CALL copy only the declared `extra_words`), `kernel/src/syscall/helpers.rs` `write_recv_output`, and `kernel/src/cap/space.rs` (`IpcDepositLeg::Send` deposits verbatim, `Reply` narrows Endpoint/Notification to `rights ∩ {WRITE}`).

For each handler the audit classified: (a) unvalidated wire fields, (b) cap deposits leaked on refusal arms, (c) caller-claimed identity vs kernel-provided `sender_tid`/`badge`, (d) bounds arithmetic (argv N×32 staging, name length, pull windows), (e) error-path state (stage/pull lapse, pool/band release, tombstone/lease records). Verdicts: **conformant**, **violation** (reachable defect), **latent** (defect class unreachable or harness-confined today), **note**.

## The fail-closed floor

`RecvOutput.out[2]` is the declared length; the kernel copies only that many payload words and `write_recv_output` zero-fills the rest — **an under-declared word always reads 0**, never attacker-stale data. Every missing declared-length gate found below therefore lands on a zero word and must be evaluated against the downstream validator, not as an information leak. Likewise every badge/`sender_tid` field is kernel-written on delivery (`endpoint.rs:1173-1210`); caller-claimed identity exists nowhere on these wires. Both doors' serve loops remain reply-bound (`ipc_reply_recv` — the reply can only reach the current caller; no wrong-caller path).

## Handler census (post-audit-door-1 surface)

| # | handler | site | verdict |
|---|---|---|---|
| 1 | pm RUN (argv-less spawn) | `pm/src/spawn_door.rs:747` | conformant + **latent** F-DOOR2-1 |
| 2 | pm RUNV arm (v3 header decode) | `pm/src/spawn_door.rs:762` | conformant |
| 3 | pm ARG push decode + commit | `pm/src/spawn_door.rs:805` | conformant |
| 4 | pm KILL (identity-proved teardown) | `pm/src/spawn_door.rs:867` | conformant + **latent** F-DOOR2-1 |
| 5 | pm STATUS/LIST/NEXT pull | `pm/src/spawn_door.rs:319-331,1256-1290` | conformant + **latent** F-DOOR2-1 |
| 6 | pm `notify_registry_exit` call-out + `sweep_dead_domains` | `pm/src/spawn_door.rs:554-605` | conformant |
| 7 | registry REGISTER (scope w[5], member w[6..8], tombstone) | `registry/src/main.rs:376-508` | conformant |
| 8 | registry LOOKUP (badge/member resolve gate) | `registry/src/main.rs:510-550` | conformant |
| 9 | registry OP_NOTIFY_EXIT (lease teardown) | `registry/src/main.rs:551-580` | conformant + **latent** F-DOOR2-2 |
| 10 | registry_srv send-only twin (frozen wire) | `bootcheck/src/payload_registry.rs:246-331` | **latent** F-DOOR2-4 |
| 11 | tmpfs D3_VFS_ATTR exec-bit arm | `tmpfs/src/main.rs:763-797` | conformant |
| 12 | shell `run`/RUNV transport + `spawn_wait`/`pm_ps`/`cmd_status`/`pm_budget` pull consumers | `shell/src/main.rs:379-919,541-600`; `libveridian/src/syscalls.rs:1620-1699`; `userland_rt/src/lib.rs:1184-1236` | conformant + **minor** F-DOOR2-3 |
| 13 | `door_contract` + `userland_rt` door-side helpers adoption | `shared/src/door_contract.rs`, `userland_rt/src/lib.rs:890-1237` | **note** F-DOOR2-5 (zero door-side adoption — every door hand-rolls) |
| 14 | pm spawn-side machinery (pool, proc_table, DDENV staging) | `pm/src/spawn_pool.rs`, `pm/src/proc_table.rs`, `pm/src/pm_loader.rs:272,545-575` | conformant |

## Per-handler detail

### 1-3. pm RUN / RUNV / ARG — `pm/src/spawn_door.rs` — conformant (+F-DOOR2-1)

- **Authority:** kernel `sender_tid` gates everything — `pool.tid_is_spawned(sender) || !is_pm_spawn_client(bound_name)` → `forbidden` on RUN/KILL/BUDGET and on RUNV/ARG (`:1172-1190`). `bound_name` is derived from the tid via the boot record (`domain_name_of`), never from the wire. Spawned programs additionally refuse RUNV/ARG at the `epoch_ver < 3` unsupported-version arm — layered.
- **RUNV** `:762-794`: `length < SPAWN_RUNV_WORDS(7)` → malformed; `w[7] != 0` reserved check (live only for over-declared `length==8` sends — zero-fill makes it unreachable at length 7); `argc ∈ 1..=8` (zero-argc refused — argv[0] is the POSIX name), `envc ≤ 8`; `decode_name` then arm-time `program_preflight` before the stage arms — **a refused program never arms a stage**. Re-preflight at commit inside `spawn_named` via `reap_dead_bands` + `program_preflight` (TOCTOU double-check).
- **ARG** `:805-866`: no-stage / `length < 6` / reserved `w[6]|w[7]` / `seq != next_seq || seq >= total` → malformed + lapse; `spawn_entry_decode` strict (in-field NUL, printable `0x20..0x7E`, zero tail); envp requires `=` at position ≥1. Final push commits via `spawn_named` — `ACK|pid` or the typed refusal. The argv staging is `DdenvArgs` — fixed `8×32B` argv + `8×32B` envp fields, no dynamic arithmetic.
- **Stage lapse lattice:** sender-scoped `stages[slot]`; any non-ARG holder op lapses; any ERR reply to the holder lapses (`:1295` post-dispatch `owned_epoch && ERR → stage.lapse()`); CLOSE/epoch-end lapses. No half-claimed stage survives any refusal arm.
- **Deposits:** `revoke_deposits` at loop top (`:536`) — `min(3)` slots revoked on every message before dispatch; no refusal arm can keep a cap.
- **F-DOOR2-1 (latent):** RUN/STATUS/KILL/NEXT/BUDGET read `w[1]`/`w[1..5]` with **no declared-length gate** — RUNV/ARG carry one, the rest of the alphabet does not. Fail-closed today: under-declared words arrive 0 → `decode_name` refuses an all-zero name (MALFORMED), `pid==0` → `NO_SUCH_PID`. The asymmetry is a consistency defect, not an exploit — add `out.length >= N` to the v1/v2 ops when the wire next changes.

### 4. pm KILL — `:867-956` — conformant

Five-stage identity lattice before the real `tcb_delete`: lazy sweep → `find_pid` → `state==LIVE` → `band_index_of` (anchor must land exactly on a band cnode slot — non-pool rows refuse `not-spawned`) → `is_used` → `band_dead_status` (priority no-op probe + `tcb_exit_status` pop-read — a bound parked-terminal thread is dead, not live) → stale-binding probe (bind the *recorded* tid — a live-resolving cap on a recycled index refuses `stale-binding` rather than deleting the innocent) → checked delete → consumed record → `mark_killed` → `notify_registry_exit` before `pool.release` clears the tid. Every refusal arm is typed; no arm mutates then refuses.

### 5. STATUS / LIST / NEXT — conformant (+F-DOOR2-1)

`arm_rows` flattens `[pid, state|code<<32, name_w0..3]` rows into the bounded pull (`PULL_WORDS_CAP`); NEXT serves cursor words then DONE. Non-NEXT ops lapse the armed pull; arms are sender-scoped. STATUS sweeps before serving (sweep-fresh rows); LIST serves all rows. Both ride the same missing-length-gate latent as RUN.

### 6. `notify_registry_exit` / `sweep_dead_domains` — conformant

Deadline-armed `SYS_CALL` (400µs…400 ms budget) to the registry door with the proven-dead tid as hint — a dead registry lapses the call, never wedges the serve loop; the registry re-proves before acting (§9). Reply deposits swept. `sweep_dead_domains` is probe-gated per band.

### 7. registry REGISTER — `registry/src/main.rs:376-508` — conformant

- Badge gate first (`out.badge != 0` → status 5 — spawned programs hold badged registry caps and cannot remint the badge away, lacking GRANT).
- `RegisterRequest::from_message` requires `length ≥ 5` + `is_wire_formed` (nonempty, clean NUL tail, UTF-8).
- Scope word `w[5]` (present when `length ≥ 6`): nonzero claims `REGISTER_SCOPE_BOOT_CLASS`. Member field `w[6..8]` (present when `length ≥ 8`): nonzero requires valid NUL-padded UTF-8 **and** a scoped claim; `length == 7 && w[6] != 0` → half-declared BAD_REQUEST — the member can never ride without its scope word.
- Tombstone consult: scope must OR-preserve (`tomb_scope && !claimed` → status 8); a membered tombstone refuses a differing member (status 8). `claim_tombstone` fills in place; else capacity → bounded `sweep_dead` (4/call) → `register` → `REGISTRY_FULL(3)`.
- Deposit hygiene: `kept = (op==REGISTER && status==0)` — every refusal arm and every non-REGISTER op revokes all deposits (`:615-620`). No leak reachable.
- Ordering wart (not a defect): member malformedness is checked only inside the `extra_caps_count > 0` arm — a membered REGISTER with no cap answers MISSING_CAPABILITY(4) rather than BAD_REQUEST; error-code ordering only.

### 8. registry LOOKUP — `:510-550` — conformant

`lookup` first (probe-tombstones a dead owner's row), then the resolve gate `!boot_class_only || (badge==0 && (member empty || sender==owner || member_owner(name)==sender))` — scoped rows mint only to badge-0 callers, membered rows only to the registrar's own tid or the member service's *live* owner tid (member resolves through the table, so a dead member owner's tombstoned row can never satisfy the pin). Reply carries the stored cap — kernel Reply leg narrows Endpoint caps to `rights ∩ {WRITE}`: resolvers receive SEND-only even though registrars deposit ALL. Refusals reply `NOT_FOUND(1)` indistinguishably — no scope-existence oracle.

### 9. registry OP_NOTIFY_EXIT — `:551-580` — conformant (+F-DOOR2-2)

Badge-0 gate, `dead_tid ∈ {0, TOMBSTONE_TID}` → status 2, liveness re-proved via the scratch probe TCB (`bind ok → status 7` = owner still live); only then does every row owned by `dead_tid` tombstone. Caller-claimed `words[1]` is a hint, never trusted. **F-DOOR2-2 (latent):** `words[1]` is read with no declared-length gate — an under-declared NOTIFY_EXIT reads `dead_tid==0` → status 2, fail-closed under kernel zero-fill; same consistency class as F-DOOR2-1. Status-0 reply on a zero-row match is honest (idempotent janitor op).

### 10. registry_srv twin — `bootcheck/src/payload_registry.rs:246-331` — latent (F-DOOR2-4)

The frozen send-only bootstrap shape, confined to the bootcheck child-CSpace probe endpoint. Post-corr/door-2 it revokes deposits correctly (F-DOOR-2/-3 closed). Divergences from the crate registry that remain: (a) LOOKUP relays the stored cap via `registry_srv_send_raw` = SYS_SEND → the Send leg deposits **verbatim rights** — a registrar's `CapRights::ALL` door cap arrives ALL-rights (READ+GRANT included) where the crate registry's reply-leg mint narrows to SEND-only; (b) no scope/member awareness — a `length ≥ 6` REGISTER registers *unscoped* (silently drops the extension words — fail-open vs the requester's intent); (c) no name validation or dedup (empty/dirty/duplicate names register; first match wins at LOOKUP). Confined to the bootcheck twin's probe window — latent.

### 11. tmpfs exec-bit — `tmpfs/src/main.rs:410,475,490,500,763-797` — conformant

`CREATE` mints `attrs == 0` (both recreate and fresh-claim paths); tombstoned `gen == u32::MAX` slots are skipped. ATTR arm: `out[2] < 7` short-args gate; `d3_wire_name_ok`; `(w[5] | w[6]) & !D3_VFS_ATTR_KNOWN` → malformed (fail-closed alphabet, never silently masked); write leg `w[5] != 0 && out[3] != 0` → PERMISSION — the kernel-stamped badge binds the grant to the boot class, and the badge check runs *before* the name lookup so a badged caller can't probe file existence through the door; query (`set_mask == 0`) is class-neutral by design. Shell enforces at `shell/src/main.rs:13916-13934`: `svc == "tmpfs"` requires `fs_attr` EXEC else `not executable`; `blk:` ungated (no attr surface, no write path — documented ruling).

### 12. shell RUNV transport + pull consumers — conformant (+F-DOOR2-3)

`cmd_run` (`:541-600`) bounds before the wire: name nonempty ≤28, argv ≤ `SPAWN_ARGV_MAX-1` entries each `<32` (clip → refuse), then `spawn_runv`. `libveridian::syscalls::spawn_runv` (`:1620-1699`) re-validates argv nonempty/≤8, envp ≤8, entry `<32` + `spawn_entry_pack` + envp `=`-check; RUNV declared `length == 8`; ARG pushes are seq-checked. Consumers: `pm_ps`, `cmd_status`, `pm_budget`, `spawn_wait` all drain via `pull_bounded` with exact `want` arithmetic — `Ambiguous`/`Overrun`/`Lapsed` are typed outcomes, never silent folds.

**F-DOOR2-3 (minor):** `spawn_pull_word` (`userland_rt/src/lib.rs:507-518`) classifies the sentinel by **class-band** match — `spawn_reply_split(w).0 == SPAWN_OP_DONE || SPAWN_OP_ERR` — where `door_contract.rs` documents the pull-wire rule as **exact-word** (`w == D3_OP_ERR`/`w == SPAWN_OP_ERR`; `d3_pull_word` implements exactly that, F-D3-A-3). Consequence on this wire: any proc row whose name word's low-32 spells bare `0x77`/`0x78` — a program named `w` or `x` (legal `decode_name` charset), or one ending `w`/`x` at name offset 8/16/24 — is classified Sentinel mid-pull → `Ambiguous` → the consumer types `refused wire-ambiguity` (ps/status — honest) but `spawn_wait` reports **`lapsed` forever** (`Ambiguous → Lapsed`, `:1230-1232`), so a spawnable `user-w.elf`/`user-x.elf` can never return its real exit verdict. The class-band part of the deviation is itself inert (no row word can carry `low32 == 0x77/0x78` with nonzero high bits: pids ≤ `PROC_TABLE_MAX`, state ∈ 1..=4, name tails NUL) — the reachable teeth are the bare-word collision, which is the same inherent ambiguity D3 documents for file content, but it was never adjudicated for names the *requester* doesn't control once any caller can spawn. Bounded (proc-name reachability requires the tar member to exist; the verdict is typed, not corrupt) → minor.

### 13. door_contract / userland_rt helper adoption — note (F-DOOR2-5)

`shared/src/door_contract.rs` ships the canonical door machinery (envelope consts, `door_reply`/`door_err`, ERR ordinals, `door_negotiate_version`) and `userland_rt` ships the door-side helpers (`door_request`, `door_revoke_deposits`, `door_tid_dead`, `door_probe_armed`, `DoorGate`/`DoorHello`/`DoorClose`/`DoorEpoch`, `DoorPull`). **Adoption census: zero on the server side** — no door file (`pm`, `registry`, `tmpfs`, `vfs_server`, `console`, `assistant`, `bootcheck`) references any of them; each hand-rolls its own epoch/lapse/deposit/probe discipline. The contract's own header defers this ("the four existing doors keep their code until a later adoption lane"), so zero adoption is by design — but the duplication is real (pm's `Pull`/`ArgStage` vs `DoorPull`, registry's `sweep_dead` probe vs `door_probe_armed`, four separate deposit-revoke loops) and each copy is a divergence surface the next wire change must re-derive individually. Client side is adopted (`pull_bounded`, `d3_pull_word`, `spawn_pull_word`, `spawn_wait`, `register_service`, `lookup_service`). Note, not defect.

### 14. pm spawn-side machinery — conformant

`spawn_pool` band arithmetic is `const` and bounded (`band_index_of` anchors exactly on cnode slots; non-band anchors → None → `not-spawned`); `proc_table` is append-only, `record` refuses pid on full table (spawn rolls back — `PROC_TABLE_FULL`); `pm_loader::spawn_driver_domain` refuses any init-authority spec field before minting, bounds `elf_pages + stack + DDENV` inside `stage_span` before any object exists, and stages `env.args` into the DDENV page mapped read-only at `DDENV_MAP_VADDR`.

## Findings

| id | severity | site | defect | consequence |
|---|---|---|---|---|
| F-DOOR2-1 | latent | `pm/src/spawn_door.rs:747` (RUN), STATUS/KILL/NEXT/BUDGET arms | ops read `w[1..]` with no declared-length gate; RUNV/ARG carry one, the rest of the alphabet does not | fail-closed today (kernel zero-fills undeclared words → downstream validators refuse); consistency defect — tighten on next wire change |
| F-DOOR2-2 | latent | `registry/src/main.rs:551-580` (NOTIFY_EXIT) | `words[1]` read ungated by `info.length` | `dead_tid==0` → typed status-2 refusal; same zero-fill class as F-DOOR2-1 |
| F-DOOR2-3 | minor | `userland_rt/src/lib.rs:507-518` (`spawn_pull_word`) | class-band sentinel match where the contract documents exact-word; a proc-row name word carrying bare `0x77`/`0x78` (program named `w`/`x`, or `w`/`x` final at name offset 8/16/24) collides with DONE/ERR mid-pull | `spawn_wait` reports `lapsed` forever for such a program; `ps`/`status` type `refused wire-ambiguity` — honest but reachable via spawner-chosen names |
| F-DOOR2-4 | latent | `bootcheck/src/payload_registry.rs:273-329` | send-only twin diverges: LOOKUP relays caps via SYS_SEND verbatim-rights (no `∩{WRITE}` narrowing), REGISTER ignores scope/member words (a scoped request registers unscoped), no name validation/dedup | confined to the bootcheck child-CSpace probe endpoint; verbatim-rights relay would grant READ/GRANT to a lookupper were the twin ever re-aimed at a real door |
| F-DOOR2-5 | note | `shared/src/door_contract.rs` vs every door | zero door-side adoption of the shipped helpers (documented deferral); four hand-rolled copies of epoch/lapse/deposit/probe logic | divergence surface — each copy must be re-derived per wire change; client side is adopted |
| F-DOOR2-6 | note | `libveridian/src/syscalls.rs:1620-1699` (`spawn_runv`) | final ARG's `ACK|pid` is shape-identical to a mid-push `ACK|next_seq`; the client cannot distinguish a wrong payload | pm is the trusted producer — a misbehaving server could hand back a wrong pid; latent under the threat model |
| F-DOOR2-7 | note | `shell/src/main.rs:417-438` (`pm_err_tag`) | tag table predates ERR codes 14/15/16 (`forbidden`, `proc-table-full`, `stale-binding`) | those typed refusals print as generic `err`; display-only |

## Non-findings (checked, sound)

- **Cap deposits on refusal arms:** pm revokes all deposits pre-dispatch every message (`revoke_deposits` loop-top); registry revokes all non-kept deposits per reply (`kept` flag); registry_srv revokes all on refused/default arms (post door1-corr). No refusal arm can retain a deposit.
- **Caller-claimed identity:** none — authority derives from kernel `sender_tid` (pm's tid-class + `domain_name_of` binding; registry's `member_owner` resolve) and kernel `badge` (registry/tmpsf write gates). Payload-claimed tids (NOTIFY_EXIT) are hints re-proved by `tcb_bind_thread`.
- **ARG/RUNV bounds:** `argc ∈ 1..=8`, `envc ≤ 8`, `seq` strictly ordered and `< argc+envc`, `spawn_entry_decode` strict, `DdenvArgs` fixed-width — no dynamic bounds arithmetic exists to overflow.
- **Stage/pull error-path state:** sender-scoped, lapsed on every non-ARG holder op, every holder ERR reply, CLOSE, and epoch end; `arm_rows`/`arm_budget` reset cursor+len on re-arm.
- **LOOKUP privilege:** crate registry's reply-deposit narrows to SEND-only at the kernel; scoped/membered gates fail closed; dead owners probe-tombstone before resolve.
- **Reserved-word checks** on RUNV `w[7]` / ARG `w[6..7]`: live only for over-declared sends, correctly layered behind the length gates.
- **proc-table `pid` collision:** pids are 1..≤`PROC_TABLE_MAX`(20) — the pid word can never alias the `0x77`/`0x78` sentinel band (F-DOOR2-3's teeth are name-words only).

## Verdict

**0 critical / 0 major / 1 minor / 6 latent-or-note.** The Wave-B/C handler surface holds its class: every authority decision rides kernel-written fields, every refusal arm is typed and deposit-clean, every stage is sender-scoped and lapse-bounded. The one minor (F-DOOR2-3) is a pull-alphabet collision reachable through a legal program name — typed but permanently wrong verdicts for `wait` on such names; the fix is a sentinel-shape change or a name-charset exclusion, a wire-contract decision for the orchestrator, not this lane. Two latents (F-DOOR2-1/-2) are a declared-length-gate asymmetry that today's kernel zero-fill already closes; F-DOOR2-4 records the frozen twin's divergence so no future re-aim inherits it silently; F-DOOR2-5/-6/-7 are note-class duplication/shape warts.

## Gate evidence

Verbatim tails in `kernel/logs/solo-integration/audit-door-2.cmd.txt`: r01a-host lib suite (from /tmp, `RUST_MIN_STACK=16777216`), `tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel --target x86_64-unknown-none` ×4 feature profiles + shared/shell/userland_rt/assistant/init/registry/bootcheck, and crate tests for veridian-vfs-core / microtensor-core / microtensor-kv-cache.
