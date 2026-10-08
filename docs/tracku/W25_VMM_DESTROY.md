# w25-vmm-destroy -- never bail mid-walk (F-VMM-5)

Kernel-src fix lane under the dispatch's audit grant. Branch
`fix/w25-vmm-destroy`, PR base `wave1/integration` (branched off
tip `8c695e05a`).

## Finding and fix

### F-VMM-5 (P2) -- mid-walk Err leaks the un-walked tail permanently

`destroy_vspace` tombstoned FIRST -- the CREATED_VSPACES registry
record is released and `note_vspace_destroyed` writes the
destruction tombstone -- and only then walked the page tables.
A mid-walk `return Err` (the `huge leaf in user half (unsupported)`
bailout on each of the three PS arms, or any `?` inside the walk)
left a tombstoned root whose un-walked tail was unresumable: a
retried destroy refuses at the tombstone gate
(`vspace already destroyed`), so the tail LEAKED permanently,
bounded only by the VSpace's resident set. The code named this
honestly in the F-MEM-REV-1-5 comment.

**Ruling** (integrator, recorded in AUDIT_FINDINGS.md): never bail
mid-walk.

**Fix** (`kernel/src/mm/vmm.rs` destroy path only):

1. Pre-tombstone refusals stay `Err` -- `invalid VSpace root`,
   `vspace incarnation required`, `cannot destroy the active
   VSpace`, `vspace incarnation superseded`, `vspace already
   destroyed`, `vspace incarnation unknown`, and the
   active-on-a-CPU guard. Unchanged.
2. Once the tombstone commits, the walk runs to completion. Every
   unrecoverable entry is classified deferred-leak instead of
   failing: `DestroyVSpaceReport` gained `pub deferred_leaks:
   usize`, and each arm counts it and `continue`s:
   - the PML4E-PS arm (a PS-marked PML4E names no leaf under
     4-level paging -- malformed, unwalkable subtree),
   - the PDPT-PS arm (an unowned 1 GiB leaf),
   - the PD-PS arm (an unowned 2 MiB leaf).
   The 1 GiB arm also gained the `cap_owns_phys` consult the 2 MiB
   arm already had -- `map_gigantic_page` (SharedFrame, A-D1-5)
   installs a 1 GiB leaf in-tree, and a cap-owned leaf skips: the
   mapping dies with the tables, the owning cap manages the page.
3. The post-tombstone `Err` return is gone: the function's tail is
   the bare `Ok(report)`. `Err` names only a pre-tombstone refusal
   -- nothing reclaimed -- which is what every caller already
   assumed: `kernel/src/sched/scheduler.rs` matches only the two
   still-active literals, and `kernel/src/syscall/mod.rs` logs the
   report counters on `Ok`. The contract is documented in-source
   where F-MEM-REV-1-5 is named (the `tombstone already committed`
   / `LEAKS` wording is preserved).

## Pins

`kernel/tests/r01a-host/src/r_fix_vmm_destroy.rs` (+ the lib.rs x3
admits: sorted MODS, pair-adjacent ROWS, END decl):

- `f_vmm_5_never_bails_mid_walk` -- no `return`/`?`/`Err(` in the
  post-tombstone region (comment-stripped); the tail is
  `Ok(report)`; the defect literal is gone.
- `f_vmm_5_report_carries_deferred_leaks` -- the report carries
  `pub deferred_leaks: usize`, initialized, counted by all three
  PS arms.
- `f_vmm_5_tombstone_gate_still_refuses` -- every pre-tombstone
  `Err` arm intact; tombstone precedes the walk and every free.
- `f_vmm_5_deferred_arms_classified` -- per-arm ordering: PS check
  -> `cap_owns_phys` consult (PDPT/PD arms) -> deferred count ->
  descend.
- `f_vmm_5_walk_host_drive` -- the post-tombstone walk is spliced
  VERBATIM (only the direct-map deref shape and
  `PageFlags::PRESENT.0` renamed) into a compilable stub harness
  and driven: a clean tree frees leaves + tables and honors a PMM
  refusal into `free_failures` (A); unrecoverable entries at all
  three PS levels count `deferred_leaks=3` while the walk still
  frees the rest (B); cap-owned huge leaves skip with no deferred
  count (C). The executed text is production's own walk.
- `fix_scope_kernel_src_limited_to_vmm` -- the lane's kernel/src
  delta is exactly `mm/vmm.rs`.
- `fix_bookkeeping` -- TRACK-U END row, lib.rs x3, doc + sidecar,
  .gitignore negations, US-ASCII.

Sanctioned re-aims (structure pins that needled the pre-fix
`return Err("huge leaf in user half (unsupported)")` shape; each
carries a `Re-aim (w25-vmm-destroy)` tag):
`g8_hugepage.rs`, `r_pdpt_rev1.rs`, `r_mem_rev1.rs`,
`r_mem_audit1.rs`.

## Gates

- `cargo check -p veridian-kernel` -- clean.
- `bash tools/check-abi-freeze.sh` -- clean (no ABI surface
  touched).
- `rustfmt --edition 2021` on the authored files.
- US-ASCII on authored surfaces.
- Paired `r01a-host` suite, base vs head:
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/<leg>-target cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- verbatim tails in
  `kernel/logs/solo-integration/w25-vmm-destroy.cmd.txt`; gate
  evidence under `kernel/logs/w25-vmm-destroy/`.

Expected-red: the frozen-scope census/recount pins every
kernel/src-carrying lane trips (the same ambient class the sibling
w25 lanes recorded) -- classified by pin-name CLASS, re-aimed by
the integrator at merge.
