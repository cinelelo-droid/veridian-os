# DOOR-CONTRACT — the service-door discipline as one named contract

Lane `feat/door-contract` · commits `door-contract: ×N` · base
`hoplite/parion-f1e092d0`. Track U Wave C, item C1 of
`docs/plans/PLAN-TRACKU-NEXT.md`.

Factoring + docs only — **no wire change, no ABI drift**. The four
existing doors keep their code; this lane NAMES the contract and adds
the helper surface, it does not refactor the doors onto it (a later
lane adopts it).

## What is named

`d3` (`shared/src/d3_contract.rs` — vfs_server + tmpfs), `console`
(`shared/src/console_contract.rs`), `spawn` (`shared/src/spawn_contract.rs`
— `init/src/spawn_door.rs`), and `assist`
(`shared/src/assist_contract.rs` — `assistant`) each re-implement the
same service-door discipline:

- **HELLO-bound epoch** — `*_OP_HELLO` binds the epoch to the
  kernel-stamped `sender_tid` (envelope `out[0]`, unforgeable):
  single slot on the single-requester doors (`console`'s
  `session_tid`, spawn's `bound_tid`), a bounded table on the
  multi-session ones (d3's `D3SessionTable`, assist's
  `sid = epoch<<8 | slot+1` mint). VB1 max-of-intersection version
  negotiation (`door_negotiate_version` is the generic form); an
  empty window refuses `unsupported-version`, never falls back.
  Non-HELLO non-CLOSE on no epoch is the no-epoch refusal
  (`no-hello` / `no-session` / `bad-sid`); a foreign tid on a live
  epoch is `busy`; re-HELLO by the bound owner re-ACKs idempotently;
  CLOSE is owner-only and idempotent on a dead epoch (still ACK).
- **Deadline-armed reply-bound transport** — a request is one
  SYS_CALL of ≤8 words with `w[0]` = op; a reply is exactly one word
  `class | payload<<32` (`SYS_REPLY_RECV` refuses multi-word replies
  fail-closed). The serve loop is `recv_out` → `reply_one`
  (`ipc_receive` → `ipc_reply_recv` inside init/registry) — receive
  once, reply folds into the next receive, delivery failure loops
  on, never wedge. Client legs are deadline-armed
  (`call_deadline`, `IPC_REPLY_TIMEOUT_US` = 400 ms).
- **Staged NEXT pull** — a door that streams arms a staged cursor on
  the answering op (d3 `D3_OP_CHUNK`, spawn `ACK | rows<<32`, assist
  `TOKEN | len<<32`); each `*_OP_NEXT` is answered with the next
  staged word; the reply past the end is `*_OP_DONE` (an idle NEXT
  is the terminator by definition — assist's `bad-state` is its
  typed equivalent). The cursor lapses at the earliest of staged
  end / any non-NEXT op / any ERR to the owner / CLOSE / epoch end;
  a lapsed cursor serves nothing. Lapse is owner-scoped — a foreign
  tid's refusal is evaluated before lapse. console is the
  non-streaming member (READ serves byte-or-none inline).
- **Typed ERR alphabet** — every refusal is one word
  `*_OP_ERR | code<<32` from a closed per-door code set. The
  canonical leading roles `malformed`, `unsupported-version`,
  `unknown-op`, `no-epoch`, `busy` sit at ordinals 1..=5 in console,
  spawn, assist; door-local codes append at 6+. d3 is the
  pre-versioning member: `malformed`, `unknown-op`, `no-session`,
  `sessions-full` at 1..=4 — same closed-set rule, older ordinals.
- **`_*_PROBE_TCB_SLOT`_ probe-liveness reclaim** — a door that
  reclaims dead owners keeps a scratch TCB retyped once into its
  probe slot (`DOMAIN_SERVICE_PROBE_TCB_SLOT` = 103 in the
  domain-service band for vfs/tmpfs, `SPAWN_DOOR_PROBE_TCB_SLOT` =
  944 on the pm door, `REGISTRY_PROBE_TCB_SLOT` = 11 on the
  registry). `SYS_TCB_BIND_THREAD` on the scratch fails iff the
  tid→thread table has no entry — the tid is dead — and is read-only
  on a live thread (the scratch is never priority-configured;
  a-wave4-corr / m-WAVE4-3). A proven-dead holder is released
  exactly as its own CLOSE would; a parked-but-alive holder stands
  (`busy`); an unarmed probe refuses conservatively. assist's
  variant is declared lapse — at-capacity HELLO evicts the
  least-recently-touched session and the `sid|epoch` mint makes the
  evicted handle unresolvable; console carries no reclaim.
- **Loop-top deposit revoke** — every message may deposit ≤3 caps
  into the envelope tail (`out[12]`/`out[13..16]`); the wire
  reserve carries no authority on v1 and the domain CNode is
  bounded, so each message's deposits are revoked before dispatch
  on EVERY op (m-U-1).

## The named surface

`shared/src/door_contract.rs` carries the contract's doc and its
wire-geometry constants:

- `DOOR_REQUEST_WORDS` (8), `DOOR_REPLY_WORDS` (1),
  `DOOR_WORD_BYTES` (8);
- the envelope offsets — `DOOR_ENV_SENDER_TID` (0), `DOOR_ENV_LABEL`
  (1), `DOOR_ENV_DECLARED` (2), `DOOR_ENV_BADGE` (3),
  `DOOR_ENV_WORDS` (4), `DOOR_ENV_CAPS_COUNT` (12),
  `DOOR_ENV_CAP_SLOTS` (13) — and `DOOR_DEPOSIT_MAX` (3);
- the reply codec — `door_reply` / `door_reply_split` / `door_err` /
  `door_err_code` / `door_is_err` / `door_err_exact` (the pull-wire
  exact-word rule) — the packing the per-door `d3_vfs_val`,
  `console_reply`, `spawn_reply`, `assist_reply` each implement;
- the ERR roles — `DOOR_ERR_MALFORMED` ..
  `DOOR_ERR_BUSY` = 1..=5, `DOOR_ERR_LOCAL_BASE` = 6;
- `door_negotiate_version` — the VB1 max-of-intersection the
  per-door `*_negotiate_version` fns implement.

`userland_rt/src/lib.rs` gains the server-side legs:

- `door_request(w0, &out)` — envelope → `w[0..8]` image (word0 from
  the reply-bound carry);
- `door_revoke_deposits(&out)` — the loop-top revoke (≤
  `DOOR_DEPOSIT_MAX`);
- `door_tid_dead(probe_slot, tid)` / `door_probe_armed(probe_slot,
  self_tid)` — the `*_PROBE_TCB_SLOT` legs (bind fails iff the tid
  is gone; read-only on a live thread);
- `DoorEpoch` — the single-holder lattice: `admit_hello` (idempotent
  re-HELLO / proven-dead reap via the `probe_dead` closure /
  `Busy`), `gate` (`Admit` | `NoEpoch` | `Busy` | `Reap` — refusal
  evaluated before lapse), `close` (owner-only, idempotent-dead),
  `release`;
- `DoorPull` — the staged cursor: `arm(len)`, `next()` → staged
  index (self-lapses at the staged end), `lapse`, `armed`,
  `remaining`.

## Per-door conformance

| clause | d3 (vfs + tmpfs) | console | spawn | assist |
|---|---|---|---|---|
| epoch bind | `sess.bind(tid)` on `D3_VFS_HELLO` | `session_open`/`session_tid` on `CONSOLE_OP_HELLO` | `bound_tid`/`bound_name`/`epoch_ver` on `SPAWN_OP_HELLO` | `Session{owner: tid, sid}` on `ASSIST_OP_HELLO` |
| no-epoch refusal | `D3_VFS_ERR_NO_SESSION` | `CONSOLE_ERR_NO_HELLO` | `SPAWN_ERR_NO_HELLO` | `ASSIST_ERR_BAD_SID` |
| busy | (multi-session: per-session owner gate) | `CONSOLE_ERR_BUSY` | `SPAWN_ERR_BUSY` | (per-sid owner gate) |
| pull | `D3_OP_CHUNK` arm + `D3_OP_NEXT`/`D3_OP_DONE` | none (byte-or-none READ) | `Pull{words,cursor,len,armed}` + `SPAWN_OP_NEXT`/`DONE` | `armed`/`out_off` + `ASSIST_OP_NEXT`/`DONE`/`BAD_STATE` |
| ERR word | `d3_vfs_err(code)` | `console_reply(CONSOLE_OP_ERR, c)` | `spawn_reply(SPAWN_OP_ERR, c)` | `assist_reply(ASSIST_OP_ERR, c)` |
| probe reclaim | `DOMAIN_SERVICE_PROBE_TCB_SLOT` sweep on HELLO | none | `SPAWN_DOOR_PROBE_TCB_SLOT` on foreign HELLO | capacity eviction (declared lapse) |
| deposit revoke | `out[12]`/`out[13+i]` loop-top | same shape in `dispatch` | `revoke_deposits(&out)` | `out[12]`/`out[13+i]` loop-top |

## Standing constraint

No wire change and no ABI drift — the ABI-freeze gate
(`tools/check-abi-freeze.sh`) stays PASS with zero manifest rows
touched. The four doors' code is unchanged; the next service lands
on `door_contract` + the `userland_rt` helpers instead of
re-deriving the discipline, and pins cite the one surface.
