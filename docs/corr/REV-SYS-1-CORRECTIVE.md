# REV-SYS-1 Corrective — sys-rev-1 findings discharge

Lane: `sys-r1-corr` · branch `corr/sys-r1-1` · cut from `hoplite/parion-f1e092d0`
tip `0d03d14f`. Both findings of `docs/reviews/REV-SYS-1.md` (verdict REVISE
0c/0M/0m/2n) are report-shape — the review found zero code defects, so this lane
touches only docs, ledger cells, and host pins. `kernel/src` untouched.

Committed history is immutable: `652b3163`'s subject keeps its "+7 r_sys_corr1"
claim as history — the subject stands as history while every restated field
(the sidecar PINS field + GATES tail, the `| a-sys-corr |` ledger row, the
report's pins/suite cells) carries the true count.

## Dispositions

| finding | verdict | stale cell | restated cell | what landed |
| --- | --- | --- | --- | --- |
| F-SYS-REV-1-1 (note) | **FIXED** | "+7 `r_sys_corr1`" + "up from 3674" | `+8` pins / `3671` base | `r_sys_corr1.rs` carries 8 `#[test]` fns (`f_sys_1_1`..`f_sys_1_5` + `stale_audit_pins_re_aimed` + `corrective_report_present` + `ledger_row_at_end_and_sidecar_fields`); the merge's live count 3679 = 3671 + 8 reconciles (static `#[test]` 3427→3435 on the merge). Restated where restatable: `a-sys-corr.cmd.txt` PINS field `+7 → +8`, GATES tail `3674 → 3671` + `+7 → +8`, `| a-sys-corr |` row `(+7 → +8 at lib.rs END)`, `A-SYS-1-CORRECTIVE.md` pins cell now reads `+8` and the gates cell carries `3679 = 3671 base + 8`. Disposition on the third "+7" claim: the `652b3163` subject stands as committed history — immutable — while the restated fields carry truth. |
| F-SYS-REV-1-2 (note) | **FIXED** | `~:2112` (report) / `:2160` (ledger) | `:2174` both cells | Re-derived mechanically: `kernel/src/syscall/mod.rs` :2174 sits `let new_rights = CapRights::from_bits(frame.r10 as u32);` (SYS_CNODE_MINT arm); :2112 is `let len = frame.rsi as usize` (the `as usize` row's own entry — the report's self-collision is discharged by the fix, :2112 now appears in exactly one census row); :2160 is a stray `}` line. `A-SYS-1-CORRECTIVE.md` :36 `~:2112 → :2174`; `| a-sys-corr |` row `:2160 → :2174`. |

## Pins

+4 `r_sys_r1_corr` at lib.rs END: count cells restated (+8/3671 across sidecar,
ledger row, report + the 8-test counter-evidence), CapRights anchor line-exact
at :2174 with `:2112` confined to the `as usize` row and `:2160` absent from the
ledger row, corrective report present with the subject-stands-as-history
disposition, ledger-row-END + sidecar fields.

No re-aim was needed: no predecessor pin asserts the stale cells —
`r_sys_rev1`'s findings-anchor pin (`rev1_report_shape_and_findings_anchors`)
already asserts the 8-test census and the `CapRights::from_bits` site shape, and
`r_sys_corr1`/`r_sys_rev1` pin only sidecar field names and ledger row
positions, never the stale values.

## Gates (recorded verbatim in `kernel/logs/solo-integration/sys-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS (docs + pins only; `shared/src/syscall_abi.rs` byte-identical).

## Recount

Zero `kernel/src` delta — mechanical recount at this lane's tree reproduces
the carried totals exactly: 248 files / 144,751 LoC / 559 lexical unsafe /
133 `asm!`. (The merge-boundary 144,330/558 figures the review verified were
renumbered post-a-ipc-corr by `0d03d14f` — merge-chronology renumbering, the
doc tails + recount pin constants already carry 144,751/559.) No recount
waterfall was needed.
