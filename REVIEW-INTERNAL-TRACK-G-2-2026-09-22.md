# REVIEW-INTERNAL-TRACK-G-2 — 2026-09-22 (Track G-rev-2)

Internal adversarial + fidelity gate over the post-review deltas on
`hoplite/parion-f1e092d0` (head `ec5c2f9b` — the prior pass covered
G1..G8 at `f125da9`): **G9** multi-turn conversation + tmpfs-persisted
history (merged `2b3a500`, commits `0864c38b`/`296ec213` — ASSIST
contract-internal v2: `SAVE` op 0x5e, `RESUME` flag on HELLO w[3],
bounded ChatML-pair history, `ASCR` transcript over the ordinary D3
write path) and **G10** the CDT-node bound-record (merged `4e21bcf` —
`MAX_CDT_NODES` disposition, `[CDT] node arena exhausted`
observability, `g10_cdt` pins). Method: the merged code was read
adversarially against the ASSIST wire contract and the hostile-
transcript trust boundary, and every ledgered claim was re-derived
from the committed logs (`kernel/logs/solo-integration/ai-g9.cmd.txt`,
`ai-g9-run/logs/{ai-g9,ai-g9.scan}.log`, `ai-g10.cmd.txt`,
`u5-g10-{measure,final}`, `track-u5/` draft logs). Review lane —
report, never fix; no functional code was touched.

**Verdict: REVISE** — 1 major / 2 minor / 8 notes.

The wire v2 extension and the transcript trust boundary are sound —
the hostile-transcript surface, the review's stated center, holds end
to end: every parsed length is bound-checked before use, the walk
terminates, malformed yields a typed `XSCR_RESUME_REFUSED` and mints
no session. The G10 bound arithmetic re-derives exactly against the
real constants, the dead band-fence pin was actually updated (not
left asserting the retired fence), and arena exhaustion still fails
the mint typed — the observability line is honest. Every verbatim
ledger claim reproduced byte-for-byte. What failed review is one
semantic hole the evidence itself demonstrates live (the single
global transcript file is last-writer-wins across sessions — a
closing session's autosave clobbered a live session's save mid-run,
and run#4 resumed a different client's conversation), one conformance
oracle divergence, and one evidence-schedule gate that desynced while
the record still claimed serialization.

## Findings

### M-G2-1 (major) — `assist_history` is an unscoped global transcript: any session's save/autosave clobbers it; RESUME loads whoever wrote last (undeclared, demonstrated live)

`assistant/src/main.rs` — `XSCR_FILE = "assist_history"` is a fixed
name; `persist_transcript` (line ~859) writes through tmpfs
CREATE-or-truncate; `load_transcript` opens the same fixed name.
There is no sid, owner, or epoch component in the file and no
fencing: every v2 `SAVE`, `CLOSE` autosave, and `alloc_slot`
eviction autosave writes the same file; a HELLO+RESUME mints
whoever-wrote-last's transcript into the new session regardless of
which client produced it.

The lane's own committed evidence demonstrates the clobber three
times in one run (`ai-g9.log`):

- `9353` `XSCR_SAVE sid=9 turns=1 bytes=130` — the shell's save.
- `9606` `XSCR_SAVE sid=8 turns=5 bytes=488` — run#2's *late* save
  (run#2 was still in flight — see m-G2-2) overwrote the shell's
  transcript; `9625` `XSCR_AUTO_SAVE sid=8` wrote it again on close.
- `9737` `XSCR_SAVE sid=9 turns=2 bytes=234` — the shell's second
  save destroyed run#2's 5-turn transcript.
- `9843` `XSCR_RESUME turns=2 bytes=226` — run#4 resumed the
  **shell's** 2-turn transcript, not the ask lineage the ledger
  narrative implies.

So the ledger's claim "run#4 resumes the repaired transcript" is
technically true (the file was repaired — by the last writer, the
shell) but the transcript run#4 loaded was a different session's
conversation — cross-session state bleed, and a session's *death*
(CLOSE/evict autosave) can regress a live session's newer save.
The contract text (`shared/src/assist_contract.rs`, the SAVE/RESUME
amendment) says "the session's transcript" — per-session language —
and never declares that the transcript is a single shared file.
Whether the singleton is intended product semantics or a defect, it
is currently **undeclared**, and the eviction-autosave arm makes a
liveness event destroy committed state.

Corrective scope: a G9-followup lane — either (a) namespace the file
per session/owner (e.g. `assist_history.<sid>` or owner-keyed) so a
resume restores *this* client's conversation, or (b) declare the
single-shared-transcript semantics explicitly in the contract and
ledger, including the last-writer-wins and epoch-end-regression
rules. The review's disposition recommendation is (a).

### m-G2-1 (minor) — conformance oracle divergence on empty SAVE: the model ACKs 0 and saves nothing; the domain writes the 8 B header and ACKs 8

`conformance/assist/src/model.rs:357`:

```rust
ASSIST_OP_SAVE => {
    ...
    if s.hist.is_empty() {
        return assist_reply(ASSIST_OP_ACK, 0);
    }
    ...
    self.saved = Some(s.hist.clone());
    assist_reply(ASSIST_OP_ACK, n as u32)
}
```

vs the domain: `persist_transcript` computes `total = XSCR_HDR +
hist_len = 8`, writes the header-only file, and replies
`ACK | 8<<32` — no empty-hist early-out. The `save-empty-ack` leg
(`conformance/assist/src/cases.rs:829`) asserts `n == 0` — it can
only pass against the model. A host-conformance leg asserting
behavior the domain does not implement is evidence that reads green
while diverging: under the model a later RESUME reloads *nothing*;
under the domain it reloads a valid 0-turn transcript — the reply
byte count differs observably (0 vs 8). Corrective: conformance lane
— reconcile the two (domain `ACK|8` is arguably the honest semantic —
the file exists — in which case the model records `saved =
Some(empty)` and the leg expects 8).

### m-G2-2 (minor) — the inject schedule's `[ASK] exit` gate is existence-based: run#2's legs straddled the hostile window; the recorded order-pair verifies run#1's stale exit, not the run it gated

`tools/run-g9-tcg.sh` — `wait_marker` greps marker *existence* (not
the nth occurrence), and `scan_order_pair` verifies `pos(first a) <
pos(first b)` (`head -n1`). After run#1's `[ASK] exit` landed
(`ai-g9.scan.log:8562`), every later `wait_marker "[ASK] exit"`
returned immediately: run#2's real exit is `scan:9682` — it straddled
`cmd=cat@8730`, the `GARBAGE9` plant, run#3's refused mint, and both
shell asks. The recorded pair `iter1_order_pair_ok=[ASK] exit@8562 ->
[SHELL] cmd=cat@8730` is literally true but verifies run#1's exit —
the serialization the pair was meant to prove did not happen. The
cmd.txt narrative ("each send gates on a marker or the next-step
output — never wall-clock — so TCG jitter can't desync it") is
thereby disproven by its own run.

Fidelity assessment: all *claimed* markers still reproduce — the G9
chain is nth-occurrence-exact (`scan_nth_chain` `nth|marker`) and the
run's true interleave happened to satisfy it; the refused resumes at
`scan:8957`/`9076` saw real garbage, and run#4's resume at `9843`
read a live valid transcript. So this is a runner-gating wart +
narrative overclaim, not fabricated evidence — but it is also what
put a third writer inside the hostile window (m-G2-1's clobber was
demonstrated *because* run#2 straddled). Corrective: nth-indexed
wait gates (count occurrences, not existence) in the runner.

## Nits (report-not-fix)

- **n-G2-1** — HELLO `w[1]`'s mid u16s are unvalidated:
  `vmin = w[1] as u32 as u16`, `vmax = (w[1]>>32) as u16`
  (`assistant/src/main.rs:1185-1187`) — bits 16..31 and 48..63 are
  silently ignored rather than shape-refused like `w[4..8]`'s
  reserved-zero rule. Cannot smuggle anything (flags live only at
  `w[3]`, features AND to 0) — strictness asymmetry, v1-inherited.
- **n-G2-2** — `user/ask` aggregates `n1 + n2` where a refused turn
  returns `u64::MAX` (`user/ask/src/main.rs:~262`): a refused t2
  after an emitted t1 prints a wrapped `emitted=` aggregate —
  dishonest marker on a path the evidence never hit.
- **n-G2-3** — `persist_transcript`'s `total > TRANSCRIPT_MAX`
  oversize arm is unreachable (`hist_len ≤ HIST_MAX=8184` ⇒
  `total ≤ 8192` always) — dead belt, harmless.
- **n-G2-4** — `alloc_slot` prints `evict sid=` before the mint that
  can still fail (`new_engine` → FAULT): on that edge the "evicted"
  session stays live — a marker that lies on a dead path (engine
  failure requires no model; with no model no sessions exist).
  Unreachable in practice.
- **n-G2-5** — the ledger's "new v2 legs" enumeration names
  `loose-hello-flags` (a *mutation*, not a leg — the leg is
  `hello-flags-closed`), and `hostile transcript`/`op-band` (TCG
  legs, not conformance legs) while omitting actual legs
  `save-empty-ack`, `multiturn-context`, `reset-clears-history`.
  CASE_COUNT=33 and pass=33 are true; the parenthetical roster is
  not.
- **n-G2-6** — `persist_transcript` doesn't check the WRITE reply's
  `written` payload — safe against atomic tmpfs (write is whole-or-
  typed-ERR); a D3-conformant short write would silently truncate and
  the next resume would malformed-refuse — fail-visible today.
- **n-G2-7** — `g10_cdt` pins the *retired* band fence
  (`1065 + 2×32 == 1129 ≤ 1130`) as "verbatim" history — dead
  arithmetic asserted forever; labeled honestly, harmless.
- **n-G2-8** — the prior pass's own diff-hygiene note holds here too:
  review lanes add no functional edits; the G9/G10 pins are all
  source-anchor scans (honest structural pins — `turn_record_len` is
  pinned against the real function name and bounds expressions).

## Axis-by-axis verdicts

1. **Wire v2 soundness** — sound. `vmin>vmax → MALFORMED` precedes
   negotiation; `assist_negotiate_version` is max-of-intersection
   (v1 client `(1,1)` → ver=1 → v1 session: `SAVE` →
   `UNSUPPORTED_VERSION`, bare-prompt `generate()` path untouched).
   `ASSIST_FLAGS_KNOWN` closes the flag alphabet at `w[3]`; a
   v1-negotiated epoch refuses any nonzero flags word; `w[4..8]`
   nonzero → MALFORMED; `w[2]` features AND to 0 (masked, never
   granted, never fatal — nothing can be smuggled through it). No
   offset lets RESUME through but `w[3]`. Resend is idempotent per
   owner (`find_owner` returns the live sid — kernel-authenticated
   `out[0]` tid, unforgeable).
2. **Transcript trust boundary (the review's center)** — sound.
   `load_transcript`'s walk bound-checks every step:
   `turn_record_len` rejects `rem < TURN_HDR`, `ulen > PROMPT_MAX`,
   `alen > OUT_MAX`, `ulen > rem-4`, `alen > rem-4-ulen` — in that
   order, subtraction-safe, u16 fields can't wrap usize; the walk
   `off += rec` strictly advances (rec ≥ 4) and `off ≤ end`
   throughout — typed `malformed` on any violation, never panic/OOB/
   index-past-end. `pair_len` is the only trusted bound (`XSCR_HDR +
   pair_len > len → malformed`; pulled length is word-padded and
   never trusted — a crafted `pair_len` may extend ≤7 B into pad
   bytes whose content is equally untrusted and bound-checked, so
   nothing beyond the attacker's own bytes is reachable). A
   transcript claiming more turns than the KV ctx holds cannot
   smuggle an unbounded splice: `render_splice` is SPLICE_MAX-bound,
   `encode > ctx_cap → evict_oldest_turn` loops to 0 turns then
   typed `CONTEXT_FULL` — never truncation.
3. **Eviction honesty** — sound. `HIST_EVICT` evicts whole records
   only (`copy_within` on a validated `turn_record_len` bound);
   `hist_turns`/`hist_len`/`hist` stay consistent; a surviving turn
   renders uniform `u/a` ChatML markup — nothing in the splice
   claims to be "turn-2 continuation", so no partial-eviction lie is
   expressible. `HIST_DROP reason=over-store` names the oversized
   turn instead of looping. RESET clears hist with the KV (contract-
   verbatim). Store-eviction (`reason=store`) and render-eviction
   (`reason=render`) are both whole-turn.
4. **Auto-save/repair cycle** — the mechanics are sound and the
   semantics carry M-G2-1: a refused resume mints no session and
   leaves no fd (the refused epoch has no live tmpfs fd — the read
   loop's CLOSE always runs before returning); CREATE-or-truncate
   makes the first post-refusal SAVE an honest repair write; but the
   repair write targets the unscoped global file and can clobber
   another session's transcript — demonstrated (M-G2-1).
5. **Death-blind check** — sound. `alloc_slot`'s LRU eviction
   persists the evicted session's transcript before the slot frees
   (marker-only on write failure — never blocks the mint); a dead
   opener's session+hist evicts honestly (no 8 KiB transcript-slot
   leak — hist lives in the `Session` struct, freed with it).
   Zombie-resume is unrepresentable: RESUME takes no sid (it loads
   *the file*), and an evicted sid resolves `BAD_SID` forever.
   D3 sessions are tid-bound and the domain is single-threaded —
   consistent.
6. **G10 bound-record** — sound, arithmetic re-derives exactly:
   `CdtEntry` = 4×u32 + 2×bool = 20 B; `CapDerivationTree` =
   `nodes[2048] + free_head(u32) + count(usize)` = 40,976 B (pinned
   against `size_of` at runtime, not a restated number); `revoke()`
   worklists = two `[u32; MAX_CDT_NODES]` on the caller's kernel
   stack = 8·N (`cdt.rs:175/179`; doc comment's "147-151" line ref
   drifted, arithmetic right); `STACK_SIZE = 128 KiB`
   (`scheduler.rs:33`); the quarter-stack margin ⇒ N ≤ 4096
   structurally, ≥8192 unsafe, 16384 impossible — the table's claims
   hold. `cap::init` now provisions `MAX_CDT_NODES` (self-maintaining)
   and the boot log prints it. The exhaustion observability line is
   honest: `alloc_node` prints `[CDT] node arena exhausted used=N/N`
   then still `return None` → `Err("failed to allocate/derive CDT
   node")` typed up through `ensure_root_cdt_node`/`derive_cdt_node`
   — log-and-refuse, not log-and-continue.
   **The band-fence pin was actually updated** — by U11's relocation
   commit `ce6c70a4`, which touched `g10_cdt.rs` and `spawn_pool.rs`
   together: the pin now asserts `MAX_SPAWNED_PROGRAMS == 4`,
   `SPAWN_POOL_LIMIT == 3760 + 4×32 == 3888 ≤ INIT_ROOT_SLOTS == 4096`
   (the live fence, verified against `spawn_pool.rs`/`loader.rs:124`
   at HEAD), and keeps `1065+64 == 1129 ≤ 1130` only as labeled
   verbatim history — it is *not* left asserting the dead fence
   (n-G2-7 for the history-as-pin choice). The G10 ledger row's Pins
   column still describes the merge-time pin (`1129 ≤ tmpfs 1130`) —
   a correct frozen record, not drift.
7. **Evidence fidelity** — reproduced verbatim; see the grep table
   below. Failures-to-reproduce: none material — every claimed
   marker, byte count, chain order, count, and line anchor verified
   against `ai-g9.scan.log`. Two honest disclosures were already
   recorded by the lanes (iter1 timeout 124 with all chains in
   order; the two detail-missing markers `XSCR_RESUME none` /
   `[SHELL] ask resumed sid=` — both prints exist in code and never
   legitimately fired: every resume saw an existing file and every
   shell mint refused or reused). The reservations are the m-G2-2
   serialization wart and the ledger's leg-roster paraphrase
   (n-G2-5) — fidelity warts, not fabrications.

## Evidence reproduction (the greps, verbatim)

    # G9 run — kernel/logs/solo-integration/ai-g9-run/logs/ai-g9.scan.log
    # chains: iter1_chainA..S,G9 all present_in_order; order_pairs all_honored
    # T14:  7356-equivalent [ASSIST] T14 bounds hist_bytes=8184 splice_bytes=4096 transcript_bytes=8192  ✓
    # T16 evicts:  HIST_EVICT reason=ctx sid=4 turns=3->2 bytes=462  ✓ (462 = 65+397 records)
    #              then 2->1 bytes=397, 1->0 bytes=0; then 4× (1->0) — 6-commit leg, 7 evicts total  ✓
    # T17:  XSCR_SAVE sid=4 turns=2 bytes=452  ✓ (8 + 444 pair_len)
    # T18:  XSCR_RESUME turns=2 bytes=444 → T18 resume ok  ✓
    # T19:  XSCR_RESUME_REFUSED cause=malformed → fresh mint sid=6 → XSCR_SAVE bytes=88  ✓
    # run#1: XSCR_RESUME turns=1 bytes=80 → sid=7 → t1 emitted=64 (60+4 pad) → SAVE bytes=280 (8+272)  ✓
    # run#2: XSCR_RESUME turns=3 bytes=272 → sid=8 → … SAVE bytes=488 (8+480, 5 turns) — LATE (straddle)  ✓
    # run#3: XSCR_RESUME_REFUSED cause=malformed → resume-refused → exit, no sid minted  ✓
    # shell: ask sid=9 (refused resume → fresh mint) → SAVE 130; ask#2 reuses sid → SAVE 234  ✓
    # run#4: XSCR_RESUME turns=2 bytes=226 → sid=10 — the shell's transcript (last writer)  ✓
    # counts: ask_exit=4, t1=3, save=3, resume_refused=1, xscr_ok=4, none=0, refused=3,
    #         xscr_save=7, autosave=6, hist_evict=7, splice=19, shell_ask_sid=2, cmds=10  ✓ all derived

    # G10 measure — kernel/logs/solo-integration/u5-g10-measure/logs/track-u5-spawn-tcg.log
    # 761:  [loader] grant_pages=24576 nodes=49 huge=48 small=0 stores=1  ✓
    # 1466: [CDT-G10] root=553 used=554/2048  (peak incl. transient paging thread)  ✓
    # 1512: used=484/2048 post-transient floor (after TCB_DELETE)  ✓
    #       spawn deltas: 487→497 (+10) … →510 (+13) — "~10-13 per program"  ✓
    #       484/2048 = 23.6%, 554/2048 = 27.0% — "~24-27% used"  ✓
    #       headroom: (2048−554)/13 = 114.9 ≈ "~115 spawned domains"  ✓
    # instrumented prints ([CDT-G10]) confirmed absent at HEAD — disclosed as temporary  ✓
    # draft-era comparison reproduced: track-u5/track-u5-cdt-bound-draft.log shows
    #   bytes=5242880 (≈1,281 4 KiB nodes) + SYS_RETYPE 'failed to allocate CDT root node'  ✓

    # suite (this tree, /tmp): 2574 passed / 0 failed / 19 ignored + 19 doctests

## Refusal-path audit

| Probe | Expected | Observed | Class |
|---|---|---|---|
| HELLO vmin>vmax | ERR MALFORMED | `main.rs:1188` typed | ok |
| HELLO disjoint window | ERR UNSUPPORTED_VERSION | negotiate → None | ok |
| HELLO unknown flags bit (v2) | ERR MALFORMED (closed alphabet) | `flags & !KNOWN` | ok |
| HELLO flags≠0 on v1 epoch | ERR MALFORMED | `ver<2 && flags!=0` | ok |
| HELLO w[4..8]≠0 | ERR MALFORMED (reserved) | OR-check | ok |
| HELLO re-send same tid | SESSION same sid | `find_owner` idempotent | ok |
| HELLO+RESUME absent file | fresh empty mint (no error) | `NOT_FOUND → Ok(None)` | ok |
| HELLO+RESUME malformed file | ERR typed, no mint, no fd | T19 + run#3 + shell-mint ×3 | ok |
| HELLO+RESUME oversize/io | ERR oversize/fault | `len+8>TRANSCRIPT_MAX` / io_fail arms | ok |
| transcript walk hostile lens | typed malformed, never OOB | `turn_record_len` all bounds | ok |
| SAVE on v1 epoch | ERR UNSUPPORTED_VERSION | `s.ver<2` arm | ok |
| SAVE oversize | ERR oversize | dead belt (n-G2-3) | ok (unreachable) |
| SAVE tmpfs absent / backend fail | ERR fault | `XSCR_SAVE_REFUSED cause=` | ok |
| ctx overrun after 0 turns | ERR CONTEXT_FULL, never truncate | evict→false→refused | ok |
| foreign-tid session op | ERR BUSY | unchanged v1 rule | ok |
| CLOSE/evict autosave fail | marker-only, epoch still ends | `let _ = persist…` | ok |
| CDT arena exhausted | typed refusal + observability | print then `None`→Err | ok |
| evicted sid reuse | ERR BAD_SID | sid table cleared | ok |

## Suite honesty

Scoped run, this tree:
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`
→ **2574 passed / 0 failed / 19 ignored** + 19 doctests — ≥ the G10
floor (2565); +9 between-lane pins landed since. No `g_rev2`
structural pins added — convention is report-only for review lanes.
The G9 row's "+11 g9_multiturn pins" reads as net suite delta (10
`#[test]` fns in `g9_multiturn.rs` + the repaired u10 pin) — fine.
The one evidence leg the ledger's roster misnames (n-G2-5) is a
roster defect, not a count defect — `CASE_COUNT=33`, `pass=33`
verify.

## Diff hygiene

Review lane — zero functional edits, nothing to audit in this diff.
On the merged lanes: `g9_multiturn.rs` pins are source-anchor scans
(they pin the presence + ordering of the parse bounds, the HELLO
gate order, and the runner chains — honest structural pins, not
gamed); `g10_cdt.rs` pins are computed-constant assertions
(`size_of::<CapDerivationTree>() == 40976` self-verifies at runtime —
it cannot assert a stale number); `g8_hugepage.rs` was correctly
switched from the literal `2048` to `MAX_CDT_NODES` so the pin stays
true at any feasible level. `spawn_pool.rs`/`u5_spawn.rs` comments
were updated to name the real bound at the time of merge and read
consistent with HEAD (the U11 relocation is recorded in-file).

## Exit recommendation

**REVISE.** Corrective scope, precisely:

1. **M-G2-1** — a G9-followup lane owns the transcript-scope
   decision: (a) preferred — namespace the file per session/owner
   (`assist_history.<sid>` or owner-keyed) so RESUME restores the
   resuming client's own conversation and a dead epoch's autosave
   cannot regress a live one; or (b) declare the
   single-shared-transcript semantics in `assist_contract.rs` +
   ledger — including that epoch end writes the global file
   unconditionally. Either way the evidence (the sid=8/sid=9
   clobber at 9606/9737 and run#4's foreign resume at 9843) should
   be cited as the demonstration.
2. **m-G2-1** — conformance lane: reconcile `save-empty-ack` with
   the domain (`ACK|8` + an 8 B file is the honest semantic; the
   model should record `saved = Some(empty)` and the leg expect 8 —
   or the domain refuses-without-write; pick one, pin the other).
3. **m-G2-2** — runner lane: nth-indexed `wait_marker` (occurrence
   counts, not existence) for repeated-marker gates; the ORDER_PAIRS
   check should take occurrence indices too, or the pairs should be
   restated to what they can actually prove.
4. Nits fold in passing on whichever lane next touches the files:
   w[1] mid-u16 strictness (n-G2-1), the `emitted` wrap (n-G2-2),
   the dead oversize belt (n-G2-3), the evict-marker ordering
   (n-G2-4), the leg roster (n-G2-5), the `written` payload
   (n-G2-6), the history-as-pin choice (n-G2-7).

Nothing here is reachable-and-wrong on the committed evidence path —
the majors and minors are semantic/fidelity gaps that the lane's own
run demonstrated but did not name. The wire itself holds.
