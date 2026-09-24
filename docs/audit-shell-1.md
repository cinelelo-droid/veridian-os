# AUDIT-REPORT — SHELL 2nd pass (`audit-shell-1`, wave 2)

**Engagement.** 27th dedicated external audit cycle — `shell/src/main.rs`
(9,370 LoC at tip), the largest never-audited userland surface, now
finally whole after 11 waves (U11–U27: verbs, vars, chains, pipes,
control flow, `$()`, glob, rc). The first-pass lane
(`docs/audits/AUDIT-REPORT-SHELL-TRACK-1.md`, `2893ab0a`) covered the
U6–U13 request/pull surface and filed `0c/0M/3m/2n`; every finding there
is now closed-verified (see §C). This pass audits the *post-U14* shell:
the line discipline, dispatch scanner, expansion stack, control-flow
runner, pipe machinery, the ~60-verb table, `source`/rc, the confirm
gate, and the `edit` sub-REPL.

**Audited tree.** `hoplite/parion-f1e092d0` @ `2c58fb7a` (merge tip —
"merge: g18-r1-corr"). Lane branch `audit/shell-1`. Read-only on
`kernel/src`, `user/`, `init/`, `bootloader/`, `shared/`,
`assist_engine/`, `assistant/`, `llm_agent/`; `shell/` itself is the
surface and was read end-to-end.

**Adversary.** Semantic deceit, not privilege gain: every "mutation" the
shell performs rides the caller's own capability doors — the failure
class is a command silently doing less/more than its name promises, a
bound silently truncating instead of refusing, an expansion minting a
file (or a pipeline stage) the user didn't mean, a consent gate
reachable around, a scripted file that stalls partway through.

**Method.** Census, not sample: every sized buffer/cap enumerated with
its overflow arm; every `$(`/glob/quote emit path walked; every mutation
verb traced against the gate alphabets; every `pull_bounded`/`vfs_read_bulk`
consumer's coverage check verified; the session/fd lifecycle traced
verb-by-verb; every refusal string on the lattice pinned host-side.
Anchors are `shell/src/main.rs` line numbers at `2c58fb7a` unless
otherwise rooted.

**Verdict.** `findings-filed` — **0c/2M/6m/8n**. The surface's typed-
refusal discipline held almost everywhere it was probed; the two majors
are both silent-input classes the console/runner never mark, and both
are reachable on ordinary scripted or typed input.

| surface | census axis | verdict |
|---|---|---|
| `con_read_line` line discipline (:261-310) | bound census — LINE_CAP | **F-SHELL-1-1** — past-128 drop is silent (echo disagrees) |
| `u26_run_file` rc/`source` runner (:9094-9264) | rc/`source` semantics + session lifecycle | **F-SHELL-1-2** — inner same-provider verb tears down the run's session mid-scan |
| `dispatch_line` scan→segs (:5347-5526) | expansion/mint census | **F-SHELL-1-3** — raw 0x01-0x04 bytes reachable via rc/provider names; 0x01 mints read-only pipe stages |
| `u19_expand`/`u25_subst_close`/`u27_glob` (:6901-7000s, :4789-4821, :5174+) | expansion ordering | CLOSED — ordering + all error arms typed; divergence documented |
| pipe machinery (:5987-6159) | bound + verb census | CLOSED — `U21_CONSUME`/`U21_PRODUCE_ONLY` cap minted stages read-only |
| consent gate (`TOOL_RUN_VERBS`/`TOOL_VERBS`/`run_subst_verb_ok`/`run_line_ok`) | gate reachability | CLOSED — shared authority over typed + tag-sourced dispatch; quoted `$(` identical |
| verbs table (:8829-9010 dispatch arms) | verb-effect parity (~60 verbs) | **F-SHELL-1-4** (cut wrap) + **F-SHELL-1-5** (pm_budget composition) + **F-SHELL-1-6** (partial writes) + **F-SHELL-1-8** (non-UTF8 arg); rest conformant |
| `u17_*` staged-file machinery (:7063-7213+) | bound + coverage | CLOSED — checked-before-write, `n<want`/`too-large` typed |
| `u23_*` control-flow runner (:5643-6340+) | state machine | CLOSED — LOOP_* cleared every exit, ctrl≤2, consumed[] exact |
| `pm_budget`/`push_*` scratch (:679-771, :435-456) | bound census | **F-SHELL-1-5** — unchecked compositions panic-bound; `buf[42]` clip |
| `ed` sub-REPL (:8415-8764) | atomicity + grammar | CLOSED except `w` partial-write residual (F-SHELL-1-6) + N-6 |
| rc census row (:9210-9262) | bound honesty | **F-SHELL-1-7** — `line cap` journal-only vs `line too long` console refusal |
| SHELL_VARS/expansion table (:6669-7000s) | bound census | CLOSED — every bound typed (`table full`/`24-byte`/`64-byte`/`malformed`) |

## A. Bound census (every sized buffer/cap, with its overflow arm)

Typed-refusal arms listed verbatim; items marked **[F-n]** are the filed
gaps.

| bound | value (:line) | overflow arm |
|---|---|---|
| `LINE_CAP` | 128 (:76) | **[F-1]** `con_read_line` drops past-cap printable bytes silently (:301-306); expansion exceeds → `expand: line too long after expansion` typed |
| `VFS_NAME_CAP` | 32 (:78) | `*: name exceeds the 32-byte wire bound` on every name-taking verb (gate sites :1248,:1308,:1361,:1428,:1495,:2019,:2237,:2498,:2689,:2844,:2928,:3327,:3456,:3786,:3914,:6436,:7318-7320,:7636,:7791,:7855,:9276) — A-S1-3 closed, total now |
| `VFS_READ_WINDOW` | 512 (:84) | armed windows `w=min(512, flen-off)` — `Done{got≥want}` guaranteed by construction |
| `COPY_MAX_BYTES` | 8192 (:1544) | `cp: err file-too-large` typed pre-open |
| `GREP_PAT_MAX`/`ROW_MAX`/`LINE_MAX` | 64/16/160 (:1547-1554) | `grep: pattern exceeds the 64-byte bound`; `+N more`; `+trunc` — typed |
| `HEAD_LINE_MAX`/`HEAD_MAX_BYTES` | 64/16384 (:2211-2217) | `-n` parse bound typed; `+? more` honesty |
| `WC_MAX_BYTES` | 16384 (:2220) | `wc: too-large` typed pre-open (STAT arms flen) |
| `TAIL_LINES`/`TAIL_MAX_BYTES`/`TAIL_SLOTS`/`TAIL_LINE_LEN` | 10/16384/64/128 (:4070-4081) | `-n` bound typed; `-? earlier` marker; ring exact |
| `ECHO_PAYLOAD_MAX` | 512 (:4076) | `echo: payload exceeds the 512-byte bound` typed |
| `DIFF_MAX_LINES`/`DIFF_LINE_LEN`/`DIFF_SYNC_MAX`/`DIFF_MAX_BYTES` | 256/128/16/33024 (:4293-4303) | `diff: too-large`/bound arms typed before write |
| `CMP_MAX_BYTES` | 8192 (:4306) | `cmp: too-large` typed |
| `CUT_FIELDS_MAX`/`CUT_LINE_MAX`/`CUT_MAX_BYTES` | 8/256/33024 (:4309-4313) | `cut: field list exceeds the 8-field bound` typed; **[F-4]** the `-f` index's own u64 fold wraps unchecked (:7512) |
| `TR_MAX_BYTES`/`TR_SET_MAX` | 512/8 (:4316-4319) | `tr: too-large`/`set` bound typed |
| `FILE_SAMPLE_MAX` | 64 (:4321) | read-bound only — verdict honest |
| `CHAIN_MAX` | 8 (:4346) | `chain: err malformed` typed at the scan's `n >= CHAIN_MAX` |
| `SED_MAX_LINES` | 256 (:4349) | `sed: too-large` typed pre-write |
| `PIPE_MAX`/`PIPE_SEGS_MAX` | 4096/8 (:4670-4672) | `pipe: err too-large`/`pipe: malformed` typed; `PIPE_OFLOW` marks swallowed output |
| `SUBST_MAX_OUT` | 4096 (:4763) | `subst: output cap` typed; `SUBST_OFLOW` marks swallowed output |
| `GLOB_PATTERN_MAX`/`GLOB_MATCHES_MAX` | 128/8 (:4895-4901) | `glob: expansion too long`/`glob: no match`/`glob: unterminated class` typed; matches-max is by-construction (tmpfs table bound) |
| `FOR_MAX_WORDS`/`WHILE_MAX_ITER`/`TEST_WORDS_MAX` | 32/64/32 (:5563-5570) | `for: too many words`/`while: iter cap`/`test: too many words` typed |
| `SHELL_VARS_MAX`/`NAME`/`VAL` | 16/24/64 (:6669-6673) | `set: table full (16 vars)`/`name exceeds the 24-byte bound`/`value exceeds the 64-byte bound`/`malformed name` — all typed |
| `CONFIRM_LINE_MAX` | 8 (:8004) | `ShellConfirmGate` — `y`/`yes` only, everything else refuses |
| `EDIT_MAX_LINES`/`EDIT_LINE_MAX` | 256/128 (:8289-8293) | `edit: too-large`/`line` bound typed |
| `RC_MAX_LINES`/`RC_LINE_MAX`/`SOURCE_DEPTH_MAX` | 64/128/2 (:9046-9052) | **[F-7]** `rc: line cap` journal-only :9210-9216,:9237-9241 vs `line too long` console-refused :9207,:9234; `source: too deep` typed :9098-9101 |
| `D3_BULK_MAX` windows | provider | every consumer coverage-checked (`n<want`→`io` or `Done{got≥want}`) |
| pm row scratch `buf[42]`/`line[96]`/`line[80]` | 42/96/80 (:679-771) | **[F-5]** `if i < buf.len()` silent store-clip + unchecked `push_*` compositions panic-bound on adversarial door values |

Every other sized structure (`SORT_LINES`/`SORT_LENS` staging,
`DIFF`/`CUT`/`SED`/`EDIT` staging arrays, `TEST_WORDS`, `FOR` word
table) is checked-before-write or armed by a provider-declared bound —
no silent store in the file.

## B. Expansion semantics (u19_expand → u25 `$(` → u27 glob ordering)

Ordering verified: `u23_run_segment` runs `u19_expand` → `u27_glob` →
pipe split (:5920-5978); `dispatch_line`'s scan copies the `$(` span
verbatim (delimiters strip pre-expansion, so a quoted `$(` is censused
identically to an unquoted one); `u19_expand` arms `SUBST_CAP`/`SUBST_OFLOW`,
`u25_subst_close` judges `TooDeep`/`Unclosed`/`Closed` before the inner
dispatch, `CMD_FAILED` saves+restores, captured output
whitespace-normalizes ` \t\r\n`→space (the capture cannot mint a 0x01
pipe sentinel — normalization folds it).

**Closed probes (held):**
- `rm tmp:$(echo 'a b')` — the substitution's output normalizes to a
  space-joined splice; POSIX's no-field-splitting divergence is
  documented (the spliced tokens arrive as one expanded segment, and the
  space inside the expanded text splits operands at the verb's own
  tokenizer — the honest-divergence class the U19/U27 ledgers record).
- Expansion cannot mint `;`/`&&`/`||`/`|` connectors: those bytes in
  expanded text are post-scan data (`segs` already closed at scan), so
  `X='a; rm tmp:z'; $X` arrives as one operand's text, never a chain —
  verified against the scan's arms.
- Glob de-mark correct on all emit paths: `u27_lit` (:4930) maps
  0x02/0x03/0x04 back to `*`/`?`/`[` on every emit; the chain-skip
  display arms do the same; `u27_has_meta` reads only unquoted metas;
  an unclosed `[` refuses before the door opens (`glob: unterminated
  class`).
- `K=$(ls tmp:a*)` captures the `+? more` can't-know tail — documented
  U27 divergence (the capture records what the provider row stream
  printed, marker included).

**The filed gap:** the sentinels are *not* console-unreachable —
F-SHELL-1-3.

## C. Consent/gate reachability (CLOSED — full census)

`TOOL_RUN_VERBS` = `[write,append,rm,cp,mv,mkdir,touch,rmdir,sed]`
(`edit` deliberately out); `TOOL_VERBS` = 15 observation verbs (no
`source`/`.`); `run_subst_verb_ok` = `echo` ∪ (`TOOL_VERBS` − `write`);
`run_line_ok` replays dispatch's scan verbatim (chain ops, `$(` census
with `run_subst_verb_ok` inside, quote arms identical — a quoted `$(`
is armed the same way, and quoted text reaching the inner census rides
the same refusal alphabet).

Every bypass axis probed and held:
- `$(rm tmp:x)` inside any chain position — `run_subst_verb_ok` refuses
  (`rm` ∉ the inner census alphabet); nested `$(`/`$(` → `TooDeep` →
  `subst: too deep` typed.
- `$(` inside `for`/`while` bodies — `u23_exec`'s head-expansion rides
  `u19_expand`, which arms the same census; `source`/`tool run`/`edit`/
  `run`/`kill`/`ask` inside a `$(` refuse via `run_subst_verb_ok`.
- `source` inside an eval'd `$(` — `source` ∉ `TOOL_VERBS` → `subst:
  verb` refusal; `run_line_ok` re-runs the real scanner so a
  line-shaped `$(` chain is judged with the same arms.
- `!n` history re-exec — trivially closed: no history machinery exists
  (no `!`-arm in the scan, no history ring const — `history` pending is
  a ledger-planned wave).
- rc-file lines — dispatch through `u26_dispatch_row` → `dispatch_line`,
  the identical grammar the REPL uses (no separate "trusted" path —
  rc is not privileged, it's just earlier input).

Non-finding note: `edit`'s absence from `TOOL_RUN_VERBS` is documented
intent (the sub-REPL is interactive, not a one-shot verb).

## D. rc/`source` semantics

- **Wedging — closed:** a malformed rc line dispatches and fails like a
  REPL line (`CMD_FAILED` reads the row's own verdict); `err-nonabort`
  is the contract — the scan keeps going to `RC_MAX_LINES`; the boot
  leg (`startup`) swallows `quit`/`exit` with a COM1 marker so a stray
  one can't wedge the prompt (:9070-9082); a missing boot `tmp:rc` is
  silent-success with a journal row (:9121-9126).
- **`source` in a loop/`$(`:** depth refusal `source: too deep` typed
  before the epoch arms (:9098-9101); inside `$(` it never reaches the
  dispatch (the inner census refuses it); inside `for`/`while` bodies
  it dispatches normally through `u23_exec` → the shared runner —
  `SOURCE_DEPTH` balances on every exit path (:9159 arm / :9250
  release).
- **Exports visible once:** `u19_store` writes the same slot a REPL
  `export` would (no double-apply — `X=…` inside rc lands in
  `SHELL_VARS` verbatim).
- **The filed gap — F-SHELL-1-2** (session teardown, §F).
- **The filed gap — F-SHELL-1-7** (`line cap` journal-only, §F).

## E. Verb-effect parity (the ~60 verbs)

Enumerated every dispatch arm (:8829-9010 verb table). Honesty markers
held verbatim: `+trunc`, `+N more`, `+? more`, `-? earlier`,
`matched=N`, `hits=N`, `files differ`, `+dir`, `capacity=ro-na`,
`is-dir`, `not-empty`, `exists`, `made`, `no-match`, `no-such-file`,
`copied-but-not-moved`, `bare names are read-path`, `read-only`,
`approx-bytes=`, `bulk_reads=`, `chunked_equiv=`. Coverage contract held:
every `vfs_read_bulk` consumer checks `n < want` → `io` (fs_copy
:1709-1718, grep :2112, head/u17 family) or rides `pull_bounded`'s
`Done{got≥want}` (tail armed leg, `u17_read_bytes` :7137-7158) — never
a silent hole; the wave-1 fold legs are all converted (A-S1-1 closed).

Held parity checks: `head -n` on short files (coverage `n<want→io` when
armed, `+? more` when can't-know); `wc` boundary counts via the armed
scan; `sed` literal `s/OLD/NEW/[g]` grammar (lenient `NEW`-contains-
delimiter — note); `find` recursion bound `FIND_DEPTH_MAX` typed;
`grep` on binary/long lines (`+trunc`/`+N more`/`<nutf8>` markers);
`touch`/`mkdir`/`rmdir` refuse classes (`is-dir`/`exists`/`not-empty`);
`test -f/-d/-e` not-found→`Some(false)` vs other-ERR→`test: err`;
`test`'s `[` … `]` grammar, `-a`/`-o`/`!`, `-eq` family i64-checked;
`env` non-empty arg → `usage: env`; `unset` miss = silent success
(documented).

The four filed gaps: F-SHELL-1-4, -1-5, -1-6, -1-8 (§F). The `ls
<name>`-streams-content shape is documented-in-code (the open+drain
probe — note N-1).

## F. Findings

### F-SHELL-1-1 — `con_read_line` drops bytes past `LINE_CAP` with no marker while the rx echo still shows them: a typed command silently resolves to its 128-byte prefix — mutation-reachable via `rm`/`write`/`cp` (major — silent input truncation minting a different operand)

- **surface:** `shell/src/main.rs` `con_read_line` :261-310 — the
  `0x20..=0x7e` printable arm accumulates only `if len < buf.len()`
  (:301-305); the else is bare `_ => {}` (:307). `LINE_CAP = 128` (:76);
  `dispatch_line` then runs `line[..len]` (:9350-9352). The docstring
  itself records the drop ("printable ASCII accumulates to `buf`'s
  bound (overflow bytes drop)" :254-256) — the honesty gap is not in
  the comment, it's that *nothing marks it where it happens*: the rx
  worker echoes every byte to the screen (the same docstring cites the
  echo for backspace, :255-256), so the console shows the full typed
  line while the shell dispatches only the first 128 bytes.
- **stream:** the input edge — console echo vs dispatched bytes.
- **reach:** `rm tmp:` + a name longer than 120 bytes → the line is
  truncated to `rm tmp:` + 124 bytes of name → `resolve_ns` →
  `fs_delete` on the *truncated* name — a different file than the one
  the user saw deleted; `write tmp:`/`cp`/`mv`/`sed` same-object class.
  Reaching it needs only typing (or a pasted line) — no provider
  misbehavior, no sentinel, no lapse. rc/`source` can't mint an
  oversized line (`line too long` refuses), so the vector is
  console-only.
- **bound analysis:** the bound itself is correct (128-B line, the
  census's constant); the violation is its silence — every other bound
  on the surface refuses typed (`chain: err malformed`, `expand: line
  too long`, `subst: output cap`, `line too long`). The blast is
  bounded to the in-namespace prefix-collision class A-S1-3 named —
  but now it's the *input itself* truncating, so the wrong operand is
  minted before any verb's own name-gate can run.
- **severity + trigger sketch:** **major** — a bound silently violated
  on the primary input path, mutation-reachable. Deterministic
  host-side: a 129-byte `rm` line resolves `name[..124]` while the
  screen shows all 129. No wire involvement at all.
- **owner suggestion:** print a marker at the drop edge (the surface's
  own idiom — e.g. a `line truncated` refusal or a bell/overwrite), or
  refuse the line at cap like rc's `line too long` arm; also consider
  draining-and-refusing until newline so the tail can't masquerade as
  the next line's input. Audit lane does not fix.

### F-SHELL-1-2 — a same-provider verb inside `source`/rc tears down the run's shared session mid-scan: `vfs_bye`→`D3_OP_CLOSE`→`release(tid)` kills `u26_run_file`'s epoch while it still owns `fd` — the remaining file lines silently never dispatch (major — wrong effect, reachable on ordinary scripted content)

- **surface:** `u26_run_file` :9094-9264 holds `ep` across the whole
  streaming scan+per-row dispatch (:9110 arm → :9251 `u17_release`);
  the scan leg `vfs_read_bulk(ep, fd, want, …)` at :9175 and the per-
  row dispatch at :9218/:9243. Session model verified:
  `D3SessionTable::bind(tid)` is same-tid idempotent — a re-HELLO
  returns the *existing* slot (`shared/src/d3_session.rs` :67-81);
  `D3_OP_CLOSE` → `sess.release(idx)` drops the slot plus every fd it
  owns (`tmpfs/src/main.rs` :259-283); `vfs_bye` = `D3_VFS_CLOSE fd` +
  `D3_OP_CLOSE` (`shell/src/main.rs` :791-796, `u17_release` :7127-7131).
- **stream:** the provider-session lifecycle vs the file scan — an
  inner line's teardown lands on the caller's epoch.
- **reach:** any sourced line that names the *same* provider —
  `source tmp:f` where a row reads `rm tmp:x`, `cat tmp:x`, `echo a >
  tmp:x`, `ls tmp:*`, or `source tmp:g`: the row's `u17_epoch` →
  `fs_open` → HELLO → `bind(tid)` returns the run's *own* slot (same
  tid); the row does its work, then `u17_release` → `vfs_bye` →
  `D3_OP_CLOSE` → `release(tid)` drops the session — including the
  run's `fd` and armed pull. The next `vfs_read_bulk` reads on a dead
  epoch → `NO_SESSION` → `u17_err` prints `source: err no-session`
  (code 3, `fs_err_tag` :846) → `stopped=true` (:9178-9188) → scan
  aborts mid-file. The abort's tag misattributes the cause — the user
  reads a wire-class refusal (`no-session` ⇒ provider fault) while the
  real event is "a row inside the file closed the reader". Everything
  before that row still dispatched (the `rm` really deleted `x`), so
  the file's effects are partial *and* the refusal is miscaptioned.
  The U26 fixtures never saw it — every exercised rc/`source` file is
  ≤128 B, so its verbs finish before the next window; a >128-B file
  with a same-provider verb before the last byte is the trigger.
- **bound analysis:** bounded to same-provider rows (`blk:` rows tear
  down the same way — `source blk:f` holds a vfs session, and a `cat
  blk:x` row on it tears it down identically); the session table is
  correct (idempotent bind + owned-fd teardown is the designed model);
  the gap is the runner holding a shared lease across a dispatch that
  can close it. No gate evasion — the inner verb's own bounds/gates
  all ran; the deceit is scope (side effect lands, the rest of the
  file silently doesn't).
- **severity + trigger sketch:** **major** — wrong effect reachable on
  ordinary content; the U26 fixtures' size hides it (`source tmp:f` of
  `rm tmp:a\ncat tmp:b\n` on a >128-B file: `rm` deletes, `cat` reads,
  the release kills the run's fd, the scan aborts `source: err
  no-session`, rows after are never dispatched). Derived by mechanism
  — the pins fix the call sequence and the table semantics host-side.
- **owner suggestion:** hold the epoch only across a single window
  (acquire/release per `vfs_read_bulk` — the same `u17_epoch`/
  `u17_release` pair the verbs already use), or have the inner verb's
  `vfs_bye` scoped so a same-tid share can't release the parent's
  lease (e.g. refcount the bind, or `D3_OP_CLOSE` only when the caller
  itself bound). Alternatively document the constraint and have
  `source` refuse lines that name its own provider.
  Audit lane does not fix.

### F-SHELL-1-3 — sentinel bytes 0x01-0x04 are not console-unreachable: rc/`source` rows carry raw bytes straight to `dispatch_line`'s scanner (a literal 0x01 mints a pipe split; 0x02-0x04 mint literal-glob suppression) and provider names mint the same bytes into operands (minor — "can never arrive" invariant is console-only; blast capped read-only by the pipe verb census)

- **surface:** `dispatch_line`'s scan (:5347-5526) — the `|` arm writes
  `segs[n][lens[n]] = 0x01` (:5439) as the private pipe split, the
  quote arm stores `u27_qmark` sentinels 0x02/0x03/0x04 for quoted
  `*`/`?`/`[` (:4919-4937, arm :5359-5372), and the default arm copies
  *any* byte verbatim into `segs` (:5445-5448). The U27 header
  documents the invariant ("the console accepts only 0x20..=0x7e
  printable ASCII" :4848-4850) — true for `con_read_line`
  (:301-306) but not for the *other* input edge: `u26_run_file`'s
  `lbuf` accumulates every byte ≠ `\n` (:9191-9204), no charset
  filter — an rc/`source` row's raw 0x01 rides the scanner verbatim.
- **stream:** rc file content → `dispatch_line` scanner → pipe split /
  glob suppression; provider LIST names → glob emission → same scanner
  positions.
- **reach:** an rc row `ls tmp:a\x01wc` (literal 0x01 in the file)
  mints stages `ls tmp:a` | `wc` — `ls` output feeds `wc`, the named
  file's own row never prints — silently a different command. A
  provider-named file mints it without crafted rc content:
  `cp tmp:x tmp:a␁wc` inside rc creates a file named `a\x01wc`
  (`d3_wire_name_ok` validates NUL padding only — arbitrary non-NUL
  bytes are legal names, `shared/src/d3_contract.rs` :408;
  `ServiceName::from_str` only bounds ≤32 B) — then `ls tmp:*` glob-
  emits the name mid-token → `ls tmp:a` | `wc` runs. 0x02-0x04 mint
  the quoted-glob suppression the same way (a raw 0x02 in a pattern
  reads as a literal `*` — `'tmp:*'`-class suppression without the
  quotes ever typed).
- **bound analysis — honest:** the blast radius is *capped* by the
  pipe verb census, and this is the load-bearing bound: `U21_CONSUME`
  is 8 read-side verbs and `U21_PRODUCE_ONLY` 22 read-side verbs
  (:4676-4692) — no mutating verb is in either alphabet, so a minted
  stage can only ever be read-side; `rm`/`write`/`sed`/`source`/`edit`
  in stage position refuse `pipe: err unsupported` *pre-dispatch*.
  The wrong effect is real but read-only: suppressed listings, stray
  `wc`/`sort` stages, output routed through a minted filter — never a
  minted mutation. `n >= PIPE_SEGS_MAX`/`CHAIN_MAX` still bound the
  mint (`pipe: malformed`/`chain: err malformed` typed).
- **severity + trigger sketch:** **minor** — the "can never arrive"
  invariant is falsified on the rc/provider-name edges, but the
  minted command is read-only-capped and needs a crafted byte (in a
  file) or a sentinel-named object (which itself needs non-console
  minting). Trigger: write `ls tmp:a␁wc` as an rc line byte-exactly;
  or `cp tmp:x tmp:a␁wc` then `ls tmp:*` from rc.
- **owner suggestion:** apply the same charset gate at the
  `u26_run_file` row leg (refuse non-printable bytes like the console
  does, or refuse only 0x01-0x04 with a typed tag), and/or have the
  scanner's default arm refuse the private byte range when it wasn't
  the arm that wrote it (the mint-vs-marked distinction the U21/U27
  comments assume). Provider-side, `d3_wire_name_ok` could bound the
  name alphabet to printable — a contract change, not a lane fix.
  Audit lane does not fix.

### F-SHELL-1-4 — `u17_cut_fields` folds the `-f` index in unchecked u64 arithmetic: a >20-digit index wraps and silently emits the wrong field (minor — wrong verdict on a single operand, no mutation)

- **surface:** `u17_cut_fields` :7485-7522 — `v = v * 10 + (b -
  b'0') as u64` (:7512) unchecked inside the digit fold; the `v == 0`
  usage-refuse (:7514) catches only wrap→0; `cut`'s output then emits
  `u17_nth_field` at the wrapped index.
- **stream:** operand → index → emitted field.
- **reach:** `cut -d : -f 18446744073709551617` wraps to `v=1` → emits
  field 1 with no marker where a conformant `cut` emits nothing (field
  18-quintillion doesn't exist). Read-only output, wrong content,
  silent.
- **bound analysis:** bounded to the `-f` index operand; the
  `CUT_FIELDS_MAX` (8) gate runs on the *list length*, not each
  index's magnitude — a single huge index slips under it. No
  mutation; release-build wrap semantics (debug would panic — a
  wedge, also unfavourable).
- **severity + trigger sketch:** **minor** — deterministic host-side
  arithmetic; the trigger is just the typed operand.
- **owner suggestion:** `checked_mul`/`checked_add` → the existing
  `usage:`/`bound` refusal idiom. Audit lane does not fix.

### F-SHELL-1-5 — `pm_budget`'s row compositions ride unchecked `push_*` writes into `line[96]`/`line[80]` and the `buf[42]` store clips by `if i < buf.len()`: an adversarial door's long decimal fields panic-bound the composition (wedge) or silently clip the row store (minor — provider-trust bound, unreachable via typed input)

- **surface:** `pm_budget` :679-771 — the session-read rows store into
  `buf[42]` under `if i < buf.len()` (silent clip on a >42-row reply);
  the totals row composes into `line[96]` (:739-751) and band rows
  into `line[80]` (:755-768) via `push_dec`/`push_str` (:435-456),
  which index `buf[n..n+len]` unchecked — a panic on overflow, not a
  refusal.
- **stream:** door reply words → console line composition.
- **reach:** only a provider returning ≥~17-digit numeric fields (the
  composition's max safe input is bounded by the row width minus the
  fixed text — `line[96]` fits 123 chars of payload worst-case) or
  >42 budget rows. pm is a trusted domain door, so this is a
  trust-boundary note — but the same unchecked `push_*` idiom on a
  *user-shaped* input would be panic-reachable, which is why it's
  filed rather than noted.
- **bound analysis:** `pm_row_print` (:604-619) is safe (66 ≤ 80); the
  gap is confined to `pm_budget`'s two compositions and the `buf[42]`
  store.
- **severity + trigger sketch:** **minor** — needs door-side values
  the typed grammar can't mint; a panic on the composition wedges the
  shell, a clipped `buf` silently loses a row.
- **owner suggestion:** bound the composition the way `cmd_run`/`cmd_kill`'s
  `build_dec_tail` already does (:487-520 — tails fit 48 by
  construction), or make `push_*` return the written index on
  `remaining` rather than slice blindly. Audit lane does not fix.

### F-SHELL-1-6 — every `fs_write_all`-loop verb leaves the partial destination on a mid-write ERR, while `fs_copy` deletes its partial dst: typed refusal, silently-different residual content (minor — fidelity asymmetry the cp contract already settled)

- **surface:** `fs_write_all` :998-1033 returns `Err` mid-stream with
  the written prefix intact; `cmd_write`/`cmd_append`/`cmd_echo`'s
  `>`/`>>` legs, `cmd_sed`'s write leg (:4584-4616), `ed`'s `w`
  (:8357+) all take the typed refusal and leave the partial file;
  `fs_copy` alone runs the delete-partial arm (:1704-1724 — "a refused
  mid-copy read leaves the partial dst — same honesty class: delete
  it before the verdict").
- **stream:** written bytes vs. the next `cat`'s view.
- **reach:** a provider ERR mid-write (space bound, IO lapse, size
  cap) on any of the listed verbs → the file exists afterward with a
  prefix that reads as a complete file. `cp`/`mv` show the intended
  behaviour (partial deleted, `copied-but-not-moved` lattice
  verbatim); the rest print the typed refusal but leave the residue.
- **bound analysis:** bounded to mid-write ERR paths; the residual is
  the provider's own bytes — nothing invented.
- **severity + trigger sketch:** **minor** — typed refusal stands;
  the residual silently differs from "no file" where the cp contract
  chose delete. Trigger needs a mid-write refusal (a full tmpfs on
  `write`/`echo >`/`sed`/`ed w`).
- **owner suggestion:** lift `fs_copy`'s delete-partial arm into the
  shared write path (delete on mid-write ERR for the create-
  truncating legs; `append`'s semantics differ — its partial is
  genuinely appended and should probably stay, documented).
  Audit lane does not fix.

### F-SHELL-1-7 — `rc: line cap` is journal-only where `line too long` is console-refused: `RC_MAX_LINES` drops the file's tail with only a COM1 marker (minor — observability asymmetry inside the same scan)

- **surface:** `u26_run_file` — `lines >= RC_MAX_LINES` prints
  `[SHELL] <verb>: line cap` via `print()` only (:9210-9216 and the
  unterminated-tail twin :9237-9241); a `llen >= RC_LINE_MAX` row
  prints `u26_refuse(con, verb, ": line too long")` on the console
  (:9207, :9234).
- **stream:** console vs COM1 journal.
- **reach:** a >64-line rc/`source` file — the 65th row onward never
  dispatches and the console shows only the census tail
  (`source_lines=64 source_err=1` COM1-side; nothing on the console
  says rows were dropped). An operator `source`ing a long file sees a
  clean `source` run while the tail silently didn't run.
- **bound analysis:** the bound itself is fine; the marker went to
  the wrong channel relative to the file's own `line too long` arm.
- **severity + trigger sketch:** **minor** — deterministic;
  `printf 'echo x\n%.0s' {1..65} > rc` shape.
- **owner suggestion:** `u26_refuse(con, verb, ": line cap")` at the
  same sites — one-word change, matches the sibling arm.
  Audit lane does not fix.

### F-SHELL-1-8 — non-UTF8 args fold to `None` at dispatch and the verbs diverge: `echo` prints a silent blank line, `ls`/`du` behave as bare (wrong-effect silent), the rest usage-refuse (minor — one conversion site, three postures)

- **surface:** `dispatch`'s arg conversion —
  `arg.and_then(|r| core::str::from_utf8(r).ok())` (:8917+) hands
  `None` to every `&str` verb on non-UTF8 bytes; `cmd_echo`'s
  `None`→blank-line arm (:4145-4149), `cmd_ls`'s `None`→bare-listing
  arm (:1193-1218), `cmd_du`'s `unwrap_or("")` bare path (:3762-3768)
  silently reinterpret the arg as absent; the usage-refusing verbs
  print `usage:` — a third posture for the same bytes.
- **stream:** raw arg bytes → `Option<&str>` → per-verb posture.
- **reach:** non-UTF8 bytes can't come from the console (the 0x20..=
  0x7e arm is ASCII-only) — they arrive via rc/`source` row bytes or
  a glob-emitted name carrying ≥0x80 — e.g. an rc row `echo <0xff>` →
  prints a blank line (silent success-looking); `ls <0xff>` → bare
  listing (the operator sees a directory listing for a command that
  named a file — wrong-effect silent); `grep <0xff>` → `usage:`
  refuse (honest). Three different verbs give three different
  outcomes for the same byte.
- **bound analysis:** bounded to the Option-fold; no mutation leg is
  `None`-lenient (the mutating verbs all take `Option<&str>` and
  usage-refuse on `None` — the divergence is confined to the
  observation verbs). Still a deceit class: `echo`'s silent-blank is
  indistinguishable from `echo ""`.
- **severity + trigger sketch:** **minor** — needs a non-printable
  byte through rc/provider-name — same reachability edge as
  F-SHELL-1-3.
- **owner suggestion:** one posture: refuse `non-utf8 input` for the
  arg (the verb-level `non-utf8 input dropped` arm at :8909 already
  does it for a non-UTF8 *verb* — extend the same tag to the arg
  fold). Audit lane does not fix.

## G. Notes (documented divergences, sanctioned classes, fidelity nits — not findings)

- **N-1 — `ls <name>` streams file content:** `cmd_ls` on a single
  named operand opens+drains the file and prints `name - ~N bytes
  (8B-word wire pad)` (:1257-1289) — an `ls` that cats. Documented-
  in-code (the open+drain probe is the verb's stated contract), but
  it surprises a POSIX reader: `ls` on a *file* prints its bytes.
- **N-2 — `help` omits aliases:** `HELP_TEXT` (:8771+) lists `edit`
  and `source` but not the `?`, `ed`, `.`, `exit` spellings — the
  verb table accepts them; the help row is partial.
- **N-3 — `print_dec_sid` truncates to u32:** the console decimal
  helper is `u32` (:8244) while COM1's `print_dec` is `u64` — a door
  value >4 GiB (`flen`, `byte_len`, a spawned pid field) prints
  truncated on console, full on COM1. Cosmetic asymmetry.
- **N-4 — refusal-text splice in `$(cmd)`:** the inner dispatch's
  *whole* console output splices into the operand — `X=$(ls
  tmp:missing)` mints `X` = the literal `ls: err not-found` text;
  `K=$(ls tmp:a*)` captures the `+? more` can't-know tail; a
  whitespace-normalized refusal becomes operand words (`unknown
  command:` secondaries dispatch). Documented U27/U19 divergence —
  POSIX-captured-stdout semantics, the refusal bytes count as output.
- **N-5 — `$(` inside quotes executes:** the quote arm strips
  delimiters pre-expansion and never suppresses `$` — `echo
  '$(rm tmp:x)'` runs `rm`. The U19 ledger records it verbatim ("no
  single-quote suppression — `$$` is the escape"); the gate matches
  (`run_line_ok` censuses a quoted `$(` identically to an unquoted
  one — F-LLM-REV-1-1 closed class). POSIX-divergent, by design.
- **N-6 — `ed w` re-terminates an unterminated tail:** `ed_write`
  writes `l` + `\n` per buffer row (:8357+) — a buffer whose last row
  has no newline gains one on disk (POSIX-ish auto-termination,
  undocumented); `sed`'s write leg preserves it correctly
  (`total == flen` gate :4606). `break`/`continue`/`ps`/`mounts`
  silently drop operands (`break 2` == `break`).
- **N-7 — `sed` NEW-may-contain-delimiter:** `s/OLD/NEW/` splits at
  the *first* interior delimiter, so `s/a/x/y/` parses NEW = `x/y` —
  lenient where POSIX would refuse; harmless, consistent.
- **N-8 — vacuous guards:** `dispatch_line`'s `lens[n] < LINE_CAP`
  guards inside the scan are unreachable under the ≤128-B input
  invariant — correct, vacuous, cheap; named honestly.

## H. Closed classes (checked, held — with the probe used)

1. **Pull legs — every consumer coverage-checked.** Probe: enumerate
   every `vfs_read_bulk`/`pull_bounded`/`d3_pull_bounded` callsite and
   trace its verdict arm — `fs_copy` `n<want→Err(io)` :1709-1718;
   `cmd_grep` STAT-armed `n<want→read_err=io` :2112 (the A-S1-2 fix,
   verbatim); `u17_read_bytes` `Ok(got) if got >= n` else `Err(io)`
   :7137-7158; `u17_scan_lines` bound-before-delivery :7165-7213;
   `cmd_tail` armed leg `Done{got≥want}` by `pull_bounded`
   construction with `Ambiguous`/`Overrun` → `refused
   wire-ambiguity`; `u26_run_file` `n<want→io` :9184-9189; `fs_ls`/
   `ls_drain` can't-know boundary → `+? more`, mid-row sentinel →
   `refused wire-ambiguity`, `Lapsed` → `io`. Every arm typed or
   honestly marked — A-S1-1 conversion held end-to-end.
2. **Gate totality.** Probe: alphabets + `run_subst_verb_ok` +
   `run_line_ok` verbatim replay vs. `dispatch_line`'s scan arms —
   every bypass axis in §C refuses through the same tag family;
   `quoted $(` censused identically (delimiters strip at scan).
3. **Sessions/fds.** Probe: `bind`/`release`/`owns_fd`/generation/
   `proven-dead sweep` on `shared/src/d3_session.rs` + `tmpfs` arms —
   per-tid sessions, generation-checked fds, every verb's `vfs_bye`
   +`cnode_revoke` on every arm; `fs_copy` dual-epoch released on all
   exits. The one lifecycle gap is the *sharing* inside `source` —
   filed F-2.
4. **Expansion can't mint connectors.** Probe: scan arms close `segs`
   before expansion runs; spliced `;`/`|`/`&&` are post-scan text —
   arrive as operand bytes, never arms. `$(` capture normalizes
   ≤0x20→space — cannot mint 0x01.
5. **Glob de-mark total.** Probe: `u27_lit` call-graph + the chain-
   skip display arms + `u27_has_meta` reading only unquoted metas —
   every emit path de-marks; the classifier judges `unterminated
   class` pre-door.
6. **State machine.** Probe: `u23_exec`/`u23_run_list`/
   `u23_run_segment` + `LOOP_*`/`ctrl[]`/`consumed[]` — LOOP flags
   cleared on every exit (break/continue/err/quit all arms); ctrl
   depth ≤ floor(CHAIN_MAX·grammar) can't overflow `segs`; `quit`
   propagates through pipes (`dispatch`→`false`→runner unwinds);
   `SOURCE_DEPTH` balanced on every `u26_run_file` exit; the
   `edit` sub-REPL returns cleanly (q/EOF/ERR arms) — no wedge
   state found.
7. **Con-bounds.** `PIPE_CAP`/`SUBST_CAP`/`OFLOW` arms mark overflow
   and refuse typed after the stage returns (`pipe: err too-large`,
   `subst: output cap`) — never a silent truncation; the staging
   `con_write` swallows in place so a verb finishes its own control
   flow before the marker.
8. **`ServiceName::from_str` bound total** — every name-taking verb
   carries `path.len() > VFS_NAME_CAP || path.is_empty()` pre-resolve
   (gate sites listed in §A) — A-S1-3 closed; `ServiceName`'s ≤32-B
   assert is unreachable from the shell surface.
9. **`u19` var machinery** — `table full`/`24-byte`/`64-byte`/
   `malformed name`/`unset` miss — all typed or documented-silent;
   `u19_expand`'s emit bound `w + s.len() > LINE_CAP → TooLong`
   checked before write; `$$`/`$?`/`${}`/`$(` arms all typed.
10. **`test`/`for`/`while` grammars** — `TEST_WORDS_MAX`/`too many
    words`, `FOR_MAX_WORDS`/`malformed name`/`missing in`,
    `WHILE_MAX_ITER`, `[` needs `]`, `-eq` i64-checked — every
    bound typed.
11. **Wave-1 findings** — A-S1-1 (six fold legs) all on bounded
    machinery now; A-S1-2 grep `n<want` landed :2112; A-S1-3 name
    gates total; A-S1-4 `status`/`budget` empty arms now print
    typed markers; A-S1-5 `cmd_stat` rides `fs_stat_typed`,
    `vfs_cat_body` request-ERR arm prints `fs_arm_err` :1113 —
    all five closed-verified at tip.

## I. Reproduction notes

Re-derive at `2c58fb7a`, neutral cwd, `RUST_MIN_STACK=16777216`:

- Host suite `kernel/tests/r01a-host`: see sidecar for the at-HEAD
  count + this lane's pins — gate ≥ prior + new pins, 0 failures.
- `tools/check-abi-freeze.sh`: PASS exit 0 — zero wire change (the
  lane adds docs+pins+ledger+sidecar only).
- `cargo check -p veridian-kernel` / `--features pci-program` /
  `cargo check --manifest-path shell/Cargo.toml`: see sidecar.
- F-1's trigger is input arithmetic only — a 129-byte line; F-2's is
  a `source` file >128 B containing a same-provider verb before the
  last byte; F-3's is a literal 0x01 byte in an rc row or a
  sentinel-named file; F-4's is the typed operand; F-5..F-8 are
  provider/byte-level reaches. The pins lock the arithmetic and the
  verbatim anchors host-side; TCG legs would only name the timing.
- Files changed this lane: `docs/audit-shell-1.md`,
  `kernel/tests/r01a-host/src/r_s_audit2.rs` (+ `pub mod` at
  `lib.rs` END), `kernel/logs/solo-integration/audit-shell-1.cmd.txt`
  (rewritten for wave 2), `TRACK-U-NATIVE-USERLAND.md` (`|
  audit-shell-1 |` row at U-ledger END). No kernel/src, user/, init/,
  bootloader/, shared/, assist_engine/, assistant/, llm_agent/ edits.

## J. Gaps (named honestly)

- **No TCG leg exercises F-1/F-2/F-3's repros** — the console line
  discipline needs the UART/console domain and a scripted `source`
  file >128 B with a same-provider verb; the pins fix the arithmetic
  and the call sequence, the session-table semantics are mechanism-
  derived. A TCG run would only name the pacing.
- **F-5's door-value reach is asserted, not observed** — pm's real
  reply fields are bounded by the pm domain's own arithmetic; the
  panic bound needs values the typed grammar can't produce. Filed
  minor for the unchecked idiom, not for a live wedge.
- **Parallel lanes:** other audit/corr lanes are in flight on
  disjoint files — read, never edited; deltas against those files
  land under a re-audit.
- **`history` is a pending wave** — no `!n` machinery exists at tip;
  the axis is named, not audited.

## K. Recommendations (corrective lane shapes)

- **F-1 → mark the drop edge** (console-visible marker at cap, or
  refuse-and-drain like rc's `line too long`).
- **F-2 → scope the epoch to the window** (`u17_epoch`/`u17_release`
  per `vfs_read_bulk`) or refcount the same-tid bind so a child's
  `vfs_bye` can't release a parent's lease.
- **F-3 → gate the non-console input edge** — charset-check
  `u26_run_file`'s rows (or scanner-refuse raw 0x01-0x04 with a typed
  tag); provider-side, consider a printable-name bound on
  `d3_wire_name_ok`.
- **F-4 → `checked_*` the `-f` fold** → the existing `usage:` arm.
- **F-5 → bound `pm_budget`'s compositions** like `build_dec_tail`
  or make `push_*` checked.
- **F-6 → lift `fs_copy`'s delete-partial arm** into the shared
  write path for the truncating legs; document `append`'s partial
  separately.
- **F-7 → `u26_refuse` at the line-cap sites** (one-word change).
- **F-8 → one posture for non-UTF8 args** — the `non-utf8 input`
  tag on the fold, not per-verb divergence.
- **Process:** the `push_*`-unchecked composition idiom deserves a
  one-sweep audit across the surface — three sites filed here, the
  pattern is grep-able.

## L. Verdict

**`findings-filed` — `0c/2M/6m/8n`.** The shell's commissioned surface
is far more honest than its size predicts: the consent gate replays the
real scanner verbatim (quoted `$(` included), every pull consumer is
coverage-checked, the staging arrays are checked-before-write, the
pipe/substitution output caps refuse typed instead of truncating, the
wave-1 folds and name-gate gaps are closed end-to-end, and the
expansion ordering can't mint connectors. What remains: the input
discipline drops bytes silently while echoing them (F-1 — the one
bound that doesn't mark), the rc/`source` runner holds a session its
own dispatched rows can kill (F-2), the sentinel bytes reach the
scanner through the file/provider edge with a read-only-capped blast
(F-3), five smaller fidelity gaps (F-4..F-8), and the documented
divergences catalogued as notes. HOLD discharges: `audit: cycle
delivered — findings-filed`.
