# REVIEW-INTERNAL-PHASE34 — 2026-09-21 (34-rev)

**Verdict: REVISE** — 0 critical / 1 major / 2 minor / 4 notes.

The milestone claim verifies against the raw evidence: under
`ptvblk`+`intremap=1` the attach progression runs
`IRTE programmed+IEC` → issuance → `IRTE cleared+IEC` + `context
cleared did=Some(2)` → `[P34-RELEASE] old_did=2 new_did=0` → IRTE
re-programmed + `context programmed did=3` → `pt vblk attach=Ok` →
`IRTE cleared` + `context cleared did=Some(3)` → `pt vblk detach=Ok`,
3/3 (release_at<attach_at<detach_at = 513/518/522, 515/520/524,
515/520/524 — byte-identical to the ledger row). Zero `P34-RELEASE`
under ptvblk+intremap=0 and under both `pt` postures (6/6). The
release seat (`space.rs:4474`) is strictly post-`issue_dma_attachment`
and post-`iommu_did` resolution, strictly pre-`attach_and_program_device`;
the capless predicate + expected-DID re-check + liveness gate +
shared detach tail are all as designed; the epoch discipline is
clean (the release touches no broker state; only the new token's
lifecycle bumps `attachment_epoch`). The host suite re-measures
2157/0/19 (+19 doctests) at the review base — exactly the 34.5
recording.

The REVISE is driven by one major on the phase's own refusal-clean
claim: the post-gate unwind the new release arm invokes
(`unprogram_irte_for_attach`) clears the device's IRTE slot
unconditionally whenever the sid is recorded — it cannot distinguish
the IRTE the gate just programmed from the IRTE PHASE4 provisioned at
boot. A refused release on a live boot-held binding therefore returns
`UnsafeToEnable` *and* severs the device's MSI route — the binding
record is byte-identical; the interrupt delivery is not. The defect
is inherited from the §6.6/25.13b unwind (r33-4b/ir1 evidence shows
the same `IRTE cleared+IEC` on the refused attach) and is not
exercised by the r34-3 grid (every release succeeded; every recorded
refusal lands upstream of the gate), but it is on the code path this
phase added, it is reachable by a legitimate same-owner claimant
under a live-binding posture, and it contradicts the door comment's
"the boot binding stays byte-identical". Corrective lane: make the
gate→unwind pair provenance-aware.

## Findings

### M-34-1 (major) — post-gate refusal unwind destroys a pre-existing IRTE; a refused release severs the boot device's MSI route

`kernel/src/iommu/intel_vtd.rs:1234-1269` (`unprogram_device_irte`)
clears the slot + `forget_sid` whenever `ir.sid_programmed(sid)`;
`kernel/src/iommu/mod.rs:1464-1470` (`unprogram_irte_for_attach`)
invokes it with no provenance check; `kernel/src/cap/space.rs:4475-4481`
runs it on the new `release_held_binding` refusal. Sequence on a
live-binding refusal: gate `program_device_irte` (`intel_vtd.rs:1174`)
re-writes sid 0x18's IRTE at index 24 — the same slot PHASE4
provisioned at boot (r34-3 `pt`/`ptvblk` intremap=1 logs, index 24 at
lines ~282/283 — `note_sid` is idempotent, `device_tree.rs:793`) →
issuance succeeds → release refuses `UnsafeToEnable` (`mod.rs:1036`)
→ unwind clears index 24 and forgets the sid. Pre-door state: IRTE
programmed. Post-refusal state: IRTE absent, sid record dropped.
Under IEC a not-present IRTE is not a passthrough — the device's MSI
delivery is severed while its DMA binding (context did=2) stays live
and mapped. That is sever-by-refusal of a live binding on the arm
whose documented invariant is "the boot binding stays byte-identical"
(`space.rs` release-block comment) — true of the assignment record,
false of the interrupt route the binding's consumer depends on.
Inherited, not regressed (identical clear on the r33-4b refused
attach, `kernel/logs/r33-4b/ir1/r33-4-pttcg.r*.log` — the phase-33
review did not surface it); unreachable on the committed r34-3
fixtures (the ptvblk binding is quiesced so release lands; `pt`
attempts no claim-attach on 00:03.0); not pin-covered (the host
harness never touches IR MMIO — `r34_2`'s refusal pins assert the
record only). Persistent: nothing re-programs index 24 until the next
attach attempt.

*Corrective shape:* provenance in the gate→unwind pair —
`attach_gate_program_irte` records `was_programmed =
ir.sid_programmed(sid)` at entry (same sid → identical encoded slot,
so restore is a re-program, not a snapshot) and the post-gate unwind
skips `unprogram_device_irte` when the slot pre-dated the gate; or
carry a `GateIrteLease` token from gate to unwind. One H pin +
ideally one TCG leg: refused release on a held binding leaves
`sid_programmed` true and the IRTE present; journal or marker should
distinguish "refused clean" from "refused with IRTE destroyed".

### m-34-1 (minor) — stale `entry.iommu_domain` stamp on the released-then-failed park path

`kernel/src/iommu/mod.rs:1416-1417` re-stamps the virtio handoff entry
only on attach success; the post-release attach-failure unwind
(`space.rs:4483-4492`) parks the device in the blocked domain but
leaves `entry.iommu_domain = Some(2)` (the boot stamp). Consumers
then read the stale target: `dma_map_and_record`
(`kernel/src/syscall/mod.rs:5568`) maps into `e.iommu_domain`, so a
WRITE-holding cap on the parked device can `SYS_VIRTIO_DMA_MAP` a
guest IOVA→HPA into capless domain 2's SLPT ledger + `mappings`
(domain 2 reads `GuestCandidate` with a bound authority — `map_iova`
admits, `mod.rs:368-378`). No translation impact today: no context
entry references domain 2 after the release and no door can re-target
a capless DID, so the planted records sit in a dead SLPT — but the
state is dishonest ("the stamp is the observable evidence of a
completed hardware program" is violated), the planted `mappings`
entries permanently outlive a later successful re-attach
(`revoke_device` unmaps only the then-stamped domain,
`handoff.rs:342-344`), and the surface is a guest-writable ledger on
a kernel-held domain. Reachability is narrow (needs a post-release
attach failure: domain-root capacity, context program, or
`attached_devices` `RegistryFull`) but real.

*Corrective shape:* on the park path clear the stamp
(`entry.iommu_domain = None` — parked = denied, `dma_map_and_record`
refuses at the `Some` check) or re-stamp to the blocked DID. One H
pin: attach failure after a completed release leaves the entry
unstamped-or-blocked and a subsequent MAP refuses.

### m-34-2 (minor) — every post-open attach refusal leaks an orphan `DmaDomain` record; `MAX_DMA_DOMAINS=8` drains to a global attach wedge

`kernel/src/iommu/mod.rs:551-570` (`create_authorized_domain`)
unconditionally pushes a new record (`id = domains.len()`); the door
opens the domain *before* the release block (`space.rs:4410-4435`),
so a release refusal — like every post-open failure — leaves an
orphaned, capless, authority-bound GuestCandidate record the object
never stamps (`bound_did` stays `None`, so the next attempt opens
another). The table is `Vec<DmaDomain, MAX_DMA_DOMAINS>` with
`MAX_DMA_DOMAINS = 8` (`mod.rs:43`): a same-owner claimant looping a
refused attach (e.g. the armed-queue live-binding refusal, or any
deterministic post-open failure) exhausts it in ≤8 attempts, after
which *every* attach door returns `CapacityFull` until reboot — a
claim-gated, permanent, global DoS on device attach. Inherited from
the pre-P34 open-or-leak shape; the release arm adds one more
refuse-after-open site without correcting it.

*Corrective shape:* reuse — `open_authorized_domain` first looks for
an existing unstamped GuestCandidate record bound to the same
authority (one pending DID per object); or scoped cleanup — the
post-open unwinds drop the record iff this attempt created it (needs
a created-or-reused flag out of the open). One H pin: N refused
attempts leave `manager.domains.len()` unchanged.

### n-34-1 (note) — the successful leg runs IRTE program ×2 + clear ×1 on the same slot

Per attach under IR-on: gate `program_device_irte` → release's
`unprogram_device_context` clears it → `attach_and_program_device`
re-programs (`intel_vtd.rs:1397`). Idempotent and correct, but the
release could inherit the gate's route (the encode is deterministic —
same slot content) and the attach would still be the final arm; the
churn is journal noise plus two gratuitous MMIO round-trips. No
correctness impact — noted for the corrective lane's consideration
alongside M-34-1 (a provenance-aware unwind would naturally skip the
release-leg drop too only if the attach's re-arm is guaranteed; if
not, keep the drop — the clear→program window is fail-closed).

*Corrective shape:* none required; if touched, keep
hardware-before-bookkeeping order unchanged.

### n-34-2 (note) — liveness gate is domain-scoped and does not cover in-flight DMA

`mod.rs:1036` reads `self.domain(live_did)?.mappings.is_empty()` —
the *domain's* map ledger, not the device's. A second device sharing
the capless domain with non-empty mappings refuses this device's
release — over-broad, but fails closed (a refused release is the
safe direction). The residual the gate structurally cannot see: DMA
posted before the context clear — `queue_armed`+`mappings` covers the
ability to *initiate* new DMA, not in-flight completion; VT-d context
invalidation does not fence already-posted writes. This is the
documented 35.3 drain-handoff surface (PLAN row 242) — refuse rather
than approximate is the designed posture — recorded here so the exit
gate shows it was weighed, not missed.

*Corrective shape:* none this phase; the 35.3 handoff is the drain
design.

### n-34-3 (note) — partial `detach_and_deprogram` failure inside the release leaves a record-vs-hardware split that only a retry heals

If `unprogram_device_context` fails between the CE clear and
`set_blocked_domain` (e.g. `iec_invalidate_irte`/`run_invalidate_plan`
QI timeout, `intel_vtd.rs:1311-1320`), `release_held_binding` returns
`Err` with the assignment still naming the old DID while the hardware
is already denied (CE blocked-posture, IRTE cleared). The door then
unwinds issuance + IRTE (no-op) and refuses — the ledger claims a
live did=2 binding on a dead device. Fail direction is correct (deny
> wedge), the split self-heals (the next release attempt re-runs the
tail idempotently — the CE is already cleared, `set_blocked_domain`
re-points), and `[P34-RELEASE]` correctly never journals a partial
release — but no marker distinguishes "release refused at gate" from
"release refused mid-sequence with hardware already moved".

*Corrective shape:* optional — a `P34-RELEASE-FAIL` journal on the Err
arm, or fold the tail into set_blocked_domain-last-with-retry;
diagnostics only.

### n-34-4 (note) — `unwind_issuance`'s `let _ =` on `clear_dma_attachment` hides a wedge class if the token invariant ever drifts

`space.rs:4404-4408` ignores the broker's refusal. Today the call is
unfailable by construction (the same `domain_token` object is
presented to `issue_dma_attachment` and `clear_dma_attachment`; the
recorded `attachment_domain` is `Some(presented)` — equality holds).
If anything ever interposed between issue and unwind (domain re-bind,
token re-mint), the clear silently refuses, `attachment_issued` stays
true, and the device can never attach again. Unreachable now; the
silent-ignore is the fragile bit.

*Corrective shape:* `debug_assert`/journal on the `Err` arm, or a
comment stating the invariant the `let _ =` relies on.

## Axis ledger

1. **Authorization — PASS (M-34-1 side-noted).** A forged/absent claim
   cannot reach the release: `issue_dma_attachment`
   (`broker.rs:224-298`) is upstream of the release block
   (`space.rs:4384` vs `4474`); its claim arm requires a live
   same-owner claim on the *target* device (`owner_of(&id)` Some) AND
   the domain bound to a live same-owner-generation claim
   (`live_gen == bound_gen`) — Unprovisioned/Revoked with neither
   refuses `InvalidStateTransition`, `Failed` is terminal, and the
   stamped-live-DID/attached-elsewhere arms refuse earlier still
   (`space.rs:4217-4230` §6.6 sweep, `4269` §6.5 policy, `4341` gate).
   Claim-dead-mid-window is unreachable: the whole door body runs
   under `CAP_SPACE.lock()` and claim mint/revoke are door operations
   on the same lock (34.5's disposition verified in code — the fault
   drain also takes CAP_SPACE first, `mod.rs:1663`, so no
   CAP_SPACE-free mutator exists). Stale generation refuses at
   issuance. Non-boot capless domains (orphaned `DmaDomain` records —
   m-34-2) are releasable only when quiesced — semantically the same
   class as boot-held; acceptable. The `expected_did` re-check inside
   `release_held_binding` (`mod.rs:1033`) closes the
   door-read→release TOCTOU even if a SMOKE_MANAGER mutator ever ran
   outside CAP_SPACE.
2. **Ordering vs IRTE churn — PASS.** The release's
   `detach_and_deprogram` (`mod.rs:1075-1097`) runs
   `unprogram_device_context` (CE→blocked-posture, IRTE drop,
   domain-scoped invalidate — `intel_vtd.rs:1291-1329`) strictly
   before `set_blocked_domain`; the re-point refuses if the record
   moved. Between CE-clear (log 512) and CE-program did=3 (516) the
   device has no present context entry — DMA faults, never
   unbound-translates; the IRTE window (510→514) is fail-closed
   blocked. No unbound-DMA window exists on the success path. The
   *refusal* path's IRTE handling is M-34-1.
3. **Liveness gate completeness — PASS (n-34-2).** `mappings` empty +
   `queue_armed` false covers the initiatable live-binding surface:
   empty `mappings` ⇒ no translated IOVA exists to hit; unarmed queue
   ⇒ the consumer never enabled DMA production; pending invalidation
   is synchronous (`run_invalidate_plan` completion-polls); the fault
   queue is drained at the door boundary before the body runs; the
   §6.6 sweep catches any recorded attachment. Uncovered surface is
   the deferred drain (in-flight posted DMA) — documented, n-34-2.
4. **Epoch correctness — PASS.** The boot-held binding carries no
   broker record; `release_held_binding` makes no broker call, so no
   `attachment_epoch`/lifecycle mutation occurs on it.
   `clear_dma_attachment` (`broker.rs:311-326`) is invoked only via
   `unwind_issuance`/`SYS_DMA_DETACH_DEVICE` on tokens issued this
   session — its epoch bump is the new-token lifecycle, and the
   token-equality check makes a foreign-epoch clear a refusal.
   Evidence under intremap=0 (refused pre-issuance) shows zero
   mutation of any kind.
5. **`pt` non-regression — PASS (with M-34-1 caveat).** Domain 2 is
   unreachable-by-sever on the *binding* dimension: detach/quiesce
   doors cannot name a capless domain (no `DmaDomainObject`, no
   `attached_devices` record); `assign_device`'s re-point lattice
   (`mod.rs:932-943`) refuses live attached→attached; release
   requires the claim on the *bdf itself* plus quiescence; a live
   binding refuses. 6/6 evidence: zero `P34-RELEASE`, claim posture
   byte-identical, `ddenv gen=3` undisturbed. The caveat: the refused
   attempt still clears the device's IRTE (M-34-1) — severed route,
   preserved binding.
6. **Refusal-clean — CONDITIONAL PASS → M-34-1.** Reproduced from raw
   logs: under ptvblk+intremap=0 (3/3) refusal is pre-write
   (`…refused the device's IRTE`, `rc=…f9`) — context `did=2` intact
   at end-of-log, zero clears, zero re-points; under `pt` (6/6) the
   only refusal is `with_entry` `rc=…f8`. Every *recorded* refusal is
   byte-identical. The unrecorded class — post-gate refusal on a
   device with a pre-existing IRTE — is not byte-identical at the IRTE
   level (M-34-1); the claim holds for the assignment record only.
7. **Diff hygiene — PASS.** Five lane commits, one commit per
   `phase34 34.X:` step, files confined to declarations: 34.1
   `kernel/src/iommu/{mod.rs,amd_vi.rs}` (the amd_vi `+1` is the
   declared cfg-gate) + harness mount + `r34_1` + re-anchored
   `r25_10/r26_9/r27_7`; 34.2 `space.rs` +45 single-hunk inside the
   `not(test)` arm (`#[cfg(test)]` arm byte-identical — verified by
   diff, single `@@ -4435` hunk) + `r34_2`; 34.3 runner + logs +
   sidecar only; 34.4 `loader.rs` comment-only + runner + `r34_4`;
   34.5 docs/logs/`r34_5`. No `cargo fmt --all` churn, no stray
   kernel-behavior edits, sidecars and ledger rows present per step,
   `git pull --rebase` discipline evident in the linear lane history.
8. **Suite — PASS.** `cd /tmp && RUST_MIN_STACK=16777216 cargo test
   --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml`
   at review base `6e0f468`: **2157 passed / 0 failed / 19 ignored**
   (+19 doctests) — matches the 34.5 recording and the ≥2157 gate.

## Evidence reproduction (the greps, verbatim)

- `ptvblk/intremap-1/r{1,2,3}.log`: each carries the full chain —
  `IRTE programmed+IEC …index=24` (gate) → `authorized guest-candidate
  domain id=3` → `IRTE cleared+IEC` + `context cleared did=Some(2)` →
  `[P34-RELEASE] bdf=0000:00:03.0 old_did=2 new_did=0` (lines
  513/515/515) → `IRTE programmed+IEC` + `domain id=3
  backend=IntelVtd` + `context programmed did=3` → `pt vblk attach=Ok`
  (518/520/520) → `IRTE cleared+IEC` + `context cleared did=Some(3)` →
  `pt vblk detach=Ok` (522/524/524). `p34_release_count=1`,
  `p34_verdict=attach_ok` per iter; `marker_chains=OK` ×3 in out.txt.
- `ptvblk/intremap-0/r{1,2,3}.log`: `interrupt remapping is a
  precondition … refused the device's IRTE` + `pt vblk attach refused
  rc=0xfffffffffffffff9`; `grep -c P34-RELEASE` = 0; context `did=2`
  programmed at ~line 279 and never cleared.
- `pt/intremap-{0,1}/r{1,2,3}.log`: zero `P34-RELEASE`; e1000
  `VirtioDevice entry not found` `rc=…f8` only.
- `[P34-RELEASE]` appears nowhere else in the tree's committed logs
  outside r34-3 (`grep -rn` scoped) and fires exactly once per
  success leg — the marker posts only after the completed tail.

## Exit recommendation

REVISE — corrective lane for M-34-1 (provenance-aware IRTE unwind;
bounded: `was_programmed` capture at `attach_gate_program_irte` +
conditional skip in `unprogram_irte_for_attach`, plus one host pin
and ideally one refused-live-binding TCG leg asserting the IRTE
survives). m-34-1/m-34-2 ride the same lane (one-line-ish fixes: stamp
clear on park, domain-record reuse-or-drop on post-open failure).
The milestone claim itself is verified sound — the corrective is
about the refusal arms, not the success chain.
