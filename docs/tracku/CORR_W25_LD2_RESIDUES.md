# CORR-W25-LD2-RESIDUES -- corrective leg closing F-LD2-2 + F-LD2-4 + F-LD2-5

Lane `corr-w25-ld2-residues` at `wave1-integration` tip
`bed02437b` (already carrying the `audit-w25-loader` merge and
the sibling corrective lane `corr-w25-ld2-bootinfo`) healing
the three `n` OPEN findings of the second-wave hostile audit
of `kernel/src/loader/` -- report
`docs/tracku/reviews/w25-audit-loader.md`, verdict
0c/0M/2m/3n. REAL heal: production-code changes in
`kernel/src/loader/elf.rs`, `kernel/src/component/ustar.rs`,
`kernel/src/component/consumer.rs` and `kernel/src/main.rs`;
the armed review defect pins
`r_audit_loader2::defect_ld2_2` / `defect_ld2_4` /
`defect_ld2_5` flip green via real literals -- their asserts
were never edited. The two `m` findings (F-LD2-1 initramfs
phys-window provenance, F-LD2-3 spawn BootInfo boundaries)
stand healed+merged by the sibling lane.

## F-LD2-2 (n) -- user-VA lower bound

Every `load_elf` vaddr gate was upper-only:
`start_vaddr >= USER_SPACE_LIMIT`, `end_vaddr > USER_SPACE_LIMIT`,
`e_entry >= USER_SPACE_LIMIT`, plus `vaddr_overlaps_reserved`
covering only high reserved bands. A PT_LOAD at `p_vaddr = 0`
therefore mapped the user NULL page, and `e_entry = 0` inside
a PF_X byte range armed `entry_in_exec_segment` -- the
conventional empty low-VA/NULL region was no longer
guaranteed (fail-loud -> fail-silent on userland null
derefs).

### Heal

`MIN_USER_VA: u64 = 0x400000` (elf.rs:59) -- the user-VA
floor every shipped userland image links at (each `*.ld`
carries `. = 0x400000`, init.elf's LOAD segment included) --
joins both gates. The PT_LOAD arm refuses a segment start
below the floor (`if start_vaddr < MIN_USER_VA`, :281)
before the ceiling check, and the entry arm refuses
`e_entry < MIN_USER_VA` (:466) before the PF_X byte-range
arm can legitimize it. `[0, 0x400000)` stays the unmapped
guard band: a userland null/near-null deref faults instead
of landing on an armed page. The ceiling literals and the
reserved-window consult stand verbatim.

## F-LD2-4 (n) -- install-refusal teardown

`install_booted_components` refusal orphans live+armed
components: `Err(set)` hands the BootSet back to `main`,
whose `Err(_) =>` arm printed
`"[CM] component registry install refused"` and dropped the
set -- every component stayed scheduled and armed (thread,
cspace root, registered vspace) but unreachable via the
registry (`booted_component_by_*` / domain teardown).

### Heal

The `Err(returned)` arm now runs
`crate::component::consumer::rollback_spawned(&returned)`
(main.rs:1945) before the refused print --
`rollback_spawned` is the shared per-component
`teardown_booted_component` loop every other consume path
rides, promoted `pub(crate)` (consumer.rs:941) so the arm
can reach it. A refused install unwinds each armed
component rather than dropping armed residue the registry
can never reach; the install-once contract
(`if registry.is_some() { return Err(set); }`) stands
verbatim.

## F-LD2-5 (n) -- ustar prefix consult

`find_file` was ustar-prefix-blind: it compared only
`header[0..name_len]` (name field) against the needle and
never consulted the prefix field `header[345..500]` -- a
member stored as `sub/manifest.vcmf` matched a top-level
`"manifest.vcmf"` lookup (over-match), and a real top-level
twin beside a prefixed member then made the archive
ambiguous -> `None` (over-refusal).

### Heal

Inside the verbatim name-match arm the prefix field is now
consulted: `let prefix_len = header[345..500].iter().
position(|&b| b == 0).unwrap_or(155)` (ustar.rs:75) and the
match requires `prefix_len == 0` (:80) before the
`found.is_some()` dup guard runs. A prefix-bearing member
can neither alias a bare-name lookup nor duplicate-count
against a true top-level member; two real top-level twins
still refuse as ambiguous. The frozen
`if &header[0..name_len] == name.as_bytes() {` compare
stands verbatim.

## Discipline kept

* Zero edits to the review pin `r_audit_loader2` and zero
  edits to the review doc's findings -- closure is the
  append-only `## Corrective addendum
  (corr-w25-ld2-residues)` (three `| CLOSED |` rows) at the
  doc's END, after the sibling addendum.
* Ledger rows keep `| OPEN |` -- the integrator flips to
  `| MERGED |`; the fix-lane cells now name this lane.
* R0_14 re-aims carry `Re-aim (corr-w25-ld2-residues)`
  provenance newest-first: `loader/` 1,278 -> 1,300 (+22
  elf.rs floor legs, bare-first positional form kept),
  `component/` 18,495 -> 18,509 (+14 ustar/consumer legs),
  `top-level` 8,345 -> 8,358 (+13 main.rs legs),
  `**total**` 175,270 -> 175,319 (+49 heal legs; unsafe/asm
  cells untouched -- the heals add zero of either).
* Pin module
  `kernel/tests/r01a-host/src/r_corr_w25_ld2_residues.rs`:
  healed-literal re-derivations + behavioral models +
  frozen review-pin verbatim + window identity +
  declared-surfaces scope + LIVE census cells
  (TRACK-U rows 1,257 / `pub mod ` decls 1,471 /
  `fn defect_` sites 1,603+0 / kernel/src dir_loc 175,319 /
  arch 21,661) + corr bookkeeping + US-ASCII; ZERO
  `fn defect_` occurrences (assembled needles), ZERO
  defect_* pins minted.
* TRACK-U +1 END row `| corr-w25-ld2-residues |`; lib.rs x3
  (sorted MODS `r_corr_w25_ld2_bootinfo` <
  `r_corr_w25_ld2_residues` < `r_corr_w25_lsr_doccell` +
  pair-adjacent ROWS after `| audit-w25-loader |` + END
  `pub mod` decl + lane comment); `.gitignore` negations
  `!kernel/logs/corr-w25-ld2-residues/**/*.{log,txt}`
  (+ unbraced twins) +
  `!kernel/logs/solo-integration/corr-ld2-residues.cmd.txt`.
* Evidence `kernel/logs/corr-w25-ld2-residues/` + sidecar
  `kernel/logs/solo-integration/corr-ld2-residues.cmd.txt`
  carrying verbatim command tails.
* Ambient reds disclosed, not healed: the every-lane census
  class (+1 row / +1 decl / +49 dir_loc net) and the
  frozen-pin census/spine cells a real heal invalidates are
  integrator-owned re-aim surface; `kernel/src/loader/elf.rs`
  rides the tree CRLF-carried, preserved verbatim.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_corr_w25_ld2_residues` -- own pins green.
* `cargo test --lib r_audit_loader2` -- defect_ld2_2 +
  defect_ld2_4 + defect_ld2_5 flip green via real literals;
  defect_ld2_1 + defect_ld2_3 stay green via the sibling
  heal; the census/spine re-aim class disclosed above.
* `cargo check -p veridian-kernel` (default legs) +
  `cargo check -p veridian-kernel --features
  component-manifest --target x86_64-unknown-none` (CM leg)
  -- clean.
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the own pin file only.
* Marker scan `^(<{7}|>{7}|\|{7})` empty on touched files.
* US-ASCII on every authored file.

PR base `wave1-integration`; the lane does not merge its own
PR.
