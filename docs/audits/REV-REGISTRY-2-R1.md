# REV-REGISTRY-2-R1 — hostile review of merged corr/registry-2-r1

**Lane:** `rev/registry-2-r1` · **Branch:** `rev/registry-2-r1` (off
`hoplite/parion-f1e092d0` = `cdaca26a`) · **Subject:** merge
`4348e769` carrying lane squash `d67c6c7f` — the corrective closing
AUDIT-REGISTRY-2's F-ARG2-1/2/3 on `registry/src/main.rs` +
`kernel/src/cap/space.rs`. **Read-only** on production code; pin
file `kernel/tests/r01a-host/src/r_rev_registry_2_r1.rs`.

## Method

Re-derived each defect's mechanism on the merged tip: read
`reply_leg_delivered_cap`/`deposit_ipc_caps_leg` end-to-end
(kernel/src/cap/space.rs:7285-7465), the mint/rights machinery
(capability.rs:39-122, 449-513), every cap-consuming syscall arm's
rights gate (syscall/helpers.rs:35-52, mod.rs bare-lookup census),
the member_tid lifecycle (registry/src/main.rs:104-353, REGISTER arm
:422-604, LOOKUP gate :635-647, NOTIFY_EXIT :652-693), the janitor
consult (:285-308), tid allocation (sched/tcb.rs:442-484), and the
reply-leg call graph (`ipc_reply_deposit_and_commit` — sole producer
at syscall/mod.rs:4197; in-tree reply-cap producers: registry only).

## Verdict

**SOUND — 0c/0M/0m/4n.**

## Verified-closed (mechanism-level)

- **F-ARG2-1 closed.** `reply_leg_delivered_cap` mints
  `rights ∩ {NONE}`, badge 0 for non-Endpoint/Notification
  (space.rs:7290). *Does the reply still commit?* Yes — mint's
  `None` arm is unreachable: the resident cap proves GRANT at
  :7412 (and at `resolve_ipc_send_caps` upstream of the deposit
  buffer), Authority is refused at :7388, Null at :7381 — the
  preconditions mint() fails on are already excluded, and a refusal
  would fault the whole deposit (`ok_or(...)`) anyway, never deliver
  verbatim. *Is rights=0 truly inert?* Yes — `mask` is a bitwise AND
  (`Self(self.0 & mask.0)`), so NONE → rights 0; every object verb
  rights-gates through `lookup_typed_cptr(cptr, type, RIGHT)`, the
  sole bare `lookup_cptr` (VSPACE_MAP_FRAME, mod.rs:2909) checks
  WRITE inline, mint/copy/re-deposit require GRANT, and a revoke or
  delete touches only the caller's own copy. *Did narrowing break
  the only reply-leg producer?* No — registry marshals
  `CapType::Endpoint` every time; pm's replies carry no caps; the
  fastpath carries none.

- **F-ARG2-2 closed.** Rows are 6-tuples carrying a bound
  `member_tid`: eager at REGISTER (:515-519) and claim (tomb.5 wins
  when nonzero, :571-575), lazy once in `lookup()` (:350-353) —
  never rebound (no `.5 = 0` write exists). The LOOKUP disjunct
  compares `sender_tid == member_tid` — bound provenance, not a live
  name→owner resolve, so the audit's attack (reclaim the dead
  member's name → consult binds the claimant) is structurally
  impossible once bound. Kernel tids come from monotonic
  `NEXT_TID.fetch_add(1)` and are never recycled — a bound dead tid
  admits nobody; `sender_tid` is kernel-written and never 0, so an
  unbound (0) pin matches nothing.

- **F-ARG2-3 closed.** NOTIFY_EXIT requires
  `janitor_tid() == Some(out.sender_tid)` where janitor = live owner
  of the `pm` row (`member_owner` excludes tombstones). pm dead or
  unregistered → `None` → fail-closed NOTIFY_DENIED — no deadlock:
  the consult is a local read, and drain coverage is verified:
  `sweep_bounded` rides every REGISTER, `lookup()` probes and
  tombstones per hit, `sweep_dead` runs at capacity. init's advisory
  `notify_pm_exit` is refused — promptness-only loss.

## Findings

- **n-REG2R1-1** — residual member-bind window: a membered row whose
  member never resolved live before death stays `member_tid=0`; the
  member name's *first live owner at consult time* binds
  permanently. The pre-fix hole (reclaim rebinding authority) is
  gone — this is the carried first-wins name-squat class (M-RT-2),
  strictly narrower and fail-closed once bound.
- **n-REG2R1-2** — janitor identity = whoever owns the `pm` row,
  including a badge-0 claimer of pm's tombstone after pm dies. The
  gate's reach degrades to the pre-fix shape exactly in the
  pm-dead/degraded state; the scratch-TCB re-proof still protects
  live owners. Noted, not a defect.
- **n-REG2R1-3** — the corrective's flipped defect pins are
  presence-only (a doc comment naming `CapType`/`member_tid`/
  `sender_tid` satisfies them). This lane's pins bind the mechanism:
  mint arm text, single `.5` write site, gate ordering, tomb-carry
  disjunct, monotonic tid allocator.
- **n-REG2R1-4** — bookkeeping: corr/registry-2-r1 landed no TRACK-U
  row or report doc (corr/ts2-r3 small-corr precedent). This lane
  adds both.

## Gates

Host suite (r01a-host --lib from /tmp with RUST_MIN_STACK=16MiB),
`tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel
--target x86_64-unknown-none` across feature sets, plus the scoped
crate checks (veridian-shared, shell, userland_rt, init, registry,
bootcheck). Verbatim tails:
`kernel/logs/solo-integration/rev-registry-2-r1.cmd.txt`.
