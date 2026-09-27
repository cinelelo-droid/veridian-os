# DOOR1-CORRECTIVE — `corr/door-1`

Corrective for `docs/audits/AUDIT-DOOR-1.md` (`audit/door-1`, verdict
0c/0M/0m/10 latent-or-note), scoped to the bootstrap registry's two
latents. Production scope: `init/src/registry_srv.rs` only — no other
production file touched.

## F-DOOR-2 (latent) — refused REGISTER drops deposits — CLOSED

The audit found `cnode_revok` = 0 in the file: every deposited cap —
refused REGISTERs included — stayed in the registry CNode slot window
forever (bounded accumulation until kernel-side deposit failure).

The file now carries two `.registry_srv.text` helpers:

- `registry_srv_cnode_revoke(cptr)` — SYS_CNODE_REVOKE through the
  existing `registry_srv_syscall` path (no new `asm!` site).
- `registry_srv_revoke_deposits(out, skip)` — sweeps the delivered
  `cap_slots` window `cap_slots[skip..min(extra_caps_count,
  IPC_MAX_EXTRA_CAPS)]`. The `IPC_MAX_EXTRA_CAPS` clamp matters: the
  receive struct only has three slots, so a hostile `extra_caps_count`
  cannot drive reads past the array.

Call sites, one per deposit-retaining hole:

- REGISTER **accepted**: `revoke_deposits(out_ptr, 1)` — `cap_slots[0]`
  is the registered cap the table stores; surplus deposits are
  released.
- REGISTER **refused** (missing deposit OR full table):
  `revoke_deposits(out_ptr, 0)` before the drop — the refusal branch is
  new.
- LOOKUP tail: `revoke_deposits(out_ptr, 0)` **after** both reply-send
  legs — the caller's deposited reply endpoint is released once the
  answer (hit cap-transfer or miss word) is sent.
- default arm: `revoke_deposits(out_ptr, 0)` (see F-DOOR-3).

The wire stays **send-only**: no reply was added on any arm, so
existing SYS_SEND callers do not hang and no wire contract changed.

## F-DOOR-3 (latent) — no default arm — CLOSED (revoke-and-drop)

Unknown `w0` previously fell through the `if/else if` chain and was
silently swallowed. The dispatch now ends in a catch-all `else` that
revokes deposits and drops. A *typed* refusal was deliberately not
added: replying would require a reply-bound channel the send-only wire
does not have — that is a wire-contract change, out of scope per the
task's "still send-only" bound.

The second half of F-DOOR-3 — LOOKUP replies through the
caller-deposited endpoint rather than a reply-bound channel — is left
as-is **by design of the wire contract**: rerouting replies to a bound
channel changes the wire (callers would have to SYS_RECV instead of
receiving an async send on their own endpoint). The audit itself marks
the shape as costing the sender its own cap, not a privilege gain.
Documented, not changed.

## Deferred to Wave C — name-owner liveness sweep

The task allows adding a `sweep_bounded`-style owner-liveness sweep on
REGISTER consults **only if** it needs no new caps and no wire change.
Both prerequisites fail in `registry_srv`:

1. **No probe cap.** The registry crate's sweep runs
   `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, owner_tid)` on a scratch
   TCB minted WRITE|REVOKE into the *registry crate's* CSpace by the
   loader (`init/src/loader.rs` — the `AgentKind::Registry` leg).
   `registry_srv`'s CSpace is populated in `init/src/main.rs`
   (`validate_multi_process`) with exactly three slots — self CNode,
   endpoint, fault/pager endpoint. Minting a probe TCB into it requires
   editing `init/src/main.rs`, a second production file.
2. **No owner tid stored.** `registry_srv`'s table rows are
   `(name, cap)` only — there is no `sender_tid` column to probe.
   Recording the owner widens the row layout (still in-file, but
   pointless without the probe cap to act on it).

Either fix therefore crosses the "no new caps / single file" boundary.
Deferred to Wave C explicitly — the Wave-B readiness note in
AUDIT-DOOR-1 (ruling 5) already flags retiring or hardening
`registry_srv` before it becomes the spawned-domain naming service.

## Re-aims

- `r_audit_door1.rs::latent_mechanism_pins`: `cnode_revok == 0` →
  `== 2` (helper def + sweep call) with the verdict flipped to
  assert-the-corrective; `UNKNOWN == 0` kept (the default arm is
  revoke-only — still no reply alphabet exists). Both marked
  `Re-aim (door1-corr)`.
- `r_audit_door1.rs::scope_line_census_exact`: `init/src/registry_srv.rs`
  344 → 384 (+40: two helpers + refusal arm + LOOKUP tail + default
  arm + comments), marked `Re-aim (door1-corr)`.
- `successor_admits` MODS/ROWS sorted inserts (`"r_door1_corr"` after
  `r_d3_corr`; `"| door1-corr |"` after `| conf-r2-rev-1 |`) plus the
  END decl block, all marked `Re-aim (door1-corr)`.

## Pins added (`r_door1_corr`, declared once at lib.rs END)

- `revoke_mechanism_exact` — SYS_CNODE_REVOKE = 1 site, both helper
  decls = 1 each, `IPC_MAX_EXTRA_CAPS` clamp present.
- `revoke_call_sites_exact` — `revoke_deposits(out_ptr, 0)` ×3
  (refuse/LOOKUP/default), `revoke_deposits(out_ptr, 1)` ×1 (accept
  surplus).
- `default_arm_present` — REGISTER < LOOKUP < `else` ordering; the
  default arm's only action is the sweep; zero `send_raw` in it.
- `send_only_wire_invariant` — `SYS_REPLY` = 0; `send_raw` = 3 (def +
  LOOKUP hit + LOOKUP miss); REGISTER arm carries none; ordering pins
  (accept→surplus-revoke→refuse; LOOKUP sends precede its sweep).
- `deferred_sweep_absent` — `tcb_bind_thread` /
  `REGISTRY_PROBE_TCB_SLOT` = 0 in registry_srv (the Wave-C deferral
  can't silently land half-done).
- `report_sections`, `lane_bookkeeping`, `reaim_census`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door1-corr.cmd.txt`
