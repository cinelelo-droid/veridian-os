# rev-w25-fix-loader-spawn -- hostile review of merged fix-w25-loader-spawn

Lane: `rev/w25-fix-loader-spawn` (hostile independent review of the merged
fix lane `fix-w25-loader-spawn`, merged as PR #779).

Reviewed at: fused `wave1/integration` tip `a3dd5060e352d6a8793ef5a0dccd772c845c74e5`
("fix-w25-fault-entry: R0_14 cells re-derived post-merge"). Merge under review:
`5b3807f283af763d73c70182cc578f1b43ac8541` (parents `587ba83875e3be3a25c2917d9bee4d17efec7f16`
+ lane tip `38b8da375b0d3480be40c3032faaff609b8fe1d0`; lane heal commit
`f0861070da985cc8650f3292fb9571730ad715b9`; ledger flip `31f604dce`).

Sources re-derived from the merged tree, not the merge message: audit doc
`docs/tracku/AUDIT_LOADER_SPAWN.md` (F-LS-1..7), fix doc
`docs/tracku/FIX_W25_LOADER_SPAWN.md`, ledger `docs/tracku/AUDIT_FINDINGS.md`,
audit pin `r_audit_loader_spawn` (510 lines, 16 tests), fix pin
`r_fix_w25_loader_spawn` (640 lines, 12 tests), the healed kernel sources, and
`git` truth for the union.

**VERDICT: CLEAN -- 0c/0M/0m/1n** (F-LSR-1 queued for a corr lane). All seven
claimed closures re-derive as real mechanisms at the merged tip; no residual
unhealed path of the same class found; the integrator's junction heals are
honest. The one finding is a records-side census drift, not a production or
lane defect.

## Per-finding re-derivation (the claims vs the merged tree)

| Finding | Sev | Claim verified | Mechanism in the merged tree |
|---|---|---|---|
| F-LS-1 | M | YES | `kernel/src/syscall/mod.rs`: the r8 cspace-root override arm does `lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)`, then `match`es the resolved cap on `cap.has_right(CapRights::GRANT)` -- a non-GRANT cap logs `cspace-root override requires a GRANT-right CNode cap` and returns `u64::MAX`. Same gate `resolve_source_grantable` (cap/space.rs:3649) enforces for CNODE_COPY/MINT. No other door installs a caller-supplied CNode root. |
| F-LS-2 | m | YES | `spawn_component` (consumer.rs) opens with a fail-closed gate: non-empty `spec.grants`, any specified `runtime.memory_limit`/`cpu_limit`/`storage_limit`, or nonzero `isolation.mmio_count()`/`irq_count()` returns `Err(ManifestError::DeclaredPolicyUnimplementable)` BEFORE any frame allocation. Variant + reason `cm-declared-policy-unimplementable` wired in validator.rs. `isolation.domain_id` lands on `BootedComponent.isolation_domain`. The inert "Phase-6 mint leg" fabrication path is gone entirely. |
| F-LS-3 | n | YES | loader/mod.rs:205 `let Some(vspace_generation) = register_vspace_record(pml4_frame, cspace_root.object_handle(), 0) else` -- the else arm destroys the cspace handle, PMM-frees the frame, returns `Err("[LOADER] vspace record registration refused")`. Positioned before `build_and_map_root_vspace`, so every later unwind leg can name the incarnation. |
| F-LS-4 | n | YES | `spawn_user_process() -> Result<InitThreadIndices, &'static str>`; `unwind_init_spawn(pml4_frame, vspace_generation, threads, cspace_root)` runs delete_thread -> destroy_cspace_handle -> generation-exact `destroy_vspace` in that order. `map_user_stack` and `inventory::publish` are `Result<(), &'static str>` and free their own frames on Err. `loader/mod.rs` + `loader/inventory.rs` carry ZERO `.expect(`/`panic!`/`.unwrap()`. main.rs keeps the single documented commit point `.expect("init spawn failed after transaction-complete unwind")`. |
| F-LS-5 | n | YES | `BOOTED_COMPONENT_REGISTRY: spin::Mutex<Option<BootSet>>` + install-once `install_booted_components` (Err(set) on second call) + public `booted_component_count`/`booted_component_by_name`/`booted_component_by_thread`. main.rs's `Ok(set)` arm installs the set and logs the count read back from the registry. |
| F-LS-6 | n | YES | Both doors resolve operand cptrs in `caller_root.id` (mod.rs:3035 `:resolve_ipc_buffer_frame(caller_root.id, frame.rsi)`; mod.rs:3146 `resolve_bound_notification(caller_root.id, ...)`). Resolvers tightened: frame requires READ|WRITE|GRANT (space.rs:13788 window), notification READ|GRANT (space.rs:14453 window). `ensure_tcb_target_isolation` (syscall/helpers.rs:252) still consulted on both arms. |
| F-LS-7 | n | YES | `create_managed_user_thread` params renamed `inherited_cspace: Capability` / `inherited_vspace: PhysAddr` and carry the documented disposition: maximal-sharing inherit stays the frozen ABI row-19 contract; the r8 GRANT-gated override + r10 registered vspace are the mandatory restrict step before `SYS_TCB_START`. Documented-not-coded per the finding's own option set -- acceptable. |

## Residual hunt (same class, elsewhere)

- F-LS-6 class (operand cptr resolved in a foreign root): swept every
  `resolve_*`/`lookup_slot_cap` operand-resolve call in the syscall dispatch --
  none resolve inside `target_root` at tip. The sibling bind-notification door
  was healed in the same commit.
- F-LS-1 class (un-gated root install): the r8 arm is the only door that
  installs a caller-supplied cspace root; `configure_user_thread`'s internal
  `set_cspace` is only reached through the gated arm.
- F-LS-3/4 class (discarded Result / panic legs): every
  `register_vspace_record` call site (loader let-else, consumer match,
  helpers->vspace-create match) checks the return; the loader spawn surface is
  panic-free.
- F-LS-5 class: the registry is write-once with one install site.
- Lane-side blemish, healed: the fix lane's ledger edit had over-stamped the
  `Fix` cell of the F-IRQ and F-FE rows with `fix-w25-loader-spawn` (a too-broad
  sed). The merge's stale-dup dedup kept the `MERGED (PR #778)` F-IRQ copies and
  the subsequent #780 flip healed the F-FE cells; no wrong attribution reached
  the tip. Recorded here as an observed junction artifact, not charged.

## Integrator heals (merge 5b3807f28 + flips 31f604dce / a3dd5060e region)

- Union honesty: `git rev-list --parents -n1` gives [P1, P2];
  merge-base(f0861070d, P2) == f0861070d so P2 descends from the heal commit.
  kernel/src drift P1->merge is exactly the lane's eight declared files; every
  merge line on a kernel/src file is a line-set union of P1 and P2 (zero
  foreign lines, zero lost heal lines). On records surfaces the only foreign
  lines are the integrator's own disclosed re-aim text (census literals,
  `sha256` manifest rows, R0_14 cell comments).
- Stale-dup ledger dedup: the lane carried stale `F-IRQ-1..10 | OPEN` copies;
  the merge kept P1's `MERGED (PR #778)` rows -- correct copies kept.
- Pin re-aims: `r_audit_loader_spawn` defect_ls* needles now name healed
  literals (`caller_root.id`, `let Some(vspace_generation)`, the GRANT gate,
  `BOOTED_COMPONENT_REGISTRY`, `inherited_cspace`, refusal strings) -- all
  live-true, and the defect pins are GREEN at tip.
- Census recounts: TRACK-U 1,195 `| ` rows, lib.rs 1,408 `pub mod ` decls,
  1,313 `fn defect_` sites, dir_loc(`kernel/src`) 170,970 -- the audit pin's
  assertions are all live-true (module re-run green modulo the ambient
  bookkeeping reds below).

## Ambient disclosures (not charged)

- `r_audit_loader_spawn::findings_rows_present` still pins `| OPEN |` text and
  `r_fix_w25_loader_spawn::{fix_findings_verbatim,fix_audit_pin_untouched_and_flips}`
  still pin pre-merge/pre-re-aim text -- RED at tip. This is the same ambient
  post-merge bookkeeping class every merged audit/fix sibling carries
  (`r_audit_irq_ipi`, `r_audit_fault_entry`, `r_audit_loader` identical), not
  the merge's declared expected-red set.

## Findings

| ID | Sev | Description | Site |
|---|---|---|---|
| F-LSR-1 | n | `docs/ring0/R0_14_TCB_STATEMENT.md` total cell reads **170,969** but the live `dir_loc("kernel/src")` recount is 170,970 -- the fault-entry merge's re-aim under-counted by one (unterminated-file edge; same miss class as w25-audit-fault-entry's 169_157/169_158). The audit pin's own `dir_loc` 170,970 assertion is live-true, so the doc cell is the stale side. | `docs/ring0/R0_14_TCB_STATEMENT.md` **total** row |

Expected-red pin `defect_n_lsrev1_r014_total_cell_stale` asserts the corrected
live recount; flips green when a corr lane re-derives the cell.

## Bookkeeping

TRACK-U +1 END row `| w25-loader-spawn-rev |`; lib.rs x3 (sorted MODS seat
`r_rev_w25_fix_loader` < `r_rev_w25_fix_loader_spawn` < `r_rev_w25_fix_pci_config`,
sorted ROWS `"| w25-loader-spawn-rev |"` after `"| w25-loader-spawn |"`, END decl
`pub mod r_rev_w25_fix_loader_spawn;`); `.gitignore` negations
`!kernel/logs/rev-w25-fix-loader-spawn/**/*.{log,txt}` + unbraced twins +
`!kernel/logs/solo-integration/rev-w25-fix-loader-spawn.cmd.txt`; ledger row
F-LSR-1 appended under a new `## rev-w25-fix-loader-spawn findings` section.
ZERO production bytes -- review records only.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_rev_w25_fix_loader_spawn`
+ `bash tools/check-abi-freeze.sh`. Verbatim tails in the sidecar
`kernel/logs/solo-integration/rev-w25-fix-loader-spawn.cmd.txt`.

## Corrective addendum (corr-w25-lsr-doccell)

| id | status | closure |
|---|---|---|
| F-LSR-1 | CLOSED | `docs/ring0/R0_14_TCB_STATEMENT.md` **total** row LoC cell re-derived to the pin-asserted live recount `**173,581**` at corr tip `d298fd295` (the doc's own dir_loc recipe: `wc -l` over `kernel/src/**/*.rs` +1 per unterminated/non-UTF-8 file -- `test.rs` edge included). The sweep also re-derived the row's sibling census cells (unsafe `682` -> `830`, `asm!` `153` -> `171`) and every other stale live-claim census cell across section 3/section 3.1/section 4.1/section 4.2 (full heal list + honest-negatives in `docs/tracku/CORR_W25_LSR_DOCCELL.md`). |

Defect pins: `fn defect_n_lsrev1_r014_total_cell_stale` in
`kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs` (pin file
untouched -- frozen review window) flips green via the real healed
`**173,581**` literal: the pin computes `want` from a live `dir_loc`
recount and asserts the `| **total**` line contains it. Two older
expected-red census pins flip green under the same heals:
`defect_n_ldrrev1_r014_cluster_cells_stale`
(`kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs`) -- `loader/`
1,027 -> 1,190 and `component/` 18,053 -> 18,495 now equal live
`dir_loc` recounts -- and `defect_n_w5sn_rev1_r014_cluster_census`
(`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs`) --
`cap/` -> 19,854 and `syscall/` -> 12,343 re-derived to bare numeric
cells so the pins' positional LoC parses succeed again.
