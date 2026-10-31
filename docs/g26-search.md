# G.26 — `[[tool:search]]`: the assistant searches tmpfs FILE CONTENT

Lane `g/26-search`, parent `hoplite/parion-f1e092d0`, single commit `g26: ×N`.

## Why

The assistant observes (the wave-2 read verbs), remembers
(`mem`), acts (`run`/`edit` behind the confirm gate),
composes (`script`), recalls (`history`), and reads the
session's var table (`vars`). One read surface stayed
closed: tmpfs FILE CONTENT at scale — `cat` reads one
file's window, `memsearch` searches only the `assist_mem_*`
namespace, and nothing walked the rest. `search` closes the
gap: a read-only literal-substring scan over one `tmp:` file
or a bounded dirent walk — `file:line:text` rows, typed
bounds, never a mutation.

## Mechanism

`[[tool:search|<scope>|<needle>]]` parses inside the existing
`[[tool:…]]` span grammar — `search` appended at END of
`TOOL_VERBS` (20→21 verbs) and in `TOOL_REPAIR_SNAP`
(22→23 members), so the dist-1 shapes `seach`/`serch`/
`sarch`/`searc` snap like every other verb. `parse_inner`'s
`search|` arm splits the `|`-rest ONCE: scope = the first
field verbatim, needle = the remainder (a needle's spaces
ride the pipe shape — `likes pie` needs no quoting
convention). A missing second `|` or an empty scope stays
Prose — the grammar owns the SHAPE; value verdicts are the
exec arm's own n-G3-2 layering. `canonical_call` echoes
`search|<scope>|<needle>` verbatim.

Scope: `tmp:<name>` scans one file's leading
`TOOL_WIN_MAX` window; bare `tmp:` walks the provider's own
dirent census bounded at `SEARCH_MAX_FILES` = 8 — tmpfs's
own slot cap, derived not duplicated (a walk past the cap
counts `+? more` can't-know — unprobed dirents are never
pretended-scanned). Any scope outside `tmp:` mints `refused
ns` — the `edit` R-U-4 boundary verbatim.

Needle: literal substring only — the `windows(pat.len())
.any(|w| w == pat)` matcher verbatim, never a second
regex/glob engine (regex/glob is the documented bound). An
empty, over-cap (`SEARCH_PATTERN_MAX` =
`MEMSEARCH_PATTERN_MAX` = 48), glob (`*`/`?`/`[`), or
non-printable needle mints `refused bad-pattern` at the
pattern census BEFORE any scan — the memsearch gate
verbatim.

Rows print `tmp:<name>:<line>:<leading ≤
SEARCH_LINE_MAX=48 bytes>` whole (never a mid-row clip),
1-based line numbers, staged inside `SEARCH_RESULT_MAX` =
384 ≤ `TOOL_RESULT_MAX`; hits past `SEARCH_MAX_MATCHES` =
`TOOL_ROW_MAX` = 16 count `+N more` (the scan keeps counting
on pulled windows); undecodable names and window-cut tails
are `+? more` can't-know; `no match` is the explicit empty
row — a miss is data, never a refusal.

`exec` is a DOOR verb: `exec_search`/`search_file`/
`search_hit` are door-side free fns under `exec()`'s own
fallthrough like `grep`/`memsearch` — `tool_loop` carries NO
`Search` arm, so the verb runs REAL tmpfs reads on BOTH
`NoConfirm` and `ShellConfirmGate`, never a proposal, never
behind the gate (the `confirm-required` catch-all sits AFTER
the Search arm in `exec`'s dispatch order — a search call
never reaches it). `NoConfirm::exec` binds tmpfs through the
same vfs doors any post-spawn program holds — the recall is
honest on the console-less ask path too.

## Classification — READ verb, never a dispatchable builtin

`search` output is READ-ONLY file content — it never mints
authority and never mutates:

- `script_stage_class` / `script_gate`: a `search` line heads
  class ReadOnly (the head-class default — `search` is not a
  mutating builtin).
- `run_subst_verb_ok` / `run_line_gate`: `search` joins the
  exclusion class `lookup`/`mem`/`edit`/`script`/`vars`
  already own — a tool-tag verb carrying no dispatch arm
  (`unknown command` inside a capture), so `$(search …)`
  refuses at the `$(`-inner census and a `search` segment
  refuses at depth-0 alike; a pipe stage refuses it likewise.
- `TOOL_RUN_VERBS` UNCHANGED (10) — `search` never headed a
  `run` line's mutation family; `run_verb_ok("search")==false`.
- `[[tool:search|blk:x|pie]]` → `refused ns`;
  `[[tool:search|tmp:x|p*e]]` → `refused bad-pattern` —
  typed, never silent; the census owns each verdict BEFORE
  any gate or probe.

## Bounds (typed, never silent)

- `SEARCH_MAX_FILES` = 8 — tmpfs's own dirent slot cap: the
  walk collects ≤ 8 names; a provider reporting past the cap
  counts `+? more` (unprobed, never pretended-scanned).
- `SEARCH_MAX_MATCHES` = `TOOL_ROW_MAX` = 16 — the row cap;
  suppressed hits count `+N more` (the scan keeps counting —
  a pulled window's rows are knowable).
- `SEARCH_LINE_MAX` = `MEMSEARCH_LINE_MAX` = 48 — each row's
  leading-text cap; rows stage whole or not at all.
- `SEARCH_PATTERN_MAX` = `MEMSEARCH_PATTERN_MAX` = 48 — the
  needle cap; over → `refused bad-pattern`.
- `SEARCH_RESULT_MAX` = 384 ≤ `TOOL_RESULT_MAX` — the staged
  budget; `TOOL_SEARCH_PREFIX.len() + 4 + 32 + 1 +
  SEARCH_PATTERN_MAX ≤ TOOL_TAG_INNER_MAX` keeps the tag
  inside the grammar's own window.
- Honest repair bound: `within_one_edit` is ins/del/sub
  distance ≤1 — `seach`/`serch`/`sarch`/`searc` snap;
  `serach`/`seacrh`/`saerch` are adjacent TRANSPOSITIONS —
  distance-2, NEVER repaired (Prose through, no call minted).
- Truncation is MARKED, never silent: `+N more` counts
  suppressed hit rows; `+? more` counts can't-know tails
  (unprobed dirents, undecodable names, `more_file` window
  cuts); `refused absent`/`refused code=<n>` splice verbatim
  for a named file that isn't there — landed rows ahead.

## Zero wire ops, zero new mints, R-U-4 intact

`find_tag`/`parse_inner`/`parse_emission` signatures and
every grammar const stand byte-verbatim;
`ToolCall::Search{scope, pat}` is a new Call variant inside
the existing span grammar. Conformance's
`c_tool_tag_grammar` extends IN PLACE (checks 55→65: pipe
parse rows incl. space/empty-needle/blk-scope, prose shapes,
the `seach` snap row, the `serach`/`seacrh`/`saerch`
distance-2 refusals) + `c_tool_bounds` gains the
`TOOL_SEARCH_*`/`SEARCH_*` const census + canonical echo.
Every row reads bytes the caller's own vfs door already
reaches — kernel/src untouched.

## Legs (ask — `run ask` t68..t78 on NoConfirm)

- **t68** `[[tool:search|tmp:assist_mem_notes|pie]]` — the
  single-file leg → the REAL exec → `tmp:assist_mem_notes:1:
  beep likes pie` (t7's write is the fixture); NO
  confirm-required anywhere in the window.
- **t69** `[[tool:search|tmp:|pie]]` — the bounded walk: the
  same row lands inside the whole-tmpfs census.
- **t70** `[[tool:search|tmp:assist_mem_notes|likes pie]]` —
  the space needle verbatim.
- **t71** `[[tool:search|tmp:assist_mem_notes|xyzzy]]` — the
  miss → `no match` (the typed empty row, never a refusal).
- **t72** `[[tool:search|blk:x|pie]]` — `refused ns` at the
  scope census — NO probe.
- **t73** `[[tool:search|tmp:assist_mem_notes|p*e]]` —
  `refused bad-pattern` at the pattern census — NO scan.
- **t74** `[[tool:seach|tmp:|pie]]` — `repaired:
  seach→search` (dist-1 snap) → the same ungated exec —
  repair mints zero authority.
- **t75** `[[tool:serach|tmp:|pie]]` — the honest dist-2
  bound: NO repair, NO call (Prose through).
- **t76** `[[tool:search|tmp:|pie]] [[tool:mem]]` — the seq
  leg: `TOOL_MULTI seq=2` threads both results in one `t\n`
  turn.
- **t77** `[[tool:run touch tmp:askpad ; search tmp: pie]]` —
  a `search` segment at depth-0 → `refused run: verb not
  allowed` — the dispatchability exclusion BEFORE any gate.
- **t78** `[[tool:run touch tmp:askpad $(search tmp: pie)]]` —
  a `search` inner head inside `$(…)` → the same refusal —
  the subst census's own exclusion.

Aggregate emission bound extends n1..n67 → n1..n78.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `echo beep likes pie > tmp:g26note` + `echo second pie
  line >> tmp:g26note` — ordinary REPL writes feed the tmpfs
  fixture the read legs walk.
- `toolseq [[tool:search|tmp:g26note|pie]]` — the READ verb
  runs UNGATED (no TOOL_CONFIRM anywhere): the staged rows
  carry `tmp:g26note:1:beep likes pie` + `tmp:g26note:2:
  second pie line`.
- `toolseq [[tool:search|tmp:|pie]]` — the bounded walk
  lands the same fixture rows.
- `toolseq [[tool:search|tmp:g26note|likes pie]]` — the
  space needle: line 1 only.
- `toolseq [[tool:search|tmp:g26note|xyzzy]]` — the miss
  stages `no match`, never a refusal.
- `toolseq [[tool:search|blk:x|pie]]` — `refused ns` typed
  at the scope census: NO exec.
- `toolseq [[tool:search|tmp:g26note|p*e]]` — `refused
  bad-pattern` typed at the pattern census: NO gate, NO exec.
- `toolseq [[tool:seach|tmp:g26note|pie]]` — `repaired:
  seach→search` discloses, then the same ungated exec stages
  the hit rows.
- `toolseq [[tool:serach|tmp:|pie]]` — the honest dist-2
  bound: NO repair mark, NO call, NO splice (a prose round —
  `tool done calls=0`).
- `quit` — honest close.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p userland_rt -p assistant -p shell`
- `tools/run-g26-tcg.sh` — COM1-FIFO TCG session. Post-U-4 the
  `[CONSOLE]`/`[SHELL]`/`[ASK]` SYS_PRINT channel is
  UART_HELD-ring-held once the console claims COM1, so the
  script rides the console wire itself: `veridian>` prompt
  census gates every send, `domains`' `live assistant` row +
  `toolseq '[[tool:vars]]'` probes gate door readiness
  (`ask: assistant not registered` until `tool vars ok`), and
  the leg evidence is the sink-written `tool <call> ok|refused`
  acks plus `repaired: seach→search` and the echo feed
  acknowledgements — the quoted `'`/`'` arg keeps `|` literal
  through the shell's pipe scanner (`pipe: err unsupported`
  otherwise). iter1 landed all eight legs: file/walk/
  space-needle/miss acks `ok`, `blk:x` + `p*e` acks `refused`,
  `repaired: seach→search` + the second `search|tmp:g26note|pie
  ok`, `serach` honestly silent (dist-2, zero acks), `quit`
  parked the epoch. The guest parks rather than exits, so
  iter1 closes at the 4200s timeout (exit 124) with the
  SYS_PRINT-side marker chains/cross-check recorded BROKEN —
  the documented honest posture; the `iter1_wire_*` census
  carries the evidence that landed. Recorded verbatim in
  `kernel/logs/solo-integration/g26_search.cmd.txt`.
- `cd /tmp && cargo test --manifest-path
  conformance/assist/Cargo.toml` — the `search` rows extend
  the shared c_tool_tag_grammar/c_tool_bounds in place.

## Sidecar

`kernel/logs/solo-integration/g26_search.cmd.txt` — the
TCG run's verbatim marker census (chains, order pairs, the
cross-check window verdicts, the per-class call/refusal/
repair/exec counts, the log sha256).
