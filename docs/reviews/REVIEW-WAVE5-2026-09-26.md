# REVIEW-WAVE5 — adversarial review of the wave-5 merged batch

Date: 2026-09-26. Branch `rev/wave-5` off `hoplite/parion-f1e092d0`
(head `aefdc451`). Review lane — findings filed, no code fixed
(pin files + this report + ledger row only).

Batch under review (merged order on `hoplite/parion-f1e092d0`):
- `g/25-sysinfo` merge `3adada79` (lane `3d4d959d`) — `[[tool:sysinfo]]`
  ReadOnly door-side pull.
- `u/37-diffcmp` merge `f8e040a5` (lane `b40adfda`) — `diff`/`cmp`
  verbs + the `<verb>: flag` refusal class.
- `u/38-sed` merge `5c1b0d04` (lane `e7a120d5`) — bounded `sed` subset.
- `g/26-search` merge `bc9f9239` (lane `35e94a0a`) — `[[tool:search]]`
  read-only tmpfs content search (TOOL_VERBS 22, SNAP 24).
- `a/wave4-corr` merge `38e57139` (lane `5827844b`) — wave-4
  corrective: BAD_SID classify inside `!armed`, COM1 intersection,
  `configured_priority` Option probe fix, uart claim tid, epoch-wrap
  prose bound.
- `u/39-textreshape` merge `aefdc451` (lane `92e78f34`) —
  `nl`/`tac`/`rev`/`fold`/`comm`/`join` over the U17 staged arms.

Verdict: **REVISE** — `0c/1M/0m/4n` (0 critical / 1 major / 0 minor /
4 notes).

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| m-WAVE5-1 | **major** | `userland_rt/src/toolcall.rs:2016-2019` (`search_file`), caller `:2143` (single-file arm of `exec_search`), guard it preempts `:1467` (`read_window`) | **Unguarded slice index on a model-controlled length — the seeded candidate CONFIRMED independently.** `pathb` is `[u8; 4+32]`; the single-file leg builds `pathb[4..4+name.len()]` BEFORE any length check, where `name` is `scope.strip_prefix("tmp:")` verbatim. `[[tool:search|tmp:` + a 33-81B name + `|x]]` parses (inner ≤ `TOOL_TAG_INNER_MAX=94` permits names to ~81B), mints `ToolCall::Search`, dispatches to `exec_search`, and panics `copy_from_slice` at :2018 — a deterministic slice-OOB abort in the door-side tool loop, killing the shell/ask domain mid-turn. The `name.len() > 32 → WinFail::Code(1)` guard exists but sits inside `read_window` (:1467), which runs at :2020 AFTER the panicking copy — `cat tmp:<33B>` refuses `code=1` typed while `search tmp:<33B>` crashes. The walk arm is safe by construction (dirent names ≤32B on the 4-word LS wire, and `names[8][32]`/`nlens` copies are bounded). Sibling `exec_find` :1901 shares the `pathb` shape but is dirent-fed (≤32B) — safe. | search_file — bound `name.len() ≤ 32` before the `pathb` copy (hoist the `read_window` malformed check, or share the `tmp:`+name encoding with a fallible builder); the typed refusal then reaches `search tmp:<long>` the same way `cat` reaches `code=1`. |
| n-WAVE5-1 | note | `userland_rt/src/toolcall.rs:146-166` (`emit_more_rows` — `*rows -= 1` at :162) + `:171-184` (`emit_more_bytes` — `*n -= 1` at :181) vs `:1604` (`emit_more_unknowable`) | Both `+N more` drop loops decrement without a floor guard — `emit_more_rows` runs `*rows -= 1` with no `*rows > 0` check and `emit_more_bytes` runs `*n -= 1` with no `*n > 0` check — while the sibling `emit_more_unknowable` carries exactly that guard (:1604). Reachable shape: a `more > 0` call whose marker can't fit even at the floor underflows `u32`/`usize` (`starts[u32::MAX]` index / `n` wrap). Latent today — every caller passes `bound ≥ 384`/`896` while the marker peaks at ~24B and a first row's `want` at ~107B, so the floor is never hit in-tree. | Add the same counter floor guard in both loops (or document why the floor bound makes it unreachable — the sibling's own comment argues it is not). |
| n-WAVE5-2 | note | `shared/src/assist_toolcall.rs:2162-2172` (`run_subst_verb_ok`) + `:2430-2439` (depth-0 exclusion) | **Exclusion-class drift: `memsearch` is the sole tool-tag-only verb missing from both lists.** Every other tool-tag verb with no shell dispatch arm (`lookup`/`mem`/`edit`/`script`/`vars`, plus wave-5's own `sysinfo`/`search`) is excluded — `memsearch` (∈ `TOOL_VERBS` since G.19) is not, so a chain segment or `$(...)` span headed `memsearch` passes the census: `run touch tmp:x ; memsearch p` is admitted by the gate and, post-confirm, dispatches `unknown command: memsearch` (shell fallthrough :12409). First-verb `run memsearch …` still refuses `tool-unsupported` at `run_verb_ok` (mutate-family gate), and `run x \| memsearch` refuses at the pipe-role census — the gap is chain-segment/`$(`-inner only, cosmetic effect, but it violates the documented "every stage head dispatchable" contract the g25/g26 edits just extended. | Add `memsearch` to both exclusion lists (the class doc comment already names it as a member of the family). |
| n-WAVE5-3 | note | `shell/src/main.rs` `u17_two_names` :9303-9352 (`diff`/`cmp`) vs `cmd_sed` :4938-4944 + `cmd_comm` :10422 + `cmd_join` :10600 | **`--` end-of-flags drift inside the wave-5 batch**: `u17_two_names`' generic flag scan refuses any `len>1` token starting `-`, so `diff -- tmp:a tmp:b` types `diff: flag` and a `-x`-named operand can never reach either verb — while u38's `sed` and u39's `comm`/`join`/`fold`-class parsers all honor `--` verbatim per the u39 doc's "the U37-class flag refusals + `--` terminator verbatim" line (that line overstates: the terminator arrived only in the later lanes). Refuse-side only; no security surface. | Extend `u17_two_names` with the same `--` arm (or document diff/cmp's deliberate omission — dash-named tmpfs files are legal, so the verbs currently can't name them at all). |
| n-WAVE5-4 | note | `kernel/src/loader/mod.rs:147` vs `kernel/src/mm/vmm.rs:1243` | Telemetry-page flag asymmetry the wave-1 telemetry contract missed: the loader arm maps `TELEMETRY_USER_VA` `PRESENT \| USER` while `create_new_vspace` maps it `PRESENT \| USER \| NO_EXECUTE` under the F-MM-1-4 "must never be executable" comment — so init's own vspace (the loader path) carries a user-executable telemetry page while every spawned domain's is NX. Read-only page → no write primitive → latent defense-in-depth gap only, and the "every vspace" coverage claim itself verifies (init_telemetry_page at `main.rs:1564` precedes all vspace creation; `vmm.rs` gates on `telemetry_phys != 0`). | Add `NO_EXECUTE` to the loader's `pte_flags` for uniformity (pre-existing, predates this batch — filed here since axis-1 verified the claim). |

## Axis dispositions (verified, not findings)

1. **sysinfo honesty** — all 8 rows ride real surfaces: volatile reads
   on the RO telemetry page (`telemetry_fields` :2486-2507 over
   `TOOL_SYSINFO_TELEM_VA`, mapping verified at `vmm.rs:1235-1251` +
   `loader/mod.rs:145-158`, ordering `main.rs:1564` before any vspace);
   pm LIST census is Done-only else `na` (`:2560-2618` — Lapsed/
   Ambiguous/Overrun all collapse to `na`, never a floor-as-truth);
   tmpfs/blk LS drains with `+?` on the can't-know arm; `svc reg` is a
   real lookup+release probe of all six `TOOL_SYSINFO_SVC` names;
   `assist sid=na` honors the 0-sentinel; the `na pmm-fr assist-live`
   row names the unanswerable metrics verbatim. No `na` collapse hides
   a real read path. Row arithmetic: 8 counted rows + trailer =
   `TOOL_SYSINFO_ROWS=8` honest.
2. **search soundness** — needle gate (empty / >48 / non-printable /
   `*?[` glob) precedes any scan (:2067-2076, before scope dispatch —
   `search|blk:x|p*e` types `bad-pattern`, doc claims no ordering —
   consistent); `windows(pat.len())` can't take size-0 since empty
   needle refuses; walk arm bounded `SEARCH_MAX_FILES=8` on
   dirent-capped names; `+N more` counts suppressed hits on pulled
   windows, `+? more` covers dirent-overflow/undecodable/window-cut;
   `no match` is the explicit empty row at :2170-2178 incl. the <9B
   pathological-buffer fallback to `+?`. Scope census refuses non-`tmp:`
   typed at :2157-2162. The ONLY soundness hole is m-WAVE5-1 (the
   single-file name-length panic above).
3. **gate surface** — `sysinfo`/`search` excluded at both depths:
   `run_subst_verb_ok` :2162-2172 + depth-0 list :2430-2439;
   `script_head_class` :3005 falls both to ReadOnly; repair
   canonicalization (`repair_candidate` :1575-1643) re-parses the
   candidate through `parse_inner` so a `seach`/`sysinf` snap mints a
   real Search/SysInfo call that meets the same exec census — never a
   mutating path. `TOOL_RUN_VERBS [&str;9]` post-u38 (sed out) verified;
   `run memsearch` still refuses `tool-unsupported` via `run_verb_ok`
   (the residual gap is n-WAVE5-2, chain/`$(` only).
4. **wave4-corr correctness** — BAD_SID classify now inside `!armed`
   (:338→:352, armed-window data words stay payload verbatim);
   `ioport_range_intersects_com1` is true intersection
   (`start <= LAST && end >= FIRST`); both bind arms forward
   `configured_priority()` (`Option<u8>`; `None` applies nothing —
   `syscall/mod.rs:1567/:1688`, `priority_configured=false` at retype
   `space.rs:2391`) — no arm defaults 128 anymore; init's probe order
   (`bind_current` → `set_priority(140)` → `bind_thread`) still
   exercises the apply path; `uart claimed by <N>` prints the real tid
   (`.then_some(tcb.tid)`); epoch-wrap prose now names the 2^24-mint
   bounded horizon.
5. **ask legs t68..t83** — `tool_leg` gates on `toolcall::NoConfirm`
   for every leg (:695); the t-labels match n-variables one-to-one
   (n68..n83 = "t68".."t83"), all 16 join the aggregate sum (:1128).
   `SCRIPT_SEARCH_SUBST`/`SCRIPT_SEARCH_CHAIN` verify the gate refuses
   `$(search)`/`; search` typed pre-dispatch.
6. **U39 sanity** — `comm` sortedness via `line_lt` per file
   (:10478-10495), `join` key-sortedness via `u17_nth_field` equal-key
   runs cross-product (:10702-10786); `fold` w∈1..=128 terminates;
   `nl`/`tac`/`rev` stage through `u17_scan_lines`/`u21_pipe_lines`
   which refuse `llen >= DIFF_LINE_LEN`/`lines > max` BEFORE the
   callback — no panic path found on adversarial input (checked every
   indexing site: `r[line.len()-1-i]` safe under the 128B cap,
   `split_at_mut(U39_MAX_LINES=256)` on the 512-deep `SORT_LINES` is
   exact halves). `-t` one-byte sep + `join: bad field` on 0/non-dec
   verified; joined `-1F`/`-1=F` forms handled.
7. **class sweep** — every `copy_from_slice`/slice-index site in
   `toolcall.rs` reviewed: all dirent-fed `nameb`/`slot` copies bound
   ≤32 by the 4-word LS wire; `push_str`/`push_dec`/`emit_*` saturate
   or bound-check; the only unguarded model-controlled-length slice is
   m-WAVE5-1. Staged-vs-dispatch drift: the run-gate pipe-role tables
   (`RUN_PIPE_CONSUME` 12 / `RUN_PIPE_PRODUCE_ONLY` 23) are a
   deliberate strict subset of the union alphabet — refuse-side only
   by construction (non-union heads never reach the role check);
   `memsearch` gap filed n-WAVE5-2. Census vs dispatch for
   `diff`/`cmp`/`sed`/`nl`/`tac`/`rev`/`fold`/`comm`/`join` verified —
   verbs absent from `TOOL_RUN_VERBS`/`TOOL_VERBS` refuse at head
   census, never reaching a role check. Sentinel packing:
   `spawn_reply_split`/`assist_reply_split` unchanged from frozen ABI.
8. **bounds** — `TOOL_TAG_INNER_MAX=94` arithmetic for `search|` +
   `tmp:` + 32B + `|` + 48B verified (leaves ~30B headroom — the
   grammar's own bound is what makes m-WAVE5-1 reachable);
   `SEARCH_RESULT_MAX=384` ≤ `TOOL_RESULT_MAX=896`;
   `SEARCH_MAX_FILES=8` is tmpfs's own slot cap; `SED_MAX_*`/`U39_*`
   all derived (`= DIFF_*`/`= PIPE_MAX`/`= GREP_PAT_MAX`);
   `stage_span` 1340..1431 (u39 doc's +4-slot claim matches
   `init/src/loader.rs:2511`); sysinfo `/8`/`/65536` denominators are
   literals matching the `df` sibling convention (`DF_TMPFS_*`) —
   honest today, drift-prone if `TMPFS_*` ever move (recorded, not
   filed — same shape as df). `+?`/`na` uses all verified honest.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — counts in sidecar.
- `bash tools/check-abi-freeze.sh` — PASS (zero kernel/src diff).
- `cargo check -p veridian-kernel` — clean.
- Pins: `kernel/tests/r01a-host/src/r_wave5_rev.rs` (+`pub mod r_wave5_rev;` at lib.rs END).
- Ledger: `| rev-wave5 |` at `## U-ledger` END.
- Sidecar: `kernel/logs/solo-integration/rev_wave5.cmd.txt`.
