# REGISTRY-TIDPIN — tid-pinning for scoped registry rows

Lane `corr/registry-tidpin` · commits `registry-tidpin: ×N` · base
`hoplite/parion-f1e092d0`. Closes the deferred residual recorded in
`docs/reviews/REVIEW-DOOR2-R1.md`: after door2-r1-corr, a scoped
row's LOOKUP mint was bound to the whole badge-0 class — ~11
boot-image principals (init incl. pm's REGISTER leg, four
spawn_agent kinds, six domain-service specs incl. the interactive
shell surface) — when the intent was that only the claimant domain
resolves its own scoped name.

## RESIDUAL — what was wrong

`OP_LOOKUP`'s arm gated on `boot_class_only ⇒ out.badge == 0` — a
*class* bound, not a *per-name* bound. Any boot-class cap holder
could resolve any scoped row: the shell, pm, console — not just the
domain pair the scope was declared for. The review deferred the
tid-pin because registrars cannot name their peers' tids: kernel
tids are assigned at spawn and never recycled, and no in-band
mechanism handed a registrar the resolver's tid.

## Consumer audit — who actually resolves scoped rows

The in-tree consumers at this base:

- **`llm_agent`** is the only scoped *registrant* — it claims
  `REGISTER_SCOPE_BOOT_CLASS` on `"llm_agent"` at
  `llm_agent/src/main.rs`.
- **`vision_agent`** is the sole legitimate *resolver* of that row —
  its `OP_LOOKUP` on `"llm_agent"` at `vision_agent/src/main.rs` is
  the only in-tree resolve.
- **pm / shell / console / init** never LOOK up `"llm_agent"`. pm's
  `BOOT_DOMAIN_TIDS` name→tid table is internal bookkeeping —
  `ProcRow` carries `pid/state/name/band_base`, no tid, and pm never
  serves tids on the wire.

So literal single-tid pinning (resolve iff `sender_tid ==
owner_tid`) would break exactly the reader the scope exists for:
vision is not llm's registrar. The narrowest correct shape that
matches real usage is a **resolve member**: the row pins its own
kernel-written owner tid *plus* one named member domain.

## Mechanism — the name-keyed member pin

REGISTER gains a second optional extension: `words[6..8]`, valid
when the declared `info.length >= 8` AND the scope word
(`words[5]`) is nonzero, carry a 16-byte NUL-padded UTF-8 service
name (`REGISTER_MEMBER_NAME_BYTES`, `libveridian/src/ipc.rs`) — the
row's *resolve member*.

Why a name, not a tid: a registrar cannot know its resolver's tid
(tids are kernel-assigned, spawn-ordered, and there is no oracle
op). A service *name* is the stable cross-domain handle both parties
already agree on. The registry resolves the member name lazily at
LOOKUP time via `member_owner` — a walk over its own live rows
matching the member's name → that row's kernel-written owner tid.
That tid→name binding is exactly what the review called missing,
and the member domain supplies it by self-registering its own name.

A membered scoped row's LOOKUP resolves iff:

    out.badge == 0
    && (out.sender_tid == owner_tid
        || registry.member_owner(&member) == Some(out.sender_tid))

Both compared tids are kernel-written on delivery — unforgeable
per REVIEW-DOOR2-R1. The badge-0 class gate still runs first: a
member pin only ever *narrows* the boot-class bound, never widens
past it. A member-less scoped row (`member == [0;16]`) keeps the
class-wide bound verbatim; unscoped rows are untouched.

## The deployment: llm_agent + vision_agent

- `llm_agent` declares `vision_agent` as its member
  (`ServiceName::from_str("vision_agent").member_words()` at
  `words[6..8]`, declared length 8).
- `vision_agent` self-registers `"vision_agent"` — scoped,
  member-less — before its llm LOOKUP loop, depositing its own
  endpoint. A refused self-claim leaves the binding absent and the
  downstream LOOKUP fails closed (parked refusal), never minting to
  a wrong tid.

## Exception justification — the member-less scoped rows

The task allows "tid==0 boot rows where genuinely needed" — the
honest rendering of that exception at this base is the member-less
scoped row, and exactly one exists: **`vision_agent`'s own
self-claim**. It exists not for reads but as the binding's
rendezvous — the row `member_owner` consults to derive the member
tid. Nothing in-tree resolves `"vision_agent"` by name; the class
bound on it is carried only because a member claim without a scope
word would be an orphan (member narrows a class gate that was never
set — refused BAD_REQUEST). Every other row in the table is either
unscoped (pm and the domain services — unchanged) or membered.

## Death, tombstones, and recycling

Kernel tids start at 1 and are never recycled (`TOMBSTONE_TID` is
the never-real sentinel), so a dead member's owner tid can never
equal a live caller's `sender_tid` — a stale member binding fails
closed, not open, and `member_owner` spends no probe on it (a
tombstoned member row binds nobody). A member respawn rebinds
through its own re-REGISTER: the name-keyed member survives owner
churn, which a literal tid pin would not.

A membered **tombstone** preserves its member word alongside the
scope word: a same-name reclaim must re-declare the identical
member or refuse `TOMBSTONE_SCOPE` — the pin survives the death
boundary; a boot-class (member-less) tombstone still accepts a
membered claim, which is a narrowing, never a loosening.

## Fail-closed decode

REGISTER refuses `BAD_REQUEST` on: a member field on an unscoped
claim; a half-declared member (`length == 7` with nonzero
`words[6]`); a member field that fails the wire-name rule (empty
prefix, non-NUL-padded tail, or non-UTF-8). A refusal answers
NOT_FOUND identically to a missing row at LOOKUP — the pin is not
an oracle.

Pre-existing caveat, unchanged by this lane: a badge-0 squatter can
still claim `"vision_agent"` first — the same NAME_TAKEN-first-wins
exposure every name carries; the pin makes squatting strictly
*worse* for an attacker (a squatted member name means llm's member
resolves to the squatter's tid, but the squatter must already hold
a badge-0 registry cap — the class gate still bounds who can even
reach the check).

## Wire delta — flagged, not amended

REGISTER's `words[6..8]` extension is **additive**: previously free
words under a new declared length, only meaningful with the scope
word set. No new op (alphabet stays REGISTER/LOOKUP/PROCESS/
NOTIFY_EXIT), no LOOKUP reply change, no §13 amendment, no manifest
rebake — `tools/check-abi-freeze.sh` stays PASS. The
`MessageRegisters` word budget (8) is exactly consumed: op + 4 name
words + scope + 2 member words.

## Pins

`kernel/tests/r01a-host/src/r_registry_tidpin.rs` binds: the 5-tuple
row + `member_owner`, the fail-closed decode ordering (badge gate →
scope → member → malformed refusals → tombstone consult), the pin
gate before the mint, the tombstone member rule, llm's member claim
+ vision's self-register ordering, the unchanged wire census, and
the lane bookkeeping (MODS/ROWS/END, ledger row, sidecar).
