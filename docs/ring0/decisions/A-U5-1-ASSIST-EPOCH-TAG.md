# A-U5-1: ASSIST sid carries a per-slot epoch tag (U-5, the in-epoch twin hazard)

- **Date:** 2026-09-26
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Wire word
  counts are verbatim (`ASSIST_REQUEST_WORDS=8`, `ASSIST_REPLY_WORDS=1`,
  `ASSIST_WORD_BYTES=8`, `ASSIST_CHUNK_WORDS=5`); the only frozen-surface
  rows added are the four sid-layout consts named below. The tag rides
  inside the sid value in `w[1]` — no new op, no new word, no new reply
  alphabet member.

## Context

ASSIST sids were minted per-HELLO as a bare monotonic counter
(`NEXT_SID`) and REUSED implicitly only by exhaustion — but the real
hazard was *value reuse across epochs*: a sid S held by a client whose
session was evicted or closed could resolve a LATER session that
happened to sit in the same slot under the same counter value (the
"in-epoch twin"). `find_sid` scanned live sessions for `s.sid == sid`,
so the twin hazard only needed the counter to collide — which it did
deterministically under LRU reuse once slots recycled, and trivially on
any counter wrap.

The v2 contract note already promised an epoch tag on the pull arm;
§8 of the freeze doc requires an amendment record for any
wire-visible semantic change to a watched file. The tag is
wire-visible: clients must not assume sid values are small ordinals.

## Decision

`sid = (epoch << ASSIST_SID_EPOCH_SHIFT) | (slot + 1)`:

- the low `ASSIST_SID_SLOT_BITS` (8) bits carry `slot + 1` — zero is
  never minted, preserving `sid == 0` as the "no session" sentinel and
  first-round mints keep their historic values 1–4;
- the high 24 bits (`ASSIST_SID_EPOCH_MASK`) carry the slot's mint
  generation, starting at 0 and bumping on every install onto that
  slot; the domain's `NEXT_SID` counter is replaced by
  `SLOT_EPOCH: [u32; MAX_LIVE]`;
- the epoch wraps at 16,777,216 mints per slot — the same
  bounded-wrap posture the bare u32 counter had, and unreachable
  inside any run by construction of MAX_LIVE=4 eviction traffic.
  The bound is recorded verbatim (a-wave4-corr/n-WAVE4-2): a stale
  sid can NEVER resolve the re-minted twin
  within 2^24 mints of a slot; past that wrap the sid MAY collide —
  the recorded bound, not an unbounded claim;
- `find_sid` resolves by direct index: `key = sid & ASSIST_SID_SLOT_MASK`;
  `key == 0` or `key > MAX_LIVE` fails; the slot's live session must
  carry the exact sid (epoch included) — a stale sid fails BAD_SID
  before any word moves, on EVERY sid-carrying op, by construction.

Census of sid-resolving ops (all route through `find_sid`): PROMPT,
CHUNK, COMMIT, NEXT, ABORT, RESET, SAVE, RESUME-rearm, and CLOSE —
each now compares the epoch implicitly in `s.sid == sid`. HELLO mints;
it resolves nothing.

Companion userland change (outside the frozen surface): the pull-drain
in `userland_rt::toolcall::assist_turn` types a mid-drain BAD_SID (or
hitting the stale bound) as `drain_lapsed` once, sends a single ABORT
against the dead sid, and never retries the same sid against a
re-minted twin inside the 2^24-mint epoch horizon — past the bounded
wrap the sid MAY collide (the recorded bound, a-wave4-corr/n-WAVE4-2).
`ask` and the shell print the typed lapse once.

## Surface touched

`shared/src/assist_contract.rs` — `[consts shared/src/assist_contract.rs]`:

- `ASSIST_SID_SLOT_BITS: u32 = 8`
- `ASSIST_SID_SLOT_MASK: u32 = (1 << ASSIST_SID_SLOT_BITS) - 1`
- `ASSIST_SID_EPOCH_SHIFT: u32 = ASSIST_SID_SLOT_BITS`
- `ASSIST_SID_EPOCH_MASK: u32 = u32::MAX >> ASSIST_SID_SLOT_BITS`

Plus the contract doc paragraph describing the slot|epoch layout —
word counts, op alphabet, and reply alphabet are byte-verbatim.

## Consequences

- A client whose session lapsed (evict/close) and whose slot was
  re-minted sees BAD_SID on the next op — never a pull against the
  twin's staging buffer or history file, inside the 2^24-mint epoch
  horizon (past the bounded wrap a stale sid MAY collide — the
  recorded bound).
- `assist_history_<sid>` filenames are decimal renders of the wider
  sid; evidence values in the TCG scripts and host pins were re-aimed
  (`XSCR_SAVE sid=7` → `sid=1537` etc., slot0 epochs 0..10).
- Downstream pins asserting the literal `assist_history_4` reclaim
  chain were re-aimed to `assist_history_769` (mint4, slot0 epoch 3).
