# AUDIT_MERGE_22 -- first-parent merge-fidelity audit over `2b1cc2e03..d4e33ac60`

Lane `audit/merge-22` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since audit-merge-21's
coverage tip: 9 first-parent merges covering corr-w19-second-boot,
w20-net-traffic (+rev), w20-shell-interact (+rev), corr-w20-net-traffic,
w20-pdptr-shadow (+rev), and corr-w20-shell-interact -- plus the two
lane-internal union resolver runs (`a8da8c34c`, `7e3628e04`) the
window's lane heads carry.

Verdict: **0c/0M/0m/5n** -- fourth consecutive fully marker-free
window. The committed per-merge report is
`kernel/logs/audit-merge-22/AUDIT-MERGE-22.md` (census table,
contested-file verification, findings); this doc is the lane summary.

## Result

Zero file drops; zero dropped TRACK-U rows / `pub mod` decls /
MODS/ROWS admits / `.gitignore` negations at any merge (label-set
subtraction vs both parents on all 16 contested-file instances);
every contested resolution a true union (resolve-to-one-side census
zero); all four B==P1 landings byte-identical to their lane heads;
zero committed conflict markers at every merge and at tip (the same
51 sanctioned marker-file set at every junction). END decls append
in merge order at tip; the TRACK-U END rows are singleton but
lane-anchored in position. TRACK-U `| `-rows walk 687 -> 696 across
the window (+9 lane rows), 697 with this lane's row.

## Findings

- **n-AM22-1 (n, healed)** -- END-decl comment-template drop class
  recurred: 9 `//` lines across 4 merges on 6 decl blocks
  (`75c67cb3` 1/1, `d3749bbe9` 6/3, `7e345cc36` 1/1, `d4e33ac60`
  1/1) -- all restored verbatim at parent positions, `heal
  (audit-22)` x6 marked on the decl lines.
- **n-AM22-2 (n, closed)** -- lane-internal fusion `a8da8c34c`
  dropped the feat lane's own 16-line decl-description head on
  r_w20_shell_interact; closed by rev-w20-shell-interact's
  F3-correction re-author (verified complete at tip; not live).
- **n-AM22-3 (n)** -- TRACK-U END-row chronology lane-anchored at
  `a8da8c34c`: the w20-shell-interact row precedes the rows of
  merges 1-3; positional union artifact, all rows singleton.
- **n-AM22-4 (n, healed)** -- census-arm drift recurred: two window
  lanes unioned stage_span re-aim provenance without a cell re-aim
  (+5 at `94ccdf77c`, +4 at `53fe01341`), leaving the loader arm 9
  lines behind live (4_984 vs 4_993); re-aimed `=> 4_993` in-lane.
- **n-AM22-5 (n)** -- inherited pre-window dup sets (TRACK-U labels
  x8 x2, `pub mod r_urt_rev1` x2, ROWS members x3 x2 -- all at
  `2b1cc2e03`) + authored single-line decl-template variants on
  three w20-net-traffic-family decls (authored shape, not drops).

## Verified claims (spot-checked re-derivations)

- Audit-21 heal persistence: the m-AM21-1 mechanisms (restored trio
  on r_corr_w19_vm_reset_op + relocated `heal (merge-w19-net-traffic)`
  annotation) and all 17 audit-21-restored `//` lines intact at tip;
  `heal (audit-21)` census 8.
- `stage_span` 4001 -> 4002 union re-aim arithmetic honest: union
  ELF demand re-measured from a release build = 97 PT_LOAD + 16
  stack + 1 DDENV = 114, inside fence 4002..4096.
- `rngprobe` CMDLINE drop honest: zero occurrences in the committed
  carrier log; committed-run citations byte-exact (exits 6398/6482
  at lines 46245/46672; w19 `pfprobe begin` at line 247798); the
  single uncommitted-run observation marked `uncommitted run 2` on
  both the doc and the sidecar (F3-correction verified).
- Merge `291acd510` clean-union reference: zero drops, zero surplus.
- `75c67cb3` cross-era junction honest: the corr-w19-second-boot
  lane branched pre-audit-21 yet the union kept P1's healed decls.

## Deliverables

`kernel/tests/r01a-host/src/r_audit_merge22.rs` (7 tests: survival
table / lane admissions / unions verified / heal_n_am22_1 /
heals_and_dedup / reaims_and_arithmetic / bookkeeping),
`kernel/logs/audit-merge-22/AUDIT-MERGE-22.md` (committed report),
this doc, TRACK-U `| audit-merge-22 |` END row, lib.rs admits
(sorted MODS + ROWS + END decl + the loader census-arm re-aim --
`Re-aim (audit-merge-22)` x4), `.gitignore`
`!kernel/logs/audit-merge-22/**`, sidecar
`kernel/logs/solo-integration/audit-merge-22.cmd.txt`, and the 6
heal-marked lib.rs restorations (9 union-dropped `//` lines). Zero
kernel/src, shared/, init/, vmm_smoke/, tools/ bytes.

Gates: serial `--lib` suite (paired base-vs-HEAD FAILED diff),
`bash tools/check-abi-freeze.sh`, `cargo check -p vmm_smoke
--target x86_64-unknown-none`, rustfmt on the pin file only --
verbatim tails in the sidecar.
