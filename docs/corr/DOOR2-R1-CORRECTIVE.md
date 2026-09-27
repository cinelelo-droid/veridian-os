# DOOR2-R1-CORRECTIVE — `corr/door2-r1`

Corrective for `docs/reviews/REVIEW-DOOR2.md` (`rev/door-2`, verdict
REVISE — 0c/0M/1m/4n), closing the minor finding and triaging the four
notes. Production scope: `registry/src/main.rs`,
`llm_agent/src/main.rs`, `libveridian/src/ipc.rs` (wire alphabet only).
`init/src/registry_srv.rs` was read and left untouched — it is a test
payload serving `CPTR_TEST_REGISTRY_ENDPOINT` inside `init`'s own test
VSpace, not the production naming service.

## F-R-DOOR2-REV1-1 (minor) — unauthenticated LOOKUP mint — CLOSED to the reachable bound

The review: `wait_for_vision_agent`'s eight shape conjuncts bound
*malformedness*, not *who may win* — the registry `LOOKUP` that mints
llm_agent's SEND cap took no caller argument, so any domain that can
reach the registry could mint the cap a conforming forged frame needs.

### What is actually reachable

The door frame's real sender IS delivered to the registry handler —
`out.sender_tid` (kernel-written, unforgeable) already lands in the
REGISTER arm and `out.badge` already gates REGISTER. What is NOT
reachable is a tid→name binding the finding's option (a) literal
allowlist `(vision_agent, init)` would need: `vision_agent` never
REGISTERs itself (it only LOOKUPs), `BOOT_DOMAIN_TIDS` is
init-internal, and the registry holds no probe TCB for remote tids
beyond owner-liveness. Hardcoding raw tids is unsound — `NEXT_TID` is
sequential, not a stable identity.

The mechanism that does carry caller identity is the **endpoint
badge**: spawned programs reach the registry only through a
WRITE-only client copy minted at `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`
(=1) and — having no GRANT on it — cannot remint the badge away;
boot-image domains hold badge-0 copies. The badge is kernel-written
on delivery, so it is caller-class authentication bound to the door,
not a caller-asserted field. This is exactly the class check
`OP_REGISTER`'s `REGISTER_DENIED` arm already authenticates with.

### The fix (smallest sound option — adapted (a))

REGISTER gains an optional extension word: `words[5]`, valid when the
declared `info.length >= 6`, claims the row's resolve scope
(`REGISTER_SCOPE_BOOT_CLASS = 1`, in `libveridian/src/ipc.rs`; absent
⇒ unscoped — wire-compatible). The row now stores
`(name, cap, owner_tid, boot_class_only)`; `lookup` returns the scope
beside the cap, and the OP_LOOKUP arm refuses the mint to a badged
caller:

```rust
match registry.lookup(&req.name, probe_armed) {
    Some((cap, boot_class_only)) if !boot_class_only || out.badge == 0 => { ... mint ... }
    _ => status = 1, // NOT_FOUND
}
```

`llm_agent` registers scoped (`reg_msg.words[5] =
REGISTER_SCOPE_BOOT_CLASS`, `info.length = 6`); `vfs`, `blk`, and
userland-rt registrations stay length-5 ⇒ publicly resolvable — the
scope is *declared by the registering service*, not hardcoded into a
registry-side name list. A badged caller's LOOKUP of a scoped row gets
NOT_FOUND — the same answer a missing row gives, so the scope bit is
not an oracle.

### Residual (recorded, not silent)

The bound is caller-**class**, not caller-**name**: every badge-0
boot-image domain (init, vfs_server, vision_agent, llm_agent itself,
…) can still mint llm_agent's cap — the closed adversary class is the
spawned-program population, which was the finding's live attack
surface. A tid-pinned per-name allowlist (`vision_agent` only)
requires a tid→name binding no in-band mechanism reaches today —
vision_agent self-registration or a boot-time name→tid export —
**DEFERRED to Wave C** with exactly that missing mechanism. Also
considered and rejected: first-resolver tid pinning on scoped rows
("one-mint-ever") — it converts a wrong-caller mint into a
boot-order-dependent lockout of `vision_agent` (fail-closed but
fragile), and any badge-0 domain racing the first LOOKUP would own
the pin.

## R-DOOR2-REV1-2 (note) — non-delivery burned strikes — CLOSED

`ipc_receive`'s bare call is replaced by a delivery discriminator that
no sender-controlled field can forge: `recv_out` is rebuilt and
`sender_tid` re-poisoned to `u64::MAX` each round — the kernel writes
`sender_tid` only when a frame lands, so a surviving sentinel marks
every non-delivery class (timeout, cancel, destroy, copyout fault,
preserved-rax resume) uniformly. The raw return value alone cannot
classify: a *delivered* `words[0]` can carry the `u64::MAX` error
band, which is why the discriminator keys on the kernel-written field,
not `rax`. Non-delivery re-arms on `nondeliveries` (independently
bounded by `VISION_RECV_BUDGET`, so a persistent error path cannot
loop forever); only a delivered-but-refused frame spends a `strikes`
unit — same worst-case bound as before, now attributed per class with
distinct exhaustion markers.

## R-DOOR2-REV1-3 (note) — mapping outlives the revoked cap — CLOSED

The accept leg now runs `frame_unmap(recv_out.cap_slots[0])` before
`cnode_revoke` — the SHARED_VADDR mapping in llm_agent's VSpace is
explicitly torn down rather than orphaned past the cap-level revoke.
The delivered frame copy arrived verbatim (send-leg deposits are not
narrowed) carrying vision's WRITE|REVOKE, and llm_agent is the mapper,
so `frame_unmap`'s gate admits it.

## R-DOOR2-REV1-4 (note) — copyout orphans committed deposits — RESIDUAL (kernel-side)

`SYS_ERR_IPC_COPYOUT` commits the receiver's deposit slots *before*
the usercopy faults: the caps are deposited but their slot numbers are
never delivered, so the receiver cannot revoke what it was never
told. Closing this is a kernel-side contract change (either
deposit-after-copyout ordering or a reported orphan window) — out of
this lane's surface. The receive-side posture is already maximal:
deposits are swept on every delivered refusal and on the accept leg,
and the sentinel classification keeps a copyout fault out of the
strike tally.

## R-DOOR2-REV1-5 (note) — budget bounds refusals, not silence — RESIDUAL (parity)

The old one-shot blocked forever on silence; the budget bounds
*wakeups*, not elapsed silence — parity is exact, and the docstring
records it. Arming an explicit `ipc_receive` deadline would be a
semantic change beyond the finding (the `r15 = 0` "block-forever"
convention is deliberate, and no deadline value was ever specified).

## Re-aims (marked `Re-aim (door2-r1-corr)`)

- `r_door2_rev1.rs`: `r1_shape_is_not_authentication` re-derived to
  pin the scope field + badge gate + llm's `words[5]` claim + the
  `REGISTER_SCOPE_BOOT_CLASS` alphabet; `r2_nondelivery_burns_strikes`
  re-derived to pin the sentinel + `nondeliveries` bound; the shared
  `VISION_RECV_BUDGET` census 3 → 4.
- `r_door2_corr.rs`: same `VISION_RECV_BUDGET` census 3 → 4.
- `r_lo_rev1.rs`, `r_u2.rs`: `services` tuple census → 4-tuple.
- `r_lo_audit1.rs`, `r_lo_corr.rs`, `r_v1_corr.rs`, `r_v_audit1.rs`:
  `register` append/call-site needles → `boot_class_only` variants;
  registry LoC census 363 → 394.
- `r_audit_door1.rs`, `r_llm_audit1.rs`: `llm_agent/src/main.rs`
  951 → 986; `libveridian/src/ipc.rs` 137 → 150.
- `successor_admits` MODS/ROWS sorted inserts (`"r_door2_r1_corr"`,
  `"| door2-r1-corr |"`) plus the END decl block, all marked
  `Re-aim (door2-r1-corr)`.
- No SYS alphabet change — `REGISTER_SCOPE_BOOT_CLASS` is a wire
  word, not a syscall; the 105/106 door pins are untouched.

## Pins added (`r_door2_r1_corr`, declared once at lib.rs END)

- `r1_scope_gate` — scope field in the row, decode in the REGISTER
  arm, badge gate in the LOOKUP arm, llm's scoped REGISTER claim,
  and the ipc.rs alphabet — each needle present, plus a
  guard-ordering check (scope precedes mint).
- `r2_delivery_classes` — sentinel re-poison before each receive,
  `nondeliveries` bound, strike path untouched by the non-delivery
  arm; `ipc_receive` census still exactly 2.
- `r3_unmap_before_revoke` — `frame_unmap` precedes the final
  `cnode_revoke` on the accept leg.
- `wire_unchanged` — vision_agent byte-exact (127 lines), llm
  `SYS_REPLY` = 0, `tcb_bind_thread` = 0.
- `report_sections`, `lane_bookkeeping`, `reaim_census`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door2-r1-corr.cmd.txt`
