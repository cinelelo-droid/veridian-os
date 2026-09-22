# REVIEW-INTERNAL-TRACKG3 — 2026-09-22

Lane: **Track G-rev-3** — adversarial + fidelity review of merged **G9** (multi-turn
+ persisted transcripts), **G10** (CDT bound record), **G11** (client-executed
tool-use). Review lane: findings are reported, never fixed — the only edits are
this lane's own `r_g_rev3` pins, this report, one `## G-ledger` row, and the
sidecar. Branch `ai/g-rev-3`; base `hoplite/parion-f1e092d0` @ `e5206a6`
(G-lane merges `2b3a500`/`4e21bcf`/`0097cdd`/`e5206a6` all landed).

Verdict: REVISE — 0 critical / 1 major / 5 minor / 4 notes (compact `0c/1M/5m/4n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| M-G3-1 | Major | `assistant/src/main.rs:954` (persist path uses only `D3_VFS_CREATE/WRITE/OPEN/READ/CLOSE` — no `D3_VFS_DELETE` anywhere in the file); `tmpfs/src/main.rs:74-79` (`TMPFS_ARENA_BYTES=64*1024`, `TMPFS_MAX_FILES=8`, `TMPFS_FILE_CAP=8192`); `assistant/src/main.rs:242` (`xscr_name(sid)` — monotonically minted sid) | **Death-blind transcript files.** Every persisted epoch writes a NEW `assist_history_<sid>` (sid increments per HELLO); nothing ever deletes one — not on supersede, not on session death, not on resume. The transcript namespace is permanent against a fixed **8-file** tmpfs table. After 8 persisted epochs in one boot: every subsequent `XSCR_SAVE`/`XSCR_AUTO_SAVE` type-refuses `cause=` (honest, not silent) **and** every other client's tmpfs CREATE/WRITE fails for the rest of the boot — a shared-resource DoS, not just lost persistence. Reproduction: `ai-g11.scan.log` minted `assist_history_4/5/6/7/8` in ONE boot (`ls ns=tmpfs entries=4` @10770). The G9 row's "the ordinary write path IS the repair path" is overstated on the same root cause: a corrupted `assist_history_5` is never repaired — the fallback mint writes a *different* file (`assist_history_<new sid>`) and the corrupt file stays orphaned forever (lineage-forward recovery, not file repair). | a `G-corr-3` row: reclaim on supersede — e.g. `D3_VFS_DELETE` the superseded own-lineage file when a newer transcript of the same owner commits, or reuse one per-owner name — or a named bound row if ≤8 persisted epochs/boot is the accepted honest bound. |
| m-G3-1 | minor | `userland_rt/src/toolcall.rs:227-249` (NEXT drain) vs `shared/src/assist_contract.rs:102-105` (DONE-tail rule) | **The client drains by sentinel, not by TOKEN's staged length.** The contract declares: "inside the armed length a staged word that happens to equal `DONE` or an `ERR` word is data, never a status — readers bound the pull by `TOKEN`'s len and classify only the terminal reply." `assist_turn` instead breaks on `w == ASSIST_OP_DONE` / `is_err_word(w)` on every word. Reachable consequence: a staged tail word shaped `0x58` or `0x5c` — final byte `X` (0x58) or `\` (0x5c) with output len ≡ 1 mod 8 — is misclassified and the byte is silently dropped from display AND capture (~2/2048 emission shapes; mid-stream words can't form sentinels since detokenized text contains no NULs — only tail padding creates the shape). Data loss, not corruption; the armed pull is lapsed cleanly by the next op. | `G-corr-3` or the owning wire lane: bound the drain by `staged` words and classify only the terminal reply (the committed-workaround comment already lives at this loop). |
| m-G3-2 | minor | `shared/src/assist_toolcall.rs:78` doc "Whole-tag bound (open..close inclusive)" vs `find_tag` `:177-184`; `shell/src/main.rs:1411` | **`TOOL_TAG_MAX` is a `]]`-search-window bound, not a whole-tag bound** (doc drift): `]]` must START within 96 bytes of `[[tool:`, so effective inner ≤94 and a maximal well-formed tag is 103 bytes — the doc says 96. Compounding: `cmd_tool`'s gate `arg.len() + 9 > TOOL_TAG_MAX + 9` admits `arg.len() ≤ 96`; args of 95-96 build a tag whose `]]` lands outside the window → never parses → silent `calls=0` (dead input band, safe fallback — no wedge). | `G-corr-3` or convention lane: gate `arg.len() ≤ 94` and/or doc the window semantics. |
| m-G3-3 | minor | `userland_rt/src/toolcall.rs:340-345` (`ls_rows` row cap) + `:393-415` (`exec_cat` READ_BULK) + `:543+` (`exec_ps` row cap) | **Silent truncation of tool results.** `ls`/`ps` rows cap at `TOOL_ROW_MAX=16` — the pull drains to DONE honestly but the result carries no `…`/`+N more` marker, so the model reads 16 rows as a complete listing. `cat`'s single READ_BULK fills ≤ `TOOL_RESULT_MAX=896` — a longer file's tail is silently dropped; the model reads a truncated file as complete. A fidelity gap, not a bound failure (the bounds themselves are honored). | `G-corr-3` or convention lane: append a truncation marker line (`…`/`+N more`) — or record as the declared honest bound. |
| m-G3-4 | minor | `user/ask/src/main.rs:122-127` (`print_bytes`) vs `userland_rt/src/toolcall.rs` doc "the parse and the user see the same bytes" | **`<nutf8>` display substitution diverges from the streamed bytes.** `print_bytes` substitutes `<nutf8>` per non-UTF8 **8-byte chunk** — a multibyte char split across the pull's word boundary prints `<nutf8><nutf8>` instead of the character; the doc claim holds only for the shell's raw `con_write` sink. Display-only (the parser sees raw bytes — a tag split this way still parses correctly). | `G-corr-3` or client lane: buffer the sink to a UTF-8 boundary — or narrow the doc claim. |
| m-G3-5 | minor | `shared/src/assist_contract.rs:180-190` (namespace declaration) vs `tmpfs` shared table; `assistant/src/main.rs:1094-1119` (strict parse: magic+fmt+lengths only — no provenance field) | **The disclosed tmpfs-ACL bound also permits forgery, not just corruption.** G-corr-2 honestly recorded "tmpfs has no per-name ACL — `cat`/`write` can address any file" (DoS/corruption consequence, typed-refused on parse). The same bound admits a different consequence: any spawned program can write a **well-formed** `ASCR` file at `assist_history_<victim sid>` (name discoverable via `ls tmp:`); the victim's next RESUME accepts it — every parsed length bound-checks, so a fabricated but well-formed transcript mints attacker-chosen context into another principal's session (a prompt-injection vector into its model, and the file is read-back-able through the same ACL-less `cat`). The wire side stays refused-by-construction (`s.owner != tid → BUSY`, `assistant/src/main.rs:1429-1431`; RESUME names only own lineage). Recorded as minor because the root bound was already honestly disclosed — the forgery consequence was not previously named. | `G-corr-3` row (a provenance mechanism — domain-recorded digest/owner-tag inside the ASCR header, or per-owner tmpfs namespace) **or** declare the shared-trust storage model in the contract text so the residual is named, not assumed. |
| n-G3-1 | note | `user/ask/src/main.rs:351-353` | Literal buffer sizes `[0u8;896]`/`[0u8;96]`/`[0u8;1024]` where the shell uses `tc::TOOL_RESULT_MAX`/`tc::TOOL_CALL_MAX`/`ac::ASSIST_MAX_PROMPT_BYTES` — values agree today, silent drift if the constants move. | const-provenance tidy in a convention lane. |
| n-G3-2 | note | `shared/src/assist_toolcall.rs:203-211` vs `userland_rt/src/toolcall.rs:369-372` | Bound layering is unprincipled: `lookup` enforces name ≤32 at *parse* (`→ Prose`, no call record) while `cat`'s over-long name parses then refuses at *exec* (`refused code=1`, spliced); `status` is parse-level. Both safe — the convention's "where a bound lives" is inconsistent. | convention lane tidy. |
| n-G3-3 | note | `tools/run-g11-tcg.sh` census detail list; `ai-g11-run/logs/ai-g11-scan-report.txt` | The census detail string `[ASK] TOOL_LIVE tag=` matches nothing — real lines are `[ASK] tN TOOL_LIVE tag=` → the committed report carries `iter1_detail_missing=[ASK] TOOL_LIVE tag=` + `iter1_ask_tool_live_count=0`. The occurrence-pinned chains themselves are correct (`t1`/`t2`/`t6` TOOL_LIVE lines found and ordered) — a census defect, not fabricated evidence. | runner lane: fix the detail string to the `tN` form. |
| n-G3-4 | note | `kernel/logs/solo-integration/ai-g11-nonreg-run/logs/` | The non-reg `iter1_marker_chains=all_present_in_order` ×2 claim is asserted in `ai-g11.cmd.txt` but the script's census echoes aren't committed — only raw + scan logs are (`ai-g11-nonreg.log`, `.scan.log`). The underlying markers ARE committed (chains re-derivable in principle); the verbatim census line is not committed evidence. | evidence lane: commit the run's census stdout or a scan-report for nonreg legs. |

## Dispositions (recorded, not findings)

- **In-session `t\n` forgery — design bound (axis 2).** The `t\n` record is plain
  prompt bytes by the zero-op choice; a client can splice arbitrary "tool output"
  into *its own* session by typing the same bytes into any PROMPT —
  indistinguishable by construction. The caller is the trust domain: it writes
  its own prompts anyway. Not a finding.
- **Cross-session fabrication on the wire — refused by construction.** A sid used
  by a foreign tid is `BUSY` before the op dispatches
  (`assistant/src/main.rs:1429-1431`); RESUME exposes no file-naming surface —
  the only name it can open is `xscr_name(last_sid(tid))` from a lineage written
  solely in `persist_transcript`'s Ok arm keyed by `s.owner`
  (`assistant/src/main.rs:958`, `:996`, `:1005`). A foreign
  `assist_history_<other>` is unaddressable. The storage-layer residual is
  m-G3-5 above.
- **`arm_short_prompt` settle helper** — pre-existing A-31-BLK discipline, not a
  G11 delta.
- **"const-proven" wording** — `tool_turn_within_prompt()` is a `pub const fn`
  whose result a conformance leg asserts (`c_tool_bounds`); adequate — the leg
  IS the pin — worth one line of honesty: it is not a compile-time
  `const _: () = assert!()`.
- **G-ledger G10 row's pin roster** cites `SPAWN_POOL_LIMIT==1129 ≤ tmpfs 1130` —
  the landed pin asserts the U11-relocated fence `3888 ≤ INIT_ROOT_SLOTS=4096`.
  Already dispositioned by G-rev-2's row ("retired `1129 ≤ 1130` kept only as
  labeled history") — no new finding.
- **`Emit::Once` chaining** — the grounded answer after a scripted once-leg is
  parsed again, so a model tag there still executes (budget-bound); designed,
  not a hole.
- **`print_bytes` vs the emission's bytes for `tool_loop` output** — the exec
  result is printed via `from_utf8`/`<nutf8>` marker, the `t\n` splice itself is
  wire bytes only; consistent with the sink contract on shell (raw `con_write`).

## Axis-by-axis verdicts

1. **Tool-call parse adversarial surface — SOUND with minors.** Malformed,
   truncated, nested, mid-token and 8-byte-boundary-split tags all reduce to
   Prose (parse runs on the assembled `emit_buf`, not per-pull); unclosed `]]`
   and over-long spans are Prose by `find_tag`'s window rule; first-tag-wins
   poisons the slot on a hostile leader (conformance `tool-tag-hostile-prose`
   covers write/create/delete/rm/append/kill/run, u64-overflow pid, two-space
   args, `ps`+arg, `ls`+junk-arg, unclosed — each asserted Prose via the real
   shared parser). The closed alphabet is exhaustive by match-arm construction
   (`_ => Prose`); no WRITE/CREATE/DELETE/KILL/RUN exec path exists. Budget
   binds before exec (findings m-G3-1..m-G3-4 are the minors).
2. **Tool result fabrication boundary — wire: refused; storage: residual
   (m-G3-5); in-session: design bound.** See dispositions.
3. **Zero-op wire claim — VERIFIED literally.** The G11 merge's only contract
   change is +13 doc lines (`git diff f7974055..b83572ce --
   shared/src/assist_contract.rs`); `ASSIST_REQUEST_OPS_V2 == [ASSIST_OP_SAVE]`,
   `ASSIST_VERSION == 2`, no `ASSIST_OP_TOOL`-shaped constant; the `t\n` record
   rides PROMPT as opaque u-record (scan-log `SPLICE turns=N … text="t` lines
   verbatim); `xscr_name`/`LAST_SID` untouched by the splice path (grep-clean).
4. **Claims-free preservation (R-AI-4) — VERIFIED.** Zero `[[tool:` /
   `assist_toolcall` / `TOOL_*` / `tool_loop` in `assistant/src/`; the domain's
   only door use is the pre-existing tmpfs transcript I/O
   (`D3_VFS_HELLO/CREATE/WRITE/OPEN/READ/CLOSE`) — no syscall gained, pinned
   (`claims_free_domain_has_no_tool_surface`).
5. **G9 machinery honesty — SOUND except the death-blind store (M-G3-1).**
   Eviction is whole-record only (`turn_record_len` subtraction-safe walk +
   `copy_within` shift + `HIST_EVICT reason=` marker — `ctx`/`store`/`render`
   named); `LAST_SID` is single-writer, owner-keyed, cap-16 evict documented;
   RESUME composes only own lineage; malformed/oversize/io/open/tmpfs-absent →
   typed `XSCR_RESUME_REFUSED cause=` (all five causes verified verbatim);
   truncated/malformed file can never wedge a sid — typed refusal → fallback
   mint. The wedge-free answer is real; the orphaned-file consequence is
   M-G3-1.
6. **G10 bound-record fidelity — VERIFIED.** `MAX_CDT_NODES=2048` unchanged;
   `size_of::<CapDerivationTree>() == 40,976` pinned by the landed test;
   worklists `2×[u32;2048]` = 16 KiB on the 128 KiB stack ⇒ N≤4096 analysis
   sound; `[CDT] node arena exhausted used={}/{}` observable;
   `u5-g10-measure` log re-derives `used=554/2048` peak, ~484 sustained band,
   `grant_pages=24576 nodes=49` verbatim; `u5-g10-final` shows
   `bands used=2/2` + `pool-exhausted` ×2.
7. **Budget/bound pins real — VERIFIED.** `TOOL_BUDGET=4` / `TOOL_ROW_MAX=16` /
   `TOOL_RESULT_MAX=896` / `TOOL_CALL_MAX=TOOL_TAG_MAX` are `pub const`s; the
   `t\n` stage bound is a `pub const fn` asserted by `c_tool_bounds`
   (995 ≤ 1024); `build_tool_turn`/`canonical_call`/`push_refusal_*` all
   buf-bound; the capture is `get_mut`-bounded ⇒ no OOB at max emission (the
   stage itself is 2048, so capture can never truncate — covered by
   construction). Budget check precedes exec (pinned).
8. **Reproduction pass — VERIFIED (one census nit n-G3-3, one evidence-gap
   n-G3-4).** Every ledgered chain marker, byte count and census count
   reproduced from the committed scan log: TOOL_CALL×12 (6 ask + 6 shell),
   TOOL_EXEC×10, TOOL_REFUSED code=5 ×2, TOOL_SPLICED×12, TOOL_BUDGET
   used=4/bound=4 + exhausted ×2, TOOL_LIVE prose ×4, emitted t1=88 t2=80 t3=56
   t4=88 t5=216 t6=72, save=735, emitted=600, shell saves 167/294/542/637,
   cross-check `ls ns=tmpfs entries=4` → same names → `tool_crosscheck=matched`;
   conformance `pass=40 fail=0` table verbatim + `drop_tool_turns` mutation
   test present; non-reg marker chains present in committed scan log.
9. **G-ledger/sidecar fidelity — VERIFIED.** G9/G10/G11 row claims reproduce
   against committed evidence; suite counts honest (2555 G9 → 2611 corr →
   2574 rev → 2682 G11 + subsequent lanes); the one stale cite (G10 pin
   roster's `1129 ≤ 1130`) was already dispositioned by the G-rev-2 row; the
   ONE evidence gap is n-G3-4 (non-reg census echoes uncommitted).

## Evidence reproduction

| claimed artifact | grep | result |
|---|---|---|
| `[ASK] TOOL_CALL call=` ×6 (sid 7) | `ai-g11.scan.log` | lines 8543,8826,9094,9385,9688,9997 ✓ |
| `[SHELL] TOOL_CALL call=` ×6 (sid 8) | same | 10825,11152,11463,11731,12013,12300 ✓ |
| `TOOL_REFUSED code=5` ×2 | same | 8833, 11159 ✓ |
| `TOOL_SPLICED sid=` ×12 | same | 12 occurrences ✓ |
| `TOOL_BUDGET used=4 bound=4` + `exhausted` ×2 | same | 10305-10306, 12578-12579 ✓ |
| `TOOL_LIVE tag=prose calls=0` ×4 | same | 8306,8541,10589 (t1/t2/t6) + 12921 (shell) ✓ |
| `emitted=600` + `save bytes=735` | same | 10639, 10613 ✓ |
| `iter1_tool_crosscheck=matched` | `ai-g11-scan-report.txt` | present; `ls ns=tmpfs entries=4` @scan:10770 ✓ |
| `XSCR_RESUME_REFUSED cause=malformed file=assist_history_5` | scan log | 7907 ✓ (T19 retargeted plant) |
| `XSCR_RESUME none` ×2 | scan log | 8060, 10820 ✓ |
| CDT peak `used=554/2048`, grant `nodes=49` | `u5-g10-measure` log | max `used=554`; `grant_pages=24576 nodes=49` @761 ✓ |
| `bands used=2/2` + `pool-exhausted` ×2 | `u5-g10-final` log | @2370 + @2117/2201 ✓ |
| conformance `pass=40` | `expected/model.txt` | `summary pass=40 fail=0 skip=0` + 6 tool legs PASS ✓ |

## Refusal-path audit

- `[[tool:*]]` hostile/malformed → `Prose` — 19-case conformance leg asserts via
  the real `parse_emission`; a hostile leading tag poisons the slot (no
  smuggling).
- Parse-bound violations: `status` arg non-numeric/overflow → Prose; `lookup`
  >32 → Prose; `cat` >32 → exec-level `refused code=1` spliced typed.
- Door legs: provider absent → `refused absent`; any wire ERR → `refused
  code=<n>` — spliced INTO the transcript verbatim, never fabricated success
  (scan log `TOOL_RESULT bytes=14` = `"refused code=5"` verbatim).
- Budget: 5th parsed call → `TOOL_BUDGET used=4 bound=4` + `exhausted` typed
  bound, loop ends — verified ×2 (ask t5, shell toolrep).
- Wire-side foreign ops: `s.owner != tid` → `ERR BUSY`; closed/unknown sid →
  `BAD_SID`; RESUME on `lsid==0`/absent file → `XSCR_RESUME none`;
  malformed/oversize/io/open/tmpfs-absent → `XSCR_RESUME_REFUSED cause=` — all
  typed, all logged, no wedges.
- Persist: over-`TRANSCRIPT_MAX` → `XSCR_SAVE_REFUSED cause=oversize`; backend
  fault → `cause=` typed; short write → `FAULT` (never silent-Ok, n-G2-6
  disposition still holding).

## Suite honesty

- r01a-host: **2827 lib + 19 doctests = 2846 passed, 0 failed**
  (gate ≥2810 + `r_g_rev3` pins only).
- assist-conf: `pass=40 fail=0` — table verbatim.
- `tools/check-abi-freeze.sh`: **PASS (exit 0)**.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` + `-p
  veridian-shared -p init -p libveridian -p vmm_smoke`: clean.
- TCG evidence committed by the reviewed lanes; this lane ran host-side
  reproduction only (no new TCG legs — review lane).

## Diff hygiene

- Review lane — zero functional edits to reviewed code; diffs are the `r_g_rev3`
  pin file + its `lib.rs` registration, this report, one appended `## G-ledger`
  row, the sidecar, and committed log references only.
- Never touched: `docs/ring0/`; lanes 41.6 (`PLAN-PHASE41.md`), 41-corr
  (`kernel/src/virtio/`, `PLAN-PHASE41.md`), 42.3 (`tools/release.sh`,
  `PLAN-PHASE42.md`); no `cargo fmt --all`.

## Exit recommendation

1. **M-G3-1** → owner row: `G-corr-3` (reclaim superseded own-lineage
   transcripts via `D3_VFS_DELETE`, or a per-owner stable name; alternatively a
   named bound row if ≤8 persisted epochs/boot is accepted — must name the
   tmpfs-starvation consequence for OTHER clients, not just lost persistence).
2. **m-G3-1** → same `G-corr-3` row or the wire lane: drain by `staged`,
   classify terminal only (contract's DONE-tail rule made real).
3. **m-G3-2, m-G3-3, m-G3-4** → `G-corr-3` or the convention lane: gate/doc the
   tag bound, truncation markers, sink utf8-boundary.
4. **m-G3-5** → `G-corr-3` row (ASCR provenance) or contract text declaring the
   shared-trust storage model — the architect's call which.
5. **n-G3-1..4** → convention/runner/evidence tidy rows; none gates the verdict.
6. Verdict stays **REVISE** on M-G3-1 alone (death-blind resource is the named
   major class); everything else is dispositionable in the same corrective
   sweep.
