# AUDIT-UNTYPED-RETYPE-W1 -- lane card

Lane `w25-audit-untyped-retype`, branch `lane/w25-audit-untyped-retype`,
record-only audit of the untyped retype + object-creation machinery --
the ownership-conversion boundary at the bottom of the capability tree
-- pinned at wave1/integration merge base `7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf`.
Zero production bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-UNTYPED-RETYPE-W1.md`
- Findings: `docs/tracku/reviews/w25-untyped-retype.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_untyped_retype.rs`
- TRACK-U: `| w25-untyped-retype |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-untyped-retype.cmd.txt`
- Evidence: `kernel/logs/audit-untyped-retype/`
  (`retype-funnel.txt`, `zero-chain.txt`, `registry-bounds.txt`)

## Verdict

**0C/1M/1m/5n.** The funnel is mechanically sound: `pre_watermark` +
`abort_retype` closes every post-carve failure arm (the focus-1 leaked
skip cannot occur), CDT edges stamp before insertion with correct
minted-vs-derived rollback on both arms, retype-vs-revoke serializes
under `CAP_SPACE`, the source edge is re-validated with `is_valid_at`
before deriving, `ParentRef` is generation-exact, and door bounds are
re-derived from the cap record (dest index into the caller's own root
cnode, `count=1` per admitted type, per-type `size_bits` whitelist, the
cap's own `size_bits` bounding the window). Six types admitted; all
kernel-only classes rejected by the same guard.

**F-UR-1 (M)**: carved physical ranges reach userspace unscrubbed --
`untyped.retype` is pure accounting, `retype_alloc` mints the Frame
bare, `SYS_FRAME_MAP` installs it raw, and the PMM never scrubs on
alloc or free. `SYS_VSPACE_MAP_ANON` zeroes the same hazard class
(F-22-13) -- retype is the unpatched sibling; any untyped-cap holder
reads recycled phys contents. **F-UR-2 (m)**: the per-domain bound is
untyped bytes while objects land in shared global registries (256
ep/notif/cnode/tcb); 16 KiB of a bootstrap untyped fills the endpoint
table and denies every domain object creation. F-UR-3 inverted refusal
message, F-UR-4 foreign-untyped overlap window (conditional on the
UEFI map), F-UR-5 `UntypedMemory::new` order guess, F-UR-6 slot-20
foreign untyped reaches kernel-local MMIO for the SystemManager root
(the fallback pins `0xFEC00000` verbatim), F-UR-7 stale
covered-devices comment -- all n-class.

## Scope

10 files / 5,909 lines: `cap/untyped.rs`, `cap/cdt.rs` (retype-side),
`cap/mod.rs`, `cap/cnode.rs`, `cap/capability.rs`,
`syscall/helpers.rs`, `mm/pmm.rs` whole; `cap/space.rs` in 8 windows
(registry bounds + alloc + funnel + abort + free-side peers + usable-RAM
check), `syscall/mod.rs` in 3 windows (SYS_RETYPE, SYS_FRAME_MAP, the
MAP_ANON zero control), `platform/device_tree.rs` `MmioWindow`.
Revoke-walk internals excluded (prior PMM/CDT audit).

## Gates

Own-module pins (`--lib r_audit_untyped_retype`), rustfmt on the pin
file, `tools/check-abi-freeze.sh`, US-ASCII scan -- verbatim tails in
the sidecar.
