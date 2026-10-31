# audit-shell-1 Corrective — a-shell-corr

Lane: `a-shell-corr` · branch `corr/shell-1` · cut from
`hoplite/parion-f1e092d0`. All eight findings of
`docs/audit-shell-1.md` (`F-SHELL-1-1..8`, verdict 0c/3M/5m) are
discharged here. `kernel/src` untouched (read-only per lane rule);
the fixes live in `shell/` + `userland_rt/` (the D3 session helper
F-SHELL-1-2 requires). Zero wire-shape changes — `shared/` is
byte-identical (`tools/check-abi-freeze.sh` PASS); zero new mints;
R-U-3/R-U-4 intact (no new verbs, no new D3 ops, no persisted state).

## Dispositions

| finding | verdict | what landed |
| --- | --- | --- |
| F-SHELL-1-1 (major) | **FIXED** | `con_read_line` refuses over-cap typed input: the printable arm stops storing at `len == buf.len()` and arms `over` while erasing the refused byte's provider echo (`\x08 \x08` — the console echoes rx before the caller sees it, so the refusal must erase what the dispatcher never accepted); Enter with `over` armed prints `line too long` and returns `usize::MAX` instead of minting a silent truncated prefix. Backspace disarms on any successful erase. All four callers (REPL, confirm gate, ed cmd REPL, ed input) treat `usize::MAX` as "reprint prompt / continue" — nothing is dispatched. Invariant closed: every dispatched line is complete and ≤ `LINE_CAP`. |
| F-SHELL-1-2 (major) | **FIXED** | Run-held provider sessions. `userland_rt` gains an ep→provider note table (`d3_epoch_note`/`d3_epoch_forget`, fed at both HELLO ACK sites — `fs_open` + `vfs_bind` — and forgotten on release/failed-HELLO) plus a counted provider-hold (`d3_hold_provider`/`d3_unhold_provider`, `D3_HELD_MAX = SOURCE_DEPTH_MAX`). `u26_run_file` holds its provider across the scan; both `D3_OP_CLOSE` call sites (`vfs_bye`, `vfs_release`) consult `d3_ep_provider_held` — a close targeting a held provider is suppressed and counted instead of tearing down the run's live session; `u26_dispatch_row` drains the counter after dispatch and refuses `<rowverb>: session busy` typed (the row's own verb, not the run's). Untracked ep during an armed hold fails closed (held). Nested same-provider `source` runs stack holds correctly — the inner run's own release is suppressed-and-marked (the session is tid-shared, so the outer session must survive; the `session busy` row is the honest evidence). |
| F-SHELL-1-3 (minor) | **FIXED** | Provider-boundary sanitize. `u26_run_file`'s byte scan now rejects any byte outside `0x20..=0x7e` (tab/CR/LF-as-terminators aside): the row drains to its terminator and is typed-refused `<verb>: bad byte` — a literal 0x01–0x04 in a sourced file can never reach `dispatch_line`'s scan, never mints a pipe split, never mints glob suppression. `u27_glob` additionally refuses `bad name` when a provider-supplied dir-entry name carries a non-printable (closing the glob-suppression side channel). The `$(...)` substitution-output hole was already closed (`u19_expand`'s normalize folds every `c <= b' '` to whitespace). Console path unchanged — `con_read_line` never produced those bytes. |
| F-SHELL-1-4 (minor) | **FIXED** | `u17_cut_fields` parses `-f` indices with a checked fold (`checked_mul(10).and_then(checked_add)`): a >20-digit index is usage-refused typed (`usage: cut -d <c> -f <n[,m..]> <name>`), never wraps to a wrong field. |
| F-SHELL-1-5 (minor) | **FIXED** | `pm_budget`'s row compositions run through `push_str_lim`/`push_dec_lim` — saturating writes, no panic-bound path remains; an over-long provider field clips and the buffer carries the `+trunc` marker. The `buf[42]` store asymmetry is resolved: `got_total > staged` now surfaces `  +N more` (computed from the dropped row count). Buffers were sized worst-case by construction (160/96) — the bounded writes are belt, the clip markers are the documented outcome. |
| F-SHELL-1-6 (minor) | **FIXED** | Unified on `fs_copy`'s posture — every `fs_write_all`-loop verb that mints/truncates a destination deletes the partial on mid-write ERR: `cmd_write`, `cmd_echo` (`>` arm + fresh `>>` mint arm, both gated on a `minted` flag), `cmd_sed` (both write legs), `ed_write` (both legs), `u28_history_to_file`, `cmd_mv`, `rmdir` were already covered or gained it. `cmd_append` is the documented exception: a mid-append partial is genuinely appended data (SEEK_END landed before the failure), nothing was minted — the partial stays, named in the code comment. |
| F-SHELL-1-7 (major) | **FIXED** | `u26_run_file`'s rc scan shares the F-1 posture: a row past `RC_LINE_MAX` (`= LINE_CAP`) is typed-refused `<verb>: line too long` on the console via `u26_refuse` (never a silent prefix mint), and the `RC_MAX_LINES` bound prints `<verb>: line cap` on the console — the journal-only `rc: line cap` arm is dead. Both arms error-count the run (`errs += 1`). **ST6-0 posture (v2):** the row-count cap refusal is *run-level bookkeeping*, not a dispatched row's verdict — it emits via `con_write(verb)` + `con_line(": line cap")` deliberately WITHOUT `fail()`, so the run's last-row `$?` stays clean (`ST6-0` in the TCG chain pins this: `source: line cap` + `source_err=1` + `ST6-0`). The `line too long` arm (a real dispatched-row verdict) keeps `fail()`. |
| F-SHELL-1-8 (minor) | **FIXED** | One posture: non-UTF8 verb args are usage-refused typed once in `dispatch` (`non-utf8 input dropped`) right after the name check — before the cmd journal — so every verb sees the same typed refusal (no silent blank operand, no bare-verb wrong effect). |

## Host pins

`kernel/tests/r01a-host/src/r_shell_corr.rs` mounted at lib.rs END
(10 tests): per-fixing code-verbatim anchors (F-1 arm shapes incl.
the `usize::MAX` verdict + echo-erase, F-2's urt consts/statics/fn
sigs + fail-closed tail + the single `D3_OP_CLOSE` census in
`vfs_release` + unhold-before-release ordering, F-3's `badbyte`/
`skip_lf`/`bad byte` needles + `BadName`/`bad name` + the unchanged
sentinel-mint census, F-4's checked-fold needle + the no-unchecked
negative + a host-side Option-fold reproducer proving
`18446744073709551615` → `Some(MAX)` and `...616` → `None`, F-5's
buffer/`push_*_lim`/`+trunc`/`+N more` needles + the
worst-case-fit asserts, F-6's per-verb delete census with the
`cmd_append` exception asserted absent, F-7's `u26_refuse` ×2 +
journal-arm dead negative, F-8's name+arg twin refuse needles +
count ≥ 2), an F-1 host reproducer driving the new arm to
`usize::MAX`, and the ledger-END + sidecar-fields cell.

## Re-aims (equal-or-greater, `// Re-aim (a-shell-corr):` markers)

- `r_s_audit2.rs` — every filed-finding pin re-aimed at post-fix
  truth: F-1 shape needles + reproducer (the fix needles in, the
  stale negative out, the finding marked CLOSED in doc), F-2 +5
  hold/busy needles, F-3 +6 badbyte/BadName needles, F-4 checked-fold
  + Option reproducer, F-5 160/96/`_lim`/`+trunc`/`got_total` +
  flipped-fit asserts + raw-region `!push_str` negative, F-6 +3
  minted/delete needles, F-7 `u26_refuse` ×2 + dead-journal negative,
  F-8 early arg-refuse needle.
- `r_u26.rs` — `u26_bound_refusal_arms` re-aimed (`u26_refuse` cap +
  `bad byte`/`line too long` arm needles, doc refresh);
  `u26_quit_family_split` order list re-aimed to the `ran` verdict
  shape (`letran=dispatch_line(con,line);` → `ifran{` →
  `returntrue;}` → `ifstartup{` — same ordering contract); the
  header doc names the cap arm console-visible.
- `r_u20.rs` — `u20_con_read_line_extracted` CR/LF-arm needle
  re-aimed to the `if over` refuse shape (equal-or-greater — the
  old `return len` tail is pinned inside the guarded arm).
- `r_llm_rev1.rs` — `f_rev_1_1_inner_dispatch_and_capture_shape`
  dispatch needle re-aimed to `letran=dispatch_line(con,line);`.
- Lib.rs-END fallout (the new `pub mod r_shell_corr;` is last):
  15 `SUCCESSORS`/`LAST_OK` unions +1 admit `pub mod r_shell_corr;`
  (r_u22 20→21, r_lo_rev1 31→32, r_plat_rev1 25→26,
  r_urt_r1_corr 32→33, r_urt_rev1 34→35, r_u23 15→16, r_g17 19→20,
  r_pci_rev1 29→30, r_plat_wire2 17→18, r_plat_wire2_rev 16→17,
  r_plat_wire_r1_corr 21→22, r_pci_rev1_corr 26→27,
  r_iommu_r1_corr 38→39, r_plat_wire_rev1 22→23, r_llm_audit1
  LAST_OK 15→16); last-mod disjunctions +`r_shell_corr` in r_u22,
  r_u24, r_u25, r_u27, r_u28, r_u26, r_g18, r_g18_rev1,
  r_g18_r1_corr, r_g19 (strict → whitelist), r_llm_corr1,
  r_llm_rev1, r_llm_r1_corr, r_llm_r1_rev, r_llm_r2_corr;
  `r_plat_wire2_rev`'s nine-file size table +1 each
  (39/32/30/27/26/23/33/35/22) + the a-shell-corr membership
  assert; the mirror tables in r_g18_r1_corr, r_g19, r_llm_corr1,
  r_llm_r1_rev, r_llm_r2_corr re-aimed to the same nine values.
- Merged-truth LoC cells: `r_urt_audit1` TOOLCALL 2665→2675,
  URT_LIB 682→860, SHELL 9772→10013; `r_g18_r1_corr` +
  `r_llm_audit1` census cells re-derived to the same counts (incl.
  the cross-file cell needles).

## Adjacent fallout: shell.elf stage-span (init/)

The corrective's typed-refusal surface grew shell.elf's real
staging demand 65 → 69 (64 PT_LOAD pages + 4 stack + 1 DDENV —
verified live by the loader's own preflight: `[loader] staging
demand 69 exceeds declared span 1340..1405; denied`). The
declared window follows real demand per the documented
convention (the spec comment narrates the same move at U.8,
a-urt-corr, U.20): `stage_span` extended `1340..1405 →
1340..1409` inside the same surveyed-free band — above the
transient test-echo rodata window (1300..1339), below the llm
idx-1 floor (1500), base unchanged (every `base:1340` cell is
untouched). Re-aims (`// Re-aim (a-shell-corr):`):
`SHELL_STAGE_LIMIT` mirror in `u5_spawn.rs` 1405→1409 plus its
prose; the spec-cell needles in `r_urt_r1_corr`, `r_urt_rev1`,
`r_urt_corr`, `r_u22`, `r36_2`, `r29_5` to `limit:1409`; the
occupancy cells in `r28_1`/`r29_5` to `(1340,1409)`; the
chain-doc token set in `r_urt_r1_corr` extended with
`1340..1409`. `init` crate `cargo check` clean (warnings
pre-existing).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` —
  verbatim tail in `kernel/logs/solo-integration/a-shell-corr.cmd.txt`.
- `tools/check-abi-freeze.sh` — **PASS** (frozen surface identical —
  zero wire change by construction).
- `cargo check` clean: `veridian-kernel` (default +
  `--features pci-program`), `shell`, `veridian-shared`,
  `userland_rt`.
- TCG evidence: `tools/run-u26-tcg.sh` (the shell lane's script —
  the rc source/line-cap legs are console-minted and ride the new
  `u26_refuse` console path verbatim) — legs + tails in the sidecar.

Verdict: **findings-closed** — 0c/2M/6m/8n → all eight FIXED on the
sanctioned shapes; no wire change, no new mints.
