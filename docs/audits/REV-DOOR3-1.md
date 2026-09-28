# REV-DOOR3-1 — `rev/door-3-1`

Independent hostile review of the merged `corr/door-3` corrective
(`b184dc3f` `door-3: ×1` + `2bb2033a` `door-3: ×2`, merged at
`ac044e69`; reviewed tree = `origin/hoplite/parion-f1e092d0` tip
`ac044e69`). Read-only on production sources — zero production bytes
changed.

**Verdict: SOUND — 0 critical / 0 major / 0 minor / 1 latent / 2 nits.**

The F-DOOR2-3 fix is verified at mechanism level: both halves of the
claim hold, the load-bearing half is the mint gate as documented, and
every reachable producer of a sentinel-shaped pull word is accounted
for.

## Verified claims

### V1 — mint gate covers every minted-name path to the pull

`decode_name` validates `words[1..5]` (all four `ServiceName` field
words — every name offset) and is the sole name gate on both mint arms:
`op_run` calls it before `spawn_named`, `op_runv` calls it before the
ARG stage commits through the same `spawn_named` leg. The pull stream
emits `proc_table::row_word(i, 2..=5)`, which re-packs `row.name` —
the same 32 bytes `decode_name` validated (record-time `.elf` strip is
inert on minted names: `.` fails the charset first; `len ≤
SPAWN_MAX_NAME_BYTES = 28` keeps the zero tail). The wire words and the
validated words are byte-identical — no divergence channel exists.

ARG string entries ride the *inbound* stage (DDENV), never the
outbound pull, so RUNV's `str_w0..w3` fields add no pull surface.

### V2 — the sentinel set is complete for this wire

The bound holder's NEXT arm emits exactly two shapes: a staged word,
or `spawn_reply(SPAWN_OP_DONE, 0)` — a *bare* `0x78`. A typed
`ERR | code<<32` can never reach a bound holder mid-pull: ERR replies
are produced only by the epoch gates (no-hello/busy/forbidden — which
go to a *foreign* or unbound sender that is not draining the pull) and
by request-level arms whose reply the caller classifies with
`spawn_reply_split`, not `spawn_pull_word`. The remaining reply class
is transport failure, covered by `is_lapse_word` (band floor
`SYS_ERR_IPC_CANCELLED = u64::MAX - 19`). `SPAWN_OP_ACK` and the
request ops are never pull sentinels. The refused set {`0x77`, `0x78`,
lapse band} is the complete collision class.

### V3 — the exact-word claim is true: classifier alone was inert

Under `decode_name`'s zero-tail + charset rules a minted field word
can equal `0x77`/`0x78` *only* as the bare word — the colliding names
are exactly `len ≡ 1 (mod 8)` ending in `w`/`x` (`len ∈ {1,9,17,25}`
under `SPAWN_MAX_NAME_BYTES = 28`). Any other `w`/`x` placement leaves
a nonzero byte below it, so the word is not the bare sentinel — and is
DATA under both the old class-band rule and the new exact-word rule
(a class-band-shaped word requires bytes 1..3 of the word NUL, i.e. an
interior-NUL name, already refused as dirty-tail). The audit's claim
that the class-band match was unobservable on reachable inputs is
correct; the mint gate is genuinely load-bearing.

### V4 — regression surface is bounded, intended, and empty today

The refusal set is exactly `len ∈ {1,9,17,25}` names ending in `w`/`x`
— every shipped `user-*.elf` member (`hello`, `pmprobe`, `fetch`,
`filereader`, `fsbind`, `fsprobe`, `bulkread`, `bye`, `ask`, `bench`)
is clean, and the refusal is the correct-by-construction `malformed`
(the name is wire-inexpressible — it can never ride the pull it would
ride). Same class and same precedent as `d3_wire_name_ok` (F-VFS-1-2).
`malformed` over `no-such-program` is right: the program may exist;
the *wire shape* is what cannot carry it.

### V5 — spawn_wait / pack arms still handle a legit sentinel correctly

`spawn_wait` keeps its class-band tail decode (`spawn_reply_split(tail)`
on the post-window word: DONE → verdict, typed ERR → `Refused(code)`,
anything else → `Lapsed`) — untouched and correct, since request/tail
replies are legitimately class-packed. `pull_bounded` at all four
consumers (exec_ps, exec_status, spawn_wait, pm_budget) fails typed on
`Ambiguous`/`Overrun`/`Lapsed` — a mid-window sentinel is a refused
pull, never a silent hole.

### V6 — no stall vector

pm is the stream producer: NEXT always answers (staged word or bare
DONE when the cursor lapses), the armed length is declared by the
LIST/STATUS/BUDGET ACK, and the drain is `want`-bounded. A producer
that never emits the terminator is impossible on this wire — a lapsed
cursor serves DONE to every later NEXT. There is no remote-controlled
withhold-the-sentinel path. `spawn_wait` is additionally bounded by
`SPAWN_WAIT_POLLS = 256`.

### V7 — the non-name row words cannot collide

Row word 0 is `pid` — `PROC_TABLE_MAX = 20 < 0x77`, monotonic from 1,
no wrap. Row word 1 is `state | exit_status<<32` — `state ∈ 1..=4`
(low 32 can never be `0x77`/`0x78`) and `exit_status` is masked to the
low-32 code at `mark_exited`/`mark_killed`, so the word tops out at
`0xFFFFFFFF_00000004 < LAPSE_BAND_FLOOR`. The name words were the sole
collision field — as the corrective claims.

### V8 — the r_audit_door2 re-aim asserts the fixed shape

The re-derived pin asserts the flattened exact-word classifier present
*and* the `spawn_reply_split` band-match absent — it fails at the
pre-fix tree (band shape present, exact shape missing). Direction is
correct; this is a real re-derivation, not a relaxation. The
`Re-aim (door-3)` census holds at 4 in lib.rs and the disjunct census
stays at 17 — no `||`-joined historical cells.

## Latent

### L-D3R-1 — the mint gate is not the only proc-row producer

`proc_table::record` carries no sentinel check itself and has a second
producer: `pack::mount` replays the delegation-pack seed rows
(`pm_delegation::record_proc` — agent names + `DRIVER_DOMAINS`
`elf_name`s) straight into the table, bypassing `decode_name`. A
future boot-domain name of `len ≡ 1 (mod 8)` ending `w`/`x` (e.g. a
renamed driver) would mint a row whose name word reads as stream
control on every LIST/STATUS pull — degrading to typed
`refused wire-ambiguity`/`Lapsed` (fail-safe, never silent), but
permanent for that row's lifetime. Verified safe *today* by
enumeration: all 14 seed names (`registry`, `llm`, `vision`, `vfs`,
`vmm_smoke`, `tcg_driver`, `virtio_blk_driver`, `e1000_claim_stub`,
`assistant`, `vfs_server`, `console`, `tmpfs`, `shell`, `bootcheck`)
pack to no sentinel word. Fix direction if a corrective wants it:
hoist the derived-set check into `proc_table::record`/`record_proc`,
or pin the seed set. Same class: the BUDGET pull stages raw slot
numbers (`cnode_slot`/`tcb_slot`/`stage_span`) — every value lives in
`{0..=4, 29, 32} ∪ [3760, 3888]` by construction, sentinel-free today
but likewise unguarded against a future layout change.

## Nits

- **N-D3R-1** — the `is_lapse_word(w)` conjunct inside `decode_name`
  is unreachable by construction: it runs after charset validation, so
  every surviving word is pure ASCII (`≤ 0x7A7A…`), never
  `≥ u64::MAX - 19`. Harmless defense-in-depth and consistent with the
  derived-from-constants discipline; worth a comment's honesty only.
- **N-D3R-2** — `spawn_pull_word`'s doc paragraph correctly rules
  typed ERR as DATA "mid-pull", but a reader could miss that this is
  *only* true on the pull leg: the same word at request level (STATUS
  reply) is still class-band. The code is right — `spawn_wait`'s tail
  decode is separate — the doc could name the boundary more sharply.

## Deliverables

- Pins: `kernel/tests/r01a-host/src/r_rev_door3_1.rs`
  (+ `pub mod r_rev_door3_1;` at lib.rs END; MODS/ROWS sorted inserts,
  marked `Re-aim (rev-door-3-1)`).
- Sidecar: `kernel/logs/solo-integration/rev-door-3-1.cmd.txt`.
- Ledger: `| rev-door-3-1 |` appended as TRACK-U's END row.
