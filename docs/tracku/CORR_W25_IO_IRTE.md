# CORR-W25-IO-IRTE -- corrective leg closing F-IO-1/2/3

Lane `corr-w25-io-irte` at `wave1/integration` tip `c5fe9808c`
(resumed after the records-only `rev-corr-u31-rev1` +
`w25-audit-sched` merges; the audit itself merged at `ac73c9c31`
= PR #831) healing three of the five OPEN findings of the
record-only deep static audit `w25-audit-iommu` -- report
`docs/tracku/AUDIT_IOMMU.md`, verdict `0c / 0M / 3m / 2n`.
F-IO-4 (AMD-Vi mint journal) and F-IO-5
(`revoke_domain_mappings` empty-mappings mislabel) are out of
scope: their `defect_io4`/`defect_io5` pins stay armed red for
the next corrective lane, and their ledger rows keep
`fix lane pending`. The frozen audit pin's asserts were never
edited -- all three armed defect pins flip green via the real
literals.

## Findings

F-IO-1 (m) -- `enable_unit_ir` (kernel/src/iommu/intel_vtd.rs)
ran `IrEnable::run(regs)` -- the IRTA store + GCMD.SIRTP/IRE
commit -- BEFORE the `ecap_qi` capability gate. An IR-but-no-QI
unit armed hardware interrupt remapping at an orphaned all-zero
IRTE table while `unit.ir` stayed absent: hardware/bookkeeping
divergence, every MSI faults on a unit the manager believes has
no IR, and the final GCMD write carried the latched IES forward.

F-IO-2 (m) -- `release_msi_route` (kernel/src/iommu/mod.rs)
discarded `unprogram_msi_irte`'s result with `let _ =`: the
returned owner verdict carried no hardware-revert verdict, so a
failed index-selective IEC freed the band slot (and the door
the vector) beside a possibly-stale cached route.

F-IO-3 (n) -- the attach-side IRTE teardown arms
(`attach_gate_program_irte`'s verdict-refused arm +
`unprogram_irte_for_attach`'s tail) discarded
`unprogram_device_irte` results where the sibling
`unprogram_irte_under_lease` serial-logs the same residue class
-- a refused/unwound attach could keep a live sid claim plus a
possibly-stale cached entry with zero trace.

## Heals

F-IO-1: the `if !ecap_qi(caps.ecap)` refusal is hoisted to sit
directly after the `if !caps.caps.interrupt_remap` early
`Ok(None)` and before `ir_table_size_sel`,
`allocate_table_block`, `IrEnable::begin(true, irta, GCMD_SRTP,
POLL_LIMIT)` and `machine.run(regs)`. A refused unit now returns
`Err(IommuError::UnsafeToEnable)` before any register commit --
the IRTE table is never allocated, the unit never arms, and the
table's pages are never minted. The doc-comment's `Err`
contract now names the gate refusal.

F-IO-2: the `let _ =` is replaced by `if let Err(err) =`: on a
failed revert the arm serial-logs `[IOMMU][VT-d] route release
residue: revert ..`, still frees the band slot (a re-mint
re-writes and re-invalidates the slot, self-healing the
possibly-stale cached line), and returns `false` -- the
hardware-revert verdict folds into the owner verdict. `false`
is the fail-closed direction: the F-SD-6 door arm in
cap/space.rs already serial-logs on it and refuses the vector
free, and `drain_orphaned_msi_routes` frees the vector only on
`true`. The `-> bool` signature, owner-tag check ordering
(check < unprogram < free) and the happy-path free are all
preserved -- every frozen sibling pin's needles survive.

F-IO-3: both arms now classify the result like the sibling
`unprogram_irte_under_lease`: `if let Err(err) =
intel_vtd::unprogram_device_irte(..)` serial-logs
`[IOMMU][VT-d] gate refusal residue: IRTE teardown` /
`[IOMMU][VT-d] attach unwind residue: IRTE teardown`. The
`!lease.slot_preexisted()` provenance gate, the `Err(UnsafeToEnable)`
verdict and the `return;` early-outs are verbatim -- only the
swallowed result is classified. `let _ =
intel_vtd::unprogram_device_irte` count in mod.rs: 2 -> 0.

## Sweep (same miss class)

Every `let _ =` in the three iommu scope files was enumerated
(18 sites): none discards an unprogram/IEC/QI-submit verdict.

| file | `let _ =` sites | verdict discards |
|------|-----------------|------------------|
| kernel/src/iommu/mod.rs | 17 | 0 -- domain-existence probes (x5), `create_blocked_domain`, bounded `views.push`/`out.push`, silenced params (`bdf` x3, `space`, `dest_id`, `route`), `manager.push_unit`, advisory smoke-leg `manager.flush_iotlb()`, best-effort `unmap_fl` ledger clear |
| kernel/src/iommu/intel_vtd.rs | 1 | 0 -- bounded `pending.push(index)` inside the fault drain (capacity-bounded record) |
| kernel/src/iommu/amd_vi.rs | 0 | 0 |

Honest negatives: `manager.flush_iotlb()`'s `let _ =` is the
read-only smoke leg's advisory flush (a failure only degrades
the smoke, and the audit's honest-negative list already covered
the flush family); the `unmap_fl` discard is the best-effort
ledger clear the audit walked and did not file; the pushes are
capacity-bounded. None is an unprogram/invalidation verdict.

## Defect-pin flips (real literals, never edited asserts)

- `r_audit_iommu::defect_io1_qi_gate_after_ire_commit` --
  baseline RED at the resume tip (`run < qi`: the commit
  preceded the gate); post-heal GREEN: the pin's own parse
  finds `if !ecap_qi(caps.ecap)` before `machine.run(regs)` --
  and this pin additionally re-derives the full chain
  `interrupt_remap` < `ecap_qi` < `ir_table_size_sel` <
  `allocate_table_block` < `IrEnable::begin` < `machine.run`
  plus the `Err(UnsafeToEnable)` refusal before sizing.
- `r_audit_iommu::defect_io2_release_discards_revert` --
  baseline RED (`let _ = intel_vtd::unprogram_msi_irte` present
  inside the 4,000-char window); post-heal GREEN: zero
  occurrences; this pin re-derives the folded verdict
  (owner-check < `if let Err(err)` unprogram < residue log <
  `return false` < happy free; `-> bool` kept).
- `r_audit_iommu::defect_io3_attach_teardown_discards` --
  baseline RED (two `let _ = intel_vtd::unprogram_device_irte`
  sites); post-heal GREEN: zero; this pin re-derives three
  classified call sites (under-lease sibling + the two healed
  arms) and both new residue-log strings.

## Ambient reds at the lane tip (not this lane's findings)

- `r_audit_iommu::defect_io4_amd_map_unwind_no_journal` +
  `defect_io5_revoke_empty_reports_absent` -- ARMED for the next
  corrective lane (F-IO-4/5 out of scope); verified still armed
  at head (`!parent_slot`, `!journal_start`, DomainNotFound arm
  verbatim).
- `r_audit_iommu::defective_sites_verbatim_at_pin` -- asserts
  the pin-time defected shapes verbatim (`run < qi`, the `let _ =`
  msi literal, the 2-count device discards); integrator-owned
  re-aim at merge (the frozen-literal class every merge's
  janitorial pass carries).
- `r_audit_iommu::lexical_spine_recount` -- the 14-file scope
  census drifts 9,326 -> 9,384 (+58 heal lines).
- `r_audit_iommu::census_re_derived_at_pin_point` -- TRACK-U
  rows 1,247 -> 1,248 and `pub mod` decls 1,461 -> 1,462 by this
  lane's mandatory admits, kernel/src dir_loc 174,805 ->
  174,863 by the heal; its sites arm stays green (1,562+7 =
  1,569 -- this pin file carries ZERO `fn defect_` text, the
  needle is assembled).
- `r34_6::gate_created_slot_still_tears_down_on_refusal` --
  pins the flattened `let_=intel_vtd::unprogram_device_irte`
  literals inside both teardown arms; the calls survive
  classified (`ifletErr(err)=intel_vtd::unprogram_device_irte`
  flattened proof in-suite), only the discarded-result shape is
  gone -- same integrator re-aim class.
- `r34_6::gate_and_unwind_carry_the_lease_provenance` -- its
  `teardown` pos-needle is the same flattened
  `let_=intel_vtd::unprogram_device_irte` literal, so the
  ordering assert re-aims red with it; every other needle
  (`GateIrteLease::capture`, `program_device_irte`,
  `if!lease.slot_preexisted(){`, `IRTEpreservedbdf={}`) still
  resolves inside the healed arms -- same class.
- `r34_6::door_conditions_the_unstamp_on_released_held` --
  AMBIENT red at the resume tip c5fe9808c itself (its
  `dma_map_and_record` syscall literal in cap/space.rs /
  syscall/mod.rs predates this lane; verified red in the
  paired base leg). Not this lane's finding, untouched.
- Sibling live-census pins across the suite (rows/decls literal
  cells in every lane's census tests) drift by the documented
  every-lane +1/+1 class -- integrator-owned, never this lane's
  finding.

## Bookkeeping

- Ledger `docs/tracku/AUDIT_FINDINGS.md` rows F-IO-1/2/3:
  assignee `fix lane pending` -> `corr-w25-io-irte`, status
  stays `| OPEN |` (integrator flips to MERGED); the in-window
  ledger delta is exactly those three lines. F-IO-4/5 rows
  untouched.
- Audit doc `docs/tracku/AUDIT_IOMMU.md`: append-only
  `## Corrective addendum (corr-w25-io-irte)` at file END,
  `| F-IO-1 | CLOSED |` / `| F-IO-2 | CLOSED |` /
  `| F-IO-3 | CLOSED |`; frozen content (including
  `## Corrective addendum (reserved)`) verbatim.
- Pin module `kernel/tests/r01a-host/src/r_corr_w25_io_irte.rs`
  (7 tests): healed-shape re-derivations x3 + same-class
  `let _ =` sweep + literal window scope + append-only addendum
  check + live census + armed/expected-red disclosure +
  bookkeeping + US-ASCII.
- TRACK-U +1 END row `| corr-w25-io-irte |`; lib.rs x3 (sorted
  MODS seat `r_corr_w25_inotify` < `r_corr_w25_io_irte` <
  `r_corr_w25_io_uring` + pair-adjacent ROWS directly after
  `| audit-iommu |` + END `pub mod` decl + lane comment);
  `.gitignore` negations
  `!kernel/logs/corr-w25-io-irte/**/*.{log,txt}` (+ unbraced
  twins) + `!kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt`.
- Evidence `kernel/logs/corr-w25-io-irte/` (suite.txt,
  audit-flip-base.txt, audit-flip-head.txt, abi-freeze.txt,
  cargo-check.txt, fmt.txt) + sidecar
  `kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt`
  carrying verbatim command tails.

## Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_io_irte`
- `cargo test --lib r_audit_iommu` -- paired legs: defect_io1/2/3
  RED at the resume tip, GREEN at head via real literals;
  io4/5 + frozen-shape cells expected-red.
- `cargo test --lib r34_6` -- paired legs: base 1 red
  (`door_conditions...`, ambient), head 3 reds
  (+ `gate_created_slot...` + `gate_and_unwind...`, the
  flattened-`let_=` re-aim class).
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features iommu-program` -- clean (0 errors).
- `rustfmt --edition 2021` on the own pin file + US-ASCII.

PR base `wave1/integration`. Do NOT merge.
