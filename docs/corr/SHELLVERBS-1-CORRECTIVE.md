# SHELLVERBS-1 CORRECTIVE — shellverbs-r1-corr

Lane: `shellverbs-r1-corr` · branch `corr/shellverbs-1` (cut from `rev/shellverbs-1` @ `48a9015f`)
Closes: `docs/reviews/REVIEW-SHELLVERBS-1.md` — verdict REVISE, 0c/0M/2m/1n.
Scope: production edits in `shell/src/main.rs` and `shared/src/assist_toolcall.rs` only; zero frozen-wire bytes, zero `kernel/src` bytes, zero `d3_contract.rs` bytes.

## Verdicts

### F-SV1-1 (minor) — FIXED. `cmd_mktemp` X-run bound.

`shell/src/main.rs` — the defect: `xrun` counted a template's
trailing `X` run up to `VFS_NAME_CAP` (32) and
`base >> (4 * (xrun - 1 - k))` shifted up to 124 ≥ 64 — debug
panic / release masked-shift name degradation.

Construction: `MKTEMP_X_MAX: usize = (u64::BITS / 4) as usize`
(= 16, the u64 nibble width) is declared next to `MKTEMP_TRIES`,
and `cmd_mktemp` refuses before any shift:

- `xrun == 0` → `mktemp: bad template` (unchanged behavior for
  templates with no X run — the same refusal text, now enforced at
  the single refuse arm);
- `xrun > MKTEMP_X_MAX` → `mktemp: too many X`.

With `xrun ∈ [1,16]` and `k < xrun`, every shift amount is
`4·(xrun−1−k) ≤ 60 < 64` — proven by a host-side exhaustive check
in `r_shellverbs_r1_corr::f1_mktemp_xrun_bounded` over all
`(xrun, k)` pairs. No panic in debug, no degradation in release;
the `mktemp <17+X>` reach is now a clean typed refusal.

### F-SV1-2 (minor) — FIXED. `cmd_split` checked chunk arithmetic.

`shell/src/main.rs` — `(nl as u64 + per - 1) / per` overflowed for
`per > u64::MAX − (nl−1)` (`nl ≤ U40_MAX_LINES = 256`). Now:

```rust
(nl as u64).div_ceil(per)
```

`div_ceil` divides first — no intermediate sum exists, so the
add-overflow class is closed by construction on both profiles. The
`-l` operand still parses `u64 ≥ 1` (`Some(v) if v >= 1` — zero
refuses `split: bad line count`), and `chunks > U40_TMPFS_SLOTS`
refuses `split: too many chunks`: `split -l u64::MAX` on a ≥2-line
file now fails with that typed error instead of panicking (debug)
or printing `wrote 0 chunks` (release).

### F-SV1-3 (note) — FIXED. Consent derives from the single RO table.

`shared/src/assist_toolcall.rs` — `script_head_class`'s ReadOnly
class was the unlisted-head default: any head the table didn't
name (including mutating verbs and struct keywords) consented
`read-only`. Now it is a pure projection of `SCRIPT_RO_VERBS` —
the same table `script_ro_stage_ok` enforces:

```rust
if SCRIPT_RO_VERBS.iter().any(|v| v.as_bytes() == head) {
    ScriptClass::ReadOnly
} else {
    ScriptClass::Mutating
}
```

Verdicts that flipped ReadOnly → Mutating (all were dispatch-
refused before; the consent now says so): `sed` + the 11 u39/u40
read-side streams (`nl tac rev fold comm join paste fmt seq yes
uname`), the `[[tool:]]` tag verbs (`sysinfo search memsearch vars
mem lookup script`), `quit`, `exit`, the dead `hist` alias,
struct stage heads `for elif fi done esac`, and every unknown
head (`a`–`i` rows etc.).

The census legs that consume construct structure
(`if`/`while`/`then`/`do`/`else` re-heads, `case` WORD+`in`
consume, `in`/`)`-arm skips, the assign-only break, the `$`-head
Mutating rule) are untouched and fire before `head_class`.
`script_ro_stage_ok` — the actual security boundary — is
byte-for-byte unchanged and still membership-locked: nothing
executable gained or lost permission; the consent summary now
describes the gate exactly (verified by
`f3_consent_derives_from_table` + `f3_consent_gate_parity`, which
assert `head_class` ⇔ `script_ro_stage_ok` agreement for every
table member and a sweep of non-members).

## F-SV1-2 numeric-arg sweep — every site audited

Sweep of all numeric-arg verbs added by g25–g27/u37–u40/wave5 for
unchecked `+ - * <<` on parsed operands:

| Site | Numeric args | Shape | Verdict |
|---|---|---|---|
| `cmd_mktemp` | trailing-X run → `4·(xrun-1-k)` shift | was `>>124`-able | **FIXED** — `MKTEMP_X_MAX` + refuse arm |
| `cmd_split` | `-l` u64 → `(nl+per-1)/per` | add overflow | **FIXED** — `div_ceil` + `U40_TMPFS_SLOTS` cap |
| `cmd_fold` | `-w`/positional u64 | `Some(v) if (1..=FOLD_W_MAX).contains(&v)` | clean — clamped, `v as usize` safe |
| `cmd_fmt` | `-w`/positional u64 | `Ok(v) if (1..=FMT_W_MAX).contains(&v)` | clean — clamped |
| `cmd_seq` | min/inc/max i64 | `rem > u64::MAX as i128` cap + `cur.checked_add(inc)` + `U40_ROW_MAX` | clean — checked |
| `cmd_head`/`cmd_tail` | `-n` u64 | `let Ok(n) = num.parse::<u64>() else` + bound check | clean |
| `cmd_join` | `-1`/`-2` field idx | parsed u64 → `u17_nth_field` | clean |
| `cmd_sed` | range/step/stepper | `saturating_*` + `SED_MAX_LINES`/`SED_MAX_BYTES`/`SED_CMD_BLANK` | clean |
| `cmd_nl` | none (local `lines` counter) | `print_dec(lines as u64)` | clean |
| `cmd_cmp` | byte offsets | `CMP_MAX_BYTES` staging + `DIFF_SYNC_MAX` sync bound | clean |
| `cmd_diff` | row indices | `DIFF_MAX_LINES`/`DIFF_MAX_BYTES` + bounded sync walk | clean |
| `cmd_paste`/`cmd_comm`/`cmd_tac` | row indices | `U39_MAX_LINES` staged lens | clean — no numeric operand arithmetic |
| `cmd_cut` | `-f` index list | `CUT_FIELDS_MAX` + `checked_mul(10)` digit fold | clean |
| `cmd_uniq`/`cmd_sort`/`cmd_rev`/`cmd_tr`/`cmd_yes`/`cmd_uname`/`cmd_sysinfo`/`cmd_search`/`cmd_memsearch`/`cmd_vars`/`cmd_mem`/`cmd_lookup`/`cmd_expr` | — | no parsed numeric operand reaching raw arithmetic (staging caps only) | clean — nothing to check |

No other unchecked `+ - * <<` on a parsed operand exists in the
swept verb set; the two defects above were the only sites.

## Re-aims

All `Re-aim (shellverbs-r1-corr)` marked, equal-or-stronger:

- `r_shellverbs_rev1` — defect pins renamed to `closed_f1`/
  `closed_f2`/`closed_f3`, needles re-bound at the fixed shapes.
- Consent flips re-asserted at Mutating in: `r_u38` (sed),
  `r_u39` (6 verbs), `r_u40` (5 verbs), `r_g24`/`r_g25`/`r_g26`
  (vars/sysinfo/search), `r_g22` family (4 files), `r_g22_r1_corr`
  + `_rev1`, `r_g22_r3_corr`, `r_shell_r3cc_rev1` (case/for/esac
  shapes), `r_shell_ro_gate_rev1` (for-string consent).
- `a\nb\nc…` Lines fixtures re-aimed to nine `ls` rows
  (`r_g22`, `r_g22_rev1`) — unlisted heads now consent Mutating
  before the row bound fires.
- LoC census cells re-derived: SHELL `16616→16635`, ASTOOL/
  TOOLCALL `3643→3660` in `r_urt_audit1`, `r_g18_r1_corr`,
  `r_llm_audit1`, `r_llm_r2_corr`, `r_shell_r3_rev1`,
  `r_shell_r3c_rev1`, `r_shell_r3cc_rev1`, `r_shell_ro_gate_rev1`,
  `r_u29`, `r_u31`, `r_u32`, `r_u34` (two sloppy u40-era unions
  whose trailing terms sit inside line comments were corrected to
  real disjuncts).

## Deliverables

- Pin module `r_shellverbs_r1_corr` (8 tests), declared once at
  lib.rs END; `successor_admits` MODS + ROWS sorted inserts.
- Ledger row at END of `TRACK-U-NATIVE-USERLAND.md`.
- Sidecar `kernel/logs/solo-integration/shellverbs-r1-corr.cmd.txt`.

## Residual notes

- `elif`/`until`/`select` are not in the row-census re-head legs —
  an interior `elif <cmd>` was never consent-censused (pre-existing
  miss, now Mutating-consented at head level; the dispatch gate
  still refuses them under RO — no security change).
- `history --clear`/`-cx`/`-c x`/`-C` remain ReadOnly-consented:
  `history` is a table member and its tail-scan rules don't match
  those forms; the dispatch gate refuses them anyway — a
  pre-existing consent-then-refuse wart the corrective leaves
  pinned (member-verb tail rules are unchanged).
