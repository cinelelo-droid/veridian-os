# g22-r1-corr-rev-1 — adversarial review of the merged `$`-marker corrective

**Lane:** `rev/g22-r1` · **Verdict: REVISE — 0c/0M/1m/2n** (3 findings, none reopening the closed holes)

The g22-r1-corr lane merged (1ae3a107 on `hoplite/parion-f1e092d0`; reviewed at merged truth
84a9731e — the u33 arithmetic lane landed on top without touching `shared/src/assist_toolcall.rs`,
and its `expr`/`let`/`$((` additions were swept through the same axes). This review re-derived every
claim at mechanism level on merged truth — never the lane's own pin text. The mechanism is as
claimed: both `$(` arms of `script_row_class` (quoted :2136-2158, unquoted :2191-2208) write one
`b'$'` marker byte into `nbuf` at the span's position, `script_stage_class` (:2362-2384) gates
`$`-heads / `echo`/`history` `$`-tails / `history -c`, and `case`/`in`/`)` heads re-enter the rest
(:2316-2332). All review-closed holes stay closed. Three residuals follow — one real
class-collapse (m), two nits (n).

## Findings

### R-G22-R1-REV-1-1 (m) — `$`-head rule collapses minted Interactive verbs to Mutating

**Site:** `shared/src/assist_toolcall.rs:2363` — `if head.contains(&b'$') { return Mutating }`
short-circuits *before* `script_head_class(head)` (:2366), so the Interactive set
(:2407-2413 — `edit`/`ed`/`ask`/`tool`/`toolrep`/`toolseq`) never sees an expansion-minted head.

**Attack trace:** `x=edit; $x tmp:f` → stage ` $x tmp:f` → head `$x` → `contains(&b'$')` →
**Mutating** → y/n consent → dispatch mints `edit` → `cmd_edit` runs the REPL inside
`exec_script` (`u26_dispatch_row` :10659 → `dispatch_line` → verb table :10514 unconditional —
no script-context interactive guard at dispatch). Same mint through `$(echo edit)`,
`$(echo ed)`, `$(echo ask)`, `$(echo tool)`, `$(echo toolrep)`, `$(echo toolseq)`,
`x=ask; $x hi`. As-written `edit tmp:f` → `refused script: interactive` — the row never runs.
So the union's Interactive posture ("a REPL/nested tool turn can never answer its own prompt
inside a scripted exec") is admitted via the mint: post-confirm, `edit` reads the console
mid-`exec_script` and `ask`/`tool*` open nested tool turns inside a script row.

Class-collapse, not ungated: the y/n consent does display the derived text (`x=edit; $x tmp:f`),
so the admitted path is consent-visible — only the class label lies (Mutating where the honest
verdict is Interactive). The review's own closing shape ("unquoted `$`/`${`/`$(` in a statement
head → Mutating") implied exactly this collapse; the corrective implemented it verbatim.

**Minimal closing shape:** the census cannot know the mint — the refusal must live dispatch-side:
an `interactive` typed refusal inside `u26_dispatch_row`/`exec_script` for the same six-verb set
on the post-expansion head (`script: interactive` inline, err-counted like `script: bad byte`),
or sanction the collapse explicitly in the doc (the consent display is the honest bound).

### R-G22-R1-REV-1-2 (n) — `history -c` whitespace parity is dead-but-latent

**Site:** `script_stage_class` :2374-2381 — `arg = tail` from the first non-` ` byte then
`arg == b"-c"`; dispatch `cmd_history` (:10544) takes `arg.unwrap_or("").trim()` — `str::trim`
trims *all* Unicode `char::is_whitespace` (`\t`,`\x0b`,`\x0c`,`\r`,`\n`,`\x85`,`\xc2\xa0`,…).

**Attack trace:** `history -c\t` (or `history \t-c`, `history -c\x0b`, `history -c\xc2\xa0` —
the `script|` payload admits them: `parse_inner` only requires UTF-8) → census `arg=-c\t` ≠ `-c`
→ **ReadOnly** → …but `exec_script`'s bad-byte arm (:8936 `row.iter().any(|&b|
!(0x20..=0x7e).contains(&b))` → `script: bad byte`) refuses the whole row before dispatch. Every
non-space whitespace byte is outside the printable alphabet, so the parity gap is unreachable
*today* — the divergence is a latent landmine: if the exec's alphabet ever widens (`\t` admitted)
or another path reaches `cmd_history` without the bad-byte arm, `history -c\t` reopens as
ReadOnly+exec-clears.

**Minimal closing shape:** make the alphabets identical — census skip
`position(|&b| !b.is_ascii_whitespace())`, or dispatch `arg.trim_start_matches(' ')`.

### R-G22-R1-REV-1-3 (n) — `echo`/`history` `$`-tail over-gates expansions that can never mint `>`

**Site:** `script_stage_class` :2370 — `(head==echo||head==history) && tail.contains(&b'$')` →
Mutating for *any* `$` in the tail.

**Attack trace (over-gate direction):** `echo $$` → Mutating though `$$` splices a literal `$`;
`echo $?` → `0`/`1`; `echo $5`/`$-` → literal bytes (`u19_expand`'s name-char gate leaves them
verbatim); `echo ${z:-a}` → `}`-scan lookup-miss → empty; `history $$` same. None of these
expansions can mint `>` — the `>`-scan channel the rule guards is unreachable through them, yet
each verdict Mutating. The corr doc sanctioned `ls $$`/`wc $?` (non-`>`-scanning verbs) but the
echo/history tail rule doesn't distinguish expansion classes.

**Minimal closing shape:** gate the tail only when `$` precedes a name-start/`{`/`(` — the
forms whose expansions carry caller-controlled bytes — or accept as sanctioned over-gate
(the sanctioned direction; flagged per the axis-3 either-direction instruction).

## Per-axis verification

**1. `$`-marker coverage — COMPLETE.** Traced from both arms to `script_stage_class` for every
position: mid-word `ab$(x)cd` → `ab$cd`; adjacent `$(a)$(b)` → `$$`; nested `$(a $(b))` → Bad →
Mutating (dispatch SubstTooDeep — consistent); `${x:-$(y)}` → `}`-verbatim + `$(` inside →
marker; quoted `'$(x)'`/`"$(x)"` → quoted arm marks identically (dispatch expands inside
delimiters — parity); `case` WORD/pattern/list positions, `for`-lists, `if`/`while`/`then`/`do`/
`else` rests, `|`/`;`/`&&`/`||` boundaries, `$(` inside `$(` inner, `#` comments. `nbuf` =
`TOOL_RUN_LINE_MAX` 86 > 79-byte payload bound — the marker can't overflow out. No arm or order
loses the marker.

**2. Evasion census — clean except REV-1-1.** `\$`/`\\$(` — `\` isn't an escape in this grammar
(verified `dispatch_line` scan), bytes land verbatim/scan-level. `$$`/`$?`/`$<digit>`/`$-` —
fixed literal splices, can't mint verbs or `>` (over-gate only, REV-1-3). `${x}` — verbatim
copy, `}`-bounded at dispatch, lookup-miss → empty. `!n`/`!-1`/`!foo` — no history-expansion
grammar in this shell (dispatch `!` → `unknown command` — dead). Multi-stage depth `x=$(y)`
where `y=$(z)` — inner `$(` → Bad → Mutating (dispatch SubstTooDeep — consistent). `$((` arith —
shared `u25_subst_close` close-scan identical at census and dispatch; inner `(expr)` census is
a conservative command-line read (never weaker). Expansion-sourced Interactive mints are the
one real gap → REV-1-1.

**3. Quote-parity — correct.** `u19_expand` expands `$`/`${}`/`$()`/`$$`/`$?`/`$(( ))` inside
`'`/`"` identically (delimiters strip at `dispatch_line` scan; only `*`,`?`,`[` get sentinels).
The census's quoted `$(` arm (:2136) mints the same marker — parity holds; over-gate direction
only (REV-1-3), never under.

**4. `history -c` arm — complete within the live alphabet.** `history -c`/multi-space/`history
'-c'`/`history -c ` → Mutating; `-cx`/`--clear`/`-c extra`/`hist`/`-- -c`/`-c-`/`-C` → ReadOnly
but dead at dispatch (`history: usage`); `history -c; rm` → `;` splits → `rm` gated anyway;
minted forms `x='-c'; history $x`/`$(echo history) -c` → Mutating via the tail/`$`-head rules.
Non-ASCII whitespace evasion is dead via the bad-byte arm → REV-1-2 is latent only.

**5. `case` re-entry — complete.** Arms after `esac`, `;;`/`;&`/`;;&` (dead at dispatch —
`case: err parse`, consistent), `case` inside `if`/`while`/`for` bodies (dead — `too deep`,
consistent), `case` in `$( )` capture (inner census + marker propagation), `(`-led patterns,
`a|b` alternations, `)` inside quotes/`$(` spans — all traced to the same `)`-re-entry verdict.
Nested `case` over-gates Mutating where dispatch `too-deep`s — consistent.

**6. Census-vs-dispatch parity sweep — complete.** Enumerated every dispatchable verb
(:9925-10564): mutate verbs {write,append,rm,cp,mv,mkdir,touch,rmdir,sed}+run/kill/source/. →
Mutating; interactive {edit,ed,ask,tool,toolrep,toolseq} → Interactive; var-table
{set,export,unset,NAME=VAL} + u33's `let` → ReadOnly (sanctioned class — `let` assigns through
`u19_assign` verbatim); `expr` → produce-only read → ReadOnly; reads; dead verbs
{elif,until,select,eval,quit,exit,stray-keywords,unknowns} → ReadOnly consistent. Nothing
dispatchable lands ReadOnly except the sanctioned classes; nothing minted lands below Mutating
except REV-1-1's Interactive collapse and REV-1-3's over-gates.

**7. Pins non-vacuous — verified.** Deleting the marker emits trips `nbuf[nlen]=b'$'` count 2→1
+ the verdict pins (`$(echo rm)` etc. → ReadOnly); deleting the `$`-head rule trips the var-mint
pins (`x=rm; $x tmp:v` — marker-independent byte); deleting `case`/`in`/`)` re-entry trips the
case-arm pins; deleting `history -c`/tail rules trips theirs; `i=close+1;continue;` ×4 trips on
any arm loss. The `x=tmp:; ls $x | head -1; echo done` TCG re-aim is gate-consistent: `ls`/`wc`
carry no `>`-scan and `$` args on non-scanning verbs stay ReadOnly → `script lines=3 err=0`, no
TOOL_CONFIRM — consistent.

**8. Zero drift — honest.** `git diff <base>..HEAD -- kernel/src` = 0 files; `shared/` delta is
exactly `assist_toolcall.rs` (the mechanism itself). Recount re-derived at 84a9731e:
246 `.rs` / 147,824 LoC / 570 `unsafe {`+`unsafe fn`+`unsafe impl` / 135 `asm!` — the claimed
numbers verbatim (earlier naive `grep unsafe` over-counts comment/usage lines — the pin metric
is the three decl forms; confirmed identical).

## Sanctioned-consistent over-gates (not findings — dead at dispatch)

`a) rm` bare `)` head on non-`case` stage → Mutating vs `unknown command` dead (the lane's own
acknowledged bound); `$(quit)`/`$(exit)`/`$(elif)`/`$(eval …)`/`$(until …)`/`$(select …)` →
Mutating vs dispatch-dead; nested `$(`/`case`/`if`/`for`/`while` → Mutating vs `too deep` dead;
`echo $$`/`$?`/`$5`/`${z:-a}`/`history $$` → Mutating vs dead reads (REV-1-3); `elif` → ReadOnly
via `elif: stray`/`if: err malformed` (the corr doc says `unknown command` — verdict-equivalent,
mechanism detail differs). `x=$(echo edit)` (assign position) stays ReadOnly — the mint never
reaches a verb.

## Host pins

`kernel/tests/r01a-host/src/r_g22_r1_corr_rev1.rs` — verdict pins at merged truth for the
mechanism (marker ×2, stage-class rules verbatim, `case`/`)` re-entry, dispatch-side expansion +
arg-scans + HISTORY clear + bad-byte arm + unconditional interactive dispatch), the three
findings' current-truth verdicts + sites, sanctions incl. u33's `let`/`expr`/`$((`, own
artifacts (mod LAST + row END + report + sidecar), kernel/src recount.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml --lib` → N/0; `tools/check-abi-freeze.sh` → PASS.
Verbatim tails in `kernel/logs/solo-integration/g22_r1_corr_rev1.cmd.txt`.
