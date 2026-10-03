# AUDIT_MERGE_21 -- first-parent merge-fidelity audit over `e1ea4a785..0faa97bd7`

Lane `audit/merge-21` (PR base `wave1/integration`) -- the merge-fidelity
audit of the integrator window since audit-merge-20's coverage tip:
14 first-parent merges + 1 non-merge first-parent heal (`38a3dfb8b`),
covering the corr-deep-audit-2, corr-w19-reset-trampoline,
w19-reset-stack-underrun, w19-net-traffic, w19-second-boot,
w19-rng-bind, w19-probe-wedge, the three rev legs, and the three
corr-w19 corrective legs -- plus the audit-merge-20 landing itself
(`179adc017`) per lane convention.

Verdict: **0c/0M/1m/4n** -- third consecutive fully marker-free
window. The committed per-merge report is
`kernel/logs/audit-merge-21/AUDIT-MERGE-21.md` (census table,
contested-file verification, findings); this doc is the lane summary.

## Result

Zero file drops; zero dropped TRACK-U rows / `pub mod` decls /
MODS/ROWS admits / `.gitignore` negations at any merge (label-set
subtraction vs both parents on all 32 contested-file instances);
every contested resolution a true union (resolve-to-one-side census
zero); all side-only resolutions byte-identical; zero committed
conflict markers at every merge and at tip. END decls and END rows
append chronologically; every semantic union keeps both sides'
machinery live at tip. TRACK-U `| `-rows walk 672 -> 685 across the
window (+13 lane rows), 686 with this lane's row.

## Findings

- **m-AM21-1 (m)** -- committed-pin regression at `64bcf1513`: the
  union re-dropped the three lines audit-20 restored on
  `r_corr_w19_vm_reset_op`'s END-decl block AND inserted the
  junction annotation between the healed blank separator and
  `// w19-vm-reset-op`, silently flipping
  `r_audit_merge20::heal_n_am20_1_decl_templates_restored` red across
  `64bcf1513..0faa97bd7`. First recorded instance of a merge breaking
  a committed green pin -- the union resolver cannot distinguish
  healed lines from authored template lines, and an honest insertion
  breaks adjacency needles like a drop. Restored verbatim +
  annotation relocated under `pub mod r_audit_merge19;`; re-greened
  at tip.
- **n-AM21-1 (n)** -- END-decl comment-template drops recurred: 17
  `//` lines across 3 merges (`abca8763c` 7 lines / 3 blocks,
  `64bcf1513` 9 / 5, `f9578c0e2` 1 / 1) on 8 decl blocks -- all
  restored verbatim at parent positions, `heal (audit-21)` x8 marked
  on the decl lines.
- **n-AM21-2 (n)** -- inherited pre-window dup sets carried unchanged
  (TRACK-U labels x8 x2, `pub mod r_urt_rev1` x2, ROWS members x3 x2 --
  all at `e1ea4a785`; screened, not healed) + integrator-owned census
  drift (rows 685->686, users 122->123, `heal (audit-21)` x8 new).
- **n-AM21-3 (n)** -- topology: `f6dcccba1` self-fusion re-chains
  `13b9cdf54` into second-parent ancestry; five B==P2
  P2-contains-union landings (result tree identical to the lane
  head's); `64bcf1513`'s m-AM20-class decl junction (P2 pre-heal bare
  `pub mod r_audit_merge19;` vs P1 heal-marked) resolved honestly
  in-commit with annotation.
- **n-AM21-4 (n)** -- census-arm drift, healed: four window lanes
  unioned loader growth without a census-cell re-aim (+6
  corr-w19-reset-trampoline, +13 w19-reset-stack-underrun, +10
  w19-second-boot, +6 w19-rng-bind), leaving the loader arm 35
  behind live (4_949 vs 4_984). Bookkeeping drift the unions
  carried, not a union defect -- no green pin flipped
  (merge_unions_verified was already drift-red on its frozen
  row-census literal). Re-aimed `=> 4_984` + provenance note.

## Verified claims (spot-checked re-derivations)

- `merge-corr-w19-rng-bind` crs_window_both_states_rederived re-aim:
  the re-aimed literals exist at tip -- `DWordMemory` doc literal
  `CRS_MEM_MIN..0x3FFFFFFF`, offset consts 137/141/149,
  `CRS_MEM_WIN_MAX = 0x3FFF_FFFF`, the three `put_u32` patcher
  writes, `emit_all(.., crs_mem_min)`; both emit_all call sites pass
  `plan.ram_size`. Pin green at tip.
- loader.rs domain-stack/stage-span arithmetic: vmm arm 16 (the
  w19-reset-stack-underrun bound, confirmed w19-second-boot, covering
  rng-bind's solo 12) + stage_span `3888..4001` -- the declared
  union demand 113 re-measured this lane from a release build: 96
  PT_LOAD pages + 16 stack + 1 DDENV == 113, inside the fence.
  Honest.
- Integrator heal `38a3dfb8b`: single-file pair on
  `r_w14_userfault_thread7.rs`, literal 8 -> 16 with
  `Re-aim (merge-w19-reset-stack-underrun)` mark. Honest.
- `64bcf1513` junction annotation honest: `pub mod r_audit_merge19;`
  singleton at tip on the heal-marked copy.
- Surplus-line review: every flagged line is authored integrator
  text (the `64bcf1513` heal annotation + 1 blank, the `8c47187e5`
  arm-cover comment, the `4a02bf576` fused doc narrative 13 -> 14
  lines). Zero fabricated bytes.

## Deliverables

`kernel/tests/r01a-host/src/r_audit_merge21.rs` (7 tests: survival
table / lane admissions / unions verified / heal_n_am21_1 /
heals_and_dedup / reaims_and_arithmetic / bookkeeping),
`kernel/logs/audit-merge-21/AUDIT-MERGE-21.md` (committed report),
this doc, TRACK-U `| audit-merge-21 |` END row, lib.rs admits
(sorted MODS + ROWS + END decl + the loader census-arm re-aim --
`Re-aim (audit-merge-21)` x4), `.gitignore` `!kernel/logs/
audit-merge-21/**`, sidecar
`kernel/logs/solo-integration/audit-merge-21.cmd.txt`, and the 8
heal-marked lib.rs restorations + junction-annotation relocation.
Zero kernel/src, shared/, init/, vmm_smoke/, tools/ bytes.

Gates: serial `--lib` suite (paired base-vs-HEAD FAILED diff),
`bash tools/check-abi-freeze.sh`, `cargo check -p vmm_smoke
--target x86_64-unknown-none`, rustfmt on the pin file only --
verbatim tails in the sidecar.
