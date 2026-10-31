# REVIEW-INTERNAL-PHASE35 — 2026-09-21 (35-rev)

**Verdict: SOUND** — 0 critical / 0 major / 3 minor / 3 notes.

The milestone claim verifies against the raw evidence: under
`ptvblk`+`intremap=1` the gen-1 vblk claim drives the PHASE4-held
capless binding live (`pt vblk live map iova=0x40020000` → `pt vblk
live armed`), the choreo's anchor sweep kills the claim with the
binding live (`[init-pt] vblk anchor revoked` → `pt vblk gen1 handle
dead`), gen-2 re-claims (`re-claim gen=5`), re-mints the domain
(`gen2 domain cptr=115`) and re-maps, and the attach is the drain
leg: `[P35-PROBE] bdf=0000:00:03.0 fsts=0x00000002
frcd=0x40020000:0xc000000600000018` → `[P35-PROBE] … observed=true
records=1` → `[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0
disarmed=true revoked=1 probe=true` → `pt vblk attach=Ok` →
`[P35-QUIESCE] did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk
detach=Ok` → `pt vblk gen2 quiesce=Ok` — 3/3, the probe's FRCD IOVA
(0x40020000) and SID (0x0018 = 00:03.0) name the drained device
verbatim. Refusal cells honest: ptvblk+intremap=0 3/3 `pt vblk
attach refused rc=0xfffffffffffffff9` pre-drain with zero P35
markers; `pt` 6/6 byte-identical (`rc=…f8` only), zero
drain/quiesce/severs on the live domain-2 consumer. Host suite
re-measures **2218/0/19 +19 doctests** at the review base — the
≥2218 gate met exactly.

## Findings

### m-35-1 (minor) — the fault-probe's `observed=true` is not requester-scoped; any live fault on any Intel unit satisfies it

`kernel/src/iommu/mod.rs:1490-1505` (`nonzero_fault_snapshot`) returns
the first nonzero `(fsts, frcd_lo, frcd_hi)` across every Intel unit
— never compared against the drained `bdf`'s requester-id nor the
revoked IOVA window. `mod.rs:1267-1283` treats the first hit as the
probe's `observed=true`. Mechanism of the lie: in the r35-3 cell the
e1000 stays live on domain 2 throughout — a concurrent e1000 (or
stale, never-cleared) fault record inside the 4M-iteration poll
window would satisfy `observed` without the disarmed device ever
being doorbelled to a fault. Direction is safe on both faces — the
drain already revoked every mapping and `detach_and_deprogram` runs
ALWAYS regardless of the probe, so `observed=true` only ever *admits*
the attach the drain already made safe, and `observed=false` refuses
while still landing the deny — and the raw `(fsts, frcd)` is journaled
(`[P35-PROBE] fsts=… frcd=…`) so the evidence is auditable
post-hoc. But "deterministic fault-probe" overstates a bounded
any-fault poll; the probe is weaker than its name. Fix shape: after a
nonzero hit, compare the FRCD hi-qword requester-id field against
`vtd_source_id(bdf)` (or require the recorded IOVA inside a revoked
window); a mismatch keeps polling within the same budget.

### m-35-2 (minor) — `disarm_queue_for_bdf` skips active-but-unarmed stamped entries; the stale `iommu_domain` stamp keeps a map channel into the retired DID

`kernel/src/virtio/handoff.rs:379-399` clears `queue_armed` AND
`iommu_domain` only on `active && queue_armed` entries. An entry that
is `active`+`iommu_domain`-stamped but never armed (claim-attached
consumer that never ran `SYS_VIRTIO_SETUP_QUEUE`, or armed-then-
disarmed earlier) keeps its stamp through the drain — the liveness
pair's armed leg reads it as absent (`armed_notify_for_bdf` :357
requires `queue_armed`), so the drain runs probe-less and still
detaches, but post-drain `dma_map_and_record` (`syscall/mod.rs:5568-
5571`) reads the surviving stamp under a brief table-lock hold and
`map_domain_iova` lands under a *later* `SMOKE_MANAGER` hold — a
split-read TOCTOU that plants guest IOVAs into the retired, capless,
dead domain's SLPT ledger. No DMA reach — `detach_and_deprogram`
re-pointed the device's CE to the blocked domain — so this is the
m-34-1 class: an un-stamp gap, ledger residue on a zombie domain, not
an escape. Fix shape: decouple the stamp clear from `queue_armed` —
`disarm_queue_for_bdf` should cut `iommu_domain` on every active
entry naming `bdf` (armed or not), matching the m-34-1 park-path
un-stamp's rationale; optionally re-validate the domain inside the
`map_domain_iova` hold.

### m-35-3 (minor) — P35-R2's "closing drain pass" is claimed but absent door-side; post-commit fault records churn the proven terminal

P35-R2 ratifies `containment_confirmed` only on "CE re-pointed +
domain-scoped flush + the closing drain pass"; `quiesce_domain_devices`'s
doc (`mod.rs:1592`) states "The closing fault drain runs door-side
over this same manager hold", and `drain_faults`'s method doc
(:1453-1454) names "the quiesce door's closing pass" as a caller.
Neither `kernel_quiesce_dma_domain` (`space.rs:3736`) nor
`claim_drain_entry` (`space.rs:3804`) calls `drain_faults` — the leg
commits the terminal immediately after `quiesce_domain_devices`.
Consequence: a fault record raised by DMA posted in the CE-clear
window (the n-34-2 unfenceable class) lands *after* the commit —
`dma_domain_process_fault` (`space.rs:4157`) walks a live `Quiesced`
domain into `Faulted` (sub-budget) or `Quarantined`+attempt-result.
Fail-closed (the flip is restrictive, still freeable on attempt
success), and the door-boundary `drain_faults` at `syscall/mod.rs:141`
consumed everything raised before door entry — but the flag's
ratified proof sequence is a leg short of its own claim, and a
`Faulted`-flipped revoked-attached domain joins the Retain class
(n-35-2). Fix shape: run `self.drain_faults(space)`/`crate::iommu::`
`drain_faults` after the leg inside the same holds (the method form
already exists for exactly this), or drop "the closing drain pass"
from P35-R2's wording and the two doc comments.

### n-35-1 (note) — the probe doorbells queue index 0 unconditionally

`mod.rs:1268`: `notify_queue(bar, notify_off, 0)` — the armed queue's
index is never threaded through `armed_notify_for_bdf` (only
`bar_phys`+`notify_off` are returned). A consumer armed on a nonzero
queue yields a doorbell the device ignores → no DMA → no fault →
4M-poll timeout → `HardwareTimeout` though the binding genuinely
drained. Denied-but-intact still lands (the always-run detach), and
the refusal self-heals: post-detach the assignment reads blocked, so
a retry attach short-circuits `Ok`. TCG only ever arms queue 0, so
this stays unexercised in evidence. Fix shape: carry the queue index
in `armed_notify_for_bdf`'s return (or probe every armed index).

### n-35-2 (note) — wedge closure is scoped to Created|Active pre-states; Quarantined-unconfirmed/Faulted attached domains retain forever

`claim_drain_entry` (`space.rs:3819-3829`) returns `Retain` for any
non-eligible lifecycle outside `Created|Active` — the hardware leg
never retries a domain that entered `Quarantined`+unconfirmed while
attached (a failed fault-path quarantine, or a pre-35 software
quiesce refusal) before revoke, nor `Faulted`/`Quiescing`. That is
fail-closed and arguably correct — an unproven containment must not
free — but "the permanent-wedge arm closes" (35.2 ledger, P35-R2
context) covers only the newly-reachable class; the unconfirmed-
quarantine subclass stays wedged by construction. Worth one line in
the carries table if a later phase owns it; no code change required
for the claim to be honest.

### n-35-3 (note) — transient attach refusal window between anchor-death and reclaim processing

A gen-2 attach landing after the anchor revoke but before the deferred
drain frees the doomed `DmaDomainObject` still sees
`dma_domain_by_iommu_did(live_did)` resolve Some → skips the drain →
fails closed at `assign_device`'s re-point legality (`space.rs:4636-
4645` → `mod.rs` assign lattice). Self-heals at the next drain point
(`SYS_PROCESS_EXIT`/`SYS_CNODE_REVOKE`/`drain_pending_reclaim`
callers) — the object is freed, the DID becomes capless, the retry
drains. Documented posture; only noted because the DQ-35-4(a) cell
interleaves re-claim→attach *after* the revoke handshake completed,
so the window is real but unexercised.

## Axis ledger

1. **Drain authorization — PASS.** `drain_held_binding`'s only caller
   is the attach door's capless survey (`space.rs:4638`), strictly
   post-`issue_dma_attachment` (`broker.rs:224` — Unprovisioned/Revoked
   need a LIVE same-owner claim on the target device + same-owner-gen
   domain binding; Provisioned/Bound/Active admitted directly; forged
   tokens refuse on `presented != broker_token`), strictly post-gate so
   refusals preserve pre-gate IRTEs (M-34-1 lease holds). The drain
   re-reads `assignment_domain(bdf)` inside its own SMOKE_MANAGER hold
   and refuses `PermissionDenied` on `live_did != expected_did` —
   caller-substituted DIDs cannot steer it, and every assignment
   mutator is a CAP_SPACE door so the survey→re-read window cannot
   drift. A stamped live DID skips the drain entirely — a forged or
   absent claim cannot reach a live claim-bound binding.
   `disarm_queue_for_bdf` is the second `queue_armed` writer and has
   exactly two callers — the program arm (:1240) and the `#[cfg(test)]`
   host arm (:1369) — both inside `drain_held_binding`, reachable only
   through the capless gate. The capless gate IS the only caller.
2. **Quiesce honesty — PASS (m-35-3).** `containment_confirmed` is
   written only where proof lands: leg `Ok` → terminal+confirmed; leg
   `Err`/`iommu_did=None` → byte-identical `Quarantined`+false
   (`space.rs:696-723`); fault-path quarantine writes
   `containment_confirmed` only on `Quarantined` with the attempt's
   own result (:4183-4184). The Quiescing race: `Quiescing` is live-
   reachable only as a committed claim `post_lifecycle`
   (`space.rs:646`); a fault is serialized by the same `CAP_SPACE`
   hold the claim/commit steps run under, and the R-16-3 arm
   (:4150-4153) forces `Quarantined`+false — no torn terminal.
   Caveat: the ratified proof's closing drain pass never runs
   (m-35-3).
3. **Drain ordering vs IRTE/probe windows — PASS (m-35-1, n-35-1).**
   The sequence is disarm → `revoke_domain_mappings` (full unmap +
   per-map flush + post-walk leaf-absence proof, `mod.rs:1403-1450`)
   → doorbell→FSTS probe → `detach_and_deprogram` ALWAYS — on probe
   failure the deny still lands and `HardwareTimeout` returns
   (denied-but-intact verified at :1302-1311). Between revoke and
   detach the CE still names the old domain whose leaves are proven
   absent — DMA faults, never unbound-translates; post-detach the CE
   is re-pointed blocked. No unbound-DMA window. Probe lies are
   limited to false-positive `observed` (m-35-1) and false-negative
   on nonzero queue index (n-35-1) — both fail in safe directions.
4. **Liveness completeness — PASS.** `mappings`+`queue_armed`+probe
   covers the initiatable surface: empty mappings ⇒ no leaf to hit;
   unarmed queue ⇒ device-side QueueReady never rose; and the claim
   never asserts more — n-34-2's posted-write window is documented
   unfenceable verbatim in the drain's doc (`mod.rs:1180-1181`), the
   probe comment (:1262-1263), P35-R3, and both sidecars. "Observed,
   never claimed fenced" — the wording check passes everywhere it
   appears. The unarmed-stamp residue the pair cannot see is m-35-2.
5. **`pt` non-regression — PASS.** Domain-2's binding is
   unreachable-by-drain, not merely undrained: its DID is stamped by
   a live `DmaDomainObject`, so `dma_domain_by_iommu_did` returns
   Some at the gate (:4637) and the drain is skipped structurally —
   `attach_device`'s re-point then refuses attached→attached. No
   claim path can drain it while its object lives; when the object
   dies the binding is a capless residual by design. 6/6 pt evidence:
   zero vblk/P35/P34 lines, `rc=…f8` only.
6. **Deferred-drain wedge closure — PASS (n-35-2).**
   `claim_drain_entry` (:3804) runs `quiesce_attached_hardware_leg`
   inside the claim's own CAP_SPACE hold (:3858-3864 — CAP_SPACE →
   SMOKE_MANAGER preserved); `DmaDomainClaim.hardware_quiesce` carries
   the verdict to `drain_pending_reclaim`'s step (b) which prefers it
   verbatim (`Some(result) => result.is_ok()`); on `Ok` the post-state
   `Quarantined`+confirmed commits and `complete_drain_entry` →
   `free_dma_domain` frees — the revoke-while-attached wedge arm
   closes on proof. `live_pre` re-check at :3894-3904 re-enqueues on
   a divergent transition; `DRAINING` guards re-entrance. The
   unconfirmed-quarantine subclass retains forever — n-35-2.
7. **Epoch/idempotence — PASS.** Re-drain on an already-detached
   binding: `Some(live_did) == blocked_domain` → `Ok` no-op
   (:1198-1200). Re-arm after a refused drain: pre-leg refusals are
   side-effect-free; post-leg refusals are denied-but-intact —
   `mark_queue_armed` can re-set `queue_armed` but never re-stamps
   `iommu_domain`, so `dma_map_and_record`'s Some-check refuses —
   verified in code. A second claimant mid-drain is unreachable —
   the whole door body (issuance → survey → drain → re-point → DID
   stamp) runs under one `CAP_SPACE.lock()` hold (`syscall/mod.rs:5176`
   door → `space.rs` body); claim mint/revoke are doors on the same
   lock. Claim-drain idempotence verified: `already_eligible` skips
   the leg and frees directly.
8. **Diff hygiene + suite — PASS.** Per-commit file sets match the
   ledger declarations: 35.1 `iommu/mod.rs`+`handoff.rs`+`r35_1`+
   declared anchor-maintenance re-points of r25_13b/r26_9; 35.2
   `space.rs`+`r35_2`+declared r34_2/r34_5 re-points; 35.3
   `vmm_smoke/pt_leg.rs`+`init/loader.rs`+runner+logs+sidecar; 35.4
   loader comment+r35_4+sidecar; 35.5 docs/r35-k/r35_5+sidecar. The
   `#[cfg(test)]` software quiesce arm (`kernel_quiesce_dma_domain_unlocked`)
   is untouched — all new door code sits under
   `all(not(test), iommu-program, virtio, r02b-i1-logical-topology)`;
   the host-harness `drain_held_binding` arm is additive bookkeeping
   only. The `shared/` ABI churn on the merged window (`ASSISTANT_WEIGHT_*`,
   `DOMAIN_DMA_EVIDENCE_SLOT` 69→73) belongs to the ai/g4+fix lanes —
   phase-35 consumed no new ABI row, consistent with DQ-35-3(a).
   Suite: **2218/0/19 +19 doctests** at review base `0d93375` — the
   ≥2218 expectation met exactly (the 35.5-recorded 2212 grew via the
   merged g4/fix lanes' pins; never decreased). Ledger rows present
   per step, all `done`.

## Evidence reproduction (the greps, verbatim)

- `ptvblk/intremap-1/r{1,2,3}.log`: identical chain ×3 —
  `pt vblk live map iova=0x40020000` → `pt vblk live armed` →
  `[init-pt] vblk anchor revoked` → `pt vblk gen1 handle dead` →
  `[init-pt] vblk re-claim gen=5` → `pt vblk gen2 domain cptr=115` →
  `gen2 dma_map` ×2 → `[P35-PROBE] fsts=0x00000002
  frcd=0x40020000:0xc000000600000018` → `[P35-PROBE] observed=true
  records=1` → `[P35-DRAIN] old_did=1 new_did=0 disarmed=true
  revoked=1 probe=true` → `pt vblk attach=Ok` → `[P35-QUIESCE]
  did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` →
  `pt vblk gen2 quiesce=Ok`. `drain pass records=1 delivered=0
  unresolved=1` — the capless DID's kernel-level record, honest.
  out.txt: `marker_chains=OK` ×3.
- `ptvblk/intremap-0/r{1,2,3}.log`: same live drive + revoke-live +
  re-claim, then `pt vblk attach refused rc=0xfffffffffffffff9`
  pre-drain; zero `P35-DRAIN`/`P35-QUIESCE`/`P35-PROBE`.
- `pt/intremap-{0,1}/r{1,2,3}.log`: `attach refused … fffffff8`
  (e1000 `with_entry` None) only; zero vblk lines, zero P35 markers,
  zero severs on domain 2.

## Exit recommendation

SOUND — no corrective lane required. The three minors are
report-not-fix candidates for a later lifecycle pass: probe
requester-scoping (m-35-1), the unarmed-stamp cut (m-35-2), and the
claimed-but-absent closing drain pass in the quiesce leg (m-35-3 —
the wording fix alone lands it, since the safe direction already
holds). The milestone claim — live-held drain → attach → quiesce →
detach → gen-2 re-attach on TCG — is verified end-to-end against
raw logs at N=3, and every review axis passed.
