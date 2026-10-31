# REV-SHELL-ENVP-R2-1 — `rev/shell-envp-r2-1`

Hostile review of merged `corr/shell-envp-r2` (squash `3933290e`,
merge `8b1c1da4` = tip of `hoplite/parion-f1e092d0` at review time),
read-only on production files. The corrective closed R-SER1-1 (the
`run` verb's name + argv reaching `spawn_runv`'s pack probe ungated)
and disposed n-SE-R1-2 (`* ` mark column in `u19_list`); n-SE-R1-1 was
documented accepted-hardening.

**Verdict: SOUND — 0c/0M/0m/3n.** The gate covers every byte class that
can reach `spawn_runv`, the ordering claim (gate → clip → `pm_open`)
verified exact in the source, every compose path funnels through the
single gated verb, and the envp leg's "already gated at bind" premise
re-verified writer-by-writer. Three honest notes, none blocking.

## R-SER1-1 — verified CLOSED at mechanism level

**Coverage is total.** `spawn_runv` has exactly one call site
(`cmd_run`, shell/src/main.rs:644). Every composer that can produce a
`run` line — typed input, `;`/`&&`/`||` chain segments, `eval`,
`source`d/rc rows, `xargs`-reheaded lines, `$( )` inner text, `case`
arm lists, `for`/`while`/`if` bodies, `[[tool:script|…]]` rows, trap
deliveries — funnels through `dispatch` → `"run" => cmd_run`. No
`alias` verb exists. A byte that bypasses `cmd_run` cannot reach the
pack probe at all; the gate sits at the single point of convergence.

**Ordering is exact.** `u19_val_wire(name.as_bytes())` precedes the
`name.len() > SPAWN_MAX_NAME_BYTES` member bound; the per-token
`u19_val_wire(tok.as_bytes())` precedes the
`argc >= SPAWN_ARGV_MAX || tok.len() >= SPAWN_ARG_BYTES` clip arm; the
argv clip, envp clip, and both wire refusals all precede the single
`pm_open()`. A token that is both over-bound and non-wire reports
`bad byte` (the honest defect), matching the review prescription.

**Every token reaching the pack probe is gated:**

- `name` — gated (and duplicated into `argv[0]`, which the pack probe
  would also have caught pre-fix — the doc's "died inside the pack
  probe" narrative is accurate for the name leg too, since `argv[0]`
  carried it).
- `argv[i]` — gated inside the split loop, pre-clip.
- The `run name -- args` split — `--` is a plain token; gated like the
  rest.
- Quoted args — the scanner stores quoted `*`/`?`/`[` as sentinels
  0x02–0x04 and `u27_glob`'s literal passthrough de-marks EVERY emitted
  byte (`u27_lit` on each byte of non-globbing tokens), so `run 'a*b'`
  reaches the verb de-marked as the legal wire byte `*` and passes —
  no quoted-meta regression.
- `$( )` splices — the capture fold maps `c <= b' '` to a space, so
  bytes ≤0x20 can never land in a token; bytes 0x7f and ≥0x80 (and
  valid multi-byte UTF-8) splice verbatim and hit the gate.
- Tab-embedded tokens — `\t` can't be typed (console discipline) but
  arrives via `source`d rows; `split(' ')` doesn't break on it, so the
  tab lands inside a name/token and the gate refuses it.
- `envp` — every `SHELL_VAR` value byte is gated at bind: the complete
  `u19_store(` census is 4 sites (fn def + `u19_assign` interior +
  the `for` var + `u19_var_restore`); `u19_assign` gates
  `u19_val_wire(val)` before the store; the `for`-var bypass carries
  its own pre-store `u19_val_wire` on post-expansion/post-glob bytes;
  `u19_var_restore` only re-stores previously-gated bytes;
  `u19_mark_exported`/`u19_unset` write no value bytes. Names are
  constrained to `[A-Za-z_][A-Za-z0-9_]*` by `u19_name_shape` (a strict
  wire subset) everywhere they can be minted — `u23_for_parse` checks
  the shape too, so no bad-byte name can sit in the table.
- `$N`/`$@`/`$*` positional splices and `$NAME` expansions re-enter
  the line text — anything they deliver lands in a gated token.

**Refusal class is right.** `run: bad byte` is the same
`<verb>: bad byte` family m-SE-1 established on the bind gate
(`set:`/`export:`/`assign:`/`read:`/`for:`/`let:`/`getopts:`), rendered
identically via `refuse_line`. The pack probe stays in place as the
belt: its refusals are now unreachable from the shell (each arm is
dominated by an earlier shell check — verified arm-by-arm), so it can
only fire for a caller that skipped the verb entirely.

## n-SE-R1-2 — disposition verified correct

`u19_list` reads `SHELL_VAR_EXPORTED` slot-aligned with names/vals and
emits `* ` ahead of `NAME=value` on exported rows only; unmarked rows
print unchanged. Mark lifecycle verified end-to-end: `export K=V`
assign-then-marks (mark never arms a refused bind), `export K`
arm-or-mints, fresh mint clears `exp[i]`, slot reuse keeps it (POSIX
export-persistence), `u19_unset` shifts `exp[]` in lockstep with the
name/val arrays, `u19_var_restore` re-arms only when the snapshot
carried the mark. `shift`/`set --` operate on the positional frame,
not this table. The mark column is accurate on exactly the rows
`run` will ship.

## Re-aims + census verified at post-fix truth

- SHELL LoC live recount = **17,007** — `census:SHELL` `(SHELL, 17007)`
  and `census:SHELL_k` `17_007` central cells agree; the +20 delta
  matches the diff (10 LoC gate + 4 LoC mark + comments).
- `r_rev_shell_envp_r1_1` defect pin re-derived to assert the landed
  gated shape (passes); the n-SE-R1-2 note pin re-derived to the
  disposed `* `-mark shape; `Re-aim (shell-envp-r2)` markers present.
- 13 satellite SHELL-LoC sites re-derived; `r_audit_merge4` user
  census 80→81 on the corr branch (82 at the merged tip after
  door-3-l2's +1); `r_evid1` fn_body census carries the lane.
- MODS/ROWS admit `"r_shell_envp_r2"` / `"| shell-envp-r2 |"` at sorted
  position; `pub mod r_shell_envp_r2;` at lib.rs END; TRACK-U row
  closes the ledger; sidecar carries all required fields + gate tails.
- Zero `||`-joined historical disjuncts added — the
  `disjunct_admission_census_exact` = 17 pin still holds.
- Zero ABI/wire drift: `shared/`, `libveridian/`, `pm/` byte-untouched.

## Notes (non-blocking)

### n-SER2-1a — `run: bad byte` covers UTF-8-valid bytes only

`dispatch` refuses a non-UTF-8 arg for every verb as
`non-utf8 input dropped` (F-SHELL-1-8) BEFORE the verb match, so a
`$( )`-spliced lone continuation byte (0x80–0xBF) or other
invalid-UTF-8 byte never reaches `cmd_run` — it refuses earlier, with
a different class. The corrective's blanket claim ("a `$( )`-spliced
byte outside 0x20..=0x7e refuses the typed `run: bad byte`") is
precise only for 0x7f and valid multi-byte UTF-8 sequences. No hole:
still pre-door, still typed — the earlier refusal is strictly
stronger. Documentation imprecision, not a defect.

### n-SER2-1b — door-side name charset is stricter than the gate

The gate admits the full wire alphabet (0x20–0x7E) for `name`, but the
door's `decode_name` accepts only `[A-Za-z0-9_-]`. Wire-legal names
like `run a.b` still cross `pm_open` and die at the door's name decode
as generic `malformed` — the same placement/legibility wart class on a
sub-range of the alphabet. Pre-existing asymmetry (the review's
prescription was the wire alphabet verbatim and the door-side decode
predates it); fails closed either way. A future tightening would gate
the name on the door's charset — recorded for whoever wants it.

### n-SER2-1c — `* ` marks enter `$(env)`/`$(set)` captures

`u19_list` is shared by `env`/bare `set`/bare `export`, so captured
listings now always carry a bare `*` token per exported row; spliced
into a `tmp:`-prefixed token position, a captured `*` mints an
unquoted glob meta. `*` was already reachable via stored values
(`export A=*`), so this adds no new capability class — the mark makes
it *guaranteed* rather than merely possible. Cosmetic; worth a glance
if a future lane parses `env` output programmatically.

## Pins

`kernel/tests/r01a-host/src/r_rev_shell_envp_r2_1.rs` binds: the
gate-order chains (name pre-bound pre-door, token pre-clip, all-`run:`
refusals pre-`pm_open`, exactly two `run: bad byte` sites); the
sole-caller/no-bypass census (`spawn_runv(ep` once, `run` arm once, no
`alias` verb); the envp writer census (`u19_store(` = 4 sites, all
value-writers gated); the fold/gate mechanism chain; the refusal-class
family match; the n-SER2-1a/b boundary pins (non-UTF8 refused earlier
in `dispatch`; `decode_name` charset a strict subset); the mark-column
slot-alignment pins; post-fix-truth re-aim + live census recounts; and
report + lane bookkeeping. 12 tests.
