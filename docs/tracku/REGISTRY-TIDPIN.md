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

- **`llm_agent`** is the only *membered* scoped registrant — it
  claims `REGISTER_SCOPE_BOOT_CLASS` on `"llm_agent"` at
  `llm_agent/src/main.rs`. (vision_agent's member-less self-claim is
  the second and only other scoped row — see the exception
  justification below.)
- **`vision_agent`** is the only *dedicated* resolver of that row —
  its `OP_LOOKUP` on `"llm_agent"` at `vision_agent/src/main.rs` is
  the only in-tree call site that resolves a membered name.
- **Generic probe path — `userland_rt::toolcall` `exec_lookup`.**
  The `[[tool:lookup <name>]]` verb issues an `OP_LOOKUP` probe on
  an *arbitrary* name through `DOMAIN_SERVICE_REGISTRY_SLOT`, and
  the boot `shell` domain holds that slot at badge 0 (the loader's
  service-spec arm mints the registry copy unbadged). Pre-lane,
  `[[tool:lookup llm_agent]]` in the boot shell resolved the scoped
  row; post-lane it reports `absent` (NOT_FOUND) — the designed
  non-oracle posture: a badge-0 non-member cannot distinguish
  "membered, not for you" from "absent", so the probe *cannot* do
  better. This is a documented behavior change, not a defect:
  shell-driven tooling that used `exec_lookup` to reach a membered
  row must instead use the row owner's own path — its published
  service door or protocol — not the name probe. (The pm-spawned
  `shell` program variant is unaffected either way: its registry
  copy carries `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`, so it could
  not resolve scoped rows even pre-lane.)
- **pm / console / init** never LOOK up `"llm_agent"`. pm's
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

Residual exposure — the member name's first-wins claim IS the
remaining attack path; the pin's trust root is name-claim ordering.
On vision's death its member-less tombstone accepts any scoped
reclaim (the member check is skipped when `tomb.4 == [0;16]`), so a
badge-0 re-claimer of `"vision_agent"` becomes the member binding's
owner verbatim and inherits exactly the resolve authority the pin
grants the honest member — nothing less. And if
`vision_agent.elf` were ever absent from the archive (init
tolerates the miss) the name would stay claimable by any badge-0
domain forever. Badged spawned programs cannot reach this —
REGISTER is REGISTER_DENIED to them — so the residual is bounded
to the boot class's name-claim ordering: whoever registers
`"vision_agent"` first owns llm's member binding.

## Review notes (REV-REGISTRY-TIDPIN)

The hostile review verified the mechanism clean (REVISE —
`0c/0M/2m/4n`; both minors were doc-truth defects, corrected
above). Three load-bearing facts stated plainly: a *self-member*
claim is accepted as a redundant no-op — it can only ever reduce
to owner-only, so a registrar that typo'd its member name to its
own name silently lands a pin that does nothing; member names
longer than 16 bytes are unencodable (`member_words` returns
`None` — an in-tree registrar fails loud, and a hand-rolled frame
encoding a truncated name would silently bind a *different*
existing row's owner — still fail-closed, it only narrows the
registrar's own row); and the pin binds *threads*, not domains —
a member that registers on one tid and resolves from another gets
NOT_FOUND, so future multi-threaded members must register and
resolve on the same tid.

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
