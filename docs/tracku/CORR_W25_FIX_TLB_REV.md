# CORR-W25-FIX-TLB-REV -- corrective leg for rev-w25-fix-tlb-liveness

Lane `corr-w25-fix-tlb-rev`, branch `corr/w25-fix-tlb-rev`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`562c23202` (which carries the review merge itself -- PR #767,
`rev-w25-fix-tlb-liveness`).

Review doc: `docs/tracku/reviews/fix-tlb-liveness.md`
(verdict REVISE -- 0c/0M/0m/3n). This lane heals F-FTLB-REV-1 and
F-FTLB-REV-2, the two open production findings. F-FTLB-REV-3 was
already healed by the integrator in the merge's union window -- the
F-TLB-4 ledger row is clean at the merged tip and
`defect_n_ftlb_rev3_ledger_row_cell_split` is green at this lane's
base -- so it is verified here, not re-edited.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_tlb_rev.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-tlb-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-tlb-rev/`.

## F-FTLB-REV-1 (n) -- quarantine-bypass re-add leg

`mark_tlb_cpu_offline` (tlb.rs) clears the CPU's ONLINE bit and
records the eviction in `QUARANTINED_TLB_CPUS`, making an
ack-deadline eviction terminal for the boot -- but
`register_online_cpu_index` re-added `ONLINE_TLB_CPUS.fetch_or(bit)`
with zero consult of the quarantine set (it had no readers anywhere
in kernel/src). The re-add leg is not hypothetical: `publish_tlb`
inside the AP commit chain is certified idempotent for duplicate
concurrent execution via `help_commit_chain` (smp.rs:2289-2291), so
a retry/duplicate run of the chain re-ORs the ONLINE bit and the
wedged CPU rejoins every later `target_mask` -- exactly the poison
mode F-TLB-5's deadline+quarantine heal meant to end.

Heal: the re-add leg consults `QUARANTINED_TLB_CPUS` and refuses the
resurrection. Semantics picked from the surrounding quarantine
protocol -- the eviction record states "a CPU that cannot
acknowledge a shootdown cannot safely remain a shootdown target",
i.e. terminal for the boot, not advisory:

- The ONLINE bit is never re-OR'd once the CPU is quarantined; the
  quarantine record stays the observable truth.
- The refusal returns `Ok(())`, not `Err` -- `publish_tlb` is an
  infallible `Fn()` commit-chain effect whose `.expect("R2 AP
  logical ID exceeds the fixed four-CPU TLB topology")` cannot
  propagate an error; surfacing Err would panic the helper chain.
  Semantically the leg is already resolved: this CPU's online state
  is "evicted".
- ACTIVE/PENDING records still publish before the refuse -- they
  are the fail-closed evidence the destroy consult reads, and a
  still-executing quarantined CPU keeps them accurate.
- A post-`fetch_or` recheck undoes our own bit
  (`ONLINE_TLB_CPUS.fetch_and(!bit, AcqRel)`) when a quarantine
  lands in the check..OR gap -- the race cannot silently
  resurrect either: whichever of our OR or the eviction's clear
  lands last, the bit ends clear.
- `note_cpu_online` is skipped on both refuse legs.

Verified by `corr_rev1_quarantine_consult_refuses` +
`corr_rev1_readd_leg_is_real_and_infallible` and the green flip of
`defect_n_ftlb_rev1_quarantine_readd_leg`.

## F-FTLB-REV-2 (n) -- phase-equality re-verify drops valid acks

The post-snapshot re-verify inside `handle_tlb_shootdown_ipi` tested
`REQUEST_STATE.load(Acquire) != state` -- phase equality, not
request identity. Between the accept-set snapshot and the recheck,
the request's own monotonic transitions (Published->IpisSent at
:670, IpisSent->WaitingForAcks at :679) legitimately move
REQUEST_STATE under a stalled handler (SMI/NMI/nested-IRQ in the
~30-400-cycle window), so the check false-bailed on a healthy
same-request sample: the handler returned without invalidating or
acking, the coordinator hit the deadline, and a live CPU was
quarantined at :701-711. Composes with REV-1 (resurrect the wedged,
evict the healthy).

Heal: the re-verify gates on request identity,
`REQUEST_ID.load(Ordering::Acquire) != id` -- the same check
`acknowledge_local` performs before accepting a bit. A republish
moves PUBLISH_SEQ (caught by the seq recheck) and rewrites
REQUEST_ID (caught here); a terminated-without-republish request
keeps its id, so this arm can then only waste one redundant CR3
reload and a stale bit still cannot land (the ack re-verifies the
same id). The ShootdownModel spec mirror converges: its
`acknowledge` always accepted the whole live window and never had a
phase-equality analog -- production now matches.

Verified by `corr_rev2_identity_reverify` +
`corr_rev2_model_mirror_converges` and the green flip of
`defect_n_ftlb_rev2_state_reverify_bail`.

## F-FTLB-REV-3 (n) -- ledger row cell split

The integrator healed the `||` split in the merge's union window:
the F-TLB-4 row is six cells at the merged tip and
`defect_n_ftlb_rev3_ledger_row_cell_split` is green at this lane's
base. Verified by `corr_rev3_integrator_healed_at_base`; the lane
carries no edit to the ledger (finding rows stay `| OPEN |` for the
integrator to flip at merge).

## Re-aims

None. Zero edits to `r_rev_w25_fix_tlb_liveness.rs` (dispatch rule:
the defect pins assert the healed literals and flip green on the
production heal alone), zero edits to `r_audit_tlb_liveness.rs`,
`r_fix_w25_tlb_liveness.rs`, and `docs/tracku/AUDIT_FINDINGS.md`.

## Head-only reds this lane legitimately drifts (integrator-owned
## re-aim class, disclosed)

- `r_rev_w25_fix_tlb_liveness::census_cells_live_at_merge` -- its
  live recounts enumerate lane surfaces: TRACK-U rows 1,182 ->
  1,183 (+1 END row), `pub mod` decls 1,395 -> 1,396 (+1 END decl),
  audit deep-walk scope 1,508 -> +30 (tlb.rs heal adds lines),
  kernel/src loc 169,101 -> +30. The defect-site cell (1,223) stays
  green -- this file carries zero `fn defect_` sites.
- `r_rev_w25_fix_tlb_liveness::rev_bookkeeping` -- asserts the rev
  decl is the lib.rs END decl; this lane's decl supersedes it
  (successor-admit convention).
- `r_audit_tlb_liveness::lexical_recount` +
  `census_re_derived_at_pin` -- same census cells (1,508 scope /
  169,101 loc / 1,182 rows / 1,395 decls).
- `r_audit_tlb_liveness::defective_sites_verbatim_at_pin` +
  `r_fix_w25_tlb_liveness::fix_tlb2_handler_epoch_seqlocked` --
  stale-literal class: both assert the superseded
  `REQUEST_STATE.load(Ordering::Acquire) != state` re-verify is
  present; the F-FTLB-REV-2 heal replaces it with the identity
  gate. Their epoch-read count floors (>=3 loads) still hold --
  the identity re-verify contributes a third load.
- Sibling self-purity class: prior lanes' frozen
  `corr_scope_*`-style pins that enumerate only their own
  declared files trip on this lane's new surfaces -- head-only
  reds, green again at merge.

## Surfaces

Production: `kernel/src/mm/tlb.rs` (register_online_cpu_index
quarantine consult + refuse + recheck-undo;
handle_tlb_shootdown_ipi identity re-verify).

Records: `docs/tracku/reviews/fix-tlb-liveness.md` (append-only
`## Corrective addendum (corr-w25-fix-tlb-rev)`),
`docs/tracku/CORR_W25_FIX_TLB_REV.md` (this doc),
`kernel/tests/r01a-host/src/r_corr_w25_fix_tlb_rev.rs` (pin),
`kernel/tests/r01a-host/src/lib.rs` (sorted MODS + pair-adjacent
ROWS + END decl + comment), `TRACK-U-NATIVE-USERLAND.md` (+1 END
row), `.gitignore` (evidence + sidecar negations),
`kernel/logs/solo-integration/corr-w25-fix-tlb-rev.cmd.txt`,
`kernel/logs/corr-w25-fix-tlb-rev/` (gate receipts).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
CARGO_TARGET_DIR=/tmp/cargo-hm-merge cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_fix_tlb_rev`
-- own module green; rev module re-run flips the two healed defect
pins green (rev3 already green at base);
`cargo check -p veridian-kernel --target x86_64-unknown-none`;
`bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021` on the
pin; US-ASCII on authored surfaces. Verbatim tails in the sidecar.
