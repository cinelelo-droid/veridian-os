# REV-REGISTRY-TIDPIN — hostile review of corr/registry-tidpin

Date: 2026-09-27. Branch `rev/registry-tidpin-1` off
`hoplite/parion-f1e092d0` tip `c62f3172` (the reviewed work is merged:
`registry-tidpin` commit `533e87c2`, merge `31382446`; report of
record `docs/tracku/REGISTRY-TIDPIN.md`). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style
`registry-tidpin-rev-1: ×N`; pins module `r_rev_registry_tidpin`
(`kernel/tests/r01a-host/src/r_rev_registry_tidpin.rs`).

Under review: the claim that a scoped row's resolve member — REGISTER
`words[6..8]` (a 16-byte NUL-padded service name resolved lazily to
its row's owner tid by `member_owner`) — correctly narrows the
badge-0 class bound to `{owner tid, member's owner tid}` without
breaking wire compat, tombstone semantics, or any legitimate reader.

Verdict: **REVISE — `0c/0M/2m/4n`**. The mechanism verifies clean at
every attack surface enumerated below — the gate genuinely narrows
(member can never widen past badge-0), every malformed member shape
refuses typed, the tombstone member rule is a true
preserve-or-tighten, and both census claims hold. The two minors are
doc-truth defects in `REGISTRY-TIDPIN.md` itself: its consumer audit
misses a real badge-0 resolve path, and its squatter framing inverts
the actual residual exposure. A doc-level corrective suffices — no
code change is indicated.

## Verified clean (mechanism level)

- **Gate ordering and strength** (`registry/src/main.rs:533-546`).
  The serve guard is `!boot_class_only || (out.badge == 0 &&
  (member == [0;16] || sender == owner || member_owner(member) ==
  Some(sender)))`. Verified: (a) the member arm can never widen —
  it sits strictly inside the badge-0 conjunct, so a membered row is
  never more permissive than the class bound it narrows; (b) both
  compared tids are kernel-written on delivery
  (`rx_frame.rsi = sender_tid`, `kernel/src/arch/x86_64/syscall.rs:596/613`;
  `out.badge` is the invoked cap's mint badge — unforgeable per
  REVIEW-DOOR2-R1); (c) a refusal answers `status = 1 // NOT_FOUND`
  identically to a missing row — the pin is not an oracle (a badge-0
  non-member cannot distinguish "membered, not for you" from
  "absent", and a membered row is never distinguishable from a
  member-less one without resolving).
- **`member_owner` is a name→owner-tid consult, not a recursive
  LOOKUP** (`registry/src/main.rs:269-277`). It reads only the owner
  field of the first live row named by the member — it mints
  nothing, so the member row's own pin is irrelevant to the consult
  and no degenerate recursion exists. Owner tids are not secret
  material (every IPC delivery carries `sender_tid` verbatim), so
  bypassing the member row's own scope for this read is sound.
  Tombstoned member rows are skipped (`services[i].2 !=
  TOMBSTONE_TID`) — a dead member name binds nobody.
- **Dead-member safety without a probe.** `member_owner` spends no
  `tcb_bind_thread` probe on the member's owner — verified this is
  fail-closed, not sloppy: `NEXT_TID.fetch_add(1)` at
  `kernel/src/sched/tcb.rs:442/484` is strictly monotonic from 1
  (tid 0 is `PLACEHOLDER_TID`, `TOMBSTONE_TID = u64::MAX` is
  unreachable), so a dead member tid can never equal a live caller's
  `sender_tid`. A dead-but-unswept member row binds a dead tid —
  comparison fails for every live caller → owner-only until the
  sweep tombstones it. Correct.
- **Member decode is fail-closed in every malformed shape**
  (`registry/src/main.rs:429-449`). Enumerated: member on an
  unscoped claim → BAD_REQUEST; `length == 7 && words[6] != 0`
  (half-declared) → BAD_REQUEST; `len == 0` (leading NUL) →
  BAD_REQUEST; interior NUL (`member[len..]` not all zero) →
  BAD_REQUEST; non-UTF-8 prefix → BAD_REQUEST; a `words[7]`-only
  claim at length ≥8 (`words[6] == 0`, `words[7] != 0`) is just the
  `len == 0` case → BAD_REQUEST. Undeclared words are correctly
  don't-care: `length == 6` with garbage `words[6]` lands memberless
  (the field is only decoded at `length >= 8`). Every refusal runs
  before the tombstone consult and any table write, and the refused
  deposit is revoked by the `kept` hygiene sweep.
- **Tombstone × member is a true preserve-or-tighten**
  (`registry/src/main.rs:470-487`, `claim_tombstone` 186-202). A
  membered tombstone reclaims only under the identical member
  (`services[tomb].4 != [0;16] && member != services[tomb].4` →
  TOMBSTONE_SCOPE) — a differing member is unorderable (neither
  narrowing nor widening), so refusal is the only sound answer. A
  member-less tombstone accepts a membered claim — a strict
  narrowing, allowed. `tombstone()` writes only `.1`/`.2`, so the
  member word survives death; `NOTIFY_EXIT` tombstones preserve it
  too. A membered tombstone's pin is therefore correctly preserved
  across the death boundary, and the name is never served while
  tombstoned (lookup returns before the serve tuple).
- **Wire compatibility — additive, inert for old frames.** All
  in-tree REGISTER callers declare `info.length <= 5` (pm
  `spawn_door.rs:972`, vfs `vfs_server/src/main.rs:398`, blk
  `virtio-blk-driver/src/main.rs:1298`) or 6 (vision), and
  `MessageRegisters::empty()/new()` zero-fill `words` — no caller
  can accidentally land a member. A hand-rolled length-8 frame with
  garbage `words[6..8]` hits the fail-closed decode (malformed or
  member-on-unscoped), and even a *validly formed* garbage member
  only narrows the registrar's own row — the member field is
  registrar-controlled trust over the registrar's own row, so a
  hostile registrar cannot use it to widen anything. The op
  alphabet is unchanged (REGISTER/LOOKUP/PROCESS/NOTIFY_EXIT), the
  LOOKUP reply is unchanged (status + one cap slot), no manifest
  touch — `check-abi-freeze.sh` PASS stands.
- **Census claims hold.** (a) "Exactly one member-less scoped row":
  `REGISTER_SCOPE_BOOT_CLASS` is claimed at exactly two sites —
  `llm_agent/src/main.rs:789` (membered, `info.length = 8`) and
  `vision_agent/src/main.rs:58` (member-less, `info.length = 6`) —
  so vision's self-claim is the sole member-less scoped row.
  (b) "Kernel tids never recycle": verified above.
- **Reader census is otherwise accurate.** llm_agent's scoped row is
  resolved in-tree only by vision_agent (`vision_agent/src/main.rs:81-106`,
  the sole hardcoded `ServiceName::from_str("llm_agent")` LOOKUP);
  pm/shell/console/assistant resolve only unscoped names
  (`pm`, `vfs`, `blk`) or nothing. assistant's only OP_LOOKUP is
  `vfs`. bootcheck's gauntlet probes `no-such-svc` (absent by
  design). A member-less scoped row keeps the class bound verbatim.
- **Rebind semantics.** A dead member rebinds by name through its
  own re-REGISTER: vision's member-less tombstone accepts a scoped
  reclaim (`tomb.3 && !boot_class_only` refuses unscoped claims;
  `tomb.4 == [0;16]` skips the member check), so a respawned vision
  restores the binding with its fresh tid — a literal tid pin could
  not survive this. An unclaimed member name fails closed
  (member-owner consult yields `None` → owner-only).

## Findings

### M-RT-1 (m) — the consumer audit misses a real badge-0 resolve path

`REGISTRY-TIDPIN.md`'s consumer audit states vision's `OP_LOOKUP` on
`"llm_agent"` "is the only in-tree resolve". That is false in the
strict sense: `userland_rt/src/toolcall.rs:799` (`exec_lookup`, the
`[[tool:lookup <name>]]` arm dispatched at `toolcall.rs:3002`) issues
an `OP_LOOKUP` probe on an *arbitrary* name through
`DOMAIN_SERVICE_REGISTRY_SLOT` — and the boot `shell` domain holds
that slot at badge 0 (`init/src/loader.rs:2779-2800`, service spec →
unbadged registry mint). So `[[tool:lookup llm_agent]]` executed in
the shell resolved the scoped row pre-lane and now reports `absent`
(NOT_FOUND). This is the designed non-oracle posture — the probe
*cannot* do better — but it is a real badge-0 reader that lost a
capability and the audit's "only in-tree resolve" claim is
overstated. A corrective should name the generic probe surface and
record that membered rows are intentionally invisible to it. (The
pm-spawned `shell` program variant at `PM_SPAWN_CLIENTS` holds only
the badged client mint — it could not resolve scoped rows even
pre-lane, so only the boot-domain shell is affected.)

### M-RT-2 (m) — the "strictly worse for an attacker" framing inverts the residual

`REGISTRY-TIDPIN.md` claims the pin "makes squatting strictly *worse*
for an attacker". Backwards: pre-lane, every badge-0 principal
resolved the scoped row for free; post-lane, the member name's
first-wins claim IS the entire residual attack path — a badge-0
principal holding `"vision_agent"` inherits exactly the resolve
authority the pin grants the honest member, nothing less. Concretely:
on vision's death its member-less tombstone accepts any scoped
reclaim (the member check is skipped when `tomb.4 == [0;16]`), so a
badge-0 re-claimer becomes the member binding's owner verbatim; and
if `vision_agent.elf` were ever absent from the archive (init
tolerates the miss, `init/src/main.rs:226-244`), the name stays
unclaimable-by-accident but claimable-by-any-badge-0-domain forever.
Badged spawned programs cannot exploit this (REGISTER is
REGISTER_DENIED to them), so the pin's real trust anchor is the
boot-class's name-claim ordering — a property the doc should state
plainly rather than bury under an inverted payoff claim.

### N-RT-1 (n) — self-member is accepted as a redundant no-op

REGISTER `"x"` scoped + member `"x"` is not refused:
`member_owner` then resolves the member to the row's own owner, so
the member arm adds nothing (the `sender == owner` arm already
covers it). Fail-closed — it can only ever *reduce* to owner-only —
but a registrar that typo'd its member name to its own name would
silently land a pin that does nothing. A `member == req.name`
refusal would be cheap; noted, not required.

### N-RT-2 (n) — member names longer than 16 bytes are unencodable

`member_words()` returns `None` above
`REGISTER_MEMBER_NAME_BYTES = 16`, so an in-tree registrar fails
loud (`.expect` in llm_agent). On the wire a >16-byte member is
simply unexpressible — a hand-rolled frame encoding a truncated
name would silently bind a *different* existing row's owner. Still
fail-closed (only narrows the registrar's own row, and only to a
principal the encoder named), but worth a sentence in the doc.

### N-RT-3 (n) — the pin binds threads, not domains

`sender_tid`/`owner_tid` are per-thread. A member domain that
registers under one thread and resolves from another gets
NOT_FOUND — the pin grants the member's *registering thread*, not
the domain. Both current principals are single-threaded `_start`s
so this is load-bearing-but-correct today; future multi-threaded
members must register and resolve on the same tid.

### N-RT-4 (n) — the member consult is unprobbed and the row itself is sweep-paced

`member_owner` reads the member row's owner field without a
liveness probe (sound only because tids never recycle — verified).
The member's row is tombstoned only by the normal sweep legs, so
between a member's death and its row's tombstone the pin binds a
dead tid — fail-closed as analyzed. No defect; the dependency is
that tid monotonicity must hold forever — pinned.

## Coverage notes

Gates: host suite (r01a-host `--lib` from `/tmp`),
`tools/check-abi-freeze.sh`, `cargo check` ×4 kernel profiles +
userland set, crate tests (vfs-core, microtensor-core,
microtensor-kv-cache). No TCG evidence — this lane is source-level
review only (no KVM on this box).
