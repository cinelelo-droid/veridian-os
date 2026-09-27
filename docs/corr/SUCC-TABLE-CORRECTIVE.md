# SUCC-TABLE CORRECTIVE — F-AM2-2 (AUDIT-MERGE-2)

Lane: `succ-table-corr` — branch `corr/succ-table` — pin/tooling edits only,
zero production bytes moved.

## Finding

`docs/audits/AUDIT-MERGE-2.md` F-AM2-2: **62** re-aim disjuncts admit
historical literal values (45 size-tuple, 11 LAST_OK, 4 verb-size, 2
recount) — a regression to any old literal passes the pin forever. Same
class for the **94 needle alternates** unless both forms are live today.

## Corrective

### One centralized mechanism (`kernel/tests/r01a-host/src/lib.rs`)

| Export | Shape | Covers |
| --- | --- | --- |
| `pub const SUCCESSORS_SIZES: [usize; 9]` | `[95,88,86,83,82,79,89,91,78]` | the 45 size-tuple sites (usize form) |
| `pub const SUCCESSORS_SIZES_STR: [&str; 9]` | `["95","88","86","83","82","79","89","91","78"]` | the quoted size tables |
| `pub fn current_value(key)` | 26 keys | LAST_OK decl, sizes literals (marked/csv), census cells (SHELL/ASTOOL/TOOLCALL/SHELL_k), spawn band/span/limit literals, verb decls+flat lists+exec fallback, belt window/budget needles, help tail/census/cmp row, kernel/src recount |
| `pub fn expected_count(path)` | `assist_toolcall 3_643`, `toolcall 3_943` | per-file wc -l admissions |
| `pub fn expected_str_len(pin_file)` | 14-entry basename map | per-pin union `&str; N` checks |

Each of the 62 sites now asserts the CURRENT value via the mechanism —
e.g. `src.contains("crate::SUCCESSORS_SIZES")`, `llm.contains(
crate::current_value("last_ok:decl"))`, `ua.contains(crate::current_value(
"census:ASTOOL"))`. A historical literal can no longer satisfy a pin;
meta-pins that verified a pin file's literal table now verify adoption of
the mechanism (the literal text moved behind it).

Historical values are kept in the report tables below as documentation
only — never admitted.

### Needle-alternate classification (94)

Each `a || b` needle alternate was classified by whether BOTH forms are
legitimately live in the tree today:

- **Keep (both forms live)** — e.g. `foridxin0..crate::sched::scheduler::MAX_THREADS{`
  serial-flat vs spaced forms; `with_tcb_mut(idx` call sites.
- **Exact (one form dead)** — `covers_com1` dead (ioport_range_intersects_com1
  live at serial.rs:281); `.priority()` dead vs `configured_priority()`
  (syscall/mod.rs:1697); `192` budget literal dead vs
  `CLAIM_IOMEM_MINT_BUDGET as usize`; `cmp <a> <b>` dead vs
  `cmp [-s] <a> <b> - byte compare`; `tok != "--"` arm dead (the `--` arm
  landed — now a positive `tok == "--"` assert); `!*n>0` dead (the
  `*n>0` floor guard landed in emit_more_rows/emit_more_bytes);
  `Some(idx)` dead vs `holder = Some(tid)` (serial.rs:306);
  swapped FIRST/LAST operand order dead.

### Census

`r_audit_merge2.rs::disjunct_admission_census_exact` — the naive counter
(`Re-aim (` + `||` + `.contains(` per assert body, comments inclusive)
re-pinned to **17** — the sanctioned END-successor/ledger disjuncts:
p37_rev:540, r38_8:159, r40_67:79, r41_6:258, r_contrib4:238,
r_g22:853, r_g22_rev1:742+763, r_llm_audit1:2139, r_mm_corr1:443,
r_pdpt_corr:434, r_plat_wire2_rev:749, r_s_audit2:678,
r_shell_rev1:984, r_u21:590, r_u23:607, r_u34:352. Dead `||` arms in
`//` comments were also stripped; every removed `Re-aim (X)` marker was
salvaged as a trailing comment so `>=` marker censuses hold.

## Non-vacuity proof (throwaway worktree `/tmp/nv`, base 7880e4e3 + pin layer)

Six reverts of current values to historical literals, one per category;
every revert now FAILS pins — 60 failures total. (Reverts kept each array
self-consistent: decl size + member count together.)

| Category | Revert | Observed pin failures (msgs) |
| --- | --- | --- |
| size-tuple | `r_pci_rev1` `SUCCESSORS [&str; 86]`→85 + drop member | `r_pci_rev1.rs array size not re-derived to 86`, `SUCCESSORS size drifted off 86`, `array size not bumped to 86` |
| LAST_OK | `r_llm_audit1` `LAST_OK [&str; 69]`→68 + drop member | `r_fp_rev1`/union-size meta-pins fail (`re_aims_equal_or_greater`, `array size`) |
| verb-size | `U21_CONSUME [&[u8]; 21]`→20 + drop verb | `bound decl missing: constU21_CONSUME:[&[u8];21]`, `U21_CONSUME census drifted off the twelve-seat bound`, `shell/src/main.rs lost constU21_CONSUME:[&[u8];21]` |
| census cells | `r_urt_audit1` `(ASTOOL, 3643)`→`(ASTOOL, 3537)`, `(SHELL, 16616)`→`(SHELL, 16615)` | `census cells not re-derived ((ASTOOL, 3643) absent)`, `SHELL census cell not at this tree's real count`, `re-aim missing '(SHELL, 16616)'` |
| stage span | `init/src/loader.rs` `limit: 1434,`→1433 | `stage_span:SlotSpan{base:1340,limit:1434,} ... exactly once`, `shell stage span must be [1340,1434) exactly once`, `the shell stage window moved` |
| verb decl | `TOOL_VERBS [&str; 23]`→22 + drop `diff` | compile-level `assert_eq!` rejection (E0277 `[&str;22]==[&str;23]`) + `shared/src/assist_toolcall.rs LoC drift` |

Verdict: the pin layer is non-vacuous — no historical literal is admitted
anywhere outside the 17 sanctioned END-successor sites.

## Marker hygiene

All rewrites carry `/* Re-aim (succ-table) */` /
`/* Re-aim (succ-table): exact at merged truth via the central table */`
/`/* Re-aim (succ-table): mechanism check */`. Merge-time re-derivation is
marked `Re-aim (merge succ-table)` inside the merge commit only.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` —
  5658 passed, 0 failed.
- `bash tools/check-abi-freeze.sh` — PASS (no frozen-surface drift).
- `cargo check -p veridian-kernel` (merge-time set incl. shared/shell/
  userland_rt/assistant) — clean.
