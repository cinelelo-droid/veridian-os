# CORR-W25-PHYSDENY-SWALLOW -- corrective leg for rev-w25-fix-pci-config

Lane `corr-w25-physdeny-swallow`, branch `corr/w25-physdeny-swallow`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`28e5a5942` (the rev-w25-fix-pci-config merge, PR #753, plus the
integrator follow-up that recorded F-PCFX-REV-1 OPEN in
`docs/tracku/AUDIT_FINDINGS.md`).

Review doc: `docs/tracku/reviews/rev-w25-fix-pci-config.md` (verdict
CLEAN -- 0c/0M/0m/1n). The one finding is n class -- a conditional
edge-honesty gap in the merged F-PCI-3 heal, not a live hole on the
shipping map shapes.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_physdeny_swallow.rs` (6 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-physdeny-swallow.cmd.txt`;
gate logs `kernel/logs/corr-w25-physdeny-swallow/`.

## F-PCFX-REV-1 (n) -- phys_deny push swallow

`boot_resource_hints` (kernel/src/main.rs, deny-list build) pushed
every deny candidate with `let _ = phys_deny.push(...)` at five
sites. `phys_deny` is a
`heapless::Vec<PhysDenyWindow, MAX_PHYS_DENY_WINDOWS>` capped at 288
(device_tree.rs:192) -- the SAME bound `register_phys_deny` fails
closed on (`DeviceCapacityExceeded`). The candidate set can exceed it
honestly: up to 256 non-MMIO memory-map regions
(`MAX_MEMORY_MAP_ENTRIES = 256`, shared/src/boot_info.rs) + kernel
image + kernel stack + 2 ramdisks + up to 24 `reserved_ranges` + MCFG
ECAM spans reaches 289+. On overflow the tail dropped silently -- the
MCFG ECAM spans, pushed LAST, drop first -- and the install proceeded
with an under-deny list: a BAR decoding over a dropped span authored
a real `MmioWindow` grant, re-opening the F-PCI-3 class under a
conditional input. The truncation also defeated the heal's own stated
contract ("a hint list exceeding it fails the install closed rather
than silently under-denying").

Heal: `boot_resource_hints` now returns
`Result<BootResourceHints, PlatformError>`. All five push sites go
through a `push_deny` closure that maps the heapless overflow to
`PlatformError::DeviceCapacityExceeded` -- the same typed error class
`register_phys_deny` uses at install -- and propagates it with `?`.
The `r02bi1_freeze_topology` caller matches the result: `Ok(hints)`
proceeds to `install_from_madt` unchanged; `Err(error)` prints the
same `[PHASE2] platform manifest rejected error={:?}` marker +
`return;` the install's own Err arm produces (no state installed).
A truncated deny list fails the install closed, never silently
under-denies.

Why propagation over the alternatives: pre-checking
`remaining_capacity()` cannot carry a verdict out of a value-returning
collector, and draining into `device_tree` at build time is
impossible -- `boot_resource_hints` runs before
`install_from_madt` constructs the `Phase2PlatformState`. The typed
`Result` is the minimal honest channel and matches the boot path's
over-capacity error class.

Verified by `corr_pcfxrev1_deny_push_propagates` (healed literals:
zero `let _ = phys_deny.push(` in the build window, the `push_deny`
propagation arm + `?` at all five sites, the `Result` signature, the
`Ok(` wrap, the caller's fail-closed arm before `install_from_madt`)
and `corr_pcfxrev1_overflow_model` (behavioral re-derivation on a
real `heapless::Vec<_, 288>`: 288 candidates accepted, the 289th
propagates `DeviceCapacityExceeded`; the `let _ =` shape contrasted
as a silent drop). The defect pin
`r_rev_w25_fix_pci_config::defect_n_pcfxrev1_phys_deny_push_swallow`
asserts this same corrected state and flips green at this lane's
head.

## Discipline kept

- Zero edits to the review pin's defect assert; the
  `defect_n_pcfxrev1_phys_deny_push_swallow` pin flips green on the
  healed live text (integrator re-verifies post-merge).
- The only edit inside `r_rev_w25_fix_pci_config.rs` is the
  `fix_claims_and_censuses_rederived` census re-anchor
  (`dir_loc("kernel/src")` 167_893 -> 167_903 -- +10 main.rs lines
  from the propagation heal), tagged `Re-aim
  (corr-w25-physdeny-swallow)` -- the same verbatim-admit-drift
  class the integrator owns at merge. The edit rides outside the
  frozen window (freeze commit), so the lane-window scope diff
  never admits the rev pin file.
- The review doc delta is append-only (`## Corrective addendum
  (corr-w25-physdeny-swallow)` at file END); no finding text touched.
- `docs/tracku/AUDIT_FINDINGS.md` untouched: the F-PCFX-REV-1 row
  stays OPEN (integrator flips at merge of this lane).
- Grant: `kernel/src/main.rs` only -- the deny build + its caller.
  `device_tree.rs`/`wiring.rs`/shared are untouched.
- lib.rs x3: sorted MODS (`r_corr_w25_perf_event` <
  `r_corr_w25_physdeny_swallow` < `r_corr_w25_pidfd`), pair-adjacent
  ROWS (`| corr-w25-physdeny-swallow |` directly after
  `| w25-pci-config-rev |`), END decl after
  `r_rev_w25_fix_pci_config` with the lane comment + Re-aim tag.
- `.gitignore`: dispatch-verbatim brace line + unbraced twins (git
  2.34.1 wildmatch never expands braces) + the sidecar negation.
- US-ASCII on every authored surface.

## Gates

- `cargo test --lib r_corr_w25_physdeny_swallow` -- 6/6 green
  (post-freeze; scope/window pins stay sentinel-red until the
  records commit lands).
- `cargo test --lib r_rev_w25_fix_pci_config` -- defect pin flipped
  green at head.
- `cargo test --lib r_fix_w25_pci_config` -- the F-PCI-3 machinery
  pins (phys_deny field, registration, build sources) stand.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean; `--features pci-program` additionally compiles the
  cfg(`r02b-i1-logical-topology`)-gated heal site.
- `bash tools/check-abi-freeze.sh` -- PASS.
- Paired base/head suite diff + verbatim tails in the sidecar and
  `kernel/logs/corr-w25-physdeny-swallow/`.
