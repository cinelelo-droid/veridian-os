# REVIEW-DOOR2-R1 — adversarial review of the door2-r1 corrective

Date: 2026-09-27. Branch `rev/door2-r1` off `hoplite/parion-f1e092d0`
tip `980f3c9f` (the corrective is merged: content commit `cf4f9660`
`door2-r1-corr: ×1`, landing range `9f41da74..cf4f9660`, merges
`deff71b2`/`980f3c9f`). Review lane — read-only: findings filed, no
code fixed (pin module + this report + ledger row + sidecar only;
zero production bytes moved). Commit `door2-r1-rev-1: ×N`; pins
module `r_door2_r1_rev1`
(`kernel/tests/r01a-host/src/r_door2_r1_rev1.rs`).

Under review: `docs/corr/DOOR2-R1-CORRECTIVE.md` — the corrective for
`docs/reviews/REVIEW-DOOR2.md` (`rev/door-2`, verdict REVISE
0c/0M/1m/4n): F-R-DOOR2-REV1-1 (unauthenticated LOOKUP mint) closed
via a REGISTER scope word + kernel-badge gate; R-DOOR2-REV1-2/-3
closed (sender_tid sentinel splits non-delivery from refusals;
frame_unmap precedes the accept-leg revoke); R-DOOR2-REV1-4/-5
documented residuals.

Verdict: **SOUND** — `0c/0M/0m/4n` (0 critical / 0 major / 0 minor /
4 notes). Every claimed closure verifies at mechanism level on the
merged tip, and every probe in the attack plan comes back clean or
lands inside the honestly-documented deferred residual. The deferred
bound (boot-class-wide, not tid-pinned) is *accurate as stated* —
enumerated precisely below — and the scope wire word is the smallest
sound shape for the reachable mechanism.

| id | class | file:line | summary — evidence / reach | scope |
|----|-------|-----------|--------------------------|-------|
| R-DOOR2-R1REV-1 | n | `registry/src/main.rs:266` | scope decode is `msg.words[5] != 0`, not `== REGISTER_SCOPE_BOOT_CLASS` — every nonzero word claims boot-class. Conservative today (the only defined scope) but a second scope value would silently collapse into boot-class instead of refusing unknown scopes; a `==` decode + explicit "nonzero ⇒ boot-class" alphabet rule is the tighter contract | wire-shape nit |
| R-DOOR2-R1REV-2 | n | `init/src/loader.rs:1078-1089,3641-3690`; `init/src/main.rs:599,617,712,734,871` | the deferred residual's "boot-image class" is materially wider than llm+init: badge-0 registry caps are held by init (incl. the `pm` spawn-door REGISTER leg, spawn_door.rs:702), the four spawn_agent kinds (registry, llm, vision, vfs_server), and all six domain-service specs (**blk, assistant, vfs, console, tmpfs, shell**) — ~11 principals, including the interactive shell surface. Verified no delegation path narrows it (no GRANT registry mint exists anywhere → IPC re-deposit is impossible for every holder); the bound is honestly documented but reads narrower than measured | residual precision |
| R-DOOR2-R1REV-3 | n | `llm_agent/src/main.rs:915` | `let _ = frame_unmap(...)` swallows failure silently — today unreachable (send-leg deposits are verbatim: `IpcDepositLeg::Send => cap.clone()` at space.rs:7433, so the copy carries vision's WRITE\|REVOKE and llm is the mapper — the unmap gate admits unconditionally), but a future deposit-rights narrowing would re-orphan SHARED_VADDR past the revoke with zero signal | hygiene/latent |
| R-DOOR2-R1REV-4 | n | `registry/src/main.rs:179,377-389` | `out` is declared once outside the loop; a non-`u64::MAX` `ipc_reply_recv` return (CANCELLED/OBJECT_DESTROYED/TIMEOUT) would reprocess the previous message as a phantom. Inert at merged truth: all such codes live in the `u64::MAX` band so `words[0]` never aliases OP_REGISTER/OP_LOOKUP on a fresh `out`, a replayed REGISTER hits NAME_TAKEN (name-keyed dedupe precedes scope decode), a replayed LOOKUP mints into `reply_cap` that the reply leg drops when no caller is owed (`if let Some(tx_idx) = reply_idx` gates the deposit, mod.rs:4103+), and the wake itself needs init-held knobs (no deadline armed — r15=0; cancel/destroy need the registry's TCB/endpoint caps). Pre-existing, not this lane's delta | pre-existing latent |

## Verified closures (mechanism level)

### F-R-DOOR2-REV1-1 — CLOSED to the stated bound, every attack line clean

- **Badge provenance is kernel-written end-to-end.** `out.badge`
  lands from `write_recv_output` → `message.badge` → stamped
  `endpoint_cap.badge` at the send door (`delivered.badge =
  endpoint_cap.badge`, syscall/mod.rs:3627/3745; queued/pending paths
  stamp `tcb.ipc_badge` identically, :3848/3895/3944/3985/4013 and
  commit-time `badge: tcb.ipc_badge` at :4488). It is the badge of
  the cap the *sender invoked* — a sender-asserted message field can
  never reach it. The whole `RecvOutput` is one contiguous
  `copy_to_user` (helpers.rs:366-395): no torn-field window between
  badge and sender_tid within a single copyout.
- **Spawned programs are pinned to badge-1 and cannot escape it.**
  The spawn door mints the only program-visible registry copy at
  `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` with rights WRITE
  (loader.rs:3641-3648). `cnode_mint` resolves through
  `resolve_source_grantable` — mint requires GRANT, which the copy
  lacks, so the badge cannot be reminted away
  (`mint_without_grant_is_rejected`, capability.rs:657). And no
  domain anywhere holds a GRANT mint of the registry endpoint
  (spawn_agent mints WRITE, or RW for registry itself; service-spec
  mints WRITE) — so no holder can IPC-deposit a badge-0 copy to a
  program either. The class check is closed in both directions.
- **Scope word parsing is bounds-safe.** The kernel stamps
  `info.length = 1 + extra_words` itself after refusing
  `extra_words > MAX_MSG_WORDS - 1` (syscall/mod.rs:214-221) — the
  delivered length cannot lie past the copied words; undeclared
  words stay zero from `MessageRegisters::one_word`. `msg.words[5]`
  is read only under the `length >= 6` short-circuit and the array
  is fixed `[u64; 8]` — no uninit or out-of-bounds read, and a
  sender who declares length 6 with a zero/garbage word 5 only ever
  declares its *own* row's scope.
- **Gate direction is right.** REGISTER's badge gate
  (`out.badge != 0` → REGISTER_DENIED, registry:232) runs *before*
  `words[5]` is consulted (:266) — a badged caller cannot register
  anything, so there is no write-side scope poisoning at all. A
  badge-0 registrar's scope word only narrows that registrar's own
  row; name-squatting by a boot domain (register another service's
  name scoped) is the pre-existing NAME_TAKEN class, unchanged.
- **No scope oracle.** Scoped-row + badged caller answers NOT_FOUND
  identically to a missing row (:297).
- **Deferred residual's stated bound — verified accurate, wider
  than intuition.** Badge-0 holders enumerated: init (+ its pm-door
  leg), registry, llm, vision, vfs_server (spawn_agent), blk,
  assistant, vfs, console, tmpfs, shell (service-spec mints) — every
  one can mint llm_agent's SEND cap and satisfy the handshake shape.
  The corrective's "every badge-0 boot-image domain" is exactly
  this set; the closed adversary class is genuinely the entire
  spawned-program population (the only badge-1 mint site is
  spawn_door's program spec, spawn_door.rs:516).
- **No second registry surface.** init's `registry_srv` serves
  `CPTR_TEST_REGISTRY_ENDPOINT` inside init's own test VSpace; no
  mint site delivers that endpoint to any child (only
  `CPTR_REGISTRY_ENDPOINT` is ever minted: loader.rs:212/1084/3643/
  3669).

### R-DOOR2-REV1-2 — CLOSED, sentinel classification sound

- The kernel writes `sender_tid` only inside `write_recv_output` on a
  successful copyout. Enumerated every SYS_RECV/SYS_REPLY_RECV exit:
  Delivered/Received arms write it; every error arm (u64::MAX family,
  SYS_ERR_IPC_TIMEOUT/CANCELLED/COPYOUT, OBJECT_DESTROYED,
  preserved-rax `return read_volatile(&frame.rax)` at :681) leaves
  the sentinel — and the copyout-after-commit orphan case returns
  SYS_ERR_IPC_COPYOUT with the sentinel intact, correctly classed as
  non-delivery (the orphaned deposits were never nameable anyway —
  REV1-4's documented kernel residual).
- A real delivered frame can never carry the sentinel: `sender_tid`
  is the deposit-time `tcb.tid` from sequential `NEXT_TID` — u64::MAX
  is unreachable as a tid. The libveridian wrapper's
  `out.words[0] = word0` post-write touches only words[0], never
  sender_tid. Re-poison per round makes replay/late-KILLED wakes land
  on a fresh sentinel — no phantom delivered-refusal strike, no
  misclassed delivery (a torn copyout that wrote only part of the
  struct fails into nondelivery or refusal, never acceptance).
- Both classes bounded by `VISION_RECV_BUDGET` (worst case ~2×4096
  iterations before fail-closed return) — parity with the old
  one-shot's silence behavior stands (REV1-5 residual).

### R-DOOR2-REV1-3 — CLOSED, ordering complete

The accept leg is `read 32B → frame_unmap(cap_slots[0]) →
cnode_revoke(cap_slots[0])` (llm_agent:891-916). The unmap follows
the read and precedes the revoke on the only path that maps — every
other exit (`!mapped` refusal, budget exhaustion, nondelivery)
returns or continues without having mapped. `frame_unmap`'s gate
(WRITE on the cap + `caller_root == owner_root` or REVOKE +
`mapper_cspace_root == caller`) is satisfied: the deposit is
verbatim (`IpcDepositLeg::Send => cap.clone()`, space.rs:7433 —
reply-leg ∩{WRITE} narrowing does not apply to sends), so the copy
carries vision's WRITE|REVOKE and llm is the mapper of the
SHARED_VADDR record. Unmap scope is exact — a sibling mapping by
another root is never selected (mapper/owner predicates both bind
the caller's root).

### Pins/census at merged tip — all verified

registry/src/main.rs 396 lines, llm_agent/src/main.rs 986,
libveridian/src/ipc.rs 150, SCOPE-11 `u64::MAX` census 1219
(re-measured independently), `VISION_RECV_BUDGET` census 4, vision
127 lines, llm `ipc_receive` census 2 / `SYS_REPLY` 0 /
`tcb_bind_thread` 0. The corr lane's `r_door2_r1_corr` pins and the
11 re-aimed files re-derive at merged truth — no stale literal, no
`||`-joined historical disjunct added (disjunct census unchanged at
17).

## Pins (`r_door2_r1_rev1`, declared once at lib.rs END)

- `badge_provenance` — the send-door stamp (`endpoint_cap.badge` →
  `delivered.badge`/`ipc_badge`), the WRITE-only badged program mint,
  the GRANT-mint gate, and the scope-gate needles — binds the
  caller-class authentication claim.
- `scope_decode_bounds` — `length >= 6 &&` short-circuit, kernel
  `info.length = 1 + extra_words` stamping, `extra_words <= 7`
  refusal, and the REGISTER arm's badge-before-scope ordering.
- `sentinel_classification` — re-poison precedes receive precedes
  the sentinel check precedes the shape gate; the kernel
  nondelivery arms all present; `nondeliveries` bound present.
- `unmap_before_revoke` — read < unmap < revoke ordering on the
  accept leg; send-leg verbatim deposit (`cap.clone()`) and the
  frame_unmap admission fields.
- `badge_zero_census` — the badge-0 holder enumeration (the six
  `service:` spec names + spawn_agent mint + spawn_door badge-1
  mint) so a future badge-0 widening trips a pin.
- `report_sections`, `lane_bookkeeping`, `reaim_census`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door2-r1-rev-1.cmd.txt`
