# CORR_W25_SPACE_DOORS -- corrective heal of F-SD-1..6

Lane `corr-w25-space-doors`, branch `corr/w25-space-doors` off
`wave1/integration` tip `95dfc054d`. Heals the six findings recorded
by `docs/tracku/AUDIT_SPACE_DOORS.md` (ledger section
`### w25-audit-space-doors` in `docs/tracku/AUDIT_FINDINGS.md` --
assignee cells flipped to this lane, status stays OPEN; the
integrator flips at merge). All six findings live in
`kernel/src/cap/space.rs`; the kernel/src delta is exactly that file.

## Heals

### F-SD-1 (m) -- pre-insert refusal arms leak the stamped CDT edge
`vcpu_create` + `sharedframe_derive` ran `derive_cdt_node` before
their remaining fallible arms, so a `RegistryFull`, a
`provision_vcpu_state`, or an `alloc_*` Err returned with a stamped,
unreferenced CDT node live (the F-CLR-REV-1 class).

* `vcpu_create`: the CDT child now derives LAST, immediately before
  the install -- after the table-slot consult, the registry-capacity
  gate, `provision_vcpu_state`, and `alloc_vcpu`. A derive refusal
  frees the allocated registry object exactly like the insert arm
  (`self.vcpus[id-1].object = None`, the dropped object retires the
  provisioned pages via Drop).
* `sharedframe_derive`: the authority prologue moved into the new
  `sharedframe_derive_check` helper (same checks, same order,
  verbatim), so the door's install sequence -- `alloc_sharedframe`,
  then the CDT derive, then `insert_cap_slot` -- stands contiguous.
  A derive refusal frees `self.shared_frames[handle.id-1].object`.
  The defect pin's lexical window now honestly sees the derive run
  after the last fallible arm (`alloc_sharedframe` guard precedes
  it, derive precedes `insert_cap_slot`).

### F-SD-2 (m) -- sharedframe_map refuse arms discard drain results
The SLPT leg closure, the FL leg closure, and the claim-commit
full-Err arm drained the hardware twins with discarded results.
All five drains now classify the result the
`drop_shared_dma_record`/`F-DMA-4` way: `Ok`, `UnsupportedMapping`,
and `DomainNotFound` absorb (absent/dead ledger rows), every other
error prints a `[CAP] sharedframe_map {slpt,fl} drain residue`
serial line -- a failed drain can no longer leave a live
translation keyed to a tuple the ledger never recorded, silently.

### F-SD-3 (m) -- widen/narrow restamp the ledger mid-window
`sharedframe_dma_widen` + `narrow_shared_dma_claim` restamped the
claim row (and the install mirror) to the new perm word BEFORE the
drain+replant legs ran, then absorbed every hardware failure. Now:

* New helper `restore_shared_dma_word` (compiled exactly when a
  hardware leg exists) reverts the domain ledger row and the
  install mirror to the word the twin actually carries -- the row
  is found by `(iova, len, frame_ref)` so it lands whether or not
  the restamp already ran; `lookup_flags` keys the install record's
  CURRENT `map_flags` word (`m.map_flags` mid-widen, `new_flags`
  mid-narrow).
* Every drain is classified (same Ok/Unsupported/DomainNotFound
  absorb + residue print); every replant loops the recorded
  device-set with `PermissionDenied` falling through to the next
  member and every other error printing residue + latching
  `moved = false` after a full restore and a best-effort re-plant
  of the OLD word.
* The FL leg plants `eff_perms` (new word only while every earlier
  leg moved; the OLD word after a failure), so both twins always
  agree with the row. On a late failure the already-moved SLPT
  twin re-plants the old word too.
* `replanted` counts only an observed move (`row_found && moved`)
  -- `Ok(n)` no longer reports success while hardware diverges.
  On the narrow arm (the over-grant direction) a failed leg can
  no longer leave the twin wider than the ledger word.

The coverage/containment predicates the install arms ran are
unchanged inputs here (same `iova`/`len`/`frame_ref`, perms bounded
by the ceiling check already upstream) -- the defect was the
unverified restamp, which the restore-on-failure now closes.

### F-SD-4 (n) -- device_claim anchor re-read skips the rollback
The post-install anchor re-read's `ok_or` arm returned Err with the
installed Authority anchor still in the caller's root slot and its
root edge armed. The miss arm now runs
`revoke_cap_in_slot(caller_root, anchor_slot)` before refusing --
the same unwind every sibling arm below carries.

### F-SD-5 (n) -- create_root_cspace partial bootstrap chain
Every `insert_cap_slot(..)?` and `alloc_untyped(..)?` leg used to
bail mid-sequence, leaving earlier installed caps, minted untyped
objects, and PMM blocks unreferenced under a dead root. The chain
now records `armed` slots and `owned` untypeds `(PhysAddr, order,
id)` and new helper `rollback_bootstrap_chain` unwinds the lot on
any Err leg: revoke each armed slot in reverse (the CDT edge goes
with the cap), clear each minted untyped registry slot and return
its PMM block to the buddy (residue printed on a refused free,
generations never rolled back), and clear the root CNode slot --
zero observable partial state, the `register_root_profile` refuse
idiom verbatim.

### F-SD-6 (n) -- irq/msi/dma-attach unwind legs discard reverts
* `unwind_irq_control_binding`: the RTE revert
  (`configure_irq_shaped` masked+fixed) result is recorded -- a
  failed revert prints `[CAP] irq unwind residue`.
* `interrupt_msi_bind`'s three unwind arms: `release_msi_route`'s
  bool is checked -- a miss prints `[CAP] msi unwind residue`.
* `dma_domain_attach_device`'s two post-commit arms:
  `detach_and_deprogram_device`'s Result is matched -- an Err
  prints `[CAP] dma attach residue`.

## Gate receipts

* `cargo test --lib r_audit_space_doors`: `defect_sd1..sd6` all GREEN
  via real literals (zero pin-file edits).
* Audit-pin flips classified honestly (frozen file, untouched):
  `defective_sites_verbatim_at_pin` now reads red -- it asserted the
  defective literals existed at pin time; the heals removed them
  (expected flip, the pin is a snapshot). `lexical_spine_recount`
  reads red -- it asserted the pre-heal 17,979-line spine; this lane
  adds the rollback/restore machinery (live re-aim for the
  integrator). `census_re_derived_at_pin_point` reads red -- live
  kernel/src census moved by the heal lines (live re-aim).
* `cargo test --lib r_corr_w25_space_doors`: all pins green.
* `bash tools/check-abi-freeze.sh`: PASS.
* `cargo check -p veridian-kernel`: clean.
* `rustfmt --edition 2021` on the own pin file only.
* US-ASCII on every authored file.

## Surfaces

* `kernel/src/cap/space.rs` (the only kernel/src file touched)
* `kernel/tests/r01a-host/src/r_corr_w25_space_doors.rs` (own pins)
* `kernel/tests/r01a-host/src/lib.rs` (sorted MODS + pair-adjacent
  ROWS + END decl + lane comment)
* `TRACK-U-NATIVE-USERLAND.md` (+1 END row)
* `docs/tracku/AUDIT_SPACE_DOORS.md` (`## Corrective addendum
  (corr-w25-space-doors)` appended; doc stays append-only)
* `docs/tracku/AUDIT_FINDINGS.md` (six assignee cells ->
  `corr-w25-space-doors`, status OPEN)
* `.gitignore` (evidence + sidecar negations)
* `kernel/logs/corr-w25-space-doors/` (gate evidence)
* `kernel/logs/solo-integration/corr-w25-space-doors.cmd.txt`
  (verbatim tails)

ONE PR to `wave1/integration`. Do NOT merge -- the integrator flips
the ledger rows and re-aims the three live-snapshot audit pins.
