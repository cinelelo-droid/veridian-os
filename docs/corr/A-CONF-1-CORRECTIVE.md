# A-CONF-1 Corrective — audit-conformance-1 findings

**Verdict: `findings-closed`** — all eleven findings FIXED.

Lane: `a/conf-corr` · branch `corr/conformance-1` · cut from
`hoplite/parion-f1e092d0` tip `306c79d6` (the merge carrying
`docs/audit-conformance-1.md`, verdict `findings-filed` 1c/3M/3m/4n).

Convention: one commit `a-conf-corr: ×11`; tools/conformance/pins only —
zero `kernel/src` bytes; the manifest was never hand-edited (regenerated
through the new gated `--amend` path); the audit's finding pins in
`r_conformance_audit1.rs` re-aimed IN PLACE at equal-or-greater strength
onto the fixed shapes (each carries a `Re-aim (a-conf-corr)` marker),
plus a new closure pin module `kernel/tests/r01a-host/src/r_conf_corr.rs`
declared at lib.rs END. TCG-only evidence; nothing here claims hardware.

## Dispositions

| finding | verdict | what landed |
| --- | --- | --- |
| F-CONF-1-1 (critical) | **FIXED** | `check-abi-freeze.sh` rewired: the identical-manifest `cmp -s` leg no longer returns PASS unconditionally — it runs a git-history **provenance replay** (`check_abi_scope.py --replay-last-regen`): the last manifest-touching commit's prev→current transition is re-evaluated through the scope rules, so a landed drift+regen+zero-amendment commit FAILs forever after at its own commit id (`FAIL (regen provenance @ <sha>)`). The non-identical leg FAILs unconditionally after printing the covered/uncovered diff. Regen is a separate gated action: `freeze_manifest.py --amend -o <manifest>` runs the scope check first and refuses (`refuse: drift without a naming amendment marker`) when the drift isn't named by a §13/decision marker; plain `-o` still writes (a script can't stop edits — the GATE is the enforcement point, and it now catches the landed artifact). Worktree-aware: `.git` is a file in linked worktrees, so history is detected via `git rev-parse --is-inside-work-tree`, not `-d .git`. |
| F-CONF-1-2 (major) | **FIXED** | Root cause found: merge `5034c8e9` ("merge class-rrc") resolved the manifest by taking branch ^2 `c2d441b1`'s copy, silently dropping the `u4` + `a-wave4-corr` rows first parent `e91e73c9` had baked — the manifest was 2 §13 amendments stale at HEAD. All three pending markers (`u4`, `a-wave4-corr`, `a-conf-corr`) baked via the gated `--amend` path; stale committed≠derived state now FAILs outright (`FAIL: committed manifest is stale or the surface drifted without an amendment`). `.github/workflows/abi-freeze.yml` gains `fetch-depth: 0` so CI provenance replay has full history. |
| F-CONF-1-3 (major) | **FIXED** | `where_alts()` for `.rs` refs is now `[ref, last-two-segments, basename]` + file-stem only when `base != "mod.rs"` — bare `mod`/`dispatch` substrings can no longer cover whole-file drift. `where_hit()` is boundary-aware: `/`-carrying alts require `(?<![A-Za-z0-9_])` on the left; bare names additionally exclude `.`/`/` neighbours (`(?<![A-Za-z0-9_/.])`), so `mod.rs` can't hide inside a longer path fragment. |
| F-CONF-1-4 (major) | **FIXED** | `what_keys()` returns `(keys, census)`; arm/body/stub/tail/cfg-block rows with >1 `SYS_*`/`GMAP_*` token now run an `all(key_hit)` per-member census instead of existential `any` — a marker naming `SYS_DMA_RESERVED_67` no longer covers drift on `SYS_DEVICE_RESERVED_72`. `expand_shorthand()` appends the expanded `SYS_X_72/78/79` member tokens to the corpus so shorthand markers must still name every member they cover. `fn`/`trait` rows key on the declared name, not the literal keyword. |
| F-CONF-1-5 (minor) | **FIXED** | Decisions-kind `where` is `[[DECISIONS_DIR, "decisions/"]]` — the marker's filename no longer doubles as its where-evidence; a marker must locate itself under `docs/ring0/decisions/`. |
| F-CONF-1-6 (minor) | **FIXED** | `marker_surface_decision_text()` bounds the decision corpus at the next ATX heading (`^#{1,6}\s`) OR next bold heading (`^\*\*[^\n]*\*\*\s*$`), hard-capped at `CORPUS_CAP=4096` chars — a marker can no longer name rows in arbitrary EOF-distance text. |
| F-CONF-1-7 (minor) | **FIXED** | `successor_admits` ROWS admits real lane-row prefixes only — the 15 non-lane labels (`| --- |`, `| Item |`, `| README |`, `| Need |`, … doc-table shapes verified against TRACK-U) were pruned with an explanatory comment. The admit-then-skip hole is closed at all 8 affected sites (`r_kvcache_audit1`, `r_conformance_audit1`, `r_mtcore_audit1`, `r_g22_rev1`, `r_g22_r2_corr`, `r_u35` (double-guard collapsed), `r_u37`, `r_u38`): each now does an unconditional own-row `find(|l| l.starts_with("| <lane> |"))` + `own.contains(needle)` cell checks — a lane's own row is always checked even when it isn't last. |
| F-CONF-1-8 (note) | **FIXED (fleet-wide)** | TCG fail-pattern hits now gate the run: every `for failpat in` loop (60 files — V1 basic ×25, V2/V4 ASSIST-ERR ×25, V3 bare-grep ×10) writes `[[ "$overall_status" -eq 0 ]] && overall_status=1` on a hit (u17 keeps its existing `fp_hit` feed). `xn` absence windows fail closed: `END {exit !(seen>=nth && !found)}` (10 files). `TOOL_SPLICED` close is domain-anchored: `cap && index($0, dom " TOOL_SPLICED")` with `dom` captured from the emit line's `[DOMAIN]` prefix (24 sites / 14 files). Fatal-family patterns (`*FAIL*`*`*PANIC*`*`*panic*`*`*unhandled*`*`*MISMATCH*`) are never suppressed by paired leg-PASS/`ok` whitelist — only evidence-family patterns stay suppressible. |
| F-CONF-1-9 (note) | **FIXED (fleet-wide)** | `scan_chain`/`scan_nth_chain`/`check_chain`/inline marker loops now emit `<name>_empty_marker_list` and fail (never `chain_ok=1` vacuity) on an empty marker list (59 + 16 + 11 + 3 files). First-occurrence `head -n1` binding replaced by post-prev-occurrence binding `awk -F: -v p="$prev_line" '$1>p{print $1;exit}'` (nth variant counts to n after prev) — a later marker hit can't shadow an earlier out-of-window occurrence. |
| F-CONF-1-10 (note) | **FIXED** | `conformance/assist/src/cases.rs` now names the attestation boundary at the G.11/G.12/G.14 table sections (`a-conf-corr/F-CONF-1-10`: `_l` grammar legs exercise the tool-call grammar and never touch the provider link — the pin asserts the boundary is named where the table claims it). |
| F-CONF-1-11 (note) | **FIXED** | `freeze_manifest.py` deriver gaps closed: lowercase consts (`([A-Za-z_][A-Za-z0-9_]*)` in CONST_RE/STATIC_RE), trailing-comma-less tail fields flushed via `field_row(..., tail=True)`/`FIELD_TAIL_RE` (no more silent last-field drop), `{`-on-next-line unit rows handled by `brace_line()` look-ahead (no more `{head} ;` phantom rows). |

## Regression proof (REQUIRED — verbatim)

The lane rules require a regression proof that the original bypass now
fails: a scratch `git worktree` at `/tmp/confw` on a scratch commit
carrying this
lane's machinery; `SYS_ERR_IPC_CANCELLED` drifted `u64::MAX - 19` →
`u64::MAX - 90`, manifest regenerated, committed WITHOUT any §13/decision
amendment — the audit's proven bypass shape:

```text
$ git commit -qm 'scratch: drift SYS_ERR_IPC_CANCELLED + unamended regen (F-CONF-1-1 bypass shape)'
c47815a3 scratch: drift SYS_ERR_IPC_CANCELLED + unamended regen (F-CONF-1-1 bypass shape)
$ bash tools/check-abi-freeze.sh
FAIL (regen provenance @ c47815a35c05): frozen surface drifted with NO amendment marker
  An ABI amendment is required (ABI-FREEZE-1.0.md §8): add a row to the
  §13 amendment record or a file under docs/ring0/decisions/ naming the
  touched rows.
$ echo $?
1
```

The blame is persistent — every later identical-manifest state still
FAILs at `c47815a35c05` until the amendment lands. The stale-manifest
leg (committed manifest older than the derived surface):

```text
$ git show 5a8cc78b:conformance/abi-freeze-1.0.manifest.txt > conformance/abi-freeze-1.0.manifest.txt
$ bash tools/check-abi-freeze.sh
-SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19
+SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 90
 LAPSE_BAND_FLOOR: u64 = SYS_ERR_IPC_CANCELLED
 GMAP_PERM_READ: u64 = 1 << 0
 GMAP_PERM_WRITE: u64 = 1 << 1
FAIL: committed manifest is stale or the surface drifted without an
  amendment — bake landed markers through the gated regen path:
  python3 tools/freeze_manifest.py --amend -o conformance/abi-freeze-1.0.manifest.txt
$ echo $?
1
```

And the legitimate-bake leg still passes (same worktree, checkout of the
lane-machinery commit whose manifest carries the three marker bakes):

```text
$ bash tools/check-abi-freeze.sh
PASS (regen provenance @ 5a8cc78b9fbd): no surface drift (3 new marker(s) recorded)
PASS: frozen surface identical to committed manifest (regen provenance verified)
$ echo $?
0
```

The proof surfaced and fixed one real gap: `[ -d .git ]` is false in a
linked worktree, so the provenance leg would have silently skipped — the
gate now asks git (`rev-parse --is-inside-work-tree`) instead.

## Residuals / carries

- None carried. All eleven findings FIXED; every "where cheap" note was
  cheap enough to land fleet-wide (74 `tools/run-*.sh` files edited,
  `bash -n` clean).

## Gates (verbatim transcripts in `kernel/logs/solo-integration/a-conf-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — host pin suite; counts in the U-ledger row.
- `bash tools/check-abi-freeze.sh` — PASS with provenance verified.
- `cargo check -p veridian-kernel` — clean.
