# G18-REV-1 — adversarial + fidelity review of ai/g18-multitool

Lane `rev/g18-1` (cut from `hoplite/parion-f1e092d0` tip `176657ad`
— the merged tree carrying `ai/g18-multitool` at merge `176657ad`,
squashed `659f766c`). Reviewed lane report: `docs/ai/G18.md`
(G.18 — multi-tool turns: SeqStep walk + seq dispatch + per-call
gate). Review lane: findings are reported, never fixed — the only
edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_g18_rev1.rs`), this report, one
`## U-ledger` row, the sidecar
(`kernel/logs/solo-integration/g18-rev-1.cmd.txt`), and
equal-or-greater Re-aims on the whitelist pins the lane's own
mod/row trips.

Verdict: **findings-filed** — 0c/0M/2m/8n (0 critical / 0 major /
2 minor / 8 notes)

The dispatch's honest spine verifies end-to-end: every call in a
sequence takes the same grammar, budget, verb-table, whole-line
gate, and per-call `gate.propose` a solo call takes; no parseable
emission shape skips a middle tag's gate; `too many` fires strictly
before call 5's dispatch; `denied at N` breaks before the next
parse ever runs. Two fidelity-class defects land: the stated
`multi_turn_within_prompt()` arithmetic under-bounds the true worst
assembled turn by ~92 bytes (the bound still holds — at exactly the
1024B stage, zero slack), and the `ctx bound` stop drops the row of
a call that already executed, hiding `applied`/`denied` verdicts
from the model's view.

## Findings

### F-G18-REV-1-1 (minor) — `multi_turn_within_prompt()` under-bounds the real worst case

`shared/src/assist_toolcall.rs:1106-1113` proves:

```
TOOL_TURN_PREFIX.len()                       // 2   (t\n)
+ MULTI_MAX * (TOOL_CALL_MAX + 1)            // 4*97 = 388
+ MULTI_CTX_MAX                              // 512
+ (MULTI_MAX - 1)                            // 3
+ TOOL_REFUSED_MULTI_DENIED.len() + 2        // 26+2 = 28
<= ASSIST_MAX_PROMPT_BYTES                   // 933 <= 1024
```

The formula counts accumulated result bytes as `MULTI_CTX_MAX = 512`
— but the `ctx` accumulator only covers calls **2..N**
(`toolcall.rs:2387`: `if seq >= 2 && ctx + rlen > MULTI_CTX_MAX`).
Call 1's result is exempt and rides `TOOL_RESULT_MAX = 896`
(`build_tool_turn` saturates at the buffer, not the ctx bound).
The true worst assembled turn is:

- `seq==1` row: `t\n` + 96B call + `\n` + 896B result = 995B.
- `seq==2` parses a malformed tag → `Bad` arm (`toolcall.rs:2168-2178`)
  appends `\n` + `refused multi: bad tool at ` + `2` = 29B. The Bad arm
  carries no ctx check — stop rows are unbounded by design.
- Total: 995 + 29 = **1024** = `ASSIST_MAX_PROMPT_BYTES` exactly.

The bound's *conclusion* survives (1024 ≤ 1024) but only because a
`>512B` first result collapses the run to ≤2 call rows — the stated
arithmetic is wrong by ~92B and proves zero slack rather than the
~91B the formula suggests. Any +1B drift (a longer stop text, a
two-digit position, a longer verb echo, another `\n` join) crosses
the stage; the failure mode is then `push_str` saturation inside
`turn_buf` silently truncating the stop row's tail, then
`compose_prompt` evicting the `[memory]` block to make the turn fit
(N6). Equal-or-greater repair: bound with
`max(TOOL_RESULT_MAX, MULTI_CTX_MAX)` for the first result
(`TOOL_TURN_PREFIX + (MULTI_MAX-1)*(TOOL_CALL_MAX+1) + TOOL_CALL_MAX
+ 1 + max(...) + MULTI_CTX_MAX + longest-stop`), or bound the sum
against `turn_buf.len()` directly.

### F-G18-REV-1-2 (minor) — `ctx bound` stop drops an executed call's row (applied/denied verdicts invisible to the model)

At `toolcall.rs:2387-2395` the ctx check runs **after** `exec` — the
call at seq≥2 has already run (marks, console `tool <call>
ok/refused` sink line, real side effects for an approved `run`)
when `ctx + rlen > MULTI_CTX_MAX` fires. The loop then breaks with
`refused multi: ctx bound` — the executed call's `\n<call>\n<result>`
row is never appended. Two conflated cases:

- **Approved mutation**: a `run` whose `y` verdict executed — the
  `applied` result row vanishes from the model's turn; a re-plan can
  re-issue the same call (`append` twice is a user-visible
  double-apply; `rm` twice is a no-op second refusal).
- **Deny + overflow overlap**: `denied` is set inside the exec match
  (:2347) but the ctx check (:2387) precedes the `if denied` break
  (:2418). A Deny whose refused row would overflow ctx types
  `stop=ctx` — the model loses BOTH the `refused confirm-denied`
  row and the `refused multi: denied at N` row; the `n` verdict
  reaches the model only as `ctx bound` (console still shows
  `verdict=deny` + `tool <call> refused` — the user sees it, the
  model doesn't).

Nothing unauthorized executes — the gate still gates — but the
result-threading contract ("call N reads calls 1..N-1's outputs
verbatim") has a hole: `ctx bound` cannot distinguish "refused
pre-exec" from "executed then suppressed". Equal-or-greater repair:
type the position (`refused multi: ctx bound at N`), or splice a
minimal indicator row for the dropped call before the stop row.

## Per-claim verdicts

| # | claim | verdict |
|---|-------|---------|
| 1 | walk order + per-call gate independence | **VERIFIED.** `parse_seq_at` walks left-to-right through `find_tag` + `parse_inner` verbatim (assist_toolcall.rs:694-712): tags after arbitrary junk parse (junk is dropped from context — consistent with solo prose semantics); `next` = one past `]]`. Each `run` goes through `gate.propose(line)` independently at the same dispatch arm (:2286) — the gate is invoked per call with that call's own line; no verdict is cached or reused (census: exactly ONE `gate.propose(` prod site, :2286, shared by solo and seq paths — seq>1 is structurally incapable of skipping it). No emission shape parses as seq>1 while skipping a middle tag's gate: tag bytes inside another tag's inner (write text, run line, or arg) are consumed as call data — `]]`-first-close keeps boundaries strict and the inner arms gate by their own rules; a `[[tool:` opener inside an inner is never dispatched (e.g. `[[tool:run write tmp:x [[tool:rm tmp:y]]]]` → inner text is data; the outer tag's `]]` closes first). |
| 2 | MULTI_MAX / MULTI_CTX_MAX bounds | **VERIFIED with F-1/F-2.** `seq >= MULTI_MAX` fires in the Call arm (:2179) strictly BEFORE `at = next`/dispatch — the 5th call's tag parses but never executes: `out.calls` stays 4, no marks, no gate, no side effects (provably absent — the exec match is unreachable). `ctx bound` cannot leave a half-written row consumed by call N+1: the row-append happens only after the bound check passes (`ctx += rlen` then the two-arm append), and on stop the row is wholly absent (F-2 — the absense is itself the defect: the call ran). |
| 3 | deny-at-N | **VERIFIED.** `denied` set at :2347; the `if denied` block (:2418) writes the denied call's own `refused confirm-denied` row + `refused multi: denied at <seq>` + `break 'seq` — the next `parse_seq_at(cur, at)` never runs; call N+1's tag text sits in `cur` unconsumed. (Overlap caveat: F-2 — when the denied row itself would overflow ctx, `stop=ctx` masks the deny.) |
| 4 | run_line_ok propagation | **VERIFIED.** The seq path shares the solo exec match verbatim: `!run_verb_ok(verb)` → `tool-unsupported` (:2249) → `!run_line_ok(line)` → `run-verb` (:2256) → `runs >= TOOL_RUN_MAX` → `run-bound` (:2257) → else `gate.propose` (:2286) — identical arm order to solo (there IS no separate seq dispatch; census: 1 prod `run_line_ok(` site). Mission-example precision (N1): `[[tool:run|ls; rm tmp:x]]` refuses `tool-unsupported` (head `ls` ∉ TOOL_RUN_VERBS family, checked first), not `run-verb` — `run-verb` needs a mutate head with a bad segment (`rm tmp:x; kill 3`). Both refuse pre-propose. |
| 5 | seq==1 solo parity | **VERIFIED.** The solo path is the seq loop's first Call arm — `seq==1` splices through `build_tool_turn` unchanged (:2400-2405); `TOOL_MULTI seq=` marks are gated `seq >= 2` (:2192); the one extra `parse_seq_at` tail call is mark-free (returns `Done`/`Bad` and breaks). Marks/ordering/bytes identical to pre-G.18 solo for clean single-tag emissions (scope caveat N2). |
| 6 | toolseq raw emission | **VERIFIED.** `cmd_tool(con, arg, repeat, raw)` stages ≤120B verbatim into `script[128]` — NO `[[tool:` wrap, NO own parsing (shell/src/main.rs:7624-7627 stage + Emit::Once). The tool_loop re-parses the staged bytes through `parse_seq_at` — the identical grammar; `toolseq` cannot mint a tag the grammar refuses (it can only carry what the grammar accepts — `zzz`/unclosed openers → `Bad` → `bad tool at N`). A raw `[[tool:confirm:...]]` parses `ToolCall::Confirm` → `refused confirm-required` as a ROW (:2242-2245) — the wire never authenticates a mutation. `ShellConfirmGate::propose` gates each `run` independently (`assist-run: <line>` + `confirm? [y/n]`). |
| 7 | ask t23/t24 NoConfirm | **VERIFIED.** `tool_leg(..., false, "t23"/"t24")` rides `toolcall::NoConfirm` (`propose` → `NoPath` → `refused confirm-required` row). t24 proves the row-shape contract: `run` mid-seq takes `confirm-required` as its row result — NOT a stop — and `df` after it still executes (refusal rows don't stop the seq; only the typed stops do). t23 = three observation calls in one splice. `emitted=` summed through n24. |
| 8 | conformance 24→28 + long 96→104 | **VERIFIED.** checks array is 28 rows (4 first-tag-wins multi rows + seq-walk legs: Call→next→Call→next→Call→Done across a 3-tag string, `[[tool:zzz]]`→Bad, unclosed `[[tool:df`→Bad, position cell `parse_seq_at("[[tool:mem]]",0)==Call{next:12,Mem}`, `c_tool_bounds` MULTI re-derivations). `long=[0u8;104]` stages `[[tool:run touch tmp:`+77a's+`]]`=100B. Census for other undersized buffers (N5): every `[0u8;N]` staging buffer in cases.rs/tool_loop checked against the emission alphabet — `res=[0u8;896]`=TOOL_RESULT_MAX, `callb=[0u8;96]`=TOOL_CALL_MAX, `turn=[0u8;1024]`=ASSIST_MAX_PROMPT_BYTES, `emit=[0u8;ASSIST_MAX_OUT_BYTES]`, script=128>120, ctag sized `7+CONFIRM_PREFIX+RUN_LINE_MAX+2` — none undersized. |

## Adversarial notes (fidelity, not findings)

- **N1** (claim-4 example): the architect's `ls; rm` example refuses
  `tool-unsupported`, one arm earlier than claimed — the ordering
  claim itself verified.
- **N2** (solo-parity scope): byte-identity holds for clean
  single-tag emissions; `tag + malformed-tail` now splices an extra
  `refused multi: bad tool at 2` row where pre-G.18 produced the
  plain transcript — the typed surfacing is designed, but
  "byte-identical" is clean-emission-scoped.
- **N3** (toolseq stage): the 120B script stage cannot mint a
  maximal 4-tag run (~412B of tags) — TCG legs ride short tags;
  gates are length-independent so coverage is honest.
- **N4** (Emit::Every): re-walks the same script each round;
  TOOL_BUDGET binds across rounds — documented budget semantics.
- **N5** (buffer census): no other undersized staging buffer found
  (claim-8 table).
- **N6** (max-turn eviction): a near-max assembled turn (tlen→1024)
  evicts the `[memory]` inject block inside `compose_prompt`
  (history/memory pay first; MEM_INJECT_EVICT marks console) —
  honest bound interplay worth naming.
- **N7** (inter-tag junk): dropped from context — consistent with
  solo prose semantics; no gate reachable through it.
- **N8** (ctx leg coverage): the `ctx bound` leg is pinned
  host/conformance-side only — the TCG script's `stop_ctx=0` cell
  records it never drove that arm; disclosed honestly in the lane's
  log, reproduced here.

## Whitelist fallout (Re-aims at equal-or-greater)

`pub mod r_g18_rev1;` lands at lib.rs END and `| g18-rev-1 |` lands
as `## U-ledger`'s last row — every frozen successor whitelist that
predates this lane trips. Re-aims (all admit this lane's own cells,
nothing weakened):

- Last-row pins: `r_g18`'s `| g18-multitool`-exact assert admits the
  `| g18-` family prefix (`| g18-rev-1` is in-family). `| g` family
  pins elsewhere already admit the row — r_llm_corr1, r_g17,
  r_u22/r_u24 (`| U`-filtered rows unaffected), r_u24 `last_any`,
  r_i1_corr2's mega-OR, every FAMILIES array (`| g` present ×9),
  r_pci_rev1_corr/r_iommu_r1_corr inline lists.
- Last-mod pins: `r_g18` (mods.last()==`pub mod r_g18;`),
  `r_llm_corr1` (r_llm_corr1/r_g18), `r_u25` (4-entry), `r_u22` +
  `r_u24` (whitelisted chains) each admit `pub mod r_g18_rev1;`.
- SUCCESSORS position whitelists grown +1 with `pub mod r_g18_rev1;`:
  r_lo_rev1 21→22, r_plat_rev1 15→16, r_plat_wire2_rev 6→7,
  r_plat_wire2 7→8, r_urt_r1_corr 22→23, r_plat_wire_r1_corr 11→12,
  r_urt_rev1 24→25, r_pci_rev1_corr 16→17, r_iommu_r1_corr 28→29,
  r_u23 5→6, r_g17 9→10, r_plat_wire_rev1 12→13, r_pci_rev1 19→20,
  r_u22 10→11 (where the file carries the array).
- This lane's own pins (`r_g18_rev1`) assert the new END states so
  the next lane trips the same way — net equal-or-greater.

Zero kernel/src bytes — merged recount stays 246 / 147,624 / 570 /
135 (mechanically re-derived).

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
tools/check-abi-freeze.sh
cargo check -p veridian-kernel
```

Verbatim outputs in `kernel/logs/solo-integration/g18-rev-1.cmd.txt`.

Read-only on `kernel/src`, `userland_rt/src`, `user/`, `shell/`,
`shared/`, `conformance/` — reported, never fixed.
