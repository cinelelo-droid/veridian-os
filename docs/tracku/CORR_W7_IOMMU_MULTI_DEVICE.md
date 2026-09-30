# CORR lane: IOMMU multi-device program corrective (rev-w7-iommu-multi-device)

Lane `corr/w7-iommu-multi-device`, base `rev/w7-iommu-multi-device`
merged on top of `wave1/integration` (the w6-dma-bind-perms chain's
`bind_perms` ceiling fused into the A-D1-11 bound device-set surface),
PR into `wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W7_IOMMU_MULTI_DEVICE.md` (**SOUND — 0c/0M/0m/4n**)
— all note-class, all in `kernel/src/cap/space.rs`; kernel-internal,
zero wire drift.

## What landed

- **F-W7IMD-REV-1 (n)** — `narrow_shared_dma_claim`'s re-plant leg
  fell through to the next recorded member on ANY `map_domain_iova`
  error where the docs and the commit leg discriminate
  `PermissionDenied` → next member, else fail-closed. Fixed shape:
  the leg now carries the commit leg's `match` verbatim —
  `Ok(()) => break`,
  `Err(crate::iommu::IommuError::PermissionDenied) => continue`
  (a detached member falls through to the next recorded member),
  `Err(_) => break` (every other error fails closed). Behavioral
  outcome is unchanged (non-PD errors are member-invariant — the
  review's own note) — the fix is the implemented check matching the
  documented one.
- **F-W7IMD-REV-2 (n)** — the `cfg(test)` door arm swept members with
  `!packed_devices.is_full()`, silently truncating an over-bound set
  where production refuses records-first. Fixed shape: the arm counts
  `devices_in_iommu_domain(did)` and refuses
  `InvalidState("bound device-set exceeds the program record bound")`
  before any record mints; the `is_full()` truncation is gone.
  (Unreachable by construction once F-W7IMD-REV-4's tie lands — the
  table bound can never exceed the record bound — the refusal is the
  parity check the review asked for.)
- **F-W7IMD-REV-3 (n)** — the model pushed the anchor into the
  record unconditionally; membership was never modeled. Fixed shape:
  the arm consults the anchor's own `entry.iommu_domain == Some(did)`
  stamp — the same evidence every other member is enumerated by and
  the mirror of production's `assignment_domain(bdf) != did` refusal —
  and refuses
  `InvalidState("device is not attached to the window's bound dma
  domain")` before the sweep. The lane's fixtures now plant the
  anchor's DID stamp (the membership the attach path guarantees);
  the hostile case the finding named — an anchor stamped to another
  DID — refuses in-model.
- **F-W7IMD-REV-4 (n)** — `MAX_DMA_PROGRAMMED_DEVICES = 4` duplicated
  `virtio::handoff::MAX_VIRTIO_DEVICES = 4` by comment only; a table
  widening would have silently narrowed the record bound. Fixed
  shape: `const _: () = assert!(crate::virtio::handoff::
  MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES)` under
  `#[cfg(any(feature = "virtio", test))]` — a compile-time machine
  tie (the `SharedFrameObject` literal itself stays so profiles
  without the virtio surface still build).

## Verification

All four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs` —
`defect_n_w7imd_rev1_narrow_replant_discriminates_permission_denied`,
`defect_n_w7imd_rev2_model_arm_refuses_over_bound_set`,
`defect_n_w7imd_rev3_model_arm_checks_anchor_membership`,
`defect_n_w7imd_rev4_record_bound_machine_tied` — flip green with zero
edits to the review file's defect tests. The corr pins at
`kernel/tests/r01a-host/src/r_corr_w7_iommu_multi_device.rs` (10
tests) re-derive each fix at source AND on the host model:

- `f1_narrow_replant_discriminates_permission_denied` — the narrow
  leg carries the three-arm match; the commit leg keeps its
  `PermissionDenied => continue` arm (parity).
- `f2_records_first_over_bound_refusal` — the sweep region carries
  the `exceeds the program record bound` refusal and no `is_full`
  guard.
- `f2_table_full_set_mints_whole` — a table-full 4-member set mints
  the whole record (boundary at the tied bound; the over-bound
  refusal is unreachable by construction).
- `f3_unstamped_anchor_refuses` — membership never planted → typed
  `InvalidState`, record un-minted.
- `f3_other_did_anchor_refuses_then_restamp` — the finding's named
  hostile case (anchor on another DID) refuses; re-stamp to the
  bound DID mints `{anchor}`.
- `f4_record_bound_machine_tied` — the const-assert tie is present.
- `defect_pins_flip_green` — the review file still carries all four
  defect tests and each needle holds green on the merged tree.
- `review_addendum_records_closure`,
  `evidence_and_bookkeeping`, `tracker_census` — review addendum,
  TRACK-U END row + impl/rev Evidence amendments, sorted MODS/ROWS +
  END decl, R0_14 `cap/`/`**total**` live recounts, lane doc +
  sidecar needles.

## Re-aims carried (merge onto wave1/integration)

- The w6-dma-bind-perms chain widened `sharedframe_dma_bind` to the
  4-arg `bind_perms` signature — 11 callsites in the lane's two pin
  files re-aimed with
  `Re-aim (merge-w7-iommu-multi-device)` markers (`0` = unrestricted,
  the pre-amendment semantics the A-D1-8 battery exercises).
- The lane's `device_cap` fixtures never stamped the anchor's
  `iommu_domain` — under the F-3 consult the anchor's stamp is
  required, so each success-path fixture plants
  `stamp_member(DEV_BDF, …)` (impl ×4, rev ×4 incl. the DID_B re-stamp
  on the re-bind leg) with `Re-aim (corr-w7-iommu-multi-device)`
  markers; every asserted record is unchanged.
- lib.rs `recount:kernel_loc` tip arm backfilled with the merge arm
  (`155_401` → `155_562`) and advanced to the corr-tip live recount
  (`155_590`); own-lane census cells `rows, 505`/`506` → 510 and the
  R0_14 needle set `16,172`/`9,874`/`155,375` →
  `16,380`/`9,881`/`155,590` re-aimed in place.
- R0_14 `cap/` 16,352 → 16,380 (+28) + `**total**` 155,562 → 155,590
  (+28) live recounts, `Re-aim (corr-w7-iommu-multi-device)` arms;
  unsafe 765 / asm 141 unmoved (no new sites).
- Manifest untouched — kernel-internal only, no amendment row;
  `tools/check-abi-freeze.sh` PASS.
- Other lanes' census literals drift integrator-owned expected-red
  (classified in the sidecar, not chased).

## Evidence shape

- TRACK-U END row `| corr-w7-iommu-multi-device |` (census 509→510)
  + impl/rev Evidence cells carry
  `(correction landed via corr-w7-iommu-multi-device)`.
- lib.rs: sorted `"r_corr_w7_iommu_multi_device"` MODS +
  `"| corr-w7-iommu-multi-device |"` ROWS inserts, END decl block.
- Verbatim gate tails:
  `kernel/logs/solo-integration/corr-w7-iommu-multi-device.cmd.txt`.
