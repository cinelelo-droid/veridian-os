# DOOR2-CORRECTIVE — `corr/door-2`

Corrective for `docs/audits/AUDIT-DOOR-1.md` (`audit/door-1`, verdict
0c/0M/0m/10 latent-or-note), scoped to the audit's two remaining door
latents. Production scope: `tmpfs/src/main.rs` and
`llm_agent/src/main.rs` only — `init/src/spawn_door.rs`,
`init/src/main.rs`, `init/src/proc_table.rs` are owned by in-flight
lanes and untouched.

## F-DOOR-4 (latent) — tmpfs fd-generation alias at the horizon — CLOSED

The audit found tmpfs fd minting bumps a per-slot generation with
`saturating_add` — at the `u32::MAX` ceiling (the counter is `u32` on
both `TFile` and `TFd`; the audit's `u64` was shorthand) a recycled
slot parks at the same generation forever, so an fd minted on the old
occupant aliases the next tenant: two live fds, one (slot,
generation) pair.

The fix keeps the saturating arithmetic — a stale snapshot can never
re-occur on a slot — and closes the ceiling at the *reuse* edge: a
dead slot parked at `u32::MAX` is a **tombstone**. The CREATE
free-slot scan's predicate is now
`!e.used && e.generation != u32::MAX`, so the bump only ever runs on a
slot proven below the ceiling. A slot that spent its horizon answers
the typed `D3_VFS_ERR_TOO_MANY_FILES` the ordinary slot bound already
carries — honest, because a tombstoned slot *is* a permanently spent
slot. No new wire code was added: the `D3_VFS_ERR_*` alphabet lives in
`shared/src/d3_contract.rs`, which is ABI-freeze-gated
(`tools/check-abi-freeze.sh` covers the manifest) — a fresh constant
would drift the freeze.

Pinned: tombstone predicate + ordering before the bump, unchanged
`saturating_add` / `D3_VFS_ERR_` censuses, and a behavior model that
drives a slot to `u32::MAX` and asserts the tombstone is never
re-admitted while a sub-ceiling slot still recycles
(`r_door2_corr::f_door4_tombstone_gate` / `f_door4_horizon_model`).

## F-DOOR-5 (latent) — llm_agent one-shot handshake — CLOSED (shape-bounded)

The audit found `wait_for_vision_agent` consumed the FIRST message
from any holder of the endpoint cap — no sender/badge probe — kept
the deposited cap, and died after one message.

`wait_for_vision_agent` is now a bounded re-arm loop under
`VISION_RECV_BUDGET` (4096 strikes — the same bound class as
vision_agent's own `LOOKUP_RETRIES`). Each delivery must match the
vision contract's exact delivered shape before its deposit is
touched:

- `sender_tid != 0 && != self_tid` — kernel-written on delivery,
  unforgeable; the sender is a real peer thread.
- `label == 0 && badge == 0` — vision_agent's endpoint copy is the
  registry's badge-0 SEND-only mint; a badged send did not arrive via
  the naming-service path.
- `length == 1`, `words[0] == OP_PROCESS`, `words[1..8]` all zero —
  `write_recv_output` copies the whole 8-word block and the
  undeclared tail stays zero from `MessageRegisters::one_word`, so a
  payload-padded message fails.
- `extra_caps_count == 1`, and that cap must map as a frame —
  `vspace_map_frame` type-checks the deposit kernel-side; a
  non-frame cap fails typed and rejoins the refusal path.

A refused message no longer consumes the one-shot: every deposit in
the delivered window is revoked (`cap_slots[..min(extra_caps_count,
MAX_EXTRA_CAPS)]` — a hostile count cannot read past the three-slot
array), a strike is counted, and the receive re-arms. Budget
exhaustion fails closed with a marker rather than hanging. On accept,
the consume order is read-then-release: the frame is mapped and read
out, then the delivered cap copy is revoked — no deposit outlives the
handshake.

### Sender identity — the documented residual

The task's preferred fix — probe the sender against vision_agent's
tid/badge — is not reachable: **vision_agent has no stable identity
visible to llm_agent.**

1. `sender_tid` arrives kernel-written and unforgeable, but there is
   no tid→name service: the registry's LOOKUP returns a SEND-minted
   cap, never an owner tid, and `BOOT_DOMAIN_TIDS` is init-internal.
2. There is no probe cap in the agent CSpace — `tcb_bind_thread`
   needs a scratch TCB the loader only mints for `AgentKind::Registry`
   (`init/src/loader.rs`), and minting one for agents lives in the
   files this lane must not touch. `SYS_THREAD_ID` yields only the
   caller's own tid.

So the accepted sender is bounded by the contract's delivered *shape*
— every conjunct above is kernel-written or kernel-verified — which
is the strongest discipline available without a caps/wire change.
Recorded here as the audit asked; if a naming service later exposes
sender identity, the shape gate composes with it rather than being
replaced.

### Wire delta: none

vision_agent's handshake bytes are unchanged — `words[0] =
OP_PROCESS`, `length == 1`, `extra_caps == 1`, one Frame deposit,
label/badge zero (verified, not assumed: the delivered `RecvOutput`
fields the new gate checks are exactly what vision_agent's
`ipc_call` sends). No reply channel was added on the llm side
(`SYS_REPLY` count stays 0) — the handshake is not silently broken;
the gate accepts precisely what vision_agent already sends.

## Re-aims

- `r_audit_door1.rs::latent_mechanism_pins`: doc block notes
  F-DOOR-4/-5 closed; `saturating_add == 2`, `ipc_receive == 2`,
  `tcb_bind_thread == 0` census cells unchanged and now assert the
  corrective rather than the latent. Marked `Re-aim (door2-corr)`.
- `r_audit_door1.rs::scope_line_census_exact`: `tmpfs/src/main.rs`
  728 → 743 (+15: tombstone predicate + gate comments);
  `llm_agent/src/main.rs` 893 → 951 (+58: shape gate + refusal loop +
  budget + release + doc). Marked `Re-aim (door2-corr)`.
- `r_llm_audit1.rs`: same `llm_agent/src/main.rs` cell 893 → 951 and
  the cluster total 1_669 → 1_727, both marked `Re-aim (door2-corr)`.
- `successor_admits` MODS/ROWS sorted inserts (`"r_door2_corr"` after
  `r_door1_corr`; `"| door2-corr |"` after `| door1-corr |`) plus the
  END decl block, all marked `Re-aim (door2-corr)`.

## Pins added (`r_door2_corr`, declared once at lib.rs END)

- `f_door4_tombstone_gate` — tombstone predicate present, ordering
  before the bump, `saturating_add` = 2 and `D3_VFS_ERR_` = 35
  censuses unchanged.
- `f_door4_horizon_model` — behavior model: a `u32::MAX` dead slot is
  refused as too-many-files and never re-admitted; a sub-ceiling slot
  still recycles with a bumped generation.
- `f_door5_sender_shape_exact` — every shape conjunct present;
  `VISION_RECV_BUDGET` census = 3; the frame map gates the read-out.
- `f_door5_deposit_discipline` — `cnode_revoke` census = 3 (import +
  refusal sweep + accept release), `MAX_EXTRA_CAPS` clamp present,
  sweep→strike→budget and read→release orderings.
- `wire_unchanged` — vision_agent handshake shape + 127-line census
  intact; llm `SYS_REPLY` = 0, `ipc_receive` = 2.
- `deferred_identity_absent` — `tcb_bind_thread` /
  `BOOT_DOMAIN_TIDS` = 0 in llm_agent (the residual can't silently
  land half-done).
- `report_sections`, `lane_bookkeeping`, `reaim_census`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door2-corr.cmd.txt`
