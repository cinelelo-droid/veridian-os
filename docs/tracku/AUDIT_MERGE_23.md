# AUDIT_MERGE_23 -- first-parent merge-fidelity audit over `49fcee820..90844a1de`

Lane `audit/merge-23` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since audit-merge-22's
coverage tip: 8 merges covering the three w21 review landings
(`4f029f06b` rev-w21-efer-door, `17589c497` rev-w21-console-open,
`6191fb99c` rev-w21-blk-write), the corr-w21-efer-door +
corr-w21-blk-write **octopus** `f474f9020`, and corr-w21-console-open
`90844a1de` (merged mid-audit, in scope per the brief's "further
merges" clause) -- plus the three lane-internal union resolver
fusions the rev lanes committed (`2f942e5de` inside
rev/w21-console-open, `f52013072` inside rev/w21-efer-door,
`ed53f6392` inside rev/w21-blk-write).

Verdict: **0c/0M/0m/5n** -- fifth consecutive fully marker-free
window and the first with zero union drops: zero heals authored.
The committed per-merge report is
`kernel/logs/audit-merge-23/AUDIT-MERGE-23.md` (census table,
contested-file verification, findings); this doc is the lane
summary.

## Result

Zero file drops; zero dropped TRACK-U rows / `pub mod` decls /
MODS/ROWS admits / `.gitignore` negations at any merge (per-parent
multiset survival + base-line floors + decl-block subset checks on
all 8 junctions); the contested set is the bookkeeping trio
`.gitignore` / `TRACK-U-NATIVE-USERLAND.md` / `lib.rs` at every
junction plus `vmm_smoke/src/linux_leg.rs` at the three junctions
where machinery met a carrier that already had it; every contested
resolution a true union; all noncontested files byte-identical to
their sole carrier parent; zero surplus fabricated bytes (the
surplus census is decl-block template copies carried by the new
decls themselves); zero committed conflict markers at every merge
and at tip. END decls append in merge order at tip; TRACK-U rows
are singleton and lane-anchored (corr-w21-console-open pair-adjacent
to its reviewed family -- the n-AM22-3 chronology convention).
TRACK-U `| `-rows walk 698 -> 707 across the window (+9 lane rows),
708 with this lane's row.

## Octopus `f474f9020`

Both-parent verification: corr-w21-efer-door (`332ec4307`) and
corr-w21-blk-write (`1488beea2`) each landed all 10 bookkeeping
artifacts (pin file + decl + MODS/ROWS singletons + ledger row +
negation + doc + sidecar + addendum + the lane's own edits)
byte-identical to their branch; MODS/ROWS admit order = octopus
parent order; zero cross-contamination between the two branches'
files. The corr-efer production token (`vmxrun.rs` `.unwrap_or(true)`
fail-closed gate, F-W21ED-REV-4) and both decl heals (the
r_w21_efer_door block add + r_rev_w21_efer_door head completion)
landed verbatim.

## Findings

- **n-AM23-1 (n)** -- octopus cosmetic union takes: the stale bare
  `// this lane's END decl */` on r_rev_w21_efer_door superseded by
  corr-efer's `/* heal (corr-w21-efer-door): decl head completed */`
  extension, and one double-blank normalization inside
  r_w21_console_open's decl block -- sanctioned one-side edits,
  both inside the editing side's region; the same supersession
  re-observed at `90844a1de` against its stale P2.
- **n-AM23-2 (n)** -- deep-base fusion supersessions: `2f942e5de`
  and `f52013072` (bases pre-dating audit-merge-22's re-aim) carried
  P2's stale `=> 4_984` loader census arm vs P1's `=> 4_993`; both
  correctly adopted P1's live arm. Correct take, not a drop.
- **n-AM23-3 (n)** -- sanctioned marker-file roster +1: the
  w21-efer-door committed carrier log carries w9 logbuf-replay
  `||||` banner lines -- same sanctioned class as the roster; 52
  files at tip. Zero committed conflict markers.
- **n-AM23-4 (n)** -- corr-w21-console-open authored no `.gitignore`
  negation where its corr siblings did; harmless convention
  deviation (the lane has no `kernel/logs/corr-w21-console-open/`
  dir and no `*.log` files to negate).
- **n-AM23-5 (n)** -- inherited pre-window dup sets carried
  unchanged: TRACK-U label dups x8 and ROWS members x3; audit-22's
  noted `pub mod r_urt_rev1` "x2 dup" resolves to the `matches()`
  substring census -- decl x1 plus a backticked comment at :10516;
  singleton-decl all along, still reads 2 (no action).

## Committed-pin regression (m-AM21-1)

Paired suite run at window base `49fcee820` (8897p/498f/19i) vs tip
(8951p/507f/19i at `f474f9020`, refreshed at `90844a1de`): every
net-new FAILED name classifies into a sanctioned expected-red class
-- defect_* pins asserting FIXED state pending their corr (six of
rev-w21-console-open's flipped green by `90844a1de` itself), the
audit-merge-22 frozen row-census literal, committed-artifact census
re-aims, superseded-literal re-aims with markers, head-relative
self-purity pins; both re-greens documented heals. **No
committed-green pin broken by any merge -- the m-AM21-1 class is
empty and zero `heal (audit-23)` marks were owed.**

## Verified claims (spot-checked re-derivations)

- Prior-heal persistence: all six `heal (audit-22)` restored decl
  lines intact at tip; heal-mark censuses 17:1/18:1/19:6/20:6/21:8/
  22:6/23:0 at audited values; the m-AM21-1 mechanisms
  (r_corr_w19_vm_reset_op trio + the relocated junction annotation)
  intact.
- Semantic unions live at tip: `w13_script_off` feed + `dsc`
  census + `pending_iid`/`IIR_THRE`/`rdai_armed`/`wire_pending` +
  corr-console-open's `rx_claimed`/`RDAI_QUIESCE` quiescence guard
  in linux_leg/uart16550; `efer_wrmsr_illegal` +
  `unwrap_or(true)` + `exit_advances_rip` in vmxrun.
- Loader census arm singleton and live-honest at tip (`=> 4_993`
  == live recount 4_993); init/src census 7_104; central-table
  users census 125 (this lane's pin joins).
- Post-merge compile state: pin crate `--lib` suite green at the
  window tip; `cargo check -p vmm_smoke --target
  x86_64-unknown-none` clean; `tools/check-abi-freeze.sh` PASS.

Gates (verbatim tails in
`kernel/logs/solo-integration/audit-merge-23.cmd.txt`): own module
`r_audit_merge23::` green; paired base-vs-HEAD FAILED diff
classified; `bash tools/check-abi-freeze.sh` PASS; `cargo check -p
vmm_smoke --target x86_64-unknown-none` clean; rustfmt on the own
pin file only; US-ASCII.
