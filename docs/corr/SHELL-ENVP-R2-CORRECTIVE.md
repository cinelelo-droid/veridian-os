# SHELL-ENVP-R2-CORRECTIVE — `corr/shell-envp-r2`

Corrective for `docs/audits/REV-SHELL-ENVP-R1-1.md` (`rev/shell-envp-r1-1`,
verdict REVISE — 0c/0M/1m/2n), closing the surviving minor and triaging
both notes. Production scope: `shell/src/main.rs` only (+20 LoC). Zero
wire/ABI drift — `shared/src/spawn_contract.rs`,
`libveridian/src/syscalls.rs`, and `pm` are untouched.

## R-SER1-1 (minor) — `run` name + argv reached the pack probe ungated — CLOSED

The defect: `cmd_run` gated `name` on emptiness + `SPAWN_MAX_NAME_BYTES`
and argv tokens on `argc < SPAWN_ARGV_MAX` / `tok.len() <
SPAWN_ARG_BYTES` only. A `$(cmd)` splice (fold covers `c <= b' '` only)
could deliver bytes outside `0x20..=0x7e` verbatim into the name word or
an arg token; the token crossed `pm_open` (epoch bound, door open) and
died inside `spawn_runv`'s client-side pack probe as generic
`malformed` — the placement + legibility wart m-SE-1 closed on envp,
verbatim on the sibling leg.

### The fix (the review's own shape)

`u19_val_wire` — the shared alphabet predicate the m-SE-1 bind gate
uses — now runs on the program name and on every argv token inside
`cmd_run`, refusing `run: bad byte`:

```rust
// corr/shell-envp-r2 (R-SER1-1): the name and every argv token
// gate the wire alphabet BEFORE the bounds clip and BEFORE
// pm_open — ...
if !u19_val_wire(name.as_bytes()) {
    refuse_line(con, "run: bad byte");
    return;
}
if name.is_empty() || name.len() > sc::SPAWN_MAX_NAME_BYTES { ... }
...
for tok in tail.split(' ').filter(|t| !t.is_empty()) {
    if !u19_val_wire(tok.as_bytes()) {
        refuse_line(con, "run: bad byte");
        return;
    }
    if argc >= sc::SPAWN_ARGV_MAX || tok.len() >= sc::SPAWN_ARG_BYTES {
        clipped = true;
        break;
    }
    ...
}
```

Placement is per the review prescription: the charset check precedes
the bounds clip on each leg, so a token that is both over-long and
non-wire reports the byte class (the honest defect) rather than the
bound. Every `run:` refusal — wire, name bound, argv clip, envp clip —
now precedes `let Some(ep) = pm_open()`; the refusal lands in the
declared class before any door opens, which is exactly the narrative
m-SE-1 established on envp. envp needed no parallel gate: every envp
byte is already gated at bind (m-SE-1), so the staging leg keeps its
bounds-only refusal surface. Fail-closed is preserved on the wire too
— the pack probe stays as the belt behind the suspenders, it is simply
unreachable from the shell now.

## n-SE-R1-1 (note) — bind gate over-covers unexported locals — ACCEPTED (documented)

The gate lives in `u19_assign`, so it binds ALL values — including
locals that never reach the wire (`set x=$(cat tmp:bin)` for a later
`[ "$x" = … ]` compare now refuses `bad byte`). This stays **bind-wide
on purpose**, and this corrective is the right place to say why:

1. **One invariant, one funnel.** `stored == wire-clean` means every
   downstream consumer — the `run` envp stager, `echo`, `test`, `case`,
   `$x` expansion — reads bytes that are already in the alphabet. A
   gate conditioned on the export mark would need either (a) a
   re-check at every mutation of the mark (`export K` on an already-
   bound slot would have to validate stored bytes — a refusal-after-
   bind asymmetry, the same legibility wart class this lane closed) or
   (b) a staging-time gate that lands a refusal *after* envp staging
   begins — the R-SER1-1 shape all over again.
2. **No consumer needs the wider alphabet.** The staged producers
   (`$( )` fold, wire-pad NUL strip) already lose most non-wire bytes
   upstream, so a truly-arbitrary-bytes var would be a leaky
   abstraction regardless; POSIX "vars hold arbitrary bytes" is a
   feature this shell has not promised.
3. **The lift is a one-line scope change** if a future "vars hold file
   bytes" lane wants it: relocate `u19_val_wire` out of `u19_assign`
   onto the export/staging path — with the re-check-at-mark-arm cost
   recorded here as the known trade-off.

The review's own wording stands: accepted-hardening trade-off, recorded
so a future feature knows which gate to lift.

## n-SE-R1-2 (note) — bare `export`/`env`/`set` showed no mark — DISPOSED

`u19_list` now reads `SHELL_VAR_EXPORTED` and prints a `* ` mark column
on exported rows; unmarked rows print `NAME=value` unchanged (no format
change for the common case). A bare `export`, `env`, or `set` listing
now shows which vars `run` will ship — the observability gap is closed
with a five-line change. No wire effect; the mark semantics are
untouched (`export` still the only armer, mint still unmarked).

## Re-aims (marked `Re-aim (shell-envp-r2)`)

- `r_rev_shell_envp_r1_1.rs`: the R-SER1-1 defect pin now asserts the
  landed shape and PASSES (doc comment re-derived to post-fix truth);
  `note_bare_list_shows_no_mark` re-derived →
  `note_bare_list_shows_mark` (u19_list reads the arena + emits `* `);
  module doc carries the disposition note.
- `lib.rs`: `census:SHELL` 16,987 → 17,007 and `census:SHELL_k`
  16_987 → 17_007 (+20: gate ×2 legs, list mark, comments).
- SHELL LoC literals re-derived to 17007/17_007 in `r_urt_audit1`,
  `r_audit_door1`, `r_audit_door2`, `r_audit_merge4` (×3 incl. the
  live-recount assert), `r_g18_r1_corr`, `r_shell_r3_rev1`,
  `r_shell_r3c_rev1`, `r_shell_r3cc_rev1`, `r_shell_ro_gate_rev1`,
  `r_u29`, `r_u31`, `r_u32` — 13 sites.
- `r_audit_merge4` central-table user census 80 → 81 (this pin file
  reads `current_value`).
- `r_evid1` fn_body terminator census 53 → 54 (this pin file's
  `fn_body` names the terminator).
- Zero `||` disjuncts added (census held at 17); zero new central-table
  keys (the existing `census:SHELL`/`SHELL_k` cells were re-derived in
  place, per the succ-table merge convention).
- `successor_admits` MODS/ROWS sorted inserts (`"r_shell_envp_r2"`,
  `"| shell-envp-r2 |"`) plus the END decl block.

## Pins added (`r_shell_envp_r2`, declared once at lib.rs END)

- `run_name_gated_pre_bound_pre_door` — name wire gate before the
  member bound, before `pm_open`.
- `run_argv_tokens_gated_pre_clip` — per-token wire gate inside the
  split loop before the clip arm; exactly two `run: bad byte` sites.
- `run_refusals_all_pre_door` — wire/bound/argv-clip/envp-clip refusals
  all precede the single `pm_open` crossing.
- `list_shows_export_mark_column` — the `* ` mark column in u19_list.
- `bind_gate_stays_bind_wide` — n-SE-R1-1 scope pin (unconditional in
  `u19_assign`, never export-conditional).
- `envp_staging_and_wire_unchanged` — exported-only staging order and
  the 0x20..=0x7e predicate verbatim.
- `census_cells_at_post_fix_truth` — live LoC recount == central cells.
- `reaims_at_post_fix_truth`, `report_present`, `lane_bookkeeping` —
  10 tests.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + virtio + bringup-self-tests + iommu-program) plus `veridian-shared`, `shell`, `userland_rt`, `assistant`, `init`, `registry`, `bootcheck`
- crate tests: `veridian-vfs-core`, `microtensor-core`, `microtensor-kv-cache`
- verbatim tails in `kernel/logs/solo-integration/shell-envp-r2.cmd.txt`
