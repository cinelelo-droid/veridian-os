# REVIEW-SHELLVERBS-1 — adversarial review of the shell/tool verb lanes

**Lane:** `rev/shellverbs-1` (READ-ONLY on production code) · **Base:** `hoplite/parion-f1e092d0` @ `314577f7`
**Scope (merge commits):** g/25-sysinfo `3adada79`, u/37-diffcmp `f8e040a5`, u/38-sed `5c1b0d04`, g/26-search `bc9f9239`, u/39-textreshape `aefdc451`, u/40-pipeutils `93af707f`, g/27-diff `1704cfae`, a/wave5-corr `8da2f1eb`.
**Method:** source-level mechanism verification of `shell/src/main.rs`, `shared/src/assist_toolcall.rs`, `userland_rt/src/toolcall.rs`, `userland_rt/src/lib.rs`, `init/src/loader{,/spawn_pool}.rs`, `user/ask/src/main.rs`; per-commit `--stat` sweep for wire/manifest drift; scratch `rustc` reproductions for the two arithmetic defects; all four gates.

## Verdict

**REVISE — 0c / 0M / 2m / 1n.**

The ReadOnly dispatch architecture is sound and correctly fail-closed, every buffer/line/range/pipe bound I could adversarially probe holds, the `[[tool:]]` verbs are genuinely read-only door-side, R-U-4 survives (writes remain provider-refused or tmpfs-only), the frozen manifest is untouched, and the seven pin modules are substantive (needle-shaped, not vacuous). Two unchecked-arithmetic defects survive in the u40 verb bodies — both panic in debug and silently mis-answer in release — plus one documented consent/dispatch asymmetry.

## Axis 1 — ReadOnly dispatch gate (verified)

- `SCRIPT_RO` (`static mut`) + `ScriptRoGuard` (Drop restores caller posture) arm only inside `Gate::exec_script_ro` → `exec_script`. The `Mutating` path routes through `confirm:` + the unarmed `exec_script` (`userland_rt/src/toolcall.rs` :3655/:3722).
- Every re-entry funnels back through `dispatch`: `eval`/`source`/`.`/`xargs`/`time`/`$(…)`/`case` arms — the RO stage gate at `dispatch`'s `:13342` consults `script_ro_stage_ok` on the post-expansion head+tail.
- `script_ro_stage_ok` (`assist_toolcall.rs:3342`) = `SCRIPT_RO_VERBS` membership ∧ `!tail.contains(&b'>')` ∧ `script_stage_class == ReadOnly`. Fail-closed on unlisted heads by construction.
- `SCRIPT_RO_VERBS` `[&str; 46]` verified: no mutating head is in it. Effectful heads absent by construction — `TOOL_RUN_VERBS` (9), `run`/`kill`/`source`/`.`/`eval`, `split`/`mktemp`/`time`, `unset`/`let`/`read`/`getopts`/`shift` (r3cc-corr), Interactive family (`edit`/`ed`/`ask`/`tool`/`toolrep`/`toolseq`), control keywords, `quit`/`exit`.
- Tail-dependent verbs in the table are tail-gated: `history -c`→Mutating, `history >f`→`>` byte, `trap` non-bare→Mutating, `set`/`export` non-empty→Mutating (pre-checked again at dispatch :13261 via `u19_assign_shape`), `xargs` consume-seated→Mutating (R-SHELL-R3-REV-1-1b fix present), `echo $x` with `>` minted by expansion→`>` byte on the post-expansion tail.
- `sed` is deliberately NOT in the RO table — it consents ReadOnly then refuses `script: read-only` at dispatch (fail-closed, pinned by `r_shell_r3cc_rev1`, see F-3).
- `[[tool:]]` verbs genuinely read-only door-side: `exec_sysinfo` = volatile telemetry reads + `pull_bounded`/`spawn_pull_word` census + `ls_drain` counts; `exec_search` = bad-pattern gate (empty/>64B/non-printable/glob-bytes) + tmp:-only scope + bounded dirent walk; `exec_diff` = scope census + `TOOL_WIN_MAX` windows + bounded resync (`dsum ≤ 2*DIFF_SYNC_MAX`). `search_file` bounds `name > 32B` BEFORE the 36-byte `pathb` copy (m-WAVE5-1 fix verified present); `memsearch` sits on both run-gate exclusion lists (n-WAVE5-2 verified).
- Consistency counts verified programmatically: `TOOL_VERBS` declared/actual 23/23, `TOOL_RUN_VERBS` 9/9 (sed correctly removed by u38), `TOOL_REPAIR_SNAP` 25/25, `SCRIPT_RO_VERBS` 46/46.
- `u19_var_snapshot`/`u19_var_restore` restore the `for`-loop var on every exit (normal/break/run_list-fail/table-full).
- Ask-side (`user/ask/src/main.rs`): console-less client refuses `confirm-required` on every `run`/`confirm:` call; emission-carried `confirm:` is a refused forge; read verbs run ungated — the split is correct.

## Axis 2 — bounds / caps (mostly verified; two defects)

Verified bounded: `u17_scan_lines`/`u21_pipe_lines`/`u17_stage_lines` (`lines > max → TooLarge` before `on_line`; `llen ≥ DIFF_LINE_LEN → TooLarge` before write — staging can never overflow `rows[n]`/`lbuf`); sed grammar `u38_sed_cmds` (ops p/d/s only, no w/r, ≤8 cmds, literal patterns ≤64B — no regex, no blowup class), `u38_sed_applies`/`u38_sed_subst` (`windows().any` bounded, SED_MAX_LINE bound, `u38_sed_out` cumulative ≤ PIPE_MAX); `cmd_diff` O(n·m·SYNC²) bounded (`DIFF_MAX_LINES/BYTES`, `dsum ≤ 2*DIFF_SYNC_MAX`, `diff_line` bounded); `comm`/`join`/`paste` (U39_MAX_LINES×2 stages, `join: unsorted` enforced BOTH sides before merge, `u17_nth_field` linear bounded); `nl` (u64 counter ≤ staged 256); `tac`/`rev`/`fold` (`-w ≤ FOLD_W_MAX=128`); `fmt` (`-w ≤ FMT_W_MAX`); `seq` (i128 remainder math, `checked_add(inc)`, U40_ROW_MAX cap); `yes` (U40_ROW_MAX + `+? more`); `xargs` (LINE_CAP-bounded compose, `xargs: too many args`); `sort`/`uniq`/`cut`/`tr`/`grep` (existing caps intact); `split` chunk-count preflight `chunks > U40_TMPFS_SLOTS(8)` before writes, mid-write ERR closes+deletes partial, tmpfs-only names; `pull_bounded`/`d3_pull_bounded`/`ls_drain` typed verdicts (Done/Ambiguous/Overrun/Lapsed); wave5 floors `*rows > 0`/`*n > 0` present in `emit_more_rows`/`emit_more_bytes`; loader stage-span extension 1340→1434 pinned inside the surveyed-free band.

**F-SV1-1 (minor): `cmd_mktemp` shift-overflow on ≥17 trailing X's.** `shell/src/main.rs` :11695 — `let d = ((base >> (4 * (xrun - 1 - k) as u64)) & 0xf) as u8;` with `xrun` = the trailing-X count of a template ≤ `VFS_NAME_CAP = 32`, so `xrun ∈ [1,32]` and the shift amount reaches `4·31 = 124 ≥ 64`. `u64 >> 64` **panics in debug builds** ("attempt to shift right with overflow" — scratch-verified) and **silently masks** (`124 & 63 = 60`) in release, degrading minted names to repeats of the counter's top nibble (then the STAT/CREATE retry churns `MKTEMP_TRIES=32` or mints duplicate-prone names). Reach: `mktemp XXXXXXXXXXXXXXXXX` (≥17 trailing X's, ≤32B) at the REPL or in a consented mutating script — `mktemp` is Mutating-classed, so RO scripts can't reach it. Contradicts the lane's pinned "never a panic" claim.

**F-SV1-2 (minor): `cmd_split` div-ceil add-overflow on huge `-l`.** `shell/src/main.rs` :11252 — `let chunks = (nl as u64 + per - 1) / per;` with `nl ≤ U40_MAX_LINES = 256` staged and `per` any `u64 ≥ 1` (the `-l` parse :11186/:11195 has no upper bound). For `nl ≥ 2` and `per > u64::MAX − (nl−1)` — e.g. `split -l 18446744073709551615 tmp:f` on a ≥2-line file — `nl + per - 1` overflows: **debug panic** ("attempt to add with overflow" — scratch-verified); **release wraps** → `chunks = (nl−2)/u64::MAX = 0`, which passes the `chunks > U40_TMPFS_SLOTS` gate and reports `wrote 0 chunks` — silently emitting no output where POSIX requires exactly one chunk. The subsequent `(i * per)` product is safe (i < chunks ≤ 8 forces per ≤ 255 when chunks ≥ 2).

## Axis 3 — R-U-4 + frozen manifest (verified)

- R-U-4 intact: `u14_write_gate` refuses bare vfs names on write verbs; `mktemp`/`split` mint `tmp:`-scoped names only; `blk:`/bare names that do reach a write resolve to the vfs provider whose mutations type `read-only` server-side (provider-level invariant, audited in audit-vfs-1, unchanged here). `sed` takes `tmp:`-only operands and refuses `-i` outright; `history > f` routes `u28_history_to_file` through `u14_write_gate` and is `>`-blocked under RO.
- Zero wire changes verified: `git show --stat` on all 8 merge commits — `shared/src/d3_contract.rs` untouched everywhere (the only `shared` edits are `assist_toolcall.rs` table/grammar rows, which are parser-side, not wire). Kernel delta across the whole set is a single flag: `af67f6b9` adds `NO_EXECUTE` to the telemetry-page map in `kernel/src/loader/mod.rs` (parity with `create_new_vspace`'s already-NX arm — defensive hardening, correct). `init/src/loader.rs`/`spawn_pool.rs` edits are the stage-slot extension 1340→1434 (surveyed-free band, pinned). `5c1b0d04` also deleted the stale `assist_toolcall.rs.orig` merge artifact.

## Axis 4 — pins (verified)

- All 8 modules exist and are substantive — `r_g25`/`r_g26`/`r_g27` (12 tests each), `r_u37` (9), `r_u38` (10), `r_u39` (10), `r_u40` (10), `r_wave5_corr` (9): needle-based source pins (`flat()`/`count()`/`read_anchor`), not vacuous admits; no `assert!(true)`/self-referential patterns.
- Merged re-aims not weakened: `r_u36` carries `Re-aim (g24)`/`(u39)`/`(u40)`/`(merge class-rrc)` as equal-or-greater disjunctions (e.g. `1340..1431 || 1340..1434`); wave5-corr's `af67f6b9` strengthened rather than weakened (memsearch added TO exclusion lists; NX flag added to a map that lacked it). `successor_admits` MODS/ROWS covers every lane.
- Census pins consistent: `SCRIPT_RO_VERBS == 46` pinned and counted 46; TOOL_VERBS/RUN/SNAP 23/9/25.
- **F-SV1-3 (note): consent/dispatch alphabet asymmetry, deliberate.** `script_head_class`'s ReadOnly fallthrough admits `sed` + the u39/u40 read-side streams (`nl` `tac` `rev` `fold` `comm` `join` `paste` `fmt` `seq` `yes` `uname` — 11 verbs) into the consent union's `read-only` verdict, but `SCRIPT_RO_VERBS` excludes all 12 → a ReadOnly-consented `[[tool:script]]` containing them runs earlier rows then refuses `script: read-only` mid-script. Fail-closed direction (over-gating, no mutating leak; `r_shell_r3cc_rev1` pins `sed`'s refusal and the len==46 table), but the consent verdict semantically over-promises executability. Acceptable as-is; a corrective could either widen the table (each verb's impl is genuinely read-only) or tighten the consent class — both are policy choices, not safety holes.

## Findings

| id | sev | site | finding | reach / proof |
|----|-----|------|---------|----------------|
| F-SV1-1 | m | `shell/src/main.rs:11695` | `base >> (4*(xrun-1-k))` shift overflow for `xrun ≥ 17` (templates ≤32B admit xrun ≤32; shift ≤124 ≥64) | `mktemp <17+X>` at REPL/mutating script → debug panic, release masked-shift name degradation; scratch-verified |
| F-SV1-2 | m | `shell/src/main.rs:11252` | `(nl + per - 1) / per` add-overflow, `per` unbounded `u64 ≥ 1` | `split -l u64::MAX tmp:f` (≥2 lines) → debug panic, release `chunks=0` → `wrote 0 chunks` while refusing nothing; scratch-verified |
| F-SV1-3 | n | `shared/src/assist_toolcall.rs:3319` | 12 genuinely-read-only verbs (sed + u39/u40 streams) consent `read-only` then refuse at dispatch — deliberate fail-closed; consent over-promises | documented, pinned; no mutating leak |

All earlier closures verified holding: the R-SHELL-R3-REV-1 series' fixes (xargs consume-seat, `$(` inner census, expansion-order `>` coverage, `for`-var restore, assign pre-check) are present and correct.
