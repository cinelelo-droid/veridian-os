# REVIEW-W7-IOMMU-MULTI-DEVICE — hostile independent review of lane `w7-iommu-multi-device`

Date: 2026-09-29. Branch `rev/w7-iommu-multi-device` off
`impl/w7-iommu-multi-device` (head `a7ef1647`, merge-base with
`wave1/integration` = `82c18000`). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w7-iommu-multi-device` (PR #90) — A-D1-11,
`SYS_SHAREDFRAME_DMA_PROGRAM` (row 84) widened from the named device
to the whole **bound device-set**: RSI names the anchor member
(cap/liveness/`assignment_domain` gates verbatim), the door
enumerates every device carrying the bound DID's live assignment
via `iommu::assigned_devices` (the assignments ledger — the set's
only provenance), runs `attach_and_program_device` per member, and
stamps the bounded `dma_programmed_devices` record
(`[Option<u32>; MAX_DMA_PROGRAMMED_DEVICES]` of packed
`seg<<16|bus<<8|dev<<3|fn` members) only after every member
succeeded. Plus the commit-leg + narrow-replant set iteration, the
cfg(test) host model (`virtio::handoff::devices_in_iommu_domain`),
the abi-twin doc re-aims, the §13 amendment + manifest markers, the
TRACK-U/R0_14 census re-aims, and an 8-test host pin module.

Verdict: **SOUND** — `0c/0M/0m/4n` (0 critical / 0 major / 0 minor /
4 notes).

Every claim was independently re-derived from the production diff
and every census cell independently recounted — nothing in the lane
doc, A-D1-11, the sidecar, or the PR description was trusted. The
mechanism is correct: the set's provenance is the manager's live
assignments ledger (never a handoff stamp), every member's
attach+program runs under the same hold, a member refusal fails the
door typed with the record un-stamped, and the re-run is idempotent
(`assign_device` re-points an already-same-domain assignment
legally — `iommu/mod.rs` ~1158). Zero wire-shape change verified by
the freeze gate on this head. The lane's sins are all in the
host-model's fidelity margins and one doc-vs-code shape mismatch —
no production-behavior divergence was found reachable.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W7IMD-REV-1 | note | `kernel/src/cap/space.rs:9485–9501` (`narrow_shared_dma_claim` re-plant leg) | The re-plant iterates `for member in members.iter().flatten() { if map_domain_iova(unpack(*member), …).is_ok() { break } }` — it falls through to the next recorded member on **any** error. The documented semantics (A-D1-11 + the commit-leg twin at :7901–7903) discriminate `PermissionDenied → try next member, else fail-closed`. Verified member-invariance at `iommu/mod.rs`: `map_domain_iova` refuses `PermissionDenied` only on the member-specific `assignment_domain(bdf) != domain` re-check; every other error class (domain dead, span/auth, pool capacity) evaluates identically on the domain regardless of member — so the outcome converges (a non-PD failure drains regardless) — but the documented discrimination is not implemented in this leg, and the code shape silently permits a semantics the docs disclaim. | Match the commit-leg's `match` shape (PD → continue, else break). Expected-red pin `defect_n_w7imd_rev1_narrow_replant_discriminates_permission_denied`. |
| F-W7IMD-REV-2 | note | `kernel/src/cap/space.rs:8583` (`cfg(test)` door arm) | The model arm's set sweep is `if *member != bdf && !packed_devices.is_full() { push }` — members past the bound are **silently dropped**; the arm's own comment claims "the whole set lands in the proof record, exactly as the production arm writes it". Reachable on the model: anchor + 4 DID-stamped active entries = a 5-member enumeration minting a 4-member record the production arm would refuse records-first (`InvalidState("bound device-set exceeds the program record bound")` at :8380ish — checked before any attach). The `program_stamps_bound_device_set` pin never plants a 5th member, so the divergence is unexercised. | Model the refusal: the test arm should answer the same `InvalidState` on an over-bound set (or the pin file should exercise the truncation as named model divergence, not claim parity). Expected-red pin `defect_n_w7imd_rev2_model_arm_refuses_over_bound_set`. |
| F-W7IMD-REV-3 | note | `kernel/src/cap/space.rs:8578` (`cfg(test)` door arm) | The model pushes `pack_dma_device_bdf(bdf)` unconditionally — the anchor's membership is never modeled. Production refuses `InvalidState("device is not attached…")` when `assignment_domain(bdf) != did`; under the model an anchor whose own `entry.iommu_domain` stamp names a different DID still mints a proof record. The pins' own `stamped_member` convention could stand the membership in (it IS the model's membership stand-in for every other member), and no pin exercises the anchor-stamped-elsewhere refusal — the disclosed "the fixture cannot plant the assignments ledger" explains why production can't be consulted, not why the model skips the check it *can* express. | Consult the anchor's `entry.iommu_domain == Some(did)` in the model arm (mirroring the enumeration's own stamp semantics). Expected-red pin `defect_n_w7imd_rev3_model_arm_checks_anchor_membership`. |
| F-W7IMD-REV-4 | note | `kernel/src/cap/space.rs:246` vs `kernel/src/virtio/handoff.rs:29` | `MAX_DMA_PROGRAMMED_DEVICES: usize = 4` duplicates `MAX_VIRTIO_DEVICES = 4` by comment convention only ("keeps `SharedFrameObject` buildable when the virtio surface isn't compiled"). A future `MAX_VIRTIO_DEVICES` widening silently narrows the door's record bound — a legitimate 5-member bound device-set would refuse records-first against a bound nobody re-derived. No machine-checked coupling exists (a `#[cfg(feature = "virtio")] const _: () = assert!(MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES);` would tie them under every build where both exist). | Machine-tie the bounds (const assertion or shared const). Expected-red pin `defect_n_w7imd_rev4_record_bound_machine_tied`. |

## Axis dispositions (verified, not findings)

1. **Gate battery order — verbatim and fail-closed.** Re-executed
   on the host model: `reserved != 0` → `InvalidArgument` first;
   then sf cap `SharedFrame`+WRITE, CDT validity, live object; then
   `dma_binding()` → `InvalidState("not dma-bound")`,
   generation-exact `slot_matches_handle(DmaDomain)`, lifecycle
   `Created|Active`, `iommu_domain` stamp → `UnsupportedBackend`;
   THEN the device legs — VirtioDevice type → `InvalidArgument`,
   READ → `NoAuthority`, active entry → `InvalidState`. The DID
   consult runs strictly before the device-cap legs in both arms.
2. **Set provenance is the assignments ledger — never a handoff
   stamp.** `assigned_devices(did)` (iommu/mod.rs ~2566) filters the
   manager's `assignments` heapless ledger (`MAX_DEVICE_ASSIGNMENTS
   = 64`, `push`-bounded — the enumeration can't over-enumerate).
   A stale `entry.iommu_domain` can never mint a set member; a
   detached device falls out of the set on the next program call.
   The handoff stamp `set_iommu_domain_for_bdf` is written by
   `attach_and_program_device` *after* the hardware leg — it is a
   mirror, not provenance. Claim holds.
3. **Records-first bound refusals.** The production arm checks
   `device_set.is_empty()` and `device_set.len() >
   MAX_DMA_PROGRAMMED_DEVICES` before any attach — defense-in-depth
   since every `attach_and_program_device` caller is
   virtio-bounded (table = `MAX_VIRTIO_DEVICES` = 4) so a
   production >4 set is unreachable; the refusal is the bound's
   only honest carrier. `is_empty` is likewise unreachable
   (the anchor's `assignment_domain` check proves ≥1 member) —
   both are cheap and correctly ordered.
4. **Member sweep + stamp discipline.** The install sweep plants
   domain rows through the anchor (`Ok|AlreadyMapped` counted as
   programmed — idempotent), then `attach_and_program_device` runs
   per set member; a member refusal propagates typed
   (`map_iommu_error`: coverage absences → `UnsupportedBackend`,
   state/guard → `InvalidState`, pool-full → `RegistryFull`) with
   the record un-stamped — F-IOMMU-1-3 stays armed. The
   not-transactional + idempotent-re-run claim verified:
   `assign_device` admits a same-domain re-point, so a re-run after
   mid-set failure attaches only the remainder and re-stamps the
   whole current set.
5. **Commit leg — domain-shared SLPT row.** At :7877 the row plants
   through the first still-assigned recorded member:
   `Ok → planted`, `Err(PermissionDenied) → continue` (the m-35-2
   stale-stamp guard — `map_domain_iova` re-checks the member's
   live assignment in-hold), `Err(_) → break` — fail closed; full
   failure drains the half-planted range + unwinds the PTE and the
   frame record (`"bound dma domain slpt install refused"`). The
   claim-fail drain (:7968) consults set-emptiness and unmaps
   domain-level. Both verified in source.
6. **`mark_dma_programmed` is clear-then-write** (:688) — re-bind
   clears the whole set (the `dma_programmed_devices = [None; 4]`
   sweep at :651 on the bind path), re-executed on the model.
7. **Generation-exactness throughout the consult chain.** The
   domain handle is `slot_matches_handle`-checked before
   `dma_domain_object(handle.id)`; the SLPT `hpa` is the same phys
   base the PTE commits (gmem interval resolution → frame-registry
   identity by phys_base+size_bits); the install consult's frame
   liveness is `slot_matches_handle(Frame)` per install. No
   F-W6DP-REV-1-class regression.
8. **cfg lattice.** Production arm under
   `all(iommu-program, virtio, r02b-i1-logical-topology)`; parked
   arm `UnsupportedBackend` otherwise; `cfg(test)` mirror under
   test. `cargo check` clean on the default profile AND the
   production feature triple — both verified on this head.
9. **Census cells — all recounted first-hand.** kernel/src: **247
   files / 155,375 LoC** (`find kernel/src -name '*.rs' -exec cat
   {} + | wc -l`), cap/ **16,172**, syscall/ **9,874**, iommu/
   **8,628**, virtio/ **15,299** — all exact against this head.
   TRACK-U `| ` rows: **505** (the lane's END row). Dispatch:
   **85 arm-pattern members** re-counted via the r40_1 convention
   (8-space `SYS_*` names between `let ret = match syscall_num` and
   the `_ =>` arm) with `SYS_SHAREDFRAME_DMA_PROGRAM` present; the
   manifest regenerates identically (abi-freeze PASS), the row-84
   doc re-aims landed on both abi twins, and the parked arm's
   `UnsupportedBackend` is intact — zero wire-shape change holds.
10. **Suite classification — every failure is a disclosed
    integrator-owned literal.** `7137 passed / 304 failed / 19
    ignored` on this head, byte-identical to the lane's claim. The
    304 decompose as: TRACK-U census literals (505 vs pinned 504),
    kernel/src recount + per-file LoC literals (155,375 vs pinned
    155,214 etc.), R0_14 cells, two w6-era source needles
    (`space.rs missing dma_programmed_device:Option<u32>` —
    the field widened to the array, disclosed), and the
    `PoisonError` cascades off the mid-lock census panics. The
    cascade claim verified first-hand: `r_w3_sharedframe_dma_bind`
    re-run in isolation — all behavioral legs green, only
    `tracker_census`/corr bookkeeping literals stay red. Zero
    `r_w7_iommu_multi_device::*` failures.
11. **Merge-order disclosure honored.** Sibling
    `feat/w7-sf-dma-unbind` (@0a2c90aa) touches `space.rs` (+265) —
    the lane's sidecar names it and the re-aim union is the
    integrator's. No overlap with the record/set edits observed in
    this diff.

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/w7rev \
  cargo test --manifest-path /tmp/w7rev/kernel/tests/r01a-host/Cargo.toml --lib
  → FAILED. 7137 passed; 304 failed; 19 ignored  (all 304 =
    integrator-owned census/literal/PoisonError classes — zero
    behavioral, zero lane-own; cascade victims pass in isolation)

bash tools/check-abi-freeze.sh
  → PASS: all 20 manifest-touching transitions amendment-covered;
    frozen surface identical to committed manifest (regen
    provenance verified) — incl. @a7ef1647: 12 drifted rows, 2
    markers

cargo check -p veridian-kernel --target x86_64-unknown-none
  → Finished `dev` profile (warnings only)
cargo check -p veridian-kernel --target x86_64-unknown-none \
    --features 'virtio,iommu-program,r02b-i1-logical-topology'
  → Finished `dev` profile (warnings only)
```

## Corrective addendum — `corr/w7-iommu-multi-device`

All four findings closed at the merged head (`wave1/integration` with
the w6-dma-bind-perms chain's `bind_perms` ceiling fused into the
A-D1-11 surface; the 155,375/505 census figures in the original
findings are the rev head's — the corr re-derives at the merged head:
kernel/src **155,590**, `cap/` **16,380**, space.rs **14,508**,
TRACK-U `| ` rows **510**):

| Finding | Closure |
|---|---|
| F-W7IMD-REV-1 (n) | **Closed — discrimination implemented.** `narrow_shared_dma_claim`'s re-plant now carries the commit leg's `match` verbatim: `Ok(()) => break`, `Err(crate::iommu::IommuError::PermissionDenied) => continue` (a detached member falls through to the next recorded member), `Err(_) => break` (every other error fails closed). The implemented check now matches the documented one; outcomes converge as the review noted. Expected-red pin `defect_n_w7imd_rev1_narrow_replant_discriminates_permission_denied` greens. |
| F-W7IMD-REV-2 (n) | **Closed — records-first refusal.** The `cfg(test)` door arm counts `devices_in_iommu_domain(did)` and refuses `InvalidState("bound device-set exceeds the program record bound")` before any record mints; the `!packed_devices.is_full()` silent truncation is gone. Expected-red pin `defect_n_w7imd_rev2_model_arm_refuses_over_bound_set` greens. |
| F-W7IMD-REV-3 (n) | **Closed — anchor membership consulted.** The model arm consults the anchor's own `entry.iommu_domain == Some(did)` stamp — the same evidence every other member is enumerated by, and the mirror of production's `assignment_domain(bdf) != did` refusal — refusing `InvalidState("device is not attached to the window's bound dma domain")` an unstamped or other-DID anchor before the record mints. Expected-red pin `defect_n_w7imd_rev3_model_arm_checks_anchor_membership` greens. |
| F-W7IMD-REV-4 (n) | **Closed — machine tie.** `MAX_DMA_PROGRAMMED_DEVICES` carries `const _: () = assert!(crate::virtio::handoff::MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES)` under `#[cfg(any(feature = "virtio", test))]` — a table widening can never silently narrow the record bound (the literal itself stays so virtio-less profiles still build `SharedFrameObject`). Expected-red pin `defect_n_w7imd_rev4_record_bound_machine_tied` greens. |

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w7_iommu_multi_device.rs` (10
tests); `pub mod r_corr_w7_iommu_multi_device;` at lib.rs END; sorted
MODS/ROWS inserts; TRACK-U END row `| corr-w7-iommu-multi-device |`
(census 509→510) + impl/rev Evidence cells amended; sidecar
`kernel/logs/solo-integration/corr-w7-iommu-multi-device.cmd.txt`;
lane doc `docs/tracku/CORR_W7_IOMMU_MULTI_DEVICE.md`. Production edits
live in `kernel/src/cap/space.rs` only (the re-plant `match`, the two
model-arm consults, the const-assert tie) — kernel-internal, zero wire
drift (`tools/check-abi-freeze.sh` PASS — no amendment needed).
Own-lane census cells re-aimed in place (`rows, 505`/`506` → 510;
R0_14 needle set `16,172`/`9,874`/`155,375` → `16,380`/`9,881`/
`155,590`; lib.rs `recount:kernel_loc` tip arm `155_590` first per
merge convention, merge-w7 arm backfilled); lane anchor-stamp fixtures
re-aimed with `Re-aim (corr-w7-iommu-multi-device)` markers (the F-3
consult requires the membership the attach path guarantees); 11
`sharedframe_dma_bind` callsites re-aimed to the 4-arg signature with
`Re-aim (merge-w7-iommu-multi-device)` markers; other lanes' census
literals stay integrator-owned expected-red.
