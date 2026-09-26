# G.25 — `[[tool:sysinfo]]`: a read-only system-information pull the model calls mid-turn

Lane `g/25-sysinfo`, parent `hoplite/parion-f1e092d0`, single commit `g25: ×N`.

## Why

The assistant observes (the wave-2 read verbs), remembers
(`mem`), acts (`run`/`edit` behind the confirm gate),
composes (`script`), recalls (`history`), and reads the
session's own variables (`vars`). One observation surface
stayed missing: the machine itself. `sysinfo` closes the
set: a bounded, fixed-layout `sysinfo v1` block the model
pulls mid-turn — uptime, scheduler/syscall counters, the
process census, fs usage, service registry — every value
drawn from a leg the caller already reads, so a `sysinfo`
call answers "what is running right now" without the model
guessing at invented counters.

## Mechanism

`[[tool:sysinfo]]` parses inside the existing `[[tool:…]]`
span grammar — `sysinfo` appended at END of `TOOL_VERBS`
(20→21 verbs) and in `TOOL_REPAIR_SNAP` (22→23 members), so
the dist-1 shapes `sysinf`/`sysino`/`sysifo`/`ysinfo` snap
like every other verb. `parse_inner`'s `sysinfo|` arm keeps
`SysInfo{arg:Some(rest)}`; the bare `sysinfo` arm yields
`SysInfo{arg:None}`. The verb takes NO args — pinned: every
`Some(_)` refuses `refused sysinfo: bad arg` typed in the
dispatch arm BEFORE any gate consult (typed refusal, the
variant picked and pinned — the alternative of ignoring the
arg was rejected: silence hides a caller mistake).
`canonical_call` echoes `sysinfo` / `sysinfo|<arg>`
verbatim.

Unlike `vars`/`history` (which ride `ConfirmGate` because
they need client-side state), `sysinfo` is DOOR-SIDE like
`ps`/`memsearch`: `exec()`'s signature gains `sid: u32` and
the `SysInfo` arm calls the free fn `exec_sysinfo(sid, out)`
— every row below is produced from doors the caller already
owns or pages already mapped, so the verb EXECUTES on EVERY
client — ask's `NoConfirm` included — never a
`confirm-required` verdict, never a gate proposal.

## The block — fixed layout, 8 rows

`exec_sysinfo` stages exactly `TOOL_SYSINFO_ROWS`=8 rows,
each ≤ `TOOL_SYSINFO_LINE_MAX`=80, the whole block inside
the staged budget:

1. `sysinfo v1` — header (the layout's version tag).
2. `ticks=T cpus=C` — the RO telemetry page
   (`TOOL_SYSINFO_TELEM_VA`=0x7FFF_FF00_0000, the init-mapped
   TelemetryData page read via volatile loads — the same
   page every vspace already carries).
3. `ctx=C sys=S pf=P` — context-switch / syscall /
   page-fault counters off the same page.
4. `assist sid=<sid|na> cap=4` — the caller's own session id
   (the `sid` the tool loop already holds; `sid==0` → `na`)
   vs `ASSIST_MAX_SESSIONS`=4.
5. `procs live=L exit=E kill=K` or `procs=na` — the pm LIST
   census via the existing pm door legs (bind → call_words
   → SPAWN_OP_LIST → pull_bounded → release); absent pm →
   `na`.
6. `tmpfs slots=N/8 bytes=B/65536` or `tmpfs=na` — the tmpfs
   door's LS drain, reusing the observation verbs' legs.
7. `blk files=N bytes=B` or `blk=na` (+` +?` when the drain
   hit the can't-know boundary) — the vfs/blk listing leg.
8. `svc reg=U/6` or `svc reg=na` — registry
   `lookup_service` probes over `TOOL_SYSINFO_SVC`
   (`pm`/`tmpfs`/`vfs`/`blk`/`console`/`assistant`), the
   hits revoked after counting.

then the `sysinfo_rows=8` census trailer.

Honest bounds (named, never invented): no init-readable free
PMM-frame counter exists (R-U-6's own bound) and no
live-session-count op rides the frozen ASSIST wire — both
report as the literal `na pmm-fr assist-live` row inside the
8. Inventing either would violate the frozen ABI; the row
discloses the bound instead.

## Classification — READ verb, zero mutation surface

`sysinfo` output is READ-ONLY — it never mints authority and
never mutates:

- ReadOnly + NoConfirm: dispatched inside `exec()`'s own
  match between `MemSearch` and the confirm-required
  refusal arm — NEVER a `ConfirmGate` member, so identical
  behavior on `NoConfirm` and `ShellConfirmGate`.
- `run_subst_verb_ok`: `sysinfo` joins the exclusion class
  `lookup`/`mem`/`edit`/`script`/`vars` own — a tool-tag
  verb carrying no dispatch arm (`unknown command` inside a
  capture), so `$(sysinfo)` refuses `refused run: verb not
  allowed` at the run-line census BEFORE any gate; the
  depth-0 line census admits `sysinfo` in the same class (a
  `sysinfo` segment at depth-0 refuses identically).
- `TOOL_RUN_VERBS` UNCHANGED — `sysinfo` never headed a
  `run` line's mutation family.

## Bounds (typed, never silent)

- `TOOL_SYSINFO_ROWS`=8, `TOOL_SYSINFO_LINE_MAX`=80 — the
  block's own census closes it (`sysinfo_rows=` trailer).
- Args: `[[tool:sysinfo|x]]`, `[[tool:sysinfo|]]`, ANY
  suffix → `refused sysinfo: bad arg` — typed, never
  silent; the dispatch arm owns the verdict BEFORE any gate
  (no keystroke, no minted authority, no exec).
- Honest repair bound: `within_one_edit` is ins/del/sub
  distance ≤1 — `sysinf`/`sysino`/`sysifo`/`ysinfo` snap;
  `sysinof`/`sysnifo` are adjacent TRANSPOSITIONS —
  distance-2, NEVER repaired (Prose through, no call
  minted).
- Every per-leg miss is a typed `na`/`+?`, never a partial
  row: the block's shape is fixed regardless of which doors
  answer.

## Zero wire ops, zero new mints, frozen ABI intact

`find_tag`/`parse_inner`/`parse_emission` signatures and
every grammar const stand byte-verbatim;
`ToolCall::SysInfo{arg}` is a new Call variant inside the
existing span grammar. Conformance's `c_tool_tag_grammar`
extends IN PLACE (checks 55→60: bare + `|x`/`|` refusal
rows + canonical echoes) + repairs 10→11 (`sysinf`→
`sysinfo`) + the `sysinof`/`sysnifo` distance-2 refusals;
`c_tool_bounds` gains the `TOOL_SYSINFO_*` const census.
Every row reads state through doors the caller already
holds — kernel/src untouched, the manifest regenerates
unchanged.

## Legs (ask — `run ask` t68..t72 on NoConfirm)

Door-side dispatch means the ask legs EXECUTE — no gate
consult, no `confirm-required`:

- **t68** `[[tool:sysinfo]]` — bare → `exec_sysinfo` stages
  the real `sysinfo v1` block on NoConfirm exactly as on
  the gate path (rows + `sysinfo_rows=` census land in the
  spliced turn).
- **t69** `[[tool:sysinfo|x]]` — `refused sysinfo: bad arg`
  typed — NO proposal, NO exec, NO rows.
- **t70** `[[tool:sysinf]]` — `repaired: sysinf→sysinfo`
  (dist-1 snap) → the same door-side exec — repair mints
  zero authority.
- **t71** `[[tool:sysinof]]` — the honest dist-2 bound: NO
  repair, NO call (Prose through).
- **t72** `[[tool:run touch tmp:askpad $(sysinfo)]]` — the
  run-line census refuses `refused run: verb not allowed`
  BEFORE any gate (`sysinfo` sits in the subst exclusion
  class — the depth gate covers the new verb by
  construction, pinned).

Aggregate emission bound extends n1..n67 → n1..n72.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `toolseq [[tool:sysinfo]]` — the READ verb runs UNGATED
  (no TOOL_CONFIRM anywhere): the staged `sysinfo v1` block
  carries `ticks=`/`assist sid=`/`sysinfo_rows=`.
- `toolseq [[tool:sysinfo|x]]` — `refused sysinfo: bad arg`
  typed: NO gate, NO exec, NO rows census.
- `toolseq [[tool:sysinf]]` — `repaired: sysinf→sysinfo`
  discloses, then the same ungated exec stages the block.
- `toolseq [[tool:sysinof]]` — the honest dist-2 bound: NO
  repair mark, NO call, NO splice (a prose round —
  `tool done calls=0`).
- `toolseq [[tool:run touch tmp:x $(sysinfo)]]` — `refused
  run: verb not allowed` typed at the run-line census — NO
  gate proposal.
- `quit` — honest close.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` + `cargo check -p
  userland_rt -p assistant -p shell`
- `tools/run-g25-tcg.sh` — COM1-FIFO TCG session per
  convention; honest bounds recorded in
  `kernel/logs/solo-integration/g25_sysinfo.cmd.txt`.
- `cd /tmp && cargo test --manifest-path
  conformance/assist/Cargo.toml` — the `sysinfo` rows extend
  `c_tool_tag_grammar` in place (checks 55→60, repairs
  10→11; CASE_COUNT=49 unchanged — the table grows inside
  the grammar check, no new rows).

## Host pins

`kernel/tests/r01a-host/src/r_g25.rs` (+`pub mod r_g25;` at
lib.rs END): the 21-verb + 23-member census verbatim, parse
arms on production (`sysinfo`/`sysinfo|x`/`sysinf`/
`sysinof` — the dist-1/dist-2 split honest), the arg-refusal
const + typed-verdict arm, door-side dispatch (`exec()`'s
`sid` signature + the `SysInfo` arm between `MemSearch` and
the refusal arm), the `TOOL_SYSINFO_*` const census (ROWS=8,
LINE_MAX=80, TELEM_VA, SVC list), the exclusion-class
censuses (`run_subst_verb_ok` + depth-0 + `TOOL_RUN_VERBS`
unchanged), ask legs t68..t72 verbatim, conformance 60/11
cell, runner + sidecar + report + `| G25 |` END row,
lib-mod LAST + re-aim census (the mechanical
equal-or-greater invariant over the whole pin directory),
kernel/src zero-drift cell.

## Re-aims

Equal-or-greater `// Re-aim (g25)` markers: `TOOL_VERBS`
20→21 + `sysinfo` member + the flat needles + `pubconst`
pins; `TOOL_REPAIR_SNAP` 22→23 + `contains(&"sysinfo")`
asserts; SUCCESSORS unions +1 member (the 9 tracked files +
the 5 untracked carriers) + FAMILIES unions +1 member (the
16 `| G25 |` admits); the 9-file size tables
`82usize→83usize` + the escaped-quote needle tables + the
`(file,n)` cells; LoC cells TOOLCALL 3,396 / ASTOOL 3,195 /
ASK 1,023 / SHELL 14,219 in r_urt_audit1 + mirrors; cases
`;55`→`;60` + repairs `;10`→`;11`; `pub mod r_g25;`/`| G25 |`
admissions on every last-mod/last-row disjunct the new END
mod + END row trip (the 77-file sweep); r_g25's own census
test enforces the invariant mechanically — zero kernel/src
bytes.
