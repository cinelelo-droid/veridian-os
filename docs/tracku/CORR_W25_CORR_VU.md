# CORR-W25-CORR-VU -- corrective leg for rev-w25-corr-vu

Lane `corr-w25-corr-vu`, branch `corr/w25-corr-vu`, forked at
`wave1-integration` tip `a31977f03` (which carries the review's
PR-#717 merge and coincides with the PR-base `wave1/integration`
slash tip, so the authored window and the merge-base match).

Review `docs/tracku/reviews/w25-corr-vu.md` returned REVISE --
0C/0M/0m/3n: the corr-w25-fix-vspace-ucv heals all re-derived
SOUND, but three severity-n residuals stood open. This lane
closes all three; every `defect_*_cvu_rev*` pin in
`kernel/tests/r01a-host/src/r_rev_w25_corr_vu.rs` flips green.

## F-CVU-REV-1 (n) -- doc under-enumerates the kernel-PML4 writers

The REV-3 heal's kernel-PML4 bullet in `mm/vmm.rs` still
claimed the writer class was `VMM.lock()` callers of the
*_no_flush twins and enumerated only amd_vi.rs:581,
intel_vtd.rs:1764, mm/mod.rs:176/181/336. Three doors went
unlisted:

* `map_mmio_region` (:241/:262 at the review's pin) and
  `rollback_mmio_installs` (:329/:330) reach the RAW journaled
  workers `map_page_install`/`rollback_install` under
  `VMM.lock()` -- never a *_no_flush twin;
* `pci::ecam`'s `map_ecam_page` is a fourth twin caller
  (`map_page_no_flush`/`unmap_page_no_flush` under
  `VMM.lock()` + `PAGE_TABLE_EDIT_LOCK`);
* the VMM `self_test` map -> write -> unmap cycle writes the
  kernel tree through `map_page`/`unmap_page` (which take
  PAGE_TABLE_EDIT_LOCK internally) under `VMM.lock()`.

Mechanism was already sound -- `VMM.lock()` serializes every
kernel-table mut accessor at every door and the trees stay
disjoint. Heal = doc honesty, again: the bullet now names the
complete three-door set and keeps the frozen pin literals
(`VMM.lock() callers of the *_no_flush`, `PAGE_TABLE_EDIT_LOCK`,
the amd_vi/intel_vtd cites, `disjoint`) verbatim. The frozen
`corr_rev3_coverage_contract_honest` pin bans the literal
`ecam.rs` anywhere in vmm.rs, so the ECAM site is named
`pci::ecam`'s `map_ecam_page` -- a documented naming
constraint, not an elision (the review doc's own wording).

## F-CVU-REV-2 (n) -- door-reachable panic one level deep

F-VU-REV-4 removed `create_new_vspace`'s three `.expect`s but
left `alloc_zeroed_table`'s
`.expect("[VMM] Direct map overflow while zeroing page table")`
standing -- reachable from SYS_VSPACE_CREATE via telemetry
`map_page` -> `map_page_install` -> `alloc_table_journaled`.

Heal (the F-SYS2-4/F-VU-REV-4 shape, one level deeper): the
checked_add arm is a `let Some(virt) = ... else` -- serial log,
raw `PMM.lock().free(frame, 0)` (the frame is not yet a
registered table tree, so no walk or journal applies -- and a
wrapped direct-map address would make any walk itself
unreachable), `return None`. The `?`/`ok_or` chain that was
already in place propagates the failure:
`alloc_table_journaled`'s `.ok_or("page table OOM")?` ->
`map_page_install`'s `Err` arm -> `map_page` -> callers (the
telemetry arm records `.is_ok()` and reclaims). Zero panic ops
inside the span; no user-triggerable kernel panic on the door.

## F-CVU-REV-3 (n) -- confirm stabilized only recover_rip

The REV-5 heal re-loads `usercopy_recover_rip` (Acquire) after
the bounds pair. Under a same-function disarm+rearm ABA -- the
republished triple is identical, same copy fn, same labels --
a reader can observe (recover=R, start=0 in the clear or idle
gap, end=E, confirm=R): the phantom window [0,E) admits any
kernel rip < E for a wrong redirect.

Heal = the dispatched triple-compare arm. The first-read
order is unchanged (recover first, then bounds -- the frozen
rev5/fix-pu3 pins pin it), now bound to locals
`start_rip`/`end_rip`. Inside the armed branch the confirm
re-loads the FULL triple in publication order -- start, end,
then recover last, matching the arm's store sequence -- and
`continue`s past the record on ANY field mismatch; only a
full-triple confirm match returns `Some(recover_rip)`. A torn
observation then survives only if the identical torn values
re-publish inside the confirm span: the remote's complete
disarm(r->s->e)+arm(s->e->r) store sequence must land between
two adjacent reader loads, not the single recover rewrite the
old check admitted.

The seq/epoch-cell alternative was forbidden: the frozen
sibling pin `corr_rev5_recover_confirm_reread` asserts the
names absent, and the frozen `offset_of!` pins pin the
CpuLocal layout (usercopy_recover_rip @16, start @96,
end @104, size 112) -- no new field was a legal pick.
`mm/usercopy.rs` needed no bytes (the disarm pins pin its
gs:[16]-clear ordering).

## Discipline kept

- Zero edits to the frozen review pin file; zero edits to the
  review doc's findings -- the append-only
  `## Corrective addendum (corr-w25-corr-vu)` section closes
  the report.
- kernel/src delta is exactly the two defect files:
  `mm/vmm.rs` (REV-1 doc bullet + REV-2 alloc arm) and
  `arch/x86_64/interrupts.rs` (REV-3 reader confirm).
- TRACK-U +1 END row `| corr-w25-corr-vu |`; lib.rs x3 (END
  decl + sorted MODS seat `r_corr_w25_copy_file_range` <
  `r_corr_w25_corr_vu` < `r_corr_w25_dns_resolve` +
  pair-adjacent ROWS `| corr-w25-corr-vu |` after
  `| w25-corr-vu-rev |`); .gitignore negations for
  `kernel/logs/corr-w25-corr-vu/` (+ unbraced twins) + the
  solo sidecar; evidence under
  `kernel/logs/corr-w25-corr-vu/`.

## Gates

- Module filter `r_rev_w25_corr_vu`: 14/14 green (all three
  defect pins flipped).
- Own module `r_corr_w25_corr_vu`: 8/8 green.
- Serial gate (verbatim tails in the sidecar):
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/cargo-corrcvu cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- paired base/head runs; head-only reds classified
  vs `docs/tracku/AMBIENT_RED.md`.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  x4 profiles (default, virtio, bringup-self-tests,
  iommu-program).
- `bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021`
  on the lane's own files; authored surfaces US-ASCII.
