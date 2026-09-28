# REV-SHELL-ENVP-R1-1 — hostile review of merged `corr/shell-envp-r1` (m-SE-1/m-SE-2/n-SE-1 corrective)

**Lane:** `rev/shell-envp-r1-1` off `hoplite/parion-f1e092d0` (base `5e1594c4`, the corr merge IS the tip). Review-only — zero production bytes moved. Reviewed: squash `acb7cf73` (`shell-envp-r1: ×1`), merge `5e1594c4`. Docs under review: `docs/audits/REV-SHELL-ENVP-1.md` (unchanged record), `shell/src/main.rs` diff +85.

**Verdict: REVISE — 0c/0M/1m/2n.** The corrective closes m-SE-1 (bind-time charset gate) and m-SE-2+n-SE-1 (per-slot export mark) correctly at mechanism level — every var-write path verified gated, the mark lifecycle verified end-to-end, the clip ordering and wire alphabet verified against the contract. One minor defect survives on the `run` verb's sibling leg: the program name and argv tokens still reach `spawn_runv`'s pack probe ungated — the same generic-`malformed`-past-`pm_open` wart m-SE-1 named on envp. Two honest notes.

## Mechanism verification

### m-SE-1 — charset gate (CLOSED)

**Every write path into the table is gated.** The complete `u19_store(` census (4 occurrences): the fn def, `u19_assign`'s interior call, the `for` executor's `u19_store(nm, …)`, and `u19_var_restore`'s `u19_store(name, &buf[..len])`. The complete `u19_assign(` census (20 occurrences): the fn def + 19 call sites — `set`, `export` ×2 (`K=V` and bare-name mint), `let`, `read`, the dispatch `NAME=VAL` head loop (`"assign"`), and `getopts` ×13 (OPTIND/OPTARG/user-named binds). Every one routes through the shared gate: `u19_assign` refuses `u19_val_wire(val)` between the 64-byte bound and `u19_store` — `<verb>: bad byte` before the store, before any door. The `for` var (the one `u19_store` path outside `u19_assign`) carries its own pre-store gate — `u19_val_wire(&rest[o..o+l])` → `for: bad byte`, LOOP_ACTIVE cleared, the SCRIPT_RO snapshot restored — on the POST-expansion, post-glob word bytes (`etxt`→`u27_glob`→`u23_rest`), so the gate sees exactly the bytes the store sees. `u19_var_restore` writes only bytes that were gated at their original bind. No spawn-time injection path exists: the shell never decodes its own inbound envp into `SHELL_VAR` (the only `envp` sites in main.rs are cmd_run's outbound staging).

**The alphabet is the right set — the contract's own.** `u19_val_wire` is `0x20..=0x7e` verbatim — identical to `spawn_entry_pack` AND `spawn_entry_decode` in `shared/src/spawn_contract.rs` ("printable ASCII (0x20..=0x7E)"). `=` (0x3d) is in-range, so `NAME=value` values stay reachable (`set K=a=b` stores `a=b`; the envp entry's first `=` still sits at position ≥1 — the wire's `NAME=` rule is satisfied by construction since the name-shape gate requires ≥1 name byte). A byte the gate refuses (<0x20, 0x7f, ≥0x80) is a byte the wire decode would refuse anyway — the gate narrows nothing the child could have consumed.

**Bypassees checked and closed:** `read`'s `pipe_in` leg binds each field through `u19_assign(con, "read", …)` (both the `cat | read` staged-row path and console `con_read_line`); `$(cmd)` splices fold only `c <= b' '` but the bind gate, not the fold, is the refusal (gate covers ≥0x7f/DEL verbatim); script replay rows are already `script: bad byte`-gated at row level AND each assign re-gates at bind; `xargs`/`eval`/`source`-minted assigns funnel through dispatch's `NAME=VAL` loop → `u19_assign`. Under SCRIPT_RO every install head (`set`/`export`/`unset`/`let`/`read`/`getopts`/`shift`) is Mutating at `script_head_class`/`script_stage_class` — refused before the table.

### m-SE-2 + n-SE-1 — per-slot export mark (CLOSED/DISPOSED)

**Mark semantics verified against the POSIX shape.** `SHELL_VAR_EXPORTED: [bool; SHELL_VARS_MAX]` rides the five table statics. `export K=V` assigns (through the gated `u19_assign`) then `u19_mark_exported(n)` — order correct, mark never armed on a refused bind. `export K` arms an existing slot, or mints `K=` marked via `u19_assign(con, "export", arg, b"")` — `u19_val_wire(b"")` is vacuous-true, so the empty mint binds cleanly. `export K V` (any space in the arg) keeps the `usage:` refusal. Bare `export` still lists. A fresh mint clears `exp[i] = false` — `set`/`read`/`let`/`getopts`/`for` binds stay shell-local by construction.

**Mark lifecycle verified.** Re-assign (`set K=v` on a marked slot) reuses the slot — mark survives (POSIX attribute persistence). `unset` shifts `exp[j] = exp[j+1]` with the rest of the row and clears the tail — no mark outlives its slot, no mark migrates onto a shifted survivor's new occupant incorrectly (marks ride their own rows). SCRIPT_RO: `u19_var_snapshot` now carries `(buf, vlen, exp[i])`; `u19_var_restore` rewrites bytes AND re-arms `u19_mark_exported` when the snapshot was marked. The arm-only asymmetry (restore can re-arm but never disarm) is unreachable as a leak: under SCRIPT_RO every head that could arm a mark (`export` with operand, `set`/`unset`/`let`/`read`/`getopts`) is Mutating → refused at `script_ro_stage_ok` before the body runs it — the body cannot arm `nm`'s mark, so restore never owes a disarm. Verified in `shared/src/assist_toolcall.rs`: `script_head_class` Mutating set + the `set`/`export` operand split + `script_ro_stage_ok`'s three-part gate.

### Budget, clip, ordering (verified)

- Exported-only staging: `if !exported[i] { continue; }` sits between the live-slot check and the `envc >= SPAWN_ENVP_MAX || n + 1 + v >= SPAWN_ARG_BYTES` clip — unmarked slots skip before competing, so bookkeeping binds can never exhaust the 8-entry budget.
- All-or-nothing preserved: `env_clipped = true; break;` → `run: envp exceeds the contract bounds (8 entries, 32 bytes each)` — legible, pre-`pm_open` (asserted ordering: clip refusal precedes `let Some(ep) = pm_open()`). A user CAN `export` 9+ vars — every `run` then refuses until `unset`; the refusal names the bound, no silent drop.
- `run` with zero exports ships `&envp[..0]` — `spawn_runv` admits `envp.len() ≤ 8` and the door's ARG-count check is `argc + envc` — envc=0 intact. argv staging unchanged (argc clip, `tok.len() >= SPAWN_ARG_BYTES`, `envbuf[envc][n] = b'='` construction puts `=` at position ≥1 always).
- Re-derived pins: all assert post-fix truth and pass on this tree (host suite green modulo the intentional r_rev_uart_rx_1 defect pin); census cells consistent (`census:SHELL`/`SHELL_k` = 16_987 live-verified, fn_body terminator census 51 live-verified, disjunct-admission census held at 17 — zero `||` disjuncts in the corrective).

## Findings

### R-SER1-1 (minor) — `run`'s name + argv tokens still reach the pack probe ungated

`cmd_run` gates `name` on emptiness + `SPAWN_MAX_NAME_BYTES` only, and argv tokens on `argc < SPAWN_ARGV_MAX`/`tok.len() < SPAWN_ARG_BYTES` only — no `u19_val_wire` anywhere in the verb. A `$(cmd)` splice (fold covers `c <= b' '` only) delivers bytes outside `0x20..=0x7e` verbatim into the name word or an arg token: `run $(cat tmp:bin)` / `run prog $(od …)`. The token then crosses `pm_open` (epoch bound, door open) and dies inside `spawn_runv`'s client-side pack probe as generic `malformed` — the exact placement + legibility wart m-SE-1's second half named on envp ("refusal fires AFTER the epoch binds and reports generic malformed, not the typed refusal"). Fails closed — the probe precedes the first `ipc_call`, so no half-armed stage and the wire never carries the byte — but the corrective's own narrative ("the refusal lands in the declared class before any door opens") is false on the sibling leg, and the fix shape is right there: `u19_val_wire` on each token (and the name) before the clip, `run: bad byte`, pre-`pm_open`. Defect pin asserts the gated shape and FAILS on the current tree.

### n-SE-R1-1 (note) — bind-time gate over-covers unexported locals

The gate lives in `u19_assign`, so it binds ALL values — including vars that are never exported and never reach the wire. A purely-local use — `set x=$(cat tmp:bin)` or `read v` capturing a staged binary-ish row for a later `[ "$x" = … ]`/`case` compare — now refuses `bad byte` even though the bytes would never leave the shell. POSIX vars hold arbitrary bytes; no current consumer (`echo`/`test`/`case`/`$x` expansion) needs >0x7e, and the staged producers (`$( )` fold, wire-pad NUL strip) already lose most non-wire bytes upstream, so stored==wire-clean is the cheaper invariant to reason about. Accepted-hardening trade-off; recorded so a future "vars hold file bytes" feature knows the gate to lift or relocate (stage-time gating of exported slots only would preserve local semantics at the cost of the simpler invariant).

### n-SE-R1-2 (note) — bare `export`/`env`/`set` list doesn't distinguish the mark

`u19_list` prints every live slot `NAME=value` with no exported marker — bare `export` (POSIX: lists *exported* names, `export K` shapes) now prints the whole table identically to `env`/`set`, so a user can't observe which vars `run` will ship. Cosmetic — the mark is internal and correct; a `declare -x`-style listing or a mark column would close the observability gap. No wire effect.

## What verified clean (no findings)

- Gate order inside `u19_assign`: name shape → 24B name bound → 64B val bound → `u19_val_wire` → `u19_store` — the charset refusal precedes the store, verb-tagged (`<verb>: bad byte`), matching the script runner's class.
- `u19_store` fresh-mint clears the mark; reuse keeps it; free slots are always `exp=false` (unset's shift+tail-clear maintains the invariant) — no stale-mark mint.
- `for` under SCRIPT_RO: snapshot before first store; restore on normal end, `break`, run_list bail, table-full refuse, AND the new bad-byte refuse — every exit covered.
- Mark mutations unreachable under RO (all mutating heads refused at `script_ro_stage_ok`); restore's arm-only asymmetry is therefore exact.
- Staging order: exported filter before the clip; clip before `pm_open`; `=` at position ≥1 by construction (name ≥1 byte → `envbuf[envc][n]`).
- envc=0 ships empty envp; argv path byte-untouched; `spawn_runv`/`spawn_entry_pack`/decode untouched — zero ABI/wire drift.
- Re-derived pins in `r_rev_shell_envp_1.rs` re-aimed to post-fix truth (all four defect/note pins flipped cleanly); no weakened assertions — the needles got strictly more exact.
- `cmd_export` edges: `export =v`/`export "A B=C"` refuse at name-shape; `export K=` mints `K=` marked; table-full mint refuses `export: variable table full` without arming.
- No u19_store/u19_assign caller outside the enumerated set; no inbound envp→table decode anywhere in the shell.

## Pins

`kernel/tests/r01a-host/src/r_rev_shell_envp_r1_1.rs` binds: the complete write-path census (`u19_store(`=4, `u19_assign(`=20, enumerated callers); gate order + wire alphabet parity with `spawn_entry_pack`/`spawn_entry_decode`; the `for` pre-store gate shape; exported-only staging order + clip-before-pm_open; mark lifecycle (mint-clear / reuse-keep / unset-shift / snapshot-carry / restore-rearm); export-verb edge semantics; the RO containment invariant (every mark-mutating head Mutating); **defect pin R-SER1-1** asserting a `u19_val_wire` gate on cmd_run's tokens before pm_open (FAILS at current truth); note pins binding the n-SE-R1-1/n-SE-R1-2 documented shapes; report + MODS/ROWS/END/sidecar bookkeeping.
