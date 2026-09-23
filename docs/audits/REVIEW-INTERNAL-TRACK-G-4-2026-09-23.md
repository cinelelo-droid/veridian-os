# REVIEW-INTERNAL-TRACK-G-4 — 2026-09-23

Lane: **Track G-rev-4** — adversarial + fidelity review of merged **G12**
(`ai/g12-mem` — the `[[tool:write|assist_mem_<slug>|<text>]]` write arm),
**a-g1-corr** (`corr/a-g1` — bounded D3 pulls + `d3_vfs_is_err`), and the
**audit-assist-1** findings' discharge. Review lane: findings are reported,
never fixed — the only edits are this lane's own `r_g_rev4` pins, this
report, one `## G-ledger` row, and the sidecar. Branch `ai/g-rev-4`; base
`hoplite/parion-f1e092d0` @ `12ecb5ae` (G12 `f12a7d00`/`1ee219dd` +
corr/a-g1 `41cff112`/`024e0c90` all landed).

Verdict: REVISE — 0 critical / 1 major / 1 minor / 4 notes (compact `0c/1M/1m/4n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| M-G4-1 | Major | `userland_rt/src/toolcall.rs:849-851` (`mem_census`'s drain: `if w == d3::D3_OP_DONE \|\| fs_is_err(w) { break; }`); `:394-396` (`fs_is_err` also swallows `u64::MAX`/`MAX-1`); `tmpfs/src/main.rs:540-555` (dirent row `[name0..3, byte_len, type]` — word 4 is `file.len.to_le_bytes()`) | **The `assist_mem_*` census is the one pull leg in the reviewed surface never converted to `pull_bounded` — and it is the leg the namespace bound rests on.** `mem_census` hand-rolls a sentinel-matched drain where THREE distinct wire events fold into the same `break` → a silently truncated `Ok((mem, exists))`: (a) **sentinel-shaped dirent data words** — a file whose `byte_len` is 53 (`0x35`, reads as `D3_OP_DONE`) or 55 (`0x37`, reads as bare ERR), or a file literally named `5`/`7` (name word0 `0x35`/`0x37`) — the break drops the partially-consumed row and every row after it; (b) **transport lapse** — `u64::MAX`/`MAX-1` pass `fs_is_err` → a lapsed pull returns a truncated census as success (lapse masquerades as DONE); (c) **a real mid-stream typed ERR** `0x37\|code<<32` — swallowed the same way, the provider's refusal never reaching `RefusedCode`. Reachable consequence: `exec_write`'s `!exists && mem >= MEM_FILES_MAX` gate reads the truncated count → `MEM_FILES_MAX=2` bypassed. **Deterministic, assistant-self-triggerable — not adversarial:** `[[tool:write|assist_mem_a\|<any 53-byte text>]]` (an ordinary write, far under 768) mints a file whose dirent word 4 is `0x35`; every subsequent `mem_census` drops that row mid-parse → `mem` reads 0 (the hole eats the row itself — undercount, never overcount) → unlimited new `assist_mem_*` files → the fixed 8-file tmpfs table fills; the `8 = 4 hist + 2 mem + 2 headroom` arithmetic is gone and the assistant CAN starve tmpfs — precisely the M-G3-1 consequence class the bound claims to prevent. Repro shape (static-only, same observability class as pre-fix A-G1-1): stage a dirent stream where row *k*'s word 4 is `0x35` → `mem_census` returns `Ok((<rows completed before k>, exists=))` with no error surfaced. | `a-g4-corr` (the corrective lane): convert `mem_census` to `pull_bounded(ep, usize::MAX, d3_pull_word, row-store)` — the `ls_rows` shape transplanted: a mid-row sentinel is a proven collision → `Err(0)` → `refused wire-ambiguity`; a boundary sentinel (`got % 6 == 0`) is the documented can't-know → honest refusal or re-LS (a boundary sentinel on a census is a count you cannot trust); `Lapsed` must be `Err`, never a truncated `Ok`; a mid-stream typed ERR must surface its code. |
| m-G4-1 | minor | `userland_rt/src/toolcall.rs:832-835` (`mem_census` doc: "count and create share one hold, so a racing writer can't slip the bound between them"); echoed in the G12 `## G-ledger` row ("`mem_census` LS inside the one tmpfs epoch BEFORE `D3_VFS_CREATE` so count+create share a hold") and the g12 sidecar | **The "one hold" claim is overstated — the hold orders only the caller's own legs.** The tmpfs epoch binds the *session*, not the file table: LS stages a point-in-time snapshot at LS-call time (`sess.arm_pull(idx, wlen)`, `tmpfs/src/main.rs:553`), and any other bound session's CREATE between this session's census snapshot and its `D3_VFS_CREATE` slips `MEM_FILES_MAX` regardless (two `ask`/`shell` callers each hold their own tmpfs door — concurrent writes are the common case). The arithmetic still holds below `TMPFS_MAX_FILES=8` because the provider's own `too-many-files` typed refusal is the real last bound (`exec_write` maps it typed at :923-931) — the consequence is bounded, but the stated guarantee ("a racing writer can't slip the bound") is false as written, and the "2 headroom" in the 8-file arithmetic is *shared*, not reserved, under a foreign writer. | `a-g4-corr` or the doc lane: the census rewrite re-documents the hold honestly (same-session ordering of the caller's own LS→CREATE legs; the provider's `too-many-files` ERR is the last bound — the wire refusal, not the hold). |
| n-G4-1 | note | `userland_rt/src/toolcall.rs:403-405` (`push_refuse_ambiguity` mints `RefusedCode(0)` → `TOOL_REFUSED code=0`); `shared/src/d3_contract.rs:166` ("Code 0 is the v1 untyped ERR") | **The code-0 band reservation is conventional, not enforced.** A provider minting a bare `0x37` (v1 untyped ERR) or `d3_vfs_err(0)` collides with the wire-ambiguity class: `push_refusal_code(out, 0)` → `refused code=0` result text + `RefusedCode(0)` → the same `TOOL_REFUSED code=0` marker. In-tree providers mint only typed 1..=12, so no collision today; the marker is ambiguous, the result text stays distinguishable (`refused wire-ambiguity` vs `refused code=0`). | convention/contract lane: document code 0 as client-reserved in the ERR taxonomy text (or reserve it explicitly). |
| n-G4-2 | note | `shared/src/assist_toolcall.rs:268-275` (the `write\|` arm); `conformance/assist/src/cases.rs:1261-1327` | **Grammar-coverage gap (evidence, not defect).** `split_once('|')` takes the FIRST pipe — `write|assist_mem_a|a\|b` → text `a\|b` verbatim; the legs pin every malformed shape to Prose and empty-text to a truncate-call, but no case carries `\|` inside text — the semantic is asserted only by the leg's prose comment, not by a case. Separately, no pin reproduces M-G4-1's sentinel-shaped dirent host-side (static-only, same class as pre-fix A-G1-1 — needs a fabricated LS stream or a booted 53-byte mem file). | conformance lane: add the pipe-in-text parse case + a host-side `mem_census` sentinel-dirent reproducer when the corrective lands. |
| n-G4-3 | note | `userland_rt/src/toolcall.rs:547` (`n = armed` — exact emit) vs `kernel/logs/solo-integration/g12-mem.cmd.txt` (serial shows `beep likes pie_8`, `pie was goodry_1`) | **Evidence-vs-head drift, honestly recorded.** The G12 serial's `cat` tail pads were the pre-corr unbounded-pull shape (`got*8` emit). Post-corr, `exec_cat` emits exactly `armed` bytes when SEEK serves (tmpfs does — :576-586); the pad survives only on the SEEK-less can't-know arm (`got*8` + `+N more`). Not a defect — noted so the committed evidence isn't read as current shape. | none — record only. |
| n-G4-4 | note | `kernel/logs/solo-integration/g12-mem.cmd.txt` "Verbatim machine census" block vs `g12-mem-run/logs/track-g12-tcg.cmd.txt:82` | **One quoted census figure slipped.** The sidecar quotes `iter1_mem_write_call_count=5 (1 ask + 4 shell)`; the committed machine verdict says `6`, and the committed scan log carries six `TOOL_CALL call="write\|` lines (:5350, :6469, :6718, :6955, :7213, :7493 — 1 ask + 5 shell). The verdict and serial agree; the sidecar's quoted figure is a transcription slip (same class as n-G3-3 — a census defect, not fabricated evidence: the underlying markers are all committed). | evidence lane: amend the quoted figure or annotate the provenance (run-1 hand census vs run-2 machine verdict). |

## Dispositions (recorded, not findings)

- **`ls_rows` can't-know honesty — VERIFIED.** `usize::MAX` want; a sentinel at a
  row boundary (`got % 6 == 0`) is the documented ambiguity → `+? more` marker
  inside the result budget (`toolcall.rs:646-651`); a sentinel mid-row is a
  proven collision → `Err(0)` → `refused wire-ambiguity` (:471, :632-638).
- **`vfs_read_bulk` can't-know ambiguity → honest short `Ok`** (`lib.rs:584-591`):
  `Ambiguous`/`Lapsed`/`Done` all return `Ok((got*8).min(buf.len()))`; only
  `Overrun` is `Err(D3_VFS_ERR_IO)`. The `cp` STAT-then-`n < want` convention
  stands as the caller-side bound — recorded per the corr row.
- **`shell/src/main.rs:689` `fs_ls`** — the same sentinel-matched drain survives
  in the shell's own fs reader. Outside this lane's commissioned surface (the
  audit's recorded scope gap: "other vfs readers"); named here so the residual
  is visible — the M-G4-1 corrective shape applies to it verbatim when ported.
- **Empty-text write = truncate** — `write|assist_mem_a|` parses to
  `Call{name, ""}`, executes `CREATE` + zero `WRITE`s → `ok 0`; pinned
  legitimate by `c_tool_write_grammar`; consistent with tmpfs's name-matched
  CREATE (existing name → truncate-in-place).
- **A-G1-3 / A-G1-4 residuals stand** — the sid-liveness oracle (sanctioned)
  and the unkeyed `xscr_tag` witness (recorded residual) carried correctly by
  a-g1-corr; unchanged here.
- **The carried wire amendment** `D3_OP_CHUNK | armed_len<<32` is a row, not
  code — `d3_contract.rs` carries no `armed_len` (grep-clean); the wire-level
  fix rides to the direction-1.x lane as recorded.

## Axis-by-axis verdicts

1. **Write-arm grammar — SOUND.** The `write|` arm runs BEFORE
   `split_verb_arg` (`assist_toolcall.rs:268-275`): `inner.strip_prefix("write|")`
   then `rest.split_once('|')` → `Call(Write{name,text})` iff `!name.is_empty()`.
   The space-form `write x` never reaches a write arm — it falls to the closed
   verb match whose `_ => Prose` owns it (conformance pins `write`, `write x`,
   `write tmp:x`, `write a|b`, `write|a`, `write||x` all Prose). The split
   takes the FIRST pipe — name is pre-second-pipe, text is the verbatim rest
   including `|` (n-G4-2: covered by comment, not by a case). `mem_name_ok`
   lives at exec — parse admits the `write|<n>|<t>` shape, exec refuses the
   name (`refused bad-name` spliced) — the ruled n-G3-2 layering, consistent.
   Tag-window arithmetic holds: `write|`(6)+`assist_mem_`(10)+slug(≤16)+`|` =
   ≤33 ≤ `TOOL_TAG_INNER_MAX=94` → a >768B text is unreachable through the tag;
   the bound is enforced at exec anyway, proven by `c_tool_write_bounds`.
2. **The census-before-create hold — FINDINGS-FILED (M-G4-1, m-G4-1).** The
   census leg itself is the unconverted sentinel drain (M-G4-1 — silent
   undercount → bound bypass → tmpfs starvation, self-triggerable by a 53-byte
   write). The hold claim is overstated (m-G4-1 — the epoch binds the session,
   LS snapshots the table, foreign writers slip between; tmpfs's typed
   `too-many-files` is the real last bound). Overwrite-vs-new is decided by
   census result at the gate and by name at the provider (truncate-in-place) —
   consistent under an honest census, broken by the hole in M-G4-1.
3. **`pull_bounded` totality — SOUND at every converted leg.** `PullWord` is
   total over word space and uniform: `d3_pull_word` (Lapsed on
   `u64::MAX`/`MAX-1` → Sentinel on `==D3_OP_DONE` or `d3_vfs_is_err` → else
   Data) shared by every D3 site; `spawn_pull_word` the same shape on the pm
   alphabet (`SPAWN_OP_DONE`/`SPAWN_OP_ERR` low-32). Sentinel-shaped data →
   Sentinel wins, same answer at every site — the recorded can't-know, never a
   misclassification. `want` arithmetic verified per site: `stage_weights` /
   `load_transcript` `ceil(min(512, file_len−pos)/8)` (STAT-declared);
   `fs_stat_len` want=2; `exec_cat` `ceil(min(out.len,flen)/8)` (SEEK_END);
   `exec_ps` `count×6`; `exec_status` 6; `vfs_read_bulk` `ceil(min(len,4096)/8)`;
   `ls_rows` `usize::MAX` can't-know. `Ambiguous{got,word}` on a legit file
   (e.g. last word `0x35`) lands the typed `refused wire-ambiguity` — never a
   silent hole — at every refusing site; the honest answer is refusal, not
   data-loss. The exception is `mem_census` — M-G4-1.
4. **`wire-ambiguity` refusal surface — SOUND with n-G4-1.** The marker text
   `refused wire-ambiguity` is emitted by one shared helper
   (`push_refuse_ambiguity`) at all four userland sites — exec_cat (:567),
   exec_ps (:777), exec_status (:822), exec_ls's `Err(0)` arm (:634) — verbatim
   and identical; `RefusedCode(0)` → `TOOL_REFUSED code=0`, out of the
   providers' 1..=12 band. The band reservation is convention (n-G4-1), not
   enforcement. Domain-side equivalents verified: `WGT_FAIL reason=wire-ambiguity`,
   `XSCR_RESUME_REFUSED cause=wire-ambiguity`.
5. **A-G1-2 fix fidelity — VERIFIED.** Both bare compares are gone
   (`fd == D3_OP_ERR`, `w == D3_OP_ERR` grep-clean); the vfs-open check is
   `d3_vfs_is_err(fd)` at :1967 → `WGT_SKIP reason=vfs-open` reachable again;
   the pull leg classifies via `d3_pull_word` inside `pull_bounded` :2032-2061.
   No caller depended on the dead arm's equivocation — its only effect was
   which marker printed (refused-OPEN mislabeled `vfs-read` FAIL vs the correct
   `vfs-open` SKIP) — the swap restores the intended marker; pins assert both
   halves (`r_g1_corr::a_g1_2_typed_is_err_swap_both_sites`,
   `r_g_audit1::a_g1_2_dead_arm_and_typed_provider_anchors`).
6. **Claims-free invariant — VERIFIED.** Zero `[[tool:`/`assist_toolcall`/
   `TOOL_TAG`/`TOOL_BUDGET`/`tool_loop` under `assistant/src` (grep-clean);
   `ASSIST_REQUEST_OPS_V2` still `[ASSIST_OP_SAVE]` (zero new ops — the `t\n`
   record still rides PROMPT as opaque bytes); the domain's import surface
   SHRANK by one (`D3_OP_ERR` dropped — `d3_vfs_is_err` was already imported;
   `pull_bounded`/`d3_pull_word` are called by qualified `userland_rt::` paths,
   no `use` added). R-AI-4 holds.
7. **Corpus + pins honesty — VERIFIED with n-G4-2/n-G4-4.** The PullModel
   reproduces each new case by hand-derivation: 022 (`0x35` inside armed
   window) → `pull:ambiguity:2`; 023 (typed `0x37|5<<32` word 1) →
   `pull:ambiguity:1`; 024 (bare `0x37` word 1) → `pull:ambiguity:1`; 025
   (DONE at `want`) → `pull:done:2` — all match `expected.txt` verbatim; the
   21 prior rows undrifted. `d3_pull_classify` mirrors `d3_pull_word`; the
   verdict code mirrors `pull_bounded`. The write conformance legs are real
   (grammar incl. every malformed shape, 18-case name matrix, bound
   constants + refusal text verbatim). The pending-G12 re-anchor is coherent:
   `r_g_audit1` pins were re-aimed at the post-fix shapes (pull anchors,
   dead-arm→typed, sentinel reproducer asserting Ambiguous) while the report
   keeps its `pending-G12` flag and the audited-tree hash verbatim — the
   audit doc untouched (artifact of record). The write-leg corpus nit is
   n-G4-2; the sidecar census slip is n-G4-4.

## Evidence reproduction

| claimed artifact | grep | result |
|---|---|---|
| `[[tool:write|assist_mem_notes|beep likes pie]]` → `ok 14` | `g12-mem-run/logs/track-g12-tcg.scan.log` | call @5350, `ok 14` @5354/5636 ✓ |
| dirent `assist_mem_notes 14 1` + verbatim `cat` | same | t8 ls names it; `beep likes pie_8` (pre-corr pad — n-G4-3) @t9 ✓ |
| `TOOL_REFUSED mem-bound` ×1, `bad-name` ×2 | same | @6725, @6956, @7214 ✓ |
| `iter1_mem_crosscheck=matched`, `iter1_order_pairs=all_honored`, `iter1_marker_chains=all_present_in_order` | `track-g12-tcg.cmd.txt` | :43, :42, :96 ✓ (write_call_count=6 — sidecar quote says 5, n-G4-4) |
| corpus 022-025 verdicts | `conformance/fuzz/corpus/d3-wire/expected.txt` | `pull:ambiguity:2`, `:1`, `:1`, `pull:done:2` verbatim ✓ |
| conformance `pass=43 fail=0` + 3 write legs | `conformance/assist/expected/model.txt` | `tool-write-grammar`/`tool-write-name-grammar`/`tool-write-bounds` PASS, `summary pass=43` ✓ |
| `WGT_SKIP reason=vfs-open` reachable | `assistant/src/main.rs` | arm present at :1967ff; typed classifier pin-asserted ✓ |
| `refused wire-ambiguity` ×4 sites | `userland_rt/src/toolcall.rs` | shared helper :403; sites :567/:634/:777/:822 ✓ |
| suite count lineage | this lane's run | 3009/0/19 baseline — ≥2846 (G-rev-3) → ≥2942 (audit-g1) → ≥2980 (a-g1-corr) → ≥3009 ✓ |

## Refusal-path audit

- `write|<name>|<text>` grammar: foreign name → `refused bad-name`; text >768
  → `refused too-large`; new name at bound → `refused mem-bound`; absent door
  → `refused absent`; provider ERR → `refused code=<n>` — all spliced verbatim
  (`TOOL_REFUSED` markers committed in the serial).
- Pull legs: sentinel inside an armed window → `refused wire-ambiguity`
  (typed, `code=0`); terminator at `want` → clean close; data past `want` →
  `Overrun` → the same typed refusal; lapse → honest partial (`+N more` /
  `+? more`) or empty-Ok where the site's shape allows — EXCEPT `mem_census`
  (M-G4-1: sentinel-shaped data, lapses, and mid-stream typed ERRs all fold
  into a silent truncated `Ok`).
- `stage_weights`: STAT miss → `vfs-stat`; `ceil8(file_len) > cap` →
  `over-budget` upfront (identical refusal set to the old mid-pull check);
  pull faults → `vfs-pull`/`wire-ambiguity` — all typed, fd closed every arm.
- `load_transcript`: stat → `stat`; oversize → `oversize`; pull →
  `wire-ambiguity`; open → `open`; absent → `tmpfs-absent`/`none` — typed.
- Provider side unchanged: `too-many-files` typed on the ninth CREATE; WRITE
  cursor/len bounds typed; blk-vfs write ops → `read-only` typed.

## Suite honesty

- r01a-host: **3009 lib + 19 doctests baseline, 0 failed** (pre-lane);
  this lane adds `r_g_rev4` pins (×10) — expected ≥3019 post-lane.
- assist-conf: `pass=43 fail=0` — table verbatim.
- `tools/check-abi-freeze.sh`: **PASS (exit 0)** — manifest byte-identical.
- TCG evidence committed by the reviewed lanes; this lane ran host-side
  reproduction only (no new TCG legs — review lane). The M-G4-1 reproducer
  is static-only (needs a fabricated dirent stream or a booted 53-byte mem
  file — same observability class as pre-fix A-G1-1).

## Diff hygiene

- Review lane — zero functional edits to reviewed code; diffs are this
  report, the `r_g_rev4` pin file + `lib.rs` registration, one appended
  `## G-ledger` row, the sidecar, and the ledger-position re-anchors on the
  two pins that assert `a-g1-corr` is the last row (`r_g1_corr`, `r_g_audit1`
  — same re-anchor convention as the merge-fix commits `910cba6d`/`12ecb5ae`,
  successor family `| G-`/`| a-`).
- Never touched: reviewed lanes' code, `docs/ring0/`, the parallel lanes
  (audit-init-1 init/loader audit, 42-rev phase-42 docs); no `cargo fmt --all`.

## Exit recommendation

1. **M-G4-1** → `a-g4-corr` (the corrective lane): convert `mem_census` to
   `pull_bounded` + `d3_pull_word` with `usize::MAX` want — mid-row sentinel →
   `Err(0)` (`refused wire-ambiguity`), boundary sentinel → honest refusal or
   re-LS, `Lapsed` → `Err` (never a truncated `Ok`), mid-stream typed ERR →
   surface its code. Until it lands, the `MEM_FILES_MAX` bound is one
   sentinel-shaped dirent word away from silent bypass — REVISE stands.
2. **m-G4-1** → same corrective (the census rewrite owns the doc): "one hold"
   reads same-session ordering; `too-many-files` is the provider's last bound.
3. **n-G4-1** → contract/convention lane: reserve code 0 explicitly in the
   ERR taxonomy text.
4. **n-G4-2** → conformance lane: pipe-in-text parse case + host-side
   sentinel-dirent reproducer when the corrective lands.
5. **n-G4-3, n-G4-4** → evidence lane: annotate/ammend the cited figures.
6. Verdict stays **REVISE** on M-G4-1 alone (silent bound-bypass to shared-
   resource starvation is the named major class — same class as M-G3-1);
   everything else is dispositionable in the same corrective sweep. REVISE
   stands until a corrective lane closes every major.
