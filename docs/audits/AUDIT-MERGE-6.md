# AUDIT-MERGE-6 — first-parent merge-fidelity audit, `c4b2beb3..851ab2b1`

**Lane:** audit-merge-6 · **Branch:** `audit-merge-6` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-5's audited cutoff
(`c4b2beb3`) and the current tip `851ab2b1` — **13 merges**, of which ten landings
carry paired single-parent repair commits (the window's resolve-then-rederive
pattern): `e128ea22`, `a34740f2`, `5ae44535`, `ad6676f3`, `d1083f8f`, `eaded5ce`,
`fe206e99`, `c6e1dec3`, `901e0bdb`, `7365f223`, `8a63ead1`, `24cc77f0`, `f5e9d8e7`,
`153d6d3f`, `ea89b81e`, `fda76cf6`. **Zero chain-internal merges** — every merged
branch tip is a linear lane head. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..5, per merge (P1 = first parent, P2 = merged tip,
B = merge-base), plus the pair rule: where a staging merge is followed by
single-parent `merge <lane>: …` repair/re-aim commits, the landing is judged on
the pair — a dropped stale literal re-derived at merged truth by the paired
commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence (with multiplicity) in the merge result; drops enumerated and
   classified.
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent.
3. **File-drop census** — files present in either parent absent from the result;
   lane-added files re-checked for presence at tip `851ab2b1`.
4. **Re-aim verification** — `Re-aim (…)` markers on merge-authored lines
   re-verified against the tree; the paired repair commits diffed for marker
   discipline.
5. **Merged-truth guards** — `current_value` cells, the `u64::MAX` SCOPE census
   arithmetic, the SHELL census, and the ABI manifest slot tables re-measured
   against the live tree.
6. **Presence census** — every TRACK-U `## U-ledger` lane's `pub mod` decl,
   MODS admit, ROWS admit, and pin file, machine-checked against lib.rs and
   the filesystem (see `r_audit_merge6.rs`).

## Verdict — 0c/0M/1m/1n: all thirteen merges clean on bytes; one minor process finding, one nit

| commit | merge | verdict | evidence |
|---|---|---|---|
| 4c018c49 | feat/wave-a-c4 (`wave-a-c4`, P2=ce06c7ec) | clean | 208 contested; 165 =>P1, 36 =>P2, zero file drops. 31 dropped line-texts: 19 manifest rows (`=>P1` resolve dropped the seventeen `BOOTCHECK_*` choreo slots + the wave-a-c4 row — **restored verbatim by `e128ea22`'s rebake**), `r_audit_merge4` user census `61`→`62` superseded at merged truth, `r_class_audit2` `u64::MAX` `1223` fused, `r_wave_a_c3` END-row/END-decl tolerant forms superseded by `successor_admits` presence (F-AM5-1 convergent-resolve class). Paired repairs: `e128ea22` + `a34740f2` (expected_count dup-key fix + pin re-aims). |
| 281636a9 | rev/class-3-r3 (`class3-r3-rev-1`, P2=811958ab) | clean | 50 contested, 45 =>P1, 3 =>P2, zero drops. Paired `5ae44535` re-aimed census/recency pins at merged truth. `REVIEW-CLASS3-R3.md`, `r_class3_r3_rev1.rs`, sidecar at tip. |
| 4199af3b | feat/tmpfs-exec (`tmpfs-exec`, P2=b40e9e2b) | clean | 100 contested, 6 drops — all manifest rows from the `=>P1` resolve (`D3_VFS_ATTR 0x4B`, `D3_VFS_ATTR_EXEC`, `D3_VFS_ATTR_KNOWN`, `D3_VFS_ERR_PERMISSION 13`, the d3_contract window row, the lane row) — **restored verbatim by `ad6676f3`'s rebake**; all present at tip. |
| a298651b | feat/spawn-runv (`spawn-runv`, P2=bdad58de) | clean | 86 contested, 52 dropped line-texts — 22 manifest rows `=>P1` (`SPAWN_OP_RUNV 0x7B`, `SPAWN_OP_ARG 0x7C`, `SPAWN_VERSION/MAX 3`, `SPAWN_ARG*/ENVP*/RUNV_WORDS`, `DDENV_*`, `spawn_entry_pack/decode`, lane row — **restored by `d1083f8f`** incl. SHELL census union) + SHELL census literals (`16_658` vs `16_768` — fused at merged truth under `Re-aim (spawn-runv)`/`Re-aim (tmpfs-exec)` on both sides) + spawn_door LoC literals superseded. Paired `eaded5ce` re-aimed the `r_tmpfs_exec` END-row pin to presence form. |
| ff205c3d | rev/spawn-runv-1 (`spawn-runv-rev-1`, P2=2d448d48) | clean | 5 contested, all =>P2 (TRACK-U, lib.rs, the lane's own files), zero drops. `REV-SPAWN-RUNV.md`, `r_rev_spawn_runv.rs`, sidecar at tip. |
| 807036ff | feat/registry-lease (`registry-lease`, P2=84569c82) | clean (bytes); see F-AM6-1-class splice | 98 contested, 76 =>P1, 9 =>P2, 15 dropped line-texts: the lane's manifest row (restored by `fe206e99` — `OP_NOTIFY_EXIT`), the `r_registry_lease` MODS admit literal (re-derived at merged position), fused census literals (`spawn_door.rs` `1026`/`1184` LoC, `u64::MAX` `1227`/`1229`, `4_017`/`4_018` mm). **Splice defect**: the merge nested the lane's `notify_registry_exit`/`sweep_dead_domains` block + a stray `fn op_run` header inside an unclosed `program_preflight` (R-RL-1, init didn't build) — repaired by `24cc77f0`; zero lane bytes lost (the splice *added* a stray copy; both lane fns + single `op_run` at :739 verified at tip). Paired `fe206e99` + `c6e1dec3` (SPAWN_ERR_ census 33→34). |
| 66e50121 | corr/spawn-runv-r1 (`spawn-runv-r1-corr`, P2=6c311f5c) | clean | 29 contested, 2 dropped line-texts (`spawn_door.rs` `1209`/`1275` LoC literals — fused). Paired `901e0bdb` re-aimed the decode_name census + registry-lease recency pins. |
| c822c173 | feat/wave-a-c5 (`wave-a-c5`, P2=11d3ed1d) | clean | 158 contested, 89 =>P1, 57 =>P2, 27 dropped line-texts: 4 manifest rows `=>P1` (`BOOTCHECK_REGISTRY_ENDPOINT_SLOT 51`, `BOOTCHECK_REGISTRY_AGENT_TCB_SLOT 201`, `BOOTCHECK_REG_DOOMED_TCB_SLOT 141` + lane row — **restored by `7365f223`**) + fused census literals (`init/src/main.rs` `1_044`→`448` — the moved-surface recount; `u64::MAX` `1230`/`1222` — parked-arm move, fused `1222`). Paired `7365f223` + `8a63ead1` (user census `65`, wave-a-c5 marker restore). |
| b6756bff | corr/door-9 (`door-9-corr`, P2=9ef98b8e) | clean | 83 contested, 70 =>P1, 5 =>P2. 65 dropped line-texts: 18 in `init/src/spawn_door.rs` (the lane's duplicated non-ARG lapse arm — collapsed by `f5e9d8e7`, which kept the door9-corr *positioned* copy past the busy/no-hello gate — and its doc rewrite, resolved to the fused P1 wording that still credits `door9-corr`; the ERR lapse resolved to P1's `owned_epoch` form — `bound_tid != 0 && bound_tid == sender`, added by `66e50121`'s spawn-runv-r1-corr — convergent with the lane's `sender == bound_tid`, equal-or-stronger) + 47 pin literals in `r_rev_spawn_runv`/`r_spawn_runv`/`r_registry_lease`/`r_audit_door1` superseded by `Re-aim (merge door-9)`/`Re-aim (door9-corr)` re-derivations at merged truth. Paired `f5e9d8e7`. Nit F-AM6-2 (glued doc line). |
| 20585e15 | rev/registry-lease-1 (`registry-lease-rev-1`, P2=9b5f90a4) | clean (bytes); F-AM6-1 | 86 contested, 79 =>P1, 3 =>P2, zero dropped line-texts. **The merge committed raw conflict markers** (`<<<<<<<`/`=======`/`>>>>>>>`/`|||||||`) in `TRACK-U-NATIVE-USERLAND.md` and `r_registry_lease.rs` — resolved by paired `153d6d3f` (union rows, presence+hatch pins); zero residual markers at tip. Paired `ea89b81e` re-aimed defect/recency pins to merged truth. |
| 6e00e694 | rev/spawn-runv-r1 (`spawn-runv-r1-rev`, P2=d773a00c) | clean | 20 contested, 14 =>P1, 4 =>P2, zero drops. Paired `fda76cf6` re-derived the defect pins to post-fix truth: `census:spawn_door_op_run_defs` `"1"` (splice repaired — single `op_run`), `census:spawn_door_decode_name_refs` `"3"` (dead dup removed) — both cells verified live at tip. |
| 5c14ab1d | feat/wave-a-c6 (`wave-a-c6`, P2=a3bde87c) | clean | 9 contested, all =>P2 (pure close-out lane), zero drops. `WAVE-A-C6.md`, `r_wave_a_c6.rs`, sidecar at tip. |
| 851ab2b1 | corr/registry-lease-r1 (`registry-lease-r1-corr`, P2=fdde986e) | clean | 16 contested: TRACK-U + lib.rs + `r_audit_door1` fused (unions), zero drops, zero markers committed. `REGISTRY-LEASE-R1-CORR.md`, `r_registry_lease_r1_corr.rs`, sidecar at tip. |

## Special-focus checks

### `24cc77f0` — registry-lease splice fix (R-RL-1)

At `807036ff` the merge spliced the lane's `notify_registry_exit` /
`sweep_dead_domains` block plus a stray `fn op_run` header (carrying preflight's
body) inside an unclosed `program_preflight` — `cargo check -p init` failed
`unclosed delimiter` at EOF. `24cc77f0` removed exactly the stray duplicated
block; verified at tip: `fn op_run(words: &[u64; 8], pool: &mut SpawnPool) ->
u64 {` exists exactly once (`:739`), `notify_registry_exit`/`sweep_dead_domains`
present with all five call sites. Zero lane bytes beyond the stray copy were
dropped — the pin census `spawn_door_op_run_defs = "1"` binds the post-fix
truth.

### `b6756bff` + `f5e9d8e7` — door-9 duplicated-lapse collapse

The merge result carried both copies of `if op != sc::SPAWN_OP_ARG
{ stage.lapse(); }` (P1's pre-gate copy + P2's post-gate copy); `f5e9d8e7`
removed the pre-gate copy, keeping the door-9 semantics (non-ARG lapse behind
the sender-binding gate). The post-dispatch ERR lapse resolved to P1's
`owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR` form — equal-or-stronger
than the lane's `sender == bound_tid` (adds the `bound_tid != 0` guard), and the
pin at tip asserts the `owned_epoch` text under `Re-aim (door9-corr)`. The
lane's module-doc rewrite resolved to fused wording that still credits
`door9-corr` ("… door9-corr tightened the same rule on the ERR and epoch-end
legs"). Sanctioned convergent resolve — same class as F-AM5-1; zero lost
semantics.

### `ea89b81e` / `fda76cf6` — defect pins re-derived to post-fix truth

`ea89b81e` (registry-lease-rev-1) re-aimed the R-RL-* defect pins to merged
truth; `fda76cf6` (spawn-runv-r1-rev) re-derived `op_run` and `decode_name`
censuses to post-fix truth via the central table
(`current_value("census:spawn_door_op_run_defs") == "1"`,
`current_value("census:spawn_door_decode_name_refs") == "3"`), each under
`Re-aim (merge spawn-runv-r1-rev)`. Verified against the live tree: one
`fn op_run`, three `decode_name(` refs.

### Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `851ab2b1`: every `## U-ledger` row that references a
`kernel/tests/r01a-host/src/r_*.rs` pin has the file present, a `pub mod` decl,
a MODS admit, and a ROWS admit — zero missing in any leg. The 19 ledger rows
without ROWS admits are all pre-succ-table era rows (`| Step |`, `| — |`,
`| U1 charter |` … `| U14 file-utils-2 |`) which predate the admit convention;
every admit-era lane row (`| U15 |` onward, 274 rows) has its
`"| <lane> |"` admit, and every ROWS entry maps back to a ledger row.
Disjunct-admission census remains exactly 17 (r_audit_merge2's exact-census
rule — re-measured). Zero `Re-aim` markers reference lanes absent from the
ledger.

## Findings

**F-AM6-1 (m)** — `20585e15` (rev/registry-lease-1 landing) committed raw
conflict markers into the tree: `<<<<<<< HEAD`/`=======`/`>>>>>>>
origin/rev/registry-lease-1`/`||||||| c6e1dec3` in `TRACK-U-NATIVE-USERLAND.md`
and `kernel/tests/r01a-host/src/r_registry_lease.rs` — the r01a-host crate does
not compile at that rev. Healed by the paired `153d6d3f` (union rows +
presence/hatch pins) before the next merge; zero residual markers and zero
dropped rows at tip. Under the pair rule the landing heals, so no byte loss —
recorded as a minor process finding: the merge itself was committed unresolved.

**F-AM6-2 (n)** — `b6756bff`'s fuse of `r_rev_spawn_runv.rs` glued three doc
fragments onto one physical line (`:80` — the `/// foreign sender's busy/
no-hello is an effect-free refusal.` tail + the `/// R-RUNV-1 — CLOSED by
door9-corr …` and `/// Re-aim (door9-corr): re-derived at the fixed shape —`
fragments). All text survives; the line shape is mangled and persists at tip.
Cosmetic only.

## Pins added (`r_audit_merge6`, lib.rs END)

- `merge_survival_table` — the thirteen merge ids, the sixteen paired repair
  commits, verdict `0c/0M/1m/1n`, and both finding ids bound as report
  literals.
- `window_lanes_admitted` — every window lane's pin file exists, has a `pub mod`
  decl, and carries MODS + ROWS admits.
- `ledger_presence_census` — every U-ledger row referencing a pin file resolves
  all four legs (file/decl/MODS/ROWS); every admit-era ledger row has a ROWS
  admit; every ROWS entry maps to a ledger row.
- `repair_merges_verified` — `fn op_run` singleton, `owned_epoch` ERR-lapse
  text, zero `<<<<<<<` markers in the tree, manifest BOOTCHECK_REG* /
  SPAWN_OP_RUNV / D3_VFS_ATTR rows present, central-table defect cells at
  post-fix truth.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/
  marker discipline for this lane.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash
tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`,
`iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt,
assistant, init, registry, bootcheck · crate tests (veridian-vfs-core,
microtensor-core, microtensor-kv-cache) — verbatim tails in
`kernel/logs/solo-integration/audit-merge-6.cmd.txt`.
