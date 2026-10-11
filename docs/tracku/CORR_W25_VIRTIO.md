# CORR-W25-VIRTIO -- corrective leg

Lane `corr-w25-virtio` (branch `corr/w25-virtio`), forked at
`wave1-integration` tip `bd3ec54e3`, healing the six OPEN findings
minted by `w25-audit-virtio` (PR #859, merge `a61d633ea`) on
`kernel/src/virtio/`. PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-VIO-1 | M | CLOSED -- `teardown_device` clears the retired fields then writes `table[idx] = None` -- the revoked device's slot returns to the free pool (`kernel/src/virtio/handoff.rs`). A re-register of that BDF no longer hits `DuplicateBdf` on a tombstone, and the table can no longer reach permanent `TableFull` after `MAX_VIRTIO_DEVICES` cumulative lifecycles. Every remaining entry in the table is live-or-absent, so the unfiltered `DuplicateBdf` scan stays correct. |
| F-VIO-2 | m | CLOSED -- `mint_device_capability` takes the table lock mutably and sets `entry.handed_off = true` inside the same hold that checks `entry.handed_off` -- check+set is atomic, so two concurrent binds can no longer both mint `VirtioDevice` caps for one handle. `mark_handed_off` is kept verbatim as the post-install re-assert for the `cap/space.rs` bind (:4165) and claim (:4340) callers. |
| F-VIO-3 | m | CLOSED -- `parse_capabilities` skips a `PCI_CAP_ID_VNDR` cap with `cap_len < 16` via `continue` instead of `InvalidCapList` -- a conforming 3..15-byte non-virtio vendor cap no longer fails enumeration (`kernel/src/virtio/transport.rs`). The link is walked before the cap is parsed (`cur`/`self_loop`), so `continue` still advances and the self-loop break keeps its post-parse position; `hops < 48` remains the bound. |
| F-VIO-4 | m | CLOSED -- packed `walk_indirect` mirrors the split walker's two indirect-table guards ahead of the whole-span `validate_range` (`kernel/src/virtio/queue/packed/chain.rs`): `IndirectAddressMisaligned` when `table_addr` is not `PACKED_DESC_SIZE`-aligned, and `IndirectEntryCountTooLarge` when `table_len / 16 > MAX_INDIRECT_ENTRIES` (imported from `queue::chain`, 65_536). The ~4GiB-per-acquire validation window is closed. |
| F-VIO-5 | n | CLOSED -- `compute_notify_offset` rejects `queue_notify_off * mult >= notify.length` (`InvalidCapList`) -- a device-supplied notify offset can no longer steer the doorbell outside the notify cap's declared region (the BAR-grant bound downstream via `checked_mmio_addr` is unchanged). |
| F-VIO-6 | n | CLOSED -- `teardown_device` clears `window`/`handed_off` before the slot free; the cfg-gated `iommu_domain`/`fault_observed` fields retire with the dropped entry -- no dormant stamps survive on a tombstone (compounds F-VIO-1's closure). |

## Discipline kept

- Minimal production heals on `kernel/src/virtio/{handoff,transport,
  queue/packed/chain}.rs` only; no speculative refactors; every heal is
  the shape the armed defect pin names (verified: all six
  `defect_vio_*` flip GREEN via real literals).
- Frozen surfaces verbatim: the `defect_vio_*` fn bodies in
  `r_audit_virtio.rs`, every other corr/rev/audit pin file, and all
  prior finding texts are byte-untouched. The audit pin's non-defect
  record cells ride sanctioned `Re-aim (corr-w25-virtio)` updates:
  `defective_sites_verbatim_at_pin` re-anchored to the healed literals,
  `lexical_spine_recount` + `census_re_derived_at_pin_point`
  re-derived live (spine 8_687 / virtio 15_433 / kernel/src 175_538 /
  TRACK-U rows 1_267 / decls 1_481 / defect sites 1_654).
- Ledger: the six `| F-VIO-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-virtio | MERGED |`.
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-virtio)` in `docs/tracku/AUDIT_VIRTIO.md`.
- Residual disclosed: a bind that fails between the (now atomic) mint
  claim and the post-install `mark_handed_off` leaves the latch set
  until device teardown -- the audit's own prescribed shape; the
  wedge is bounded by the F-VIO-1 slot free, which retires the stamp
  with the entry. `cap/space.rs` was left frozen as scoped.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_virtio` -- 8/8 GREEN.
- `cargo test --lib r_audit_virtio` -- defect_vio1..6 GREEN; all
  non-defect pins green after the sanctioned re-aims
  (`r_audit_virtio_dev::lexical_recount_matches_doc` red at base by
  ambient vmm_smoke drift +1_156 -- zero bytes of this lane's window,
  classified ambient, not chased).
- `cargo check -p veridian-kernel` -- clean (warnings pre-existing).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only.
- Marker scan + US-ASCII on every authored surface.
EOF
