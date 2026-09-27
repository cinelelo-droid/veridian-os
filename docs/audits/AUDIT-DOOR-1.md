# AUDIT-DOOR-1 — userland IPC door/server message-handler audit

**Lane:** audit-door-1 · **Branch:** `audit/door-1` (off `hoplite/parion-f1e092d0` = `634a8ac4`) · **Read-only** on all production code. Groundwork for Track U Wave B (argv/spawn changes extend these doors).

## Method

Every userland `ipc_receive`/`ipc_reply_recv`/`reply_one`/`recv_out` serve loop and every non-syscall message consumer in the declared scope was read end-to-end. For each handler the field classifies: (a) the untrusted inputs (label, declared length, payload words, counts, badge, deposited cap slots), (b) whether each is bounds-checked before use, (c) reply-to-wrong-caller / stale-badge confusion, (d) cap-transfer handling on error paths (deposits revoked? left in slot?), (e) the op-code dispatch default arm (typed refusal vs fallthrough/silent drop), (f) authority model (kernel-delivered `sender_tid` vs badge vs payload-claimed identity). Verdicts: **conformant** (every field safe), **violation** (reachable defect), **latent** (defect class reachable only under conditions not produced today, or bounded/harness-scoped).

Wire context (`libveridian/src/types.rs:166-172`): `RecvOutput.out[0]` = kernel-delivered `sender_tid`, `out[1]` = label, `out[2]` = delivered word count (`1 + extra_words`), `out[3]` = badge, `out[4..12]` = payload words 0..8, `out[12]` = `extra_caps_count`, `out[13..16]` = `cap_slots[3]`. The serve idiom `w0 = reply_one(door, reply, &mut out)` (or `w0 = recv_out(door, &mut out)` first) runs reply-bound `SYS_REPLY_RECV`: the reply can only go to the current caller — **no wrong-caller path exists on any door that uses it** (vfs `vfs_server/src/main.rs:927`, tmpfs `tmpfs/src/main.rs:296`, console `console/src/main.rs:529`, assistant `assistant/src/main.rs:3494`, spawn door `init/src/spawn_door.rs:614`, registry `registry/src/main.rs:330`).

## Door census

| # | handler | transport | verdict |
|---|---|---|---|
| 1 | pm spawn door serve loop + SPAWN ops v1/v2 | `init/src/spawn_door.rs:673-881` | conformant |
| 2 | bootstrap registry (`registry_server_main`) | `init/src/registry_srv.rs:224-291` | **latent** (F-DOOR-2, F-DOOR-3) |
| 3 | `proc_table` bookkeeping (no message surface) | `init/src/proc_table.rs` | conformant (not a door) |
| 4 | registry crate serve loop (REGISTER/LOOKUP/UNREGISTER) | `registry/src/main.rs:160-358` | conformant + **latent** F-DOOR-1 |
| 5 | vfs_server D3 door (10 ops) | `vfs_server/src/main.rs:480-606,611-923` | conformant |
| 6 | tmpfs D3 door (11 ops incl. write family) | `tmpfs/src/main.rs:208-307,373-713` | conformant + **latent** F-DOOR-4 |
| 7 | console.elf provider door | `console/src/main.rs:224-543` | conformant |
| 8 | assistant door dispatch (14 ops) | `assistant/src/main.rs:1573-1833`, loop `:3501-3522` | conformant |
| 9 | llm_agent one-shot vision handshake | `llm_agent/src/main.rs:795-818` | **latent** F-DOOR-5 |
| 10 | vision_agent (client only — no receive) | `vision_agent/src/main.rs` | conformant (no surface) |
| 11 | init in-image harnesses (echo/shmem/fastpath/r01c2/cross-root/receiver_loop) | `init/src/main.rs` various | **latent** F-DOOR-6, F-DOOR-7 (test surface) |
| 12 | loader choreo notification threads (tcg / svc_revoke / pt) | `init/src/loader.rs:3850-4464` (now `bootcheck/src/choreo.rs`) | **latent** F-DOOR-8 (cap-scoped) — closed corr/door-8 |
| 13 | `userland_rt` IPC helpers (call/recv/reply/pull/lookup/register/D3-epoch) | `userland_rt/src/lib.rs:273-868` | conformant |
| 14 | `userland_rt::toolcall` exec + `ConfirmGate` (the `[[tool:]]` door) | `userland_rt/src/toolcall.rs:2998-3061,3115-3127,3362+` | conformant |
| 15 | `shared::d3_session` session table (bind/find/release/pull) | `shared/src/d3_session.rs` | conformant (mechanism) |
| 16 | shell door/toolcall **client** surface (no serve loop in `shell/src/main.rs`) | `shared/src/assist_toolcall.rs` + `shell/src/main.rs` | conformant (client-only) |

Not serving (out of scope, verified by inspection): `assist_engine` (pure compute), `ipc_copyout`/`ipc_timeout` (kernel conformance domains), all `user/*` programs (clients), `conformance/assist` (host tests).

## Per-handler detail

### 1. pm spawn door — `init/src/spawn_door.rs` — conformant

- **Untrusted fields:** `w0` (op), `w[1]` version window word, `w[2]` features word, `w[3..8]` arg words, `out[2]` length, `out[0]` sender_tid, deposit window `out[12..16]`. Payload-claimed identity exists nowhere on the wire — all authority derives from `out[0]`.
- **HELLO** (`:688-728`): `w[1]` mid-u16 stray-bits check + `ver_min > ver_max` → malformed; `w[2] != 0` → malformed; `out.length < 3` → malformed; dead-tid reclaim probes the bound TCB (`tcb_bind_thread` at `:701-710`, scratch probe only — read-only); `bound_tid != 0 && != sender` → busy; `spawn_negotiate_version` → unsupported-version or binds `bound_tid = sender`, `bound_name = domain_name_of(sender)`, `epoch_ver`. Reserved-word laxity: `w[3..8]` are not zero-checked (assist door checks `w[4..8]`) — see F-DOOR-9.
- **Epoch model:** non-HELLO/CLOSE without epoch → `no-hello`; foreign `sender != bound_tid` → `busy`. Authority gate `:785-791`: RUN/KILL/BUDGET require `is_pm_spawn_client(bound_name)` (`PM_SPAWN_CLIENTS = &["shell"]` `:186`; `domain_name_of` reads the write-before-publish `BOOT_DOMAIN_TIDS` table `:145-178`, fail-closed on overflow). LIST/STATUS/NEXT/CLOSE ungated (read-only/self ops). CLOSE `:730-739` owner-only, idempotent ACK.
- **RUN** `:404-525`: name charset+length bound, tar-resolve `user-<name>.elf`, `elf_demand_pages + 5 > SPAWNED_STAGE_SLOTS` → too-large, pool acquire → claims-free spawn; proc-table-full → rollback → `spawn-failed` (no half-claimed pool entry).
- **KILL** `:544-604` (v2-gated): no-such-pid / already-exited / not-spawned / stale-binding (probe TCB dead) / kill-failed — typed each.
- **BUDGET** (v2-gated) arm_budget; LIST arm_rows(0,count); STATUS reap+find_pid→arm_rows; NEXT staged pull or DONE; **default → `SPAWN_ERR_UNKNOWN_OP`** `:858-864`.
- **Cap handling:** `revoke_deposits(&out)` `:681` (impl `:395`) before every dispatch — deposits never reach op arms; no error path can keep a cap.
- **Liveness:** `reap_dead_bands` runs on STATUS/RUN entry; LIST serves the documented optimistic `live` field between exit and next reap (`proc_table.rs` header) — recorded as a consistency note, not a defect.

### 2. bootstrap registry — `init/src/registry_srv.rs:224-291` — latent

Legacy pre-crate service in its own `.registry_srv.text` section, raw-asm syscalls, send-only wire (clients SYS_SEND; replies only via the caller's deposited endpoint on LOOKUP).

- **REGISTER `:251-262`:** requires `extra_caps_count >= 1` (msg cap) and `count < 16`; stores `(name, cap_slots[0])`. On full table OR missing cap the message is **silently dropped** — no reply word exists on any REGISTER arm (wire is send-only so today's callers don't hang, but see F-DOOR-2).
- **LOOKUP `:264-288`:** walks the table; on hit sends the stored cap through `cap_slots[0]` — the *caller's own deposited endpoint* — via `registry_srv_send_raw` SYS_SEND. Reply target is sender-supplied, so there is no privilege gain (a forged reply endpoint costs the sender its own cap), but see F-DOOR-3.
- **No default arm:** unknown `w0` falls through the `if/else if` chain and the loop continues — silent swallow (F-DOOR-3).
- **Cap handling:** `cnode_revoke` appears **0 times** — every deposited cap (refused REGISTERs included) stays in the receiver CNode slot forever (bounded leak until cnode exhaustion, then kernel-side deposit failure).
- **Authority:** none — world-writable naming, no tid/badge check. By design for the bootstrap naming service; documented.

### 3. proc_table — `init/src/proc_table.rs` — conformant (not a door)

Pure static-table bookkeeping: `PROC_TABLE_MAX = 20`, `record` strips `.elf`/truncates to 32B, `row_word` returns 0 out of band, `mark_exited`/`mark_killed` scan the live band row. No IPC surface — the door's bookkeeping backend only.

### 4. registry crate — `registry/src/main.rs:160-358` — conformant + latent

- **REGISTER `:207-215`:** `out.badge != 0` → status 5 — the **only badge read for authority in the whole userland surface** (spawned programs carry WRITE+badged registry copies → denied; init-origin clients present badge 0). `RegisterRequest::from_message` requires `length >= 5` + wire-formed name. `sweep_bounded` (4-probe lazy leg) before the NAME_TAKEN consult — a dead owner's row is released before a false duplicate verdict. `extra_caps_count > 0` required else status 4; full table → `sweep_dead` then status 3. Stores `(name, cap_slots[0], sender_tid)`.
- **LOOKUP:** per-hit **owner liveness probe** via the init-minted `REGISTRY_PROBE_TCB_SLOT` scratch TCB — a dead owner releases the row and answers NOT_FOUND (never serves a stale cap).
- **Deposits:** `kept` flag `:298` — only a successful REGISTER keeps `cap_slots[0]`; every other message's deposits are revoked `:299-303`; `release()` revokes the stored cap. Error paths cannot leak.
- **Reply cap:** declared `CapType::Endpoint`/`WRITE` but only `object_ref` marshals — the kernel narrows to the resident∩WRITE (SEND) on delivery `:307-338`.
- **Default:** unknown op → status 2.
- **F-DOOR-1 (latent):** REGISTER stores `cap_slots[0]` with **no cap-type check** — any depositable cap type (frame, cnode, tcb…) registers under a name and is relayed to every LOOKUP'er WRITE-narrowed. A non-endpoint cap fails typed at `ipc_call`, so reach is squatting/DoS-shaped distribution of the registrar's own caps, not privilege escalation — but the relay launders cap types through the naming service.

### 5. vfs_server — `vfs_server/src/main.rs` — conformant

- **Loop `:497-606`:** deposit revoke `:504-509` before dispatch; `tid = out[0]`; HELLO `out[2]`-gated → `sess.bind(tid)`; sessions-full → probe-armed dead-tid sweep (release fds + zero `SESS_STAGE[idx]`) → retry → `D3_VFS_ERR_SESSIONS_FULL`; D3_OP_CLOSE owner-session release + fd close + stage zero, idempotent ACK; other ops `sess.find(tid)` → no-session; `serve_op` lapse-pulls first on every non-NEXT op.
- **Per-op `out[2]` length gates `:638-648`** — every arm declares its required arg-word count; a short declared length → `short_args` malformed, never zero-filled args.
- **fd discipline (A-V1-2):** `out[5] >= D3_VFS_MAX_FDS` before the `+1` token on READ/READ_BULK/CLOSE/SEEK (`:704, :738, :762, :858`) — `u64::MAX` cannot wrap into the table's 0 sentinel.
- **LS/STAT/OPEN:** `d3_wire_name_ok` (interior-NUL refuse, A-V1-6) + `d3_wire_len_ok` (sentinel-class lengths unservable, F-VFS-REV-1-M2) + `d3_wire_name_ok` on blk-image dirents (`:813`, fail-closed per-row abort — pinned never-skip); stage bound `wlen + need > buf.len()` break.
- **SEEK `:856-910`:** whence alphabet checked; offset clamped through `stat` to `0..=size`.
- **Write ops:** `CREATE|WRITE|DELETE` → `D3_VFS_ERR_READ_ONLY` `:914-917` (R-U-4); **default → `UNKNOWN_OP` `:918`**.
- **Authority:** tid-bound sessions only; `out.badge` is never read for authority (only the registry-client legs write `badge: 0`).

### 6. tmpfs — `tmpfs/src/main.rs` — conformant + latent

Same D3 shape as vfs plus the write family:
- **Per-op `out[2]` gates `:389-399`** (WRITE requires the full 8 words); NEXT pull `:400-414` zero-pads the tail (F-D3-A-5).
- **Names:** `d3_wire_name_ok` on OPEN/CREATE/STAT/DELETE; `nlen == 0` refuses CREATE.
- **fds:** generation-bound `fd_get` `:356-371` — DELETE invalidates open fds; `sess.owns_fd(idx, fd+1)` required.
- **WRITE `:545-580`:** `len == 0 || len > TMPFS_WRITE_CAP` → malformed; `cursor > file.len` → malformed (contiguous-only); `cursor + len > TMPFS_FILE_CAP` (8192) → file-too-large; payload `out[7..12]` verbatim.
- **CREATE `:434-477`:** dup name → truncate-in-place (recorded semantics); free-slot scan → `TOO_MANY_FILES`; `files[f].generation = saturating_add(1)` `:465`.
- **F-DOOR-4 (latent):** the saturating generation can *stay* `u64::MAX` across recreates — an fd minted on a `gen == u64::MAX` file survives a subsequent delete+create on the same slot (aliasing needs 2^64 slot recycles — the same horizon class as the kvcache epoch wrap, recorded honest).
- **Default → `UNKNOWN_OP` `:709-712`.**

### 7. console.elf — `console/src/main.rs:224-543` — conformant

- Deposit revoke `:257-258` before dispatch. HELLO stray-bits check `w[1] & 0xffff_0000_ffff_0000` → malformed; `ver_min > ver_max` → unsupported-version; `CONSOLE_VERSION_MIN/MAX = 1/1`; single-requester session — `*session_open && sender != session_tid` → busy.
- CLOSE owner-only + ACK-on-dead-epoch; non-HELLO without session → no-hello; foreign tid → busy.
- WRITE: `len == 0 || len > CONSOLE_CHUNK_BYTES` (48, fits `w[2..8]` exactly) → malformed. FLUSH spin-bound.
- **Default → `unknown-op`.** Authority = kernel tid; badge never read.

### 8. assistant door — `assistant/src/main.rs:1573-1833` — conformant

The most structurally hardened door in the surface:
- **HELLO `:1577-1693`:** `vmin > vmax` → malformed → unsupported-version; flag alphabet `w[3] & !ASSIST_FLAGS_KNOWN` → malformed (+ v1 rejects nonzero flags); `w[4..8]` reserved-zero checked; `w[1]` mid-u16 stray-bits checked; idempotent re-HELLO via `find_owner(tid)`; RESUME loads the transcript keyed on `tid`'s own lineage only; sid mint = `epoch << 8 | slot + 1` — slot epoch bumps on every install, so a stale sid cannot resolve a re-minted session inside the 2^24-mint horizon (`:1644-1648`; the wrap is itself masked to the 24-bit epoch field — documented horizon, see F-DOOR-9).
- **Dispatch `:1695+`:** `assist_op_known(op)` else unknown-op; `(w[1] >> 32) != 0` → malformed; CLOSE idempotent ACK on unresolvable sid; `find_sid` → bad-sid; **`s.owner != tid` → busy — authority is the kernel-delivered tid, never a payload field**; non-NEXT ops lapse any armed pull.
- **Bounds:** PROMPT `byte_len <= ASSIST_CHUNK_BYTES` + `max_new <= ASSIST_MAX_NEW_TOKENS` (256); CHUNK `off > PROMPT_MAX.saturating_sub(ASSIST_CHUNK_BYTES)` → oversize (no wrap arithmetic); COMMIT `total > s.staged` → malformed (staged fidelity); NEXT armed-state gate → bad-state/DONE; SAVE v2-gated.
- **Loop `:3501-3522`:** `out[12] > 0` → `cnode_revoke` per slot `:3511-3516`; `w.copy_from_slice(&out[4..12]); w[0] = w0`; `dispatch(out[0], &w)`; `reply_one` bound. The mbx phase-A leg runs the same dispatch under `MBX_TID` — in-domain plumbing, not a wire surface.
- **Default → `unknown-op` `:1829`.**

### 9. llm_agent — `llm_agent/src/main.rs:795-818` — latent

`wait_for_vision_agent`: **one** `ipc_receive`, checks `words[0] == OP_PROCESS && extra_caps_count > 0`, maps `cap_slots[0]` WRITE at a fixed `SHARED_VADDR`, prints ≤32 bytes to serial, then never serves again. **F-DOOR-5 (latent):** no sender/badge check — the first message from *any* endpoint-cap holder consumes the single handshake; the deposited cap is trusted to be the scratch frame (kernel type-checks the map — a non-frame cap fails typed, so the exposure is self-inflicted content echo of whatever frame the sender supplied); the deposit is never revoked and the door dies after one message. Prototype one-shot surface — harden before it becomes a loop.

### 10. vision_agent — conformant (client only)

Pure client: lookup → map scratch frame → send OP_PROCESS + frame cap → bounded `LOOKUP_RETRIES = 4096`. No receive surface.

### 11. init in-image harnesses — `init/src/main.rs` — latent (test surface)

- `echo_server_main` `:886-970`: R01B3/ECHO label dispatch, `length <= 8` checksum bound `:929`, unknown labels silently dropped; the reply deposits the cap at **cptr = checksum** `:937-943` (a sender-derived cspace index — kernel resolves an almost-certainly-empty slot; send failure ignored). Harness quirks.
- `receiver_loop` `:1882-1914`: label `0x200` cap-transfer messages `continue` **without revoking the deposit** — per-message CNode slot accumulation on the bootstrap probe endpoint (bounded; deposits fail kernel-side once the CNode fills).
- `shmem_server_main` `:1156` (notification+shared-queue echo), `fastpath_server_entry` `:3000` (reply-bound xor echo), `cross_root_frame_worker`/`r01c2_*`/`sender_loop` — feature-gated or phase-limited validation fixtures, all bounded-checksummed echoes.
- Only production arm: `arm_spawn_door` `:2787`.

### 12. loader choreo threads — `init/src/loader.rs:3850-4464` — latent (cap-scoped)

`tcg_choreo_thread` / `svc_revoke_choreo_thread` / `pt_choreo_thread` are `sys_wait`/`sys_signal` notification-bit channels: `seen |= got` OR-accumulate, no message words, no caps, no sender identity — any holder of the d2i notification cap can set protocol bits early (advancing choreography prematurely). Consequence is bounded to the choreography state machine and to cap holders — **F-DOOR-8 (latent)**: record the trust assumption explicitly before Wave B reuses these channels.

*Post-audit closure (corr/door-8, `docs/tracku/DOOR-8.md`):* the threads moved to `bootcheck/src/choreo.rs` during Wave A. The cap census was re-run on the current tree: each sync notification has exactly three caps (init's retype original, the domain's spawn mint, bootcheck's sweep copy) and the doorbell two — but the bootcheck gauntlet's test fixtures held ALL-rights copies of **bootcheck's own root CNode cap** as their slot-0 "self" caps, and multi-level cptr descent made every bootcheck-root cap (all seven choreo notifications) reachable by fixture children. Both halves of the finding were fixed: the four fixture self-cap copies now install each child's *own* root cap (`cnode_copy(0, ..)` → `cnode_copy(X, X, ..)`), and the pt i2d word's IOAPIC badge moved `0x32` → `1 << 45` (it had collided with `PT_I2D_RECLAIMED`). The cap set is now provably closed over {init, domain, bootcheck}; sender discrimination rides disjoint bit fields (protocol `0..7`, gens `8..39`, IRQ badges `40..45`), since `SYS_WAIT` carries no badge.

### 13. userland_rt IPC helpers — `userland_rt/src/lib.rs:273-868` — conformant

- `call_deadline_us` `:273-324`: shared `decode_cap_transfer_window` refuses the None-hole (F-INIT-1-1); bounded call.
- `call_words(_deadline)` `:336-357`, `recv_out` `:363` (SYS_RECV into the 16-word out), `reply_one` `:390` (SYS_REPLY_RECV), `next_word(_deadline)`.
- `pull_bounded` `:525-552`: want-bounded window; honest Ambiguous/Overrun/Lapsed/Done verdicts — no sentinel collapse. `d3_pull_bounded` `:558`, `vfs_read_bulk` `:585-632` (ERR terminator classifies typed; Overrun → IO fault).
- `lookup_service` `:641` / `register_service` `:664`: bounded retries.
- D3 held-provider epoch table `:693-868`: fail-closed on table overflow.

### 14. toolcall exec + ConfirmGate — `userland_rt/src/toolcall.rs` — conformant

- `exec` `:2998-3061`: all read verbs ungated; the mutation family (`Run|Confirm|Edit|Script|History|Vars`) → `RefusedReason("confirm-required")` — never reaches a door arm.
- `tool_loop` mutation path `:3362+`: `run_verb_ok` union alphabet + whole-line `run_line_ok` chain/substitution gate **before** any `propose`, `TOOL_RUN_MAX` bound; `gate.propose` Approve rebuilds `[[tool:confirm:<line>]]` client-side and re-parses through `parse_emission` — it must land `Confirm{same line}` verbatim else confirm-required; confirm tags parsed from raw model emissions always refuse (`exec` arm Confirm → confirm-required). Edit rides the same gate.
- `ConfirmGate` trait `:3115-3127` (propose/exec_line/exec_edit/exec_script/exec_script_ro — the RO leg enforces `SCRIPT_RO` at dispatch, the F-SV1-3 fix); `NoConfirm` refuses everything.
- `assist_turn` `:231-421`: armed-length bounded pull, lapsed-drain sentinel bound, stale-ERR retry bound `ASK_STALE_MAX` + ABORT lapse.

### 15. shared::d3_session — `shared/src/d3_session.rs` — conformant (mechanism)

`D3SessionTable` (`MAX_SESSIONS = 4`): bind idempotent on same tid, `find(tid)` gates all ops, `release` returns owned fds for server-side close, `owns_fd` bad-handle guard, `arm_pull` clamps `len.min(D3_BULK_MAX)`, `lapse_pull`, `pull_next` bounded cursor.

### 16. shell door/toolcall surface — client-only, conformant

`shell/src/main.rs` contains **no** `ipc_receive`/serve loop — every door interaction is the client half (`shared/src/assist_toolcall.rs` parses the model's `[[tool:]]` emissions; `userland_rt/src/toolcall.rs` gates them). The adversarial surface is the emission parser → classifier → ConfirmGate chain, covered by shellverbs-rev-1/shellverbs-r1-corr; `script_ro_stage_ok` remains the security boundary (byte-identical post-corr).

## Findings

| id | class | site | summary | reach |
|---|---|---|---|---|
| F-DOOR-1 | latent | `registry/src/main.rs:236` (stores `cap_slots[0]`), `:307-338` reply mint | REGISTER never type-checks the deposited cap; LOOKUP relays WRITE-narrowed copies of **any** cap type to requesters | a badge-0 registrar launders its own caps through the naming service; resolver `ipc_call` fails typed on non-endpoints → squatting/DoS shape, not escalation |
| F-DOOR-2 | latent | `init/src/registry_srv.rs:251-262` | refused REGISTER (full table or missing cap) is silently dropped **and** its deposited cap is never revoked (`cnode_revok` = 0 in the file — no deposit is ever revoked) | bounded CNode-slot accumulation; send-only wire means no caller blocks today, but any future CALL-style client would hang |
| F-DOOR-3 | latent | `init/src/registry_srv.rs:289` (loop tail) | no default arm — unknown `w0` is silently swallowed; LOOKUP replies through the caller-deposited endpoint (`:279-288`) rather than a bound reply channel | legacy send-only wire; reply target costs the sender its own cap (no privilege gain); diverges from the reply-bound discipline every other door uses |
| F-DOOR-4 | latent | `tmpfs/src/main.rs:465` (`saturating_add`), fd check `:356-371` | generation saturates at `u64::MAX`; an fd minted on a `gen == MAX` file survives a subsequent delete+create on the same slot | 2^64 slot recycles — same documented horizon class as the kvcache epoch wrap |
| F-DOOR-5 | latent | `llm_agent/src/main.rs:795-818` | one-shot handshake: no sender check, trusts deposited cap type, never revokes the deposit, never re-arms | first message from any endpoint holder wins the single slot; self-inflicted frame echo (≤32B to serial); DoS-shaped; prototype surface |
| F-DOOR-6 | latent | `init/src/main.rs:1898-1903` | bootstrap `receiver_loop` label `0x200` messages keep the deposited cap (never revoked) | per-message slot accumulation on the test endpoint until cnode exhaustion |
| F-DOOR-7 | latent | `init/src/main.rs:937-943` | echo_srv replies deposit `cap_slot = checksum` — a sender-influenced cspace index | resolves an almost-certainly-empty slot; send error ignored; harness-only |
| F-DOOR-8 | latent | `init/src/loader.rs:3850-4464` (moved to `bootcheck/src/choreo.rs`, Wave A) | choreo threads consume raw notification bits with no sender discrimination — any d2i-notif-cap holder can advance choreography early | cap-holder-scoped; bit-bounded protocol — **closed by corr/door-8** (`docs/tracku/DOOR-8.md`): holder census closed {init, domain, bootcheck}; fixture self-cap leak sealed; IRQ badge disjoint |
| F-DOOR-9 | latent | `init/src/spawn_door.rs:688-728` (HELLO: `w[2]`+`length` checked, `w[3..8]` ignored) | spawn HELLO does not zero-check reserved words `w[3..8]` — the assist door's strict `w[4..8]` shape is not matched | forward-compat laxity: a future extension field could silently collide with garbage a client already sends; tighten or document before the wire grows |
| F-DOOR-10 | note | `init/src/proc_table.rs` header + `spawn_door.rs:796` (LIST) | LIST serves the optimistic `live` field between a child's exit and the next reap; STATUS/RUN reap on entry | documented window; BUDGET's `used`-band count stays accurate because release — not reap — frees bands |

**Previously-filed residuals** (recorded, not re-counted): spawn-door epoch starvation via a live parked holder (A-I1-6, sanctioned); pm door single-requester serialization (by design).

**Tally: 0 critical / 0 major / 0 minor / 10 latent-or-note.** No violation found: every production door bounds-checks untrusted fields before use, runs reply-bound `SYS_REPLY_RECV` (no wrong-caller path), revokes deposited caps on all paths (except the two legacy/test surfaces), refuses unknown op-codes with a typed error, and derives authority from the kernel-delivered `sender_tid` — the single exception being the registry's `badge != 0` REGISTER gate, which is itself deliberate (badge marks spawned-program registry copies).

## Merge parity — `634a8ac4` production hunks

`git diff 634a8ac4^1 634a8ac4 -- shell/src/main.rs shared/src/assist_toolcall.rs` (vs the base parent `11f7f9ac`): 62 +/- lines — all three F-SV1 corrective hunks present: the `mktemp` `MKTEMP_X_MAX = u64::BITS / 4` bound + refusals, the `split` `div_ceil` chunk arithmetic, and the `script_head_class` ReadOnly arm as a pure `SCRIPT_RO_VERBS` projection. `git diff 634a8ac4^2 634a8ac4` (vs the corr parent `3c397cf5`) on the same files: +5 lines — only the a-class2-corr `SHELL_VARS_MAX == 16` const-assert comment block at `shell/src/main.rs:7811`; `shared/src/assist_toolcall.rs` zero diff. **Both sides preserved** — no production hunk lost in the merge.

## Wave B readiness

Mappings from the Track U rulings to the door legs that must change or be hardened **before** the extensions land:

1. **`SPAWN_OP_RUNV` (argv+envp block):** RUN's wire shape carries only `w[1..5]` (name); argv/envp cannot ride 8 words → needs a cap-transferred argv frame or a staged block. The spawn door currently revokes **all** deposits unconditionally before dispatch (`revoke_deposits`, `spawn_door.rs:681`) — RUNV requires parse → claim → revoke-unused ordering (the registry's `kept`-flag pattern is the model to copy). Client-side `decode_cap_transfer_window` already exists in `userland_rt`. The `length < 3` HELLO gate and the F-DOOR-9 reserved-word laxity must be resolved first — a v3 extension needs the reserved-word discipline assist already has.
2. **Kernel-carried exit status + pm `wait()`:** the pm door is reply-bound single-epoch — a blocking WAIT would park every pm client on one epoch. Shape: pull-style WAIT (arm like STATUS and let NEXT serve the eventual row) or per-pid pull — do not add a blocking arm. `proc_table` gains an exit-code field fed by the §8 kernel amendment; LIST's optimistic `live` window (F-DOOR-10) must be closed for rows a wait() has reaped.
3. **Separate `pm.elf` domain holding delegated spawn authority:** the authority map is `domain_name_of` over `BOOT_DOMAIN_TIDS` (`spawn_door.rs:145-178`) — a **boot-only** table written by init's driver loop. A pm.elf spawned as a pool program lands in `pool.tids` → `tid_is_spawned` → FORBIDDEN: a spawned pm could never itself RUN. The delegation split needs (a) `is_pm_spawn_client`/the PM class rebound to pm.elf's recorded domain, (b) pm to hold band-retype + `tcb_delete` authority over spawned bands (today init's own untyped/CNode roots do this), and (c) the door itself to move or be proxied — `arm_spawn_door` is init's serve loop. Decide whether pm inherits the BOOT_DOMAIN_TIDS entry or a new delegation record type.
4. **tmpfs exec only with explicit exec permission:** D3 has no permission bits — `d3_contract.rs` gains an exec flag/attr word; CREATE/WRITE need a chmod-class op or an attr word on CREATE (wire amendment — bump the D3 version window, keep `unknown-op` typed for old clients). Enforcement lands wherever the ELF source is read: spawn resolves `user-<name>.elf` from the initramfs today — if Wave B moves exec-able images onto tmpfs, the spawn path gains a provider-side exec-bit check, and `shell`'s run/source resolution should consult it too.
5. **Registry leases cleaned on owner death:** the registry crate already implements this (per-hit owner probe on LOOKUP + `sweep_bounded`/`sweep_dead` on REGISTER) — the ruling **formalizes** existing behavior: pin it in the contract doc and make sure the bootstrap `registry_srv` (no probes at all) is either retired from the Wave-B path or gains the same owner-death release before it becomes the naming service for spawned domains.
6. **Cross-cutting (adopt before extending):** the conformant-door invariants this audit verified — per-message deposit revocation, `out[2]` arg-length gates per op, tid-bound epochs with dead-tid reclaim probes, fail-closed default arms, authority from `sender_tid` only — should be stated as the Wave-B door contract; any new handler that can't satisfy all six needs an explicit deviation record.

## Pins added (`r_audit_door1`, declared once at lib.rs END)

- `door_census_exact` — per-file serve-loop/deposit-revoke/probe counts measured on this tree (pins the enumerations above to the code).
- `err_alphabet_census` — `SPAWN_ERR_`/`D3_VFS_ERR_`/`ASSIST_ERR_`/`CONSOLE_ERR_` occurrence counts per door.
- `report_sections` — the report's verdict/finding/parity/readiness sections bound.
- `lane_bookkeeping` — END-row/END-mod/MODS/ROWS/sidecar/`Re-aim` discipline.

## Gates

`cargo test --no-run` first (clean); `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`; `bash tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel -p init -p registry -p shell` — verbatim tails in `kernel/logs/solo-integration/audit-door-1.cmd.txt`.
