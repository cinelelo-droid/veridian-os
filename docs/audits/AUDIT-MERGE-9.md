# AUDIT-MERGE-9 — first-parent merge-fidelity audit, `df6ddcfa..c0acad37`

**Lane:** audit-merge-9 · **Branch:** `audit/merge-9` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-8's own landing
(`df6ddcfa`, the merge-8 tip marker) and the audit branch cut `c0acad37` — **24
merges**: `8ed1398f`, `c8e93ce3`, `7ac204e0`, `d86691d5`, `d5901b7b`, `06d74a97`,
`cfcfe7ba`, `0f4cfe4d`, `9f0afc4f`, `ac044e69`, `94b6a622`, `d975be2b`, `df6bc86a`,
`21dc66a7`, `42014b1b`, `a2025ace`, `978fe764`, `9e69e6fc`, `c95b5c18`, `312bdd66`,
`dd7782e0`, `5e1594c4`, `3f990620`, `f92041bf` — plus the paired single-parent
repair/re-aim commits `d2cd897b`, `de5264f2` (post corr/pm-failure-domain-r3),
`c7bd9eaa` (pm-failure-domain-r3 nits, a direct doc land on the chain),
`8813e2f7` (post corr/cnode-gates-d1), `5c44ef80` (post corr/tcg-gate-r2),
`0a38d615` (post diag/pm-register), `9d534138` (post rev/door-3-1), `1081c241`
(post feat/shell-envp), `4a81f5eb` (post corr/uart-rx), `5bd6e5b6` (post
corr/door-3-l1), `b115732c` (post corr/uart-rx-r1), `c0acad37` (post
rev/door-3-l1-1). **Zero chain-internal merges** — every merged branch tip is a
linear lane head. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..8, per merge (P1 = first parent, P2 = merged
tip, B = merge-base), plus the pair rule: where a staging merge is followed by a
single-parent `merge <lane>: …` repair/re-aim commit, the landing is judged on
the pair — a superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence in the merge result; drops enumerated and classified. This window:
   exactly two superseded line-shapes across the whole window, both at
   `f92041bf`, both sanctioned contested-census re-derivations fused inside the
   merge itself (see special focus).
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine fuse.
   Five merges are pure lands (B = P1): `d86691d5`, `06d74a97`, `ac044e69`,
   `42014b1b`, `9e69e6fc` — each tree-identical to its lane tip
   (`git diff P2 M` empty).
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 24 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between P2 and
   the result; every base-only file byte-identical between P1 and the result:
   zero tears in either direction, including the 142 lane-only files of the
   window's largest merge (`d5901b7b`, corr/cnode-gates-d1).
5. **Re-aim verification** — every census cell the window wrote re-measured
   against the live tree at each repair commit and at tip: users 75 (`4a81f5eb`),
   77 (`5bd6e5b6`), 78 (`b115732c`), 79 (`c0acad37`/tip); init/src LoC 6129
   (`de5264f2`), 6132 (`8813e2f7`), 6141 (`0a38d615`/tip); expected_count cells
   465 / 780 / 521 / 1332 / 4071 all live at tip.
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: zero committed in the
   window. One pre-window residual observed (see Observations).
7. **Double-assert / torn-union census** — the union splices that produced
   stacked asserts (users census at `dd7782e0` 76/75, `3f990620` 77/76; stale
   duplicate expected_count cells at `d975be2b`; END-decl tears at `df6bc86a`,
   `c95b5c18`) are each followed by the canonical splice repair; at tip every
   contested pin is single-assert at live truth.
8. **Presence census** — every window lane's `pub mod` decl, MODS admit, ROWS
   admit, pin file, ledger row, doc, and sidecar machine-checked against lib.rs,
   TRACK-U, and the filesystem (see `r_audit_merge9.rs`).

## Verdict — 0c/0M/0m/0n: all 24 merges clean on bytes; zero findings

| commit | merge | verdict | evidence |
|---|---|---|---|
| 8ed1398f | rev/tcg-gate-1 (`tcg-gate-rev-1`, P2=85fc1d70) | clean | 2 contested (TRACK-U, lib.rs), fused union — lane row + `pub mod r_rev_tcg_gate;` + MODS/ROWS admits present alongside base's merge-8 block. `REV-TCG-GATE.md`, `r_rev_tcg_gate.rs`, sidecar at tip. |
| c8e93ce3 | audit/cnode-gates (`cnode-gates`, P2=8d6e1b68) | clean | B=df6ddcfa (lane branched off the merge-8 landing itself): 2 contested, fused. `CNODE-GATES.md`, `r_cnode_gates.rs`, sidecar at tip. |
| 7ac204e0 | corr/pm-failure-domain-r3 (`pm-failure-domain-r3`, P2=3f990236) | clean | B=a87d16d5 — lane branched **before** merge-8 landed, so the merge absorbed merge-8's whole landing on P1: 2 contested, fused. Paired repairs `d2cd897b`+`de5264f2` re-derived merge-8's own contested cells in place (init/src total 6089→6129, pm_delegation 738→778) — verified live at their commits. |
| d86691d5 | rev/pm-failure-domain-r3-1 (`pm-failure-domain-r3-rev-1`, P2=86247b42) | clean | B = P1 (branched at repaired tip `de5264f2`): pure land, result tree-identical to P2. |
| d5901b7b | corr/cnode-gates-d1 (`cnode-gates-d1`, P2=3bb2feb4) | clean | Largest lane in the window (144 files: tcb_cptr door args + caller threading + census re-derivations): 2 contested, fused; all 142 lane-only files byte-identical to P2. Paired repair `8813e2f7` re-derived cells to merged truth (pm_delegation 778→780 after the r3-nits doc land `c7bd9eaa`, runtime 520→521, init/src total 6130→6132) — all verified live; also flipped the r3 nit pin to post-fix truth. |
| 06d74a97 | rev/cnode-gates-d1-1 (`cnode-gates-d1-rev-1`, P2=4d3f3e7d) | clean | B = P1 (`8813e2f7`): pure land, tree-identical to P2. |
| cfcfe7ba | corr/tcg-gate-r1 (`tcg-gate-r1`, P2=e0ee18dd) | clean | B=8ed1398f — lane branched at the window's first merge: 2 contested, fused; the intervening pm-failure-domain-r3 / cnode-gates-d1 landings were all on the P1 side. |
| 0f4cfe4d | audit/door-2 (`audit-door-2`, P2=1e75fb32) | clean | 2 contested, fused; `AUDIT-DOOR-2.md` + `r_audit_door2.rs` + sidecar at tip. |
| 9f0afc4f | rev/tcg-gate-r1-1 (`tcg-gate-r1-rev-1`, P2=6f2b37d7) | clean | 2 contested, fused; `REV-TCG-GATE-R1.md`, `r_rev_tcg_gate_r1.rs`, sidecar at tip. |
| ac044e69 | corr/door-3 (`door-3`, P2=2bb2033a) | clean | B = P1: pure land, tree-identical to P2 (exact-word classifier + sentinel mint refusal + re-aims). |
| 94b6a622 | corr/tcg-gate-r2 (`tcg-gate-r2`, P2=de665247) | clean | 2 contested, fused. Paired repair `5c44ef80` relaxed r_door_3's END-decl pin to the `successor_admits` superset — needed: the merge appended `pub mod r_tcg_gate_r2;` after r_door_3's decl. `check-boot-smoke.sh` BDF spine + denial-token lands intact. |
| d975be2b | diag/pm-register (`pm-register`, P2=b28e4132) | clean | 4 contested (TRACK-U, `docs/tracku/TCG-GATE.md`, lib.rs, `r_audit_merge8.rs`), all fused — the TCG-GATE union keeps base's tcg-gate-r2 spine/denial table rows AND lane's "Residual resolved" wedge analysis verbatim. Union kept both stale+live expected_count cells (loader 4062+4071, spawn_door 1317+1332 — self-inconsistent); paired repair `0a38d615` dropped the stale pair in place. `DIAG-PM-REGISTER.md`, `r_pm_register.rs`, sidecar + `pm-register.evidence.txt` at tip. |
| df6bc86a | rev/door-3-1 (`rev-door-3-1`, P2=75a90eb2) | clean | 3 contested incl. `r_door_3.rs` — the union tore door-3's END-decl assert (stacked `assert!`/`assert_eq!` remnants); paired repair `9d534138` spliced it to the single `successor_admits` form with provenance comment. `REV-DOOR3-1.md`, `r_rev_door3_1.rs`, sidecar at tip. |
| 21dc66a7 | feat/shell-envp (`shell-envp`, P2=0c5fb8dd) | clean | 3 contested incl. `r_audit_merge4.rs` (users census fused at 74, single assert). Paired repair `1081c241` relaxed r_rev_door3_1's END-decl pin — needed: `pub mod r_shell_envp;` appended past it. |
| 42014b1b | rev/pm-register-1 (`rev-pm-register-1`, P2=407bb233) | clean | B = P1: pure land, tree-identical to P2. |
| a2025ace | corr/pm-register-r1 (`pm-register-r1`, P2=9d336025) | clean | 2 contested, fused; `r_pm_register_r1.rs` + sidecar at tip. |
| 978fe764 | rev/shell-envp-1 (`rev-shell-envp-1`, P2=0a2c413e) | clean | 2 contested, fused; `REV-SHELL-ENVP-1.md`, `r_rev_shell_envp_1.rs`, sidecar at tip. |
| 9e69e6fc | rev/pm-register-r1-1 (`rev-pm-register-r1-1`, P2=afd5605b) | clean | B = P1: pure land, tree-identical to P2. |
| c95b5c18 | corr/uart-rx (`uart-rx`, P2=daf86649) | clean | 6 contested — the window's only production-side contest: `bootcheck/src/gauntlet.rs` fuses lane's elevation machinery (`GAUNTLET_PRIORITY`/`AMBIENT_PRIORITY`/`LOOKUP_SETTLE_TRIES`, bounded lookup rendezvous, `park_at_ambient` discipline) with base's cnode-gates-d1 `tcb_migrate(tcb_cptr, …)` signature on disjoint hunks — verified line-for-line both directions. `r_audit_merge4.rs` + `r_tcg_gate.rs` unions tore (double users asserts 74/71/72, split END-decl pin); paired repair `4a81f5eb` spliced both to single-assert/successor_admits form at live 75. `TCG-GATE.md` union keeps base's uart-rx residual table + lane's TCG-side analysis. |
| 312bdd66 | rev/uart-rx-1 (`rev-uart-rx-1`, P2=ce56862a) | clean | 2 contested, fused; `REV-UART-RX-1.md`, `r_rev_uart_rx_1.rs`, sidecar at tip. |
| dd7782e0 | corr/door-3-l1 (`door-3-l1`, P2=47414f00) | clean | 3 contested incl. `r_audit_merge4.rs` — union double-assert (76/75); paired repair `5bd6e5b6` collapsed to live 77 with door-3-l1's provenance comment. Funnel-guard + BUDGET const-proof + proc_table/spawn_pool cells intact. |
| 5e1594c4 | corr/shell-envp-r1 (`shell-envp-r1`, P2=acb7cf73) | clean | 5 contested (TRACK-U, lib.rs, `r_audit_door1.rs`, `r_audit_door2.rs`, `r_audit_merge4.rs`) — all fused, SHELL 16_902→16_987 census cells re-derived lane-side verify at tip; users census single-assert at 77 untouched. |
| 3f990620 | corr/uart-rx-r1 (`uart-rx-r1`, P2=3903dc65) | clean | 3 contested; union double-assert (77/76); paired repair `b115732c` collapsed to live 78 AND relaxed r_shell_envp_r1's END-decl + last-row pins to the successor_admits superset (needed: `pub mod r_uart_rx_r1;` + `| uart-rx-r1 |` appended past them). |
| f92041bf | rev/door-3-l1-1 (`rev-door-3-l1-1`, P2=73fcdf97) | clean | 4 contested incl. `r_audit_merge4.rs` + `r_evid1.rs` — the window's only contested-census re-derivations, both fused inside the merge itself: users 78+78→79 (single assert, both provenance chains), terminator files 51+51→52 (single assert carrying the union of Re-aim markers). Paired `c0acad37` re-aimed r_rev_door_3_l1_1's absorbed-count pin 78→79. |

## Special-focus checks

### `f92041bf` — the window's only contested-census re-derivations (in-merge)

Both sides of the rev/door-3-l1-1 landing added `assert_eq!(users, 78)` /
`assert_eq!(files, 51)` texts over B=`5bd6e5b6` with different provenance
chains. The merge result itself — not a follow-up — carries the canonical fused
form: a single `assert_eq!(users, 79, …)` in `r_audit_merge4.rs` and a single
`assert_eq!(files, 52, …)` in `r_evid1.rs` whose comment chains union both
sides' `Re-aim` markers (rev-door-3-l1-1 + shell-envp-r1 + ancestors). The only
lane-added line-texts absent from the result are the superseded `78`/`51`
assert lines and their pre-union comment variants. Both verified live at tip:
79 pin files read the central table (audit-merge-9 makes it 80 — re-aimed in
place this lane), and 52 files name the `\n    fn ` terminator literal.

### `c95b5c18` — the window's only production-side contested file

`bootcheck/src/gauntlet.rs`: the lane (corr/uart-rx, branched at `44d76cdb` —
five windows old) rewrote the gauntlet's park/settle discipline; the base's
cnode-gates-d1 landing had re-signed `tcb_migrate` with a `tcb_cptr` first arg.
The result applies both sides' hunks on disjoint regions — lane's
`park_at_ambient` callers still invoke `tcb_migrate` nowhere in the contested
band, and every base-side `tcb_migrate(BOOTCHECK_*_TWIN_TCB_SLOT, …)` call site
survives verbatim. Genuine fuse, zero resolve-to-one-side.

### The repair chain — all canonical resolve-then-rederive

| repair | after | fix |
|---|---|---|
| `d2cd897b`+`de5264f2` | 7ac204e0 | audit-merge-8 census cells → 6129/778 (pre-merge-8 lane base) |
| `8813e2f7` | d5901b7b | cells → 6132/780/521 after r3-nits land + r3 nit pin flip |
| `5c44ef80` | 94b6a622 | r_door_3 END-decl → `successor_admits` superset |
| `0a38d615` | d975be2b | dropped stale duplicate cells (4062/1317) from the union |
| `9d534138` | df6bc86a | spliced union-torn END-decl assert in r_door_3 |
| `1081c241` | 21dc66a7 | r_rev_door3_1 END-decl → superset past r_shell_envp |
| `4a81f5eb` | c95b5c18 | spliced double users asserts → 75 + r_tcg_gate END pin superset |
| `5bd6e5b6` | dd7782e0 | users double-assert → 77 |
| `b115732c` | 3f990620 | users double-assert → 78 + r_shell_envp_r1 END/last-row supersets |
| `c0acad37` | f92041bf | r_rev_door_3_l1_1 absorbed-count pin 78→79 |

Every re-derived value was re-measured at its own commit: users 75/77/78/79,
init/src 6129/6132/6141 — all live-accurate.

## Contested-file profile of the window

Nineteen contested merges touched the two bookkeeping surfaces (TRACK-U,
lib.rs) plus at most four pin files (r_audit_merge4 ×6, r_evid1, r_door_3,
r_tcg_gate, r_audit_door1/r_audit_door2 ×1, r_audit_merge8 ×1) and two docs
(TCG-GATE.md ×2); one merge contested production code (`gauntlet.rs`, clean
fuse). No file drops, no committed conflict markers in the window, no
unrepaired double-asserts, no new `||`-joined disjuncts — the
disjunct-admission census holds at 17 (`r_audit_merge2.rs`).

## Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `c0acad37`: all 24 window lanes have U-ledger rows
(`| tcg-gate-rev-1 |` through `| rev-door-3-l1-1 |`, ending the ledger), every
row names a pin file that exists with `pub mod` decl + MODS admit + ROWS admit,
every lane's `kernel/logs/solo-integration/*.cmd.txt` sidecar exists carrying
all five TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields, and every lane's doc exists
(REV-TCG-GATE.md, CNODE-GATES.md, PM-FAILURE-DOMAIN.md, REV-PM-FAILURE-DOMAIN-R3.md,
REV-CNODE-GATES-D1.md, AUDIT-DOOR-2.md, REV-TCG-GATE-R1.md, DOOR3-CORRECTIVE.md,
DIAG-PM-REGISTER.md, REV-DOOR3-1.md, REV-PM-REGISTER-1.md, REV-SHELL-ENVP-1.md,
REV-PM-REGISTER-R1-1.md, TCG-GATE.md, REV-UART-RX-1.md, REV-DOOR3-L1-1.md).

## Observations (not findings)

- `docs/ring0/ABI-FREEZE-1.0.md:449` carries a committed diff3 base-marker
  residual `|||||||`-style base marker `ee1cbf3a` inside the §-amendment table — introduced by merge
  `93d55d66` (feat/wave-a-c3, 09-27 15:40), which predates this window AND
  merge-8's window base (`a69a7acd`). Inherited artifact, documented here for a
  future doc-hygiene corrective; zero window merges touch that file's marker
  region.

## Pins added (`r_audit_merge9`, lib.rs END)

- `merge_survival_table` — the 24 merge ids, the 12 paired repair/nit commit
  ids, and verdict `0c/0M/0m/0n` bound as report literals; verdict-table row
  census = 24.
- `window_lanes_admitted` — all 24 window lanes' pin file + `pub mod` decl +
  MODS admit + ROWS admit + ledger row + doc + sidecar fields.
- `merge_unions_verified` — live recounts bound at tip: central-table users
  (single assert, `r_audit_merge4` re-aimed 79→80 this lane), `\n    fn `
  terminator carriers 52, init/src LoC 6141, expected_count cells
  465/780/521/1332/4071, the five repaired END-decl/last-row supersets present,
  zero committed conflict markers in the audited texts, disjunct census 17.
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
`kernel/logs/solo-integration/audit-merge-9.cmd.txt`.
