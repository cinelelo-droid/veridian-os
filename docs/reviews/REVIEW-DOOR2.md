# REVIEW-DOOR2 — adversarial review of the door-2 corrective

Date: 2026-09-27. Branch `rev/door-2` off `hoplite/parion-f1e092d0` tip
`cb3b918c` (the corrective is merged: content commit `ca6bc3ce`
`door2-corr: ×1`, landing range `b63aaae7..ca6bc3ce` — tmpfs tombstone
fix + llm_agent handshake). Review lane — read-only: findings filed,
no code fixed (pin module + this report + ledger row + sidecar only;
zero production bytes moved). Commit `door2-rev-1: ×N`; pins module
`r_door2_rev1` (`kernel/tests/r01a-host/src/r_door2_rev1.rs`).

Under review: `docs/corr/DOOR2-CORRECTIVE.md` — the corrective for
`docs/audits/AUDIT-DOOR-1.md`'s two remaining door latents: F-DOOR-4
(tmpfs fd-generation alias at the saturating horizon) and F-DOOR-5
(llm_agent one-shot vision handshake, no sender discipline).

Verdict: **REVISE** — `0c/0M/1m/4n` (0 critical / 0 major / 1 minor /
4 notes). F-DOOR-4's tombstone closure verifies clean at mechanism
level — no bypass found. F-DOOR-5's mechanism is exactly as claimed
and its deposit discipline is complete, but the "shape-bounded
sender" provides **no sender authentication**: every conjunct is
either contract-public or satisfied by any live thread, and the
registry LOOKUP that hands out llm_agent's endpoint cap is
unauthenticated — the audit's "first message from any endpoint-cap
holder wins" exposure survives intact in kind; what changed is the
cost of a *malformed* consume (now swept + counted) and the deposit
hygiene, not *who* may win the handshake. The corrective documents
the residual honestly; the CLOSED label is what's contested.

| id | class | file:line | summary — evidence / reach | scope |
|----|-------|-----------|--------------------------|-------|
| R-DOOR2-REV1-1 | m | `llm_agent/src/main.rs:836-881`; `registry/src/main.rs:140-157,254+`; `vision_agent/src/main.rs:37-58` | the accepted "shape" is satisfiable by ANY domain: registry `OP_LOOKUP` answers "llm_agent" with a SEND-minted endpoint cap and no caller check (`fn lookup(name, probe_armed)` takes no sender argument — probe is owner-liveness, not caller authz); `sender_tid` is kernel-written but any real peer thread satisfies nonzero/≠self; label 0/badge 0/length 1/OP_PROCESS/zeroed tail/one cap are all sender-controlled contract bytes; the deposited frame only needs to be a frame the sender owns. A hostile domain still wins the handshake and supplies the mapped+echoed frame — attacker cost went from "send anything" to "send the public contract," i.e. ~nil | the audit finding's core mechanism persists; residual documented but "CLOSED" overstates |
| R-DOOR2-REV1-2 | n | `llm_agent/src/main.rs:836` (bare `ipc_receive` call); `kernel/src/syscall/mod.rs:450-735` | `ipc_receive`'s u64 return is ignored. Non-delivery returns — `u64::MAX` (bad cptr/out-ptr/sender-reuse/PeerGone/deposit-reject), `SYS_ERR_IPC_TIMEOUT`, `SYS_ERR_OBJECT_DESTROYED`, `SYS_ERR_IPC_CANCELLED`, `SYS_ERR_IPC_COPYOUT`, and the resumed-without-pending preserve-rax wake — leave `recv_out` stale except `words[0]` (the wrapper stores the return code there). Each is treated as a refusal: sweeps STALE `cap_slots[..min(count,3)]` (idempotent on the deposit window — harmless today) and burns a strike with no message delivered. A persistent kernel-side failure becomes a bounded 4096-iteration syscall spin, then fails closed. Not attacker-reachable (timeout/cancel need the receiver's own TCB caps — init-held), but a future legitimate spurious wake spends budget silently | robustness nit; bounded and fail-closed |
| R-DOOR2-REV1-3 | n | `kernel/src/syscall/mod.rs:631-637` ("copyout failed after commit") | on `SYS_ERR_IPC_COPYOUT` the kernel has ALREADY committed the deposits into llm's CSpace but never delivered the slot numbers — the refusal sweep cannot revoke caps it never learned → orphan caps persist per failed delivery. Requires llm's own out buffer to fail copyout mid-syscall (not attacker-reachable in practice); pre-existing C3 copyout-after-commit contract, outside this lane — recorded so the revoke-completeness claim is scoped to delivered-slot knowledge | kernel-level residual, not this lane's code |
| R-DOOR2-REV1-4 | n | `llm_agent/src/main.rs:851,870-881` | `cnode_revoke` releases the delivered cap copy but does NOT unmap: the accepted frame stays WRITE-mapped at `SHARED_VADDR` (0x6100_0000_0000) in llm's VSpace forever — a sender-owned frame remains a live writable alias in the agent's address space. Harmless today (`SHARED_VADDR` is touched only for the one 32-byte read; census of uses = decl + map + read), but if that vaddr is ever reused as scratch it aliases caller-owned memory | hygiene note; pre-existing shape (old code mapped identically) |
| R-DOOR2-REV1-5 | n | `llm_agent/src/main.rs:834-867`; `vision_agent/src/main.rs:112` | liveness parity, not regression: `ipc_receive` blocks forever on a silent vision_agent exactly as the old one-shot did — `VISION_RECV_BUDGET` bounds DELIVERED refusals, not time. Budget exhaustion is one-way: after 4096 strikes a later-arriving legitimate vision_agent frame is never consumed (fail-closed return, llm idles without vision input). Kill-work-factor rose 1 → 4096 invalid sends, but a conforming first send wins outright per R-DOOR2-REV1-1. Separately: a refused `ipc_call` sender (vision_agent's own shape) parks BlockedOnReceive awaiting a reply that never comes — refused callers self-wedge; attacker price is using bare `ipc_send`-style fire-and-forget instead | residual class unchanged; documented for the record |

## Verified closures (mechanism level)

### F-DOOR-4 — CLOSED, clean

The attack surface was probed four ways; all probes come back clean.

- **Tombstone is distinguishable.** Dead-slot encodings partition on
  `generation`: fresh/never-used slots sit at 0, spent-and-recyclable
  at 1..u32::MAX, tombstoned at u32::MAX — `!e.used && e.generation
  != u32::MAX` (tmpfs/src/main.rs:473) separates the spent class
  exactly. No other code path produces a dead slot at the ceiling.
- **No resurrection.** The ONLY post-init write to
  `files[*].generation` is the CREATE-recycle bump at :487
  (`files[f].generation =` assignment census = 1); the DELETE arm
  (:716-726) clears `used`/`len`/`name_len` and erases the arena span
  but never touches `generation` — verified by slicing the arm. The
  existing-name CREATE arm truncates in place without a bump
  (documented "position preserved" semantics — fds on the live file
  stay valid, correct). The second `saturating_add` (:700) is SEEK
  cursor arithmetic, not generation.
- **No cheap park.** Reaching u32::MAX requires a genuine delete +
  create recycle per increment — ~2^32 D3 round-trips per slot. No
  path writes the generation directly; the tombstone DoS vector the
  prompt asked about does not exist below the real horizon.
- **Aliasing impossible.** `fd_get` (:364-371) requires
  `file.used && file.generation == tf.generation`; two live fds alias
  iff a slot recycles without a bump — saturation + tombstone refusal
  removes the only such edge. An fd minted on the live gen==MAX
  occupant dies correctly at DELETE (`used` gates it) and can never
  be re-matched, since the slot is never re-admitted.

Residual by design (honest): a tombstoned slot permanently shrinks the
8-slot pool — the typed `D3_VFS_ERR_TOO_MANY_FILES` it answers is the
same bound the full table already returns, so the wire sees no new
failure class. The `f_door4_horizon_model` pin is a local lifecycle
simulation (the host harness cannot drive tmpfs) — adequate in
composition with the structural gate/ordering pins, noted for
completeness.

### F-DOOR-5 — mechanism verified, deposit discipline complete; closure is shape-level only

- **Kernel semantics checked against the claims.** `write_recv_output`
  (kernel/src/syscall/helpers.rs:366-395) copies the sender's full
  8-word array verbatim plus `deposited_count` and all three
  `cap_slots` — every real delivery fully overwrites `recv_out`, so
  the zero-tail conjunct is enforced against attacker-padded payloads
  (no stale-tail false refusal of a conforming message), and
  `extra_caps_count` is the kernel's deposited count (≤3;
  `resolve_send_caps` rejects >3 outright), making the
  `min(MAX_EXTRA_CAPS)` clamp belt-on-belt. `sender_tid` is captured
  inside the deposit commit hold (or carried in `pending_ipc` from
  deposit time) — unforgeable, and a died+reused slot cannot
  substitute its new occupant.
- **Exit-path enumeration — revocation is complete.** (a) accept:
  `break` → read 32B → revoke `cap_slots[0]`; `extra_caps_count == 1`
  is a shape conjunct, so all deposits are released. (b) refusal:
  sweep `cap_slots[..min(count,3)]` → strike → re-arm or
  budget-exhaust return — the sweep precedes BOTH exits. (c) map
  failure on a conforming shape rejoins the refusal leg and sweeps
  the bad cap. No exit path leaks a delivered deposit.
- **Wire unchanged.** vision_agent untouched (127-line census,
  `OP_PROCESS` + `extra_caps = 1` intact); llm `SYS_REPLY` census = 0,
  `ipc_receive` census = 2 (import + call site).
- **Scope clean.** The merge range `b63aaae7..cb3b918c` carries zero
  edits to `init/src/spawn_door.rs`, `init/src/main.rs`, or
  `init/src/proc_table.rs` — reserved-file discipline held (the range
  also folds `class3-r1-rev-1`'s review artifacts, which move no
  production bytes either).
- **Deferred identity is genuinely unreachable.** Verified: the
  registry's LOOKUP returns a SEND-minted cap, never an owner tid;
  `BOOT_DOMAIN_TIDS` is init-internal; `SYS_THREAD_ID` is self-only;
  and `tcb_bind_thread` needs a scratch TCB the loader mints only for
  `AgentKind::Registry` (init/src/loader.rs) — in the files this lane
  must not touch. The shape gate is the strongest in-scope
  discipline; the residual is architectural, not laziness.

### What the shape gate actually buys (the honest delta)

Real gains: malformed/confused messages no longer consume the
handshake (was: any first message); every refused deposit is revoked
(was: kept forever); the deposit must be a kernel-type-checked frame
(was: trusted); flooding costs 4096 deliveries instead of 1; the door
re-arms instead of dying on the first bad message.

Not bought: sender authentication (R-DOOR2-REV1-1) — any registry
client can still be the first conforming sender and supply the frame
llm_agent echoes and treats as vision input. If llm_agent ever acts
on the frame's content beyond a 32-byte serial echo, this residual
promotes from cosmetic to material.

## Pins (`r_door2_rev1`, declared once at lib.rs END)

- `f_door4_tombstone_hold` — predicate + ordering + `saturating_add`
  census 2 + sole `files[f].generation =` assign + DELETE arm carries
  no generation write + `u32::MAX` census 3 (re-derived at merged
  truth, not re-pinned from the corr lane's file).
- `f_door4_fd_gate` — the `used && generation == tf.generation`
  two-conjunct gate binds the alias-impossibility claim.
- `f_door5_shape_and_sweep` — all 8 conjuncts + clamp + sweep/strike/
  budget orderings + `VISION_RECV_BUDGET`/`cnode_revoke` censuses.
- `f_door5_recv_full_overwrite` — kernel copyout writes
  `words: message.words`, `extra_caps_count: deposited_count`,
  `cap_slots: *deposited_slots` — binds "no stale-field acceptance."
- `r1_shape_is_not_authentication` — FINDING pin: registry `lookup`
  takes no sender/caller argument (signature `fn lookup(&mut self,
  name: &ServiceName, probe_armed: bool)`) and vision_agent obtains
  the endpoint by name LOOKUP — a corrective that adds caller authz
  or sender identity flips this pin.
- `r2_nondelivery_burns_strikes` — FINDING pin: the `ipc_receive`
  call is a bare statement (return ignored) and the kernel's
  non-delivery error arms exist — a corrective that handles them
  flips this pin.
- `wire_unchanged`, `report_sections`, `lane_bookkeeping`,
  `reaim_census` — same shape as the corr lane's bookkeeping pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door2-rev-1.cmd.txt`
