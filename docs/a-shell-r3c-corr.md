# a-shell-r3c-corr — corrective for `docs/shell-r3c-rev-1.md`'s filed finding

Lane: `corr/shell-r3c` cut from `rev/shell-r3c` @ `fa44a392`. Source
review: the adversarial verification of `a-shell-r3-corr` (`987a233f`),
verdict `findings-filed` **0c/1M/0m/0n**. ONE commit
`corr shell-r3c: ×1`. Verdict: **closures-confirmed** — 1/1 findings
closed, plus one same-class instance found and closed by the mandated
ordering sweep.

## Scope

The filed finding, R-SHELL-R3C-REV-1-1, in
`shared/src/assist_toolcall.rs` (+30 LoC, no other production byte
touched). The finding pin in
`kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs` flips to a closure pin
(`// Re-aim (a-shell-r3c-corr)`); prior-lane pins tripped by the fix
re-aimed equal-or-greater with the same marker. No frozen body-sha
drifted — `tools/check-abi-freeze.sh` PASS, no ABI §13 row.

## Closure — 1/1 (+1 sweep instance)

**R-SHELL-R3C-REV-1-1 (major, C2/C3 ordering) — closed**, on the
hoist-the-`$`-check option the finding preferred — applied at all three
skip legs:

- **(a) the stage-loop assign skip.** Inside `script_row_class`'s
  construct loop, the `run_assign_shape(&rest[..head_end])` skip now
  fails closed on `rest[..head_end].contains(&b'$')` BEFORE either exit
  — the `continue` re-head and the assign-only
  `None => break ScriptClass::ReadOnly`. Every probe-verified defect
  shape (`x=$(echo a rm tmp:v)`, `x=$v`, `x=${v}`,
  `x=1 y=$(echo a rm tmp:v)`, `x=$v echo`, and the same inside
  `if`/`while`/`case`/`&&` rest regions) now classes Mutating, matching
  what `u19_expand`'s verbatim splice hands `dispatch`'s leading-assign
  loop (main.rs:10924): the skipped word expands derived bytes into the
  word stream, `x=a` installs, and the re-headed `rm`/`echo`-arg verb
  runs — so the census can no longer call the pre-expansion shape
  ReadOnly.
- **(b) the xargs arm ordering.** The skipped-prefix `$` check moves
  above `inner_head.is_empty()`'s ReadOnly return —
  `stage_verb_rest`'s `(b"", b"")` on assign-only input makes the
  checked span the whole arg, so `xargs X=$v`, `xargs X=${v}`,
  `xargs X=1 Y=$v`, `xargs X=$(echo a rm tmp:v)` all fail closed. The
  check itself is unchanged — same span math, same posture as the
  head-`$` rule.
- **Sweep, mandated:** every early return in `script_stage_class` /
  `script_row_class` was re-audited for the ordering class — a return
  taken before a fail-closed check on bytes the walk skips.
  - `script_stage_class`: head-`$` → Mutating (:2694) is first; the
    head-class table, echo/history `tail_dollar_sourced`, `consume`,
    `history -c`, `trap` arms all return Mutating-or-recurse after it;
    the final ReadOnly fires only when every check is exhausted. Clean.
  - `script_row_class`: the `$(` arms return `Mutating`/`Hit(class)`
    verbatim; `>`/quoted-`>`/`[[tool:` returns are fail-closed; the
    `if`/`while`/`then`/`do`/`else` `None` exits fire only on an EMPTY
    rest (no skipped bytes to hide `$`); `stage.is_empty()` skips
    nothing. Clean — EXCEPT:
  - **`case`/`in`/`)`-arm metadata skips — same class, fixed here.**
    The `)`-arm walked past pattern metadata without consulting `$`:
    `case x in a$v) rm tmp:v;; esac` and `a$(echo ))`-style spans
    expand `)` boundaries and arm bodies the census never saw (the
    arm's `)` re-entry then dispatches them). Now `head` and the
    skipped `rest[..p]` span (and the no-`)` `rest` on the `None`
    exit) fail closed on `$`. Probe-verified: both shapes class
    Mutating.
- **Flips (equal-or-greater, pinned):** `x=$(cat tmp:f)`,
  `x=$((1+2))`, `x=$(echo a)`, `x=$(echo edit)`, `x=$((a;rm))`,
  `x=$(cat tmp:f); wc $x`, `count=$(ls tmp: | wc); wc $count` — the
  fail-closed hoist can't see inside the subst, so benign captures
  over-gate rather than under-gate (the finding's own posture; every
  flip landed in the asserting file's Mutating table with markers).
- **No over-gate on honest legs:** `x=1`, `xargs X=1`,
  `xargs X=1 echo ok`, `x=tmp:; ls $x`, `x=3; ls $x | head -1`,
  `case x`, `for f in $(ls tmp:); do ls $f; done` stay ReadOnly —
  the check fires only on skipped words carrying `$` (incl. the `$(`
  marker), never on bare assigns or substitution-free stages.
- **Re-entry census unchanged** — no dispatch/`dispatch_line`/
  `u36_trap_deliver` site was touched; the fix lives entirely inside
  the census (`script_*_class`), so 8/4/4 holds and no mint path was
  added or removed.
- **Run-side still immune** — `xargs`/assigns are in no run alphabet;
  `run_line_ok` refuses the defect shapes outright.
- **Reach bound unchanged** — `[[tool:script]]` only; `$(…)` output
  folds `c <= b' '` so word boundaries mint but 0x01 stage boundaries
  stay unreachable; Interactive heads still gated by the SCRIPT_CAP
  re-gate.

## Re-aims (equal-or-greater, `Re-aim (a-shell-r3c-corr)` markers)

- **Verdict flips** — moved from ReadOnly tables to Mutating tables
  with markers: `r_g22` (`count=$(ls tmp: | wc); wc $count`),
  `r_g22_r1_corr` (`x=$(cat tmp:f)`, `x=$(cat tmp:f); wc $x`),
  `r_g22_r1_corr_rev1` (`x=$(cat tmp:f)`, `x=$((1+2))`,
  `x=$((a;rm))`, `x=$(echo edit)`), `r_g22_r2_corr`,
  `r_g22_r2_corr_rev1` (`x=$((1+2))`, `x=$(cat tmp:f)`),
  `r_g22_r3_corr`, `r_g22_rev1` (`x=$(cat tmp:f); wc $x`). The refusal
  pins (`x=$(echo 1) cat tmp:f` et al. in `r_llm_r1_rev`/
  `r_llm_r2_corr`/`r_g22_r3_corr` `run_line_ok` lists) still refuse —
  the flip runs Mutating, never admit-direction.
- **Line cells** — `shared/src/assist_toolcall.rs` 3,126 → 3,156
  (+30): `r_urt_audit1` `(ASTOOL, 3156)` cell re-derived; consumers
  `r_u29`, `r_u31`, `r_llm_r2_corr`, `r_g18_r1_corr` textual needles
  + `assert_eq!(count(...), 3_156)` in `r_g18_r1_corr`,
  `r_llm_audit1`, `r_llm_r2_corr`; `r_shell_r3_rev1` and
  `r_shell_r3c_rev1` production-zero-drift tables. SHELL 14,224 and
  RUNTIME 3,122 unchanged.
- **Row admissions** — every last-row / rows-after-mine assert that
  admitted `| a-shell-r3-corr |` or `| shell-r3c-rev-1 |` now also
  admits `| a-shell-r3c-corr |` (111 files, `/* Re-aim
  (a-shell-r3c-corr) */` markers); `r_shell_r3_rev1`'s own_artifacts
  gained a dedicated `a-shell-r3c-corr` successor branch (its own
  markers), and `r_shell_r3c_rev1`'s own_artifacts resolves its row
  by prefix the same way. `| a-` FAMILIES-prefix asserts admit it
  unmodified.
- **Finding pin flipped** — `r_shell_r3c_rev1::f1_skipped_assign_
  dollar_rehead` is the closure pin: defect shapes assert Mutating
  (including the two `)`-arm sweep shapes), honest non-`$` legs stay
  ReadOnly, and the mechanism needles assert the NEW ordering —
  `rest[..head_end].contains(&b'$')` inside the assign-skip branch,
  `$` check preceding `inner_head.is_empty()` in the xargs arm.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — GREEN.
- `bash tools/check-abi-freeze.sh` — PASS (frozen surface identical).
- `cargo check -p veridian-kernel` / `-p veridian-shared` /
  `-p shell` — clean.

Verbatim tails in sidecar
`kernel/logs/solo-integration/shell-r3c-corr.cmd.txt`. TCG legs not
run — host-side corrective surface only.
