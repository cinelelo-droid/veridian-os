# DOOR3-CORRECTIVE — `corr/door-3`

Corrective for `docs/audits/AUDIT-DOOR-2.md` (`audit/door-2`, verdict
0c/0M/1m/6 latent-or-note), closing the minor finding F-DOOR2-3 and
disposing the six latent/note findings. Production scope:
`userland_rt/src/lib.rs` (`spawn_pull_word`) and
`pm/src/spawn_door.rs` (`decode_name` + its `is_lapse_word` import).
No wire-contract change — `spawn_contract`/`door_contract` are
byte-untouched; the fix brings the code to the contract's documented
rule.

## F-DOOR2-3 (minor) — class-band sentinel match on the pm pull — CLOSED

The finding: `spawn_pull_word` classified pull words by class-band —
`spawn_reply_split(w).0 == SPAWN_OP_DONE || == SPAWN_OP_ERR` — where
`door_contract` documents the pull-wire ruling as **exact-word**
(`word == err_class`, never the class band; the same ruling
`d3_pull_word` rides via `d3_vfs_is_err`'s exact `==`).

### What is actually reachable

`pm`'s NEXT arm emits only staged row words and the bare
`spawn_reply(SPAWN_OP_DONE, 0)` terminator (`0x78`). Of the six
`SPAWN_ROW_WORDS`, the pid word is bounded by `PROC_TABLE_MAX` (20 <
`0x77`) and the state word is `state | code<<32` with `state` ∈ 1..=4
— neither can carry `0x77`/`0x78` in the low 32. The name words
(w2..w5) are the only collision surface: under `decode_name`'s
strict zero-tail rule the reachable colliding names are exactly the
ones whose packed field word IS a bare sentinel — `w`/`x` whole
(len ∈ {1}) or `w`/`x` final at a field word's byte 0 (len ∈
{9, 17, 25}). Every other `w`/`x` placement leaves a nonzero byte
below it in the word.

Exact-word alone does not retire that residual class: a bare `0x77`
word is the sentinel under BOTH rules. So the fix is two halves,
each lifted straight from the sibling-door precedent:

1. **Classifier conformance** (`userland_rt/src/lib.rs`) —
   `spawn_pull_word` now matches `w == SPAWN_OP_DONE ||
   w == SPAWN_OP_ERR` on the whole word, structurally identical to
   `d3_pull_word`'s `w == D3_OP_DONE || d3_vfs_is_err(w)`. Typed
   `SPAWN_OP_ERR | code<<32` words are DATA mid-pull (pm's NEXT arm
   never emits one to a bound holder — request-level replies, which
   are correctly class-band, stay on `spawn_wait`'s
   `spawn_reply_split(tail)` decode, untouched).
2. **Mint-gate refusal** (`pm/src/spawn_door.rs`) —
   `decode_name` refuses a name whose packed field word is
   `sc::SPAWN_OP_DONE`, `sc::SPAWN_OP_ERR`, or `is_lapse_word(w)` —
   the `d3_wire_name_ok` F-VFS-1-2 precedent: the refused set is
   derived from the constants, never a hand-list, and the refusal is
   the typed `SPAWN_ERR_MALFORMED` both RUN and RUNV already return
   on `None`. A `run w` now fails loud at spawn instead of minting a
   proc row whose name word collides with stream control on every
   STATUS/LIST pull.

Net effect: sentinel-class name words are unmintable, and any future
producer of a band-shaped (not bare) sentinel word rides DATA as the
contract rules. The audit's defect pin in `r_audit_door2.rs` was
re-derived to pin the new shape (`Re-aim (door-3)`); `r_s1_corr`'s
local pm model was re-derived to exact-word.

## Latents — guards verified and pinned

### F-DOOR2-1 — pm v1/v2 ops carry no declared-length gate — LATENT (zero-fill closes)

RUN/STATUS/KILL/NEXT/LIST/BUDGET read `words[…]` without consulting
`out.length` (only HELLO/RUNV/ARG gate on it). Reachability requires
a sender that declares `info.length` short but relies on words it
never sent — impossible by construction: `MessageRegisters::empty()`
/`one_word()` zero-fill `words: [0; MAX_MSG_WORDS]` and the SYS_SEND/
SYS_CALL arms copy only `msg.words[1..(1 + extra_words)]` then
publish `info.length = 1 + extra_words`. An under-declared word is
delivered as literal `0`, which lands RUN on MALFORMED (len-0 or
dirty-tail decode), STATUS/KILL on pid-0 refusal, NEXT/BUDGET on the
existing zero-tolerant arms. Latent, not live — the kernel's copy
bound IS the declared-length gate. Pinned: zero-fill constructor +
both declared-length copy sites (`r_door_3::latent_zero_fill_guard`).

### F-DOOR2-2 — registry NOTIFY_EXIT reads `msg.words[1]` ungated — LATENT (same class)

Same mechanism: an under-declared NOTIFY_EXIT delivers `words[1] ==
0`, and the arm already refuses `dead_tid == 0 ||
dead_tid == TOMBSTONE_TID`. The `0`-word case fails closed, never
untombstones a live row. Pinned: same zero-fill guard +
the arm's `dead_tid` refusal (already in `r_audit_door2::defect_pins`).

### F-DOOR2-4 — registry_srv twin divergences — LATENT (bootcheck-confined)

The twin (`Send`-leg verbatim-rights LOOKUP relay, no scope/member
awareness, no name validation) exists only as
`bootcheck/src/payload_registry.rs`, linked into `bootcheck.elf`'s
`.registry_srv.text` for the bootcheck gauntlet. No production door
source references `registry_srv`/`payload_registry` — the twin can
never serve a production client, and `init/src/registry_srv.rs` no
longer exists (the wave-a-c5 wholesale move). Its divergences are a
test-payload fidelity gap, not a production door defect. Pinned:
confinement census over every production door source dir
(`r_door_3::registry_srv_bootcheck_confined`).

## Notes — disposed

### F-DOOR2-5 — zero door-side helper adoption — DISPOSED (documented deferral)

`door_contract`/`userland_rt` ship door-server helpers
(`door_request`, `DoorEpoch`, `DoorPull`, `door_revoke_deposits`, …)
that no door uses — every door hand-rolls its epoch/lapse/deposit
legs. Deliberate deferral: retrofitting four working hand-rolled
machineries onto shared helpers is a refactor lane, not a defect;
the audit's `door_helper_adoption_census` pin keeps the count at 0
so any adoption lane re-aims it explicitly. No code change.

### F-DOOR2-6 — final-ARG `ACK|pid` vs `ACK|next_seq` shape ambiguity — DISPOSED (trusted producer)

On the client's final ARG push pm replies `spawn_reply(SPAWN_OP_ACK,
pid)` — a word shape-identical to the intermediate `ACK|next_seq`
acks. The ambiguity is interpretation-only: `spawn_runv` stops
pushing after the final entry, so the client never consumes the
value as a seq; the pid payload is exactly what the caller wants.
The producer is the trusted pm server (sender is kernel-attested —
`sender_tid`/`badge`), so a forged `ACK|pid` cannot reach the
shape-blind site. No code change.

### F-DOOR2-7 — `pm_err_tag` lacks codes 14–16 — DISPOSED (display-only)

`SPAWN_ERR_FORBIDDEN`/`_PROC_TABLE_FULL`/`_STALE_BINDING` print as
the generic `err` tag in shell diagnostics. Display fidelity only —
the typed code still reaches the caller in `SpawnWait::Refused(code)`
and every programmatic consumer reads the code, not the tag.
Low-value cosmetic gap; recorded, deliberately not churned (the
tag table's growth policy is a UX lane). No code change.

## Re-aims (marked `Re-aim (door-3)`)

- `r_audit_door2.rs`: F-DOOR2-3 defect pin re-derived to the
  exact-word shape (band shape now asserted absent);
  `scope_line_census_exact` literals 1317→1332
  (`pm/src/spawn_door.rs`), 1237→1242 (`userland_rt/src/lib.rs`).
- `r_audit_door1.rs`, `r_audit_merge7.rs`, `r_audit_merge8.rs`,
  `r_urt_audit1.rs`: the same two line-census cells re-derived.
- `lib.rs`: `expected_count("pm/src/spawn_door.rs")` 1317→1332;
  `successor_admits` MODS/ROWS sorted inserts (`"r_door_3"`,
  `"| door-3 |"`) + the END decl block.
- `r_s1_corr.rs`: the self-contained pm classifier model re-derived
  to exact-word (class-band word → DATA, bare word → sentinel).
- No `||`-joined census disjuncts; the disjunct census stays at 17.

## Pins added (`r_door_3`, declared once at lib.rs END)

- `exact_word_classifier` — the new flattened classifier shape, the
  old band shape asserted absent, the contract's `exact-word` ruling
  + `door_err_exact`, and `spawn_wait`'s untouched tail decode.
- `sentinel_names_unmintable` — the `is_lapse_word` import, the
  derived-constant refusal inside `decode_name`'s body (ordered
  before the copy-out), single `Some(len)` exit, `decode_name(`
  census 3 via the central table.
- `exact_word_model_check` — behavioral model: bare `0x77`/`0x78`
  still Sentinel, band words DATA, lapse band Lapsed; packed-name
  proof that `w`/`x`/`abcdefghw`/`abcdefghijklmnopx` are unmintable
  while `aw`/`wx`/`ls` mint — and that the bare `0x77` word is the
  sentinel under both rules (why the mint gate is load-bearing).
- `row_shape_bounds_collision_class` — `SPAWN_ROW_WORDS` 6,
  `PROC_TABLE_MAX` 20, states 1..=4, `0x77`/`0x78` constants, the
  `state | exit_status<<32` row shape, the bare-DONE NEXT
  terminator.
- `latent_zero_fill_guard` — `words: [0; MAX_MSG_WORDS]` + the two
  declared-length copy/publication sites (SYS_SEND + SYS_CALL).
- `registry_srv_bootcheck_confined` — the twin's `pub mod
  payload_registry;` in bootcheck + zero references in every
  production door dir.
- `report_sections`, `lane_bookkeeping`, `reaim_census`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/door-3.cmd.txt`
