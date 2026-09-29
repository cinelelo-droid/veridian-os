# A-D1-1-MERGE — manifest/doc-hash rebake at the w2-sharedframe merged tip

Merge-ordering record, not a new ABI decision. The
`w2-sharedframe-d1` chain (feat + rev + corr) merged onto
`wave1/integration` on top of the sregs chain; the A-D1-1
amendment (`docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md`,
§13 row `a-d1-1`) already names the row-81..83 surface. This marker
only names the residual census/manifest drift the gated regen
requires be named: the `arms`/`members` counters inside
`kernel/src/syscall/mod.rs`'s manifest section (78 → 81 arms,
81 → 84 members) and the §2 doc-hash row of
`docs/ring0/ABI-FREEZE-1.0.md`, whose §2 census prose was re-derived
at the merged tip.

## Surface touched

- `kernel/src/syscall/mod.rs` — arm census rows only:
  `arms` 78 → 81, `members` 81 → 84 (the three
  `SYS_SHAREDFRAME_DERIVE`/`SYS_SHAREDFRAME_MAP`/`SYS_SHAREDFRAME_UNMAP`
  arms adjoined in previously `_`-arm space; `match-sites` unchanged).
- `ABI-FREEZE-1.0.md` (docs/ring0/) §2 — census text and its doc-hash
  manifest row (implemented-row enumeration + arm-pattern member
  count now read the merged truth). No const, arm, body, or
  reserved-row surface drifts beyond the A-D1-1-recorded rows
  81–83.
