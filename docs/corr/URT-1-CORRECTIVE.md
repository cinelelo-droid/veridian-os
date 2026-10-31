# URT-1 Corrective — `docs/audits/AUDIT-REPORT-URT-1.md` findings

`docs/corr/URT-1-CORRECTIVE.md` · lane `a-urt-corr` · branch `corr/urt-1` · cut from
`hoplite/parion-f1e092d0` tip `82db44f6`. Anchors re-derived at
that tip.

Convention: one commit `corr a-urt-corr: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS; every
refusal reuses the existing `u13_err`/`fs_err_show` typed-IO
convention — no new wire code needed); host pins in
`kernel/tests/r01a-host/src/r_urt_corr.rs` (+`pub mod r_urt_corr;`
at lib.rs END) and `r_urt_audit1` pins re-aimed at
equal-or-greater strength where they asserted pre-fix truth.
kernel/src untouched — the lane is userland + one init slot
geometry re-declaration (below); the recount
cell (248 files / 145,933 LoC) stands unre-aimed. TCG-only
evidence.

## Dispositions

| finding | verdict | pre anchor (audit tree `e89192b9`) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-URT-1-1 (m) | **FIXED** | `cmd_head`/`cmd_wc` `Ok(n)` arms took `vfs_read_bulk`'s folded short count verbatim — `Ok(0) => break` silently yielded on the fold; the only two of the seven content-read call sites without the recheck | `shell/src/main.rs` `cmd_head`/`cmd_wc` | Both sites carry the file's own arm shape verbatim — `if n < n_want { print(" refused\n"); u13_err(con, <verb>, D3_VFS_ERR_IO); refused = true; break; }` — the same `n < want` → `err io` classification fs_copy/cmd_grep/scan_lines/u17_scan_lines (and u17_read_bytes' `got >= n` equivalent) already enforce, with the already-printed `refused` marker closed out. A sentinel-shaped content word or lapsed NEXT now surfaces `head: err io` / `wc: err io` typed — never a silent hole mid-file or an undercount under wc's "never a silent short count" doc. Census post-fix: **0 of 7** content-read sites delinquent (the 8th call, `cmd_tail`'s 1-byte `Ok(_)` probe, is A-URT-1-4's documented-inert marker leg). |
| F-URT-1-2 (n) | **FIXED** | `u14_parent_check` gated mkdir/touch/rmdir/echo/sed only; write/append/rm/cp/mv carried `/` verbatim — `tmp:a/b` creatable-but-un-touchable across half the write surface | `shell/src/main.rs` `cmd_write`/`cmd_append`/`cmd_rm`/`cmd_cp`/`cmd_mv` | One grammar, all ten mutating+reading verbs: every wire name now routes through `u14_parent_check` after `fs_open` (+ the `[SHELL] <verb> name=` print) and before any mutation — same order the five already-gated verbs use. Single-arg verbs (write/append/rm) check `path`; cp/mv check **both** `spath` and `dpath` before either side opens dst, refusing `err not-found` on the first `/`-carrier. Census post-fix: 12 call sites = 8 single-arg + cp/mv dual-arg. Success transcripts unchanged byte-for-byte; the refusal path adds the same `vfs epoch released` cleanup the gated verbs run. blk image authors flat names only (`build_d1_disk.py` emits basename-level entries), so gating cp/mv's src arg can't refuse a legitimate tmp:a/b read — refusing it is the point. |
| F-URT-1-3 (n) | **FIXED** | `exec_write`'s WRITE reply decoded `d3::d3_vfs_err_code(r)` under `fs_is_err(r)` — a lapsed `u64::MAX`/garbage answer spliced `refused code=4294967295`; the file's own `err_code_or_io` sat ~20 lines away, converted at 8 sibling sites by a-d3-corr but never here | `userland_rt/src/toolcall.rs` `exec_write` | The site now calls `err_code_or_io(r)` — typed ERR replies still report their code, and lapse/garbage answers resolve to `D3_VFS_ERR_IO` like every sibling. Post-fix there is no `d3_vfs_err_code` call under `fs_is_err` left in the file — every decode is the helper or the guard. |
| F-URT-1-4 (n) | **FIXED** | `assist_turn`'s armed pull ran `sink(&b)` + `for &byte in &b` — captured the whole 8-byte word; TOKEN's declared `bound` bounded termination only, so a non-8-aligned emission leaked ≤7 stale stage bytes as content | `userland_rt/src/toolcall.rs` `assist_turn` | The capture extent is now `let take = (bound - out.pulled).min(8) as usize;` — both `sink(&b[..take])` and the capture loop trim to the declared byte len. `out.pulled += 8` stays word-granular (the pull is a word — the count of *words moved* is unchanged); only what lands in the emission/capture buffers is len-bounded. Same `min`-trim shape `mem_collect`'s `(got * 8).min(cap)` already carries in-file. |

## Note dispositions (A-URT-1 ×9 — verbatim)

- **A-URT-1-1 (n)** — `vfs_read_bulk` folds `Lapsed` into the same `Ok(got*8)` as `Ambiguous`; doc justified Ambiguous only; lapsed ⇒ unknowable cursor — convention-carried, not typed. → **FIXED-DOC**: the fold's doc comment now names the Lapsed arm explicitly and states the fold is defensible ONLY under the caller-recheck contract every consumer carries (`n < want`) — the convention is recorded as load-bearing, and F-1's two sites now carry it. Typing the fold (an `Err` arm) is rejected on the same grounds the doc gives: `got*8` honest bytes plus caller recheck is the file's one convention — a typed variant would fork the wire class for no reachable-caller gain.
- **A-URT-1-2 (n)** — `call_deadline_us` zeroes `out.badge`/`out.sender_tid`; CALL replies carry no provenance — client can't verify which door answered (bounded — forging needs the caller's own ep). → **DOCUMENTED-INERT**: zeroing is honest (SYS_REPLY_RECV delivers word0+words only); verification-by-door is structurally impossible on this wire and `lookup_service`'s `words[0]==0 && extra_caps>0` shape is already bounded to the caller's own endpoint. No code change; the zeroed fields remain the pin-visible shape.
- **A-URT-1-3 (n)** — `fs_stat_typed`/`fs_stat_pair` check `fs_is_err(len)` but return `ty` unchecked — a sentinel/lapse-shaped type word flows as valid type. → **FIXED**: both STAT twins now `else if fs_is_err(ty) { Err(ty) }` — a lapse/sentinel type word takes the same typed refusal the length word gets; only a real `D3_VFS_TYPE_*` (or a non-err unknown tag the caller compares) reaches callers.
- **A-URT-1-4 (n)** — `cmd_tail`'s 1-byte probe takes `Ok(_)` unchecked; `Ok(0)` fold decides `skip_first`. → **DOCUMENTED-INERT**: the fold lands `probe[0]==0 ≠ '\n'` → `skip_first=true` — the safe arm (drops a possibly-fragmented first covered row, and the `-? earlier` marker already advertises the coverage cut). `Err` also maps to `true`. No path yields a confident-but-wrong answer.
- **A-URT-1-5 (n)** — `flen - pos`/`flen - consumed` underflows on concurrent truncate → huge armed window → typed-refusal arms catch it (latent — no second writer on the flat fabric). → **DOCUMENTED-LATENT**: no second writer exists; the wrapped window's first pull lands sentinel/lapse/typed-refusal arms that refuse — never a silent read. `cmd_tail`'s `flen.saturating_sub(TAIL_MAX_BYTES)`/`flen.saturating_sub(off)` legs already carry the saturating shape.
- **A-URT-1-6 (n)** — `D3_BULK_MAX` comment says "16 KiB" vs const 4096 — stale doc. → **DEFERRED**: `shared/` is byte-identical under the freeze gate this lane must pass (`check-abi-freeze.sh`); a comment-only fix in `shared/src/d3_contract.rs` is still a shared/ byte change. Filed for the next shared-touching lane; the pin keeps asserting the stale comment's presence so the deferral is visible, not silent.
- **A-URT-1-7 (n)** — every `usize::MAX` can't-know pull leg (ls_rows, ls_drain, mem_drain, exec_cat fallback, read_window leading fallback, exec_ps `count*6`) is provider-termination-bounded — deadline-armed per NEXT but provider-honesty-bound. → **DOCUMENTED-INERT**: each NEXT returns by `IPC_REPLY_TIMEOUT_US` (a dead provider can't hang the caller); a talkative non-terminator holds a drain but the `+? more`/`wire-ambiguity` markers record it. Bounding provider honesty is a policy, not a defect — unchanged.
- **A-URT-1-8 (n)** — absent surface: no var-expansion machinery exists (`$x`/`$?`/`${x}` echo literally; no `let`/`export`/`env` verbs). → **DOCUMENTED-ABSENT**: confirmed — `export` appears nowhere in the shell source (host pin asserts); the expansion-order axis resolves to comment-strip → connector split → token split per the audit. Nothing to fix; named for the record.
- **A-URT-1-9 (n)** — `mem_collect`'s `MEM_SKIP`/`MEM_FAIL` logs decode `d3_vfs_err_code` unguarded (×3) + `u64::MAX` at the OPEN_FAIL site — F-3's class at marker-log only. → **FIXED**: all four sites now print `err_code_or_io(...)` (`fd`, `r2`, `r3`, `tail`), and the last guarded-but-inline decode in the fn (`reply`) was converted to the helper for uniformity — `mem_collect` contains no `d3_vfs_err_code(` and no raw `u64::MAX` print. Lapse/garbage answers render `code=1` (the typed IO class) at the log, same class F-3's fix enforces in records.

## Pin re-aims (equal-or-greater strength)

`r_urt_audit1` (audit pins assert current truth — the buggy cells
drifted, so each was re-aimed at post-fix truth, stronger than
before):

- `f_urt_1_1_head_wc_no_want_recheck` → `f_urt_1_1_head_wc_want_recheck`:
  was `!head.contains("n < want")` etc; now asserts `if n < n_want`
  + `D3_VFS_ERR_IO` + `!Ok(0) => break` at both sites, plus the
  five sibling legs' convention retained.
- `f_urt_1_2_parent_check_divergence` → `f_urt_1_2_parent_check_uniform`:
  was 5 gated / 5 ungated / uses==5; now 10 gated (cp/mv dual-arg)
  / uses==12.
- `f_urt_1_3_write_reply_unguarded_err_code` → `f_urt_1_3_write_reply_gated_err_code`:
  asserts `err_code_or_io(r)` present and `d3::d3_vfs_err_code(r)`
  absent in `exec_write`.
- `f_urt_1_4_armed_pull_pad_capture` → `f_urt_1_4_armed_pull_len_bound_capture`:
  asserts `sink(&b[..take])`, `for &byte in &b[..take]`,
  `(bound-out.pulled).min(8)`, `!sink(&b)`.
- `conformant_note_anchors` A-3 arm: `!st.contains("fs_is_err(ty)")`
  → asserts `fs_is_err(ty)` in BOTH twins.
- `census_counts_and_constants` LoC cells: TOOLCALL 2134→2151,
  SHELL 5641→5740, URT_LIB 677→682.

`r_urt_corr` (new) adds the discharge census pins: 0-of-7
delinquent bulk consumers, 12-site parent-check census,
`mem_collect` gated-decode census, fold-doc Lapsed naming,
report/ledger-END/sidecar fields, kernel/src recount unchanged.

## Surfaced bound — shell stage span (lane-inflicted)

The fix surface grew `shell.elf`'s staging demand from 58 to 63
slots (58 PT_LOAD pages + 4 stack + 1 DDENV, measured off the
built ELF) — over the declared `stage_span 3700..3760` (60), which
cannot widen: the U11-relocated spawn pool abuts its limit at
`3760..3888`. Per the file's own convention (vfs `600..643`: the
declared bound is the real demand's own edge, a grown ELF refuses
rather than silently overruns a neighbour), the shell's span
re-declared to `init/src/loader.rs`
`stage_span: SlotSpan { base: 1065, limit: 1128 }` — the first
63 slots of the U11-freed old-pool band `1065..1129`, surveyed
vacant in `init/src/loader/spawn_pool.rs`'s module geometry
(above the door territory `1059..1064`, below tmpfs's
`1140..1199`, clear of every declared span/band/static row).
`r29_5`'s disjoint-window pin, `r36_2`'s span-bound pin, and
`r28_1`'s occupied-band collision table re-aimed at the same
strength; `r_urt_corr` adds the relocation census pin. kernel/src
still zero-delta; `shared/` byte-identical.

## Recount

`kernel/src`: **248 files / 145,933 LoC** — byte-identical to the
audited cell; the lane touches `shell/` + `userland_rt/` +
`init/` (the stage-span re-declaration above) only.
Recount cells not re-aimed (nothing moved). `shared/`:
byte-identical (`check-abi-freeze.sh` PASS). `assist_toolcall.rs`,
`assist_contract.rs`, `user/ask`, `user/bulkread`,
`libveridian`, `tmpfs`: untouched.

## Gates

Sidecar: `kernel/logs/solo-integration/a-urt-corr.cmd.txt`.

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS byte-identical (shared/ untouched).
- `cargo check -p veridian-kernel` — clean (warnings pre-existing baseline).
- `cargo check -p shell -p userland_rt` — clean.

## TCG leg

`tools/run-u14-tcg.sh` gains two evidence legs (F-URT-1-2's
`write tmp:a/b` → `err not-found`; F-URT-1-1's sentinel-short
`sent.bin` via `--extra-file`: `wc`/`head` must surface
`err io`, not a silently-holed count). Legs + expected markers
added to the runner; the TCG run's PASS/`named-bound` outcome is
recorded verbatim in the sidecar — TCG-only evidence, never
hardware.
