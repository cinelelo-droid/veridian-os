# PLAN-PHASE35 — the live-binding lifecycle phase: the kernel quiesce of an attached, live-mapped `DmaDomain` lands for real (door arm + deferred-drain arm), the claim-authorized held drain generalizes `release_held_binding` to a *live* binding (disarm → unmap → fault-probe → detach tail), and the ptvblk claim→attach→quiesce→detach→revoke→reclaim→re-claim arc is exercised verbatim on TCG under `intremap=1` (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `5dbf6ff` (Phase-34 closure —
the 34.6 corrective merged: `GateIrteLease` provenance for M-34-1,
the park-path unstamp, orphan `GuestCandidate` reclaim, the
`[P34-RELEASE-FAIL]` marker; host suite baseline **2167/0/19** + 19
doctests; TCG ptvblk `attach=Ok`/`detach=Ok` 3/3 IR-on).
**Track:** R0.8 Track-E — the eighth phase of
`PLAN-ROADMAP-PHASES-28-42.md`. The roadmap's Phase-35 text is
"Lifecycle under live services: LDD death, quiesce, revoke,
re-provision" — its guest-observing legs (35.1 fault matrix on the
LDD, 35.2 registry-withdrawal as the client sees it, 35.3's Linux
re-serve, 35.5's `-smp 4` teardown storms, 35.6's deferred-teardown
items) are K-parked per the standing doctrine. What the roadmap text
*presumes* and the merged tree does not yet have is the kernel half of
every one of those rows: **a `DmaDomain` holding an attached device
and live mappings cannot be quiesced at all today** — the cooperative
door (`SYS_DMA_DOMAIN_QUIESCE`, row 61) and the deferred-reclaim drain
both run the Ruling-12 snapshot body, which refuses
`has_attached_devices` outright (`UnsupportedBackend`, domain parked
`Quarantined`+unconfirmed — `cap/space.rs:651-657`), so the roadmap's
35.3 sequence (quiesce → detach → IoMem unmap → revoke → reclaim →
re-claim) wedges at its first verb. Phase 35 is that kernel leg —
plus the carry this phase's base names verbatim: the **live-binding
handoff** (the P34-R2 liveness gate refuses a held-but-live binding
typed; the drain + fault-probe transfer that makes it releasable is
the named Phase-35 / roadmap-35.3 work — n-34-2 documents the
in-flight-DMA surface the gate structurally cannot see).

**Why now:** 34.2 seated the claim-authorized release inside
`SYS_DMA_ATTACH_DEVICE` and 34.3 proved the claim→release→attach→
detach round trip on TCG — but only on a *held-but-idle* binding
(`ptvblk`: the native consumer is spawn-denied, so domain 2's
`mappings` stay empty and `queue_armed` stays false). The `pt`
profile's binding is genuinely live (the blk driver DMAs through
`entry.iommu_domain = 2`) and unreachable-by-sever is its current,
correct posture. The endgame the phase feeds — a device the guest
drives, then an LDD death, then re-provision to a fresh `vmm` — runs
the same machinery the other direction: the claim-domain side must
quiesce a device that is still attached (row 61 refuses today), the
revoke cascade must drain a domain rather than wedge it (the deferred
queue re-enqueues a live domain forever), and the held side must
transfer a live binding instead of refusing it. Every leg of that is
host- and TCG-provable now; only the guest's own observation waits
for the box.

**The two quiesce faces share one machinery.** Door face:
`SYS_DMA_DOMAIN_QUIESCE` holds `CAP_SPACE` on a normal syscall
context — the same boundary `drain_faults` already does real MMIO
from (`iommu/mod.rs:1759`; invoked at the DMA-family door boundary,
`syscall/mod.rs:141`). Drain face: `drain_pending_reclaim` runs at the
ratified door-boundary points (`SYS_PROCESS_EXIT` :1192,
`SYS_CNODE_REVOKE` :2011) — also a syscall context, also legally
SMOKE_MANAGER-taking in CAP_SPACE→SMOKE_MANAGER order; its quiesce
step is non-blocking *by contract* (the unlocked body sees only the
claimed snapshot — "no waits, no polls, no hardware I/O" at :624-628),
which is why the hardware arm lands as a separate leg that the
hardware-capable contexts call and the snapshot body never does.
Underneath both sits the already-proven device-side sequence:
`quarantine_domain` (`iommu/mod.rs:1170` — per-device CE blocked
re-point over every attached device + the domain-scoped
`flush_domain`) is the §3.2 quiesce's existing shape, invoked today
only by the fault path (`dma_domain_attempt_quarantine`,
`space.rs:4089`). The held-binding drain face reuses the
`revoke_device` shape (`virtio/handoff.rs:360` — unmap every recorded
mapping → doorbell the armed queue → observe the hardware fault →
`drain_faults`) — the deterministic fault-probe is what makes "the
unmap took" a device-visible fact, not an assumption.

**What Phase 35 produces:**
1. The kernel live-quiesce: `SYS_DMA_DOMAIN_QUIESCE` on a domain with
   attached devices runs the real §3.2 sequence under `iommu-program`
   (per-device CE→blocked posture + domain-scoped flush + completion
   proof + a closing fault drain) — `Quiesced` with
   `containment_confirmed` set iff the sequence proved, `Quarantined`
   fail-closed otherwise (the R-16-3 fault race keeps its existing
   abort shape). The no-attached arm stays byte-identical.
2. The deferred-drain arm: a claim-revoked domain carrying an
   attached device drains to `Quarantined`+confirmed → teardown
   eligible → freed, instead of re-enqueueing forever — the wedge the
   snapshot body's refusal leaves today.
3. The held-binding drain: the attach door's release arm generalizes
   — a *live* capless held binding under a live same-owner claim
   attempt runs disarm → `revoke_domain_mappings` → fault-probe →
   the shared `detach_and_deprogram` tail → attach, where the disarm
   handshake can be proven; where it cannot (a consumer the kernel
   cannot evict, an unreachable notify surface) the P34-R2 typed
   refusal stands verbatim — never approximate (n-34-2's posture).
4. The TCG verdict grid: `ptvblk`+`intremap=1` extended — `pt vblk
   attach=Ok` → **`pt vblk quiesce=Ok`** (the device still attached,
   the domain still mapped — the milestone marker) → `detach=Ok` →
   the re-provision arc (revoke while attached → reclaim → gen-2
   re-claim → re-attach); `ptvblk`+`intremap=0` and `pt` keep their
   byte-identical refusal/non-regression postures.
5. `kernel/logs/r35-k/NOTES.md` — every parked leg carried verbatim
   (the r30/r31/r32/r33/r34 sets + 34-K1) plus the roadmap's own
   Phase-35 text recorded run-ready as the 35-K set — and each carried
   leg's expectation updated for the landed quiesce/drain (a
   `quiesce=Ok` under K is the milestone's evidence shape, not a
   finding).

Rulings marked **PROPOSED** await architect ratification — see the
Sign-off block.

## Normative inputs (binding)

- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §3.2 (kernel-enforced quiesce:
  CE re-point → blocked posture, IOTLB flush, completion proof;
  `Quiescing` is transient, failure → `Quarantined`), §4.5/§4.6
  (fault → quarantine; owner notification), §6.6 (A16-D-13:
  re-assignment requires quiesce+detach), §4.2 (the lifecycle —
  `Quiesced` is what teardown eligibility reads, A-16-5).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 60–66 (the DMA
  block; row 61 `SYS_DMA_DOMAIN_QUIESCE` is the cooperative pre-verb
  on a domain cap — the hardware arm lands *inside* it; rows 67–69
  stay reserved — never allocate without an amendment), the MAX-6
  refusal row.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §2 (claim minting + ownership
  ledger), §9 (teardown order — the claim-anchor revoke cascade is
  what reaches a live domain on provider death; the phase's drain arm
  is what makes it finish).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-5/6/8/9
  (unmap order; guest output hostile; one LDD until Phase-35 proves
  re-provision — *this phase is that proof's kernel half*; H/T/K/HW
  discipline — parked legs recorded pending, never absent).
- `PLAN-PHASE34.md` + `REVIEW-INTERNAL-PHASE34-2026-09-21.md` — the
  format, the review that shipped the corrective (M-34-1
  `GateIrteLease`, m-34-1 park unstamp, m-34-2 orphan reclaim,
  n-34-1..4), and **n-34-2** — the in-flight-DMA residual this phase
  owns: VT-d context invalidation does not fence already-posted
  writes; the drain's posture is bounded-poll + fault-probe +
  documented-unfenceable, refuse where unprovable.
- `kernel/src/iommu/mod.rs` — `release_held_binding` (`:1052` — the
  liveness gate at :1066: `mappings` non-empty OR `queue_armed` →
  `UnsafeToEnable`; the gate this phase's drain arm precedes);
  `detach_and_deprogram` (`:1117` — the shared tail);
  `quarantine_domain` (`:1170` — the per-device CE-clear + flush the
  quiesce arm reuses); `revoke_domain_mappings` (`:1690` — the unmap
  leg); `drain_faults` (`:1759` — the door-boundary drain context
  precedent, CAP_SPACE → SMOKE_MANAGER); `nonzero_fault_snapshot`
  (`:1804` — the probe's observation point).
- `kernel/src/cap/space.rs` — `dma_domain_quiesce` (`:3602` →
  `kernel_quiesce_dma_domain` :3668 → `kernel_quiesce_dma_domain_unlocked`
  :629 — the snapshot body whose `has_attached_devices` arm :651
  refuses `UnsupportedBackend` and parks `Quarantined`+unconfirmed);
  the deferred-reclaim machinery (`PENDING_RECLAIM` :472,
  `claim_drain_entry` :3697, `complete_drain_entry` :3740, the kernel
  wrapper `drain_pending_reclaim` :736 and its ratified call points
  `syscall/mod.rs:1192`/`:2011`); `dma_domain_attempt_quarantine`
  (`:4089` — the fault path's *existing* real-hardware quiesce call,
  `containment_confirmed` honest); the release arm (`:4490-4500`);
  `unwind_issuance` (`:4406`); `claim_binding` (:3342 — the
  revoke-cascade containment link).
- `kernel/src/virtio/handoff.rs` — `revoke_device` (`:360` — the
  drain shape this phase generalizes: `revoke_domain_mappings` →
  `notify_queue` doorbell → `nonzero_fault_snapshot` poll →
  `drain_faults` → reset+inactive LAST); `mark_queue_armed` (`:324`
  — the only `queue_armed` writer); `entry.iommu_domain` /
  `record_window` — the native consumer's live-binding surface.
- `kernel/src/syscall/mod.rs` — `dma_map_and_record` (`:5560` — the
  `SYS_VIRTIO_DMA_MAP` consumer path into `entry.iommu_domain`);
  `setup_queue_epilogue` (`:5604` — arm + readback proof);
  `drain_faults` at the DMA-door boundary (`:141`).
- `vmm_smoke/src/pt/` — `teardown.rs` (`QUIESCE → DETACH →
  DMA_UNMAP → GMEM_UNMAP (IoMem first) → Frame free → anchor revoke`
  — the order the door quiesce must now actually serve on an attached
  domain), `bookkeep.rs` (INV-PT-1 + the order witness), `mod.rs`
  (`PtDoor` — `dma_quiesce` already a leg), `pt_leg.rs` (`:855-871`
  — the attach/detach verbatim pair the quiesce leg slots between;
  the GCP-6 choreo `:1032` — revoke → death probes → gen-2 re-claim —
  the re-provision arc's existing skeleton).
- `init/src/loader.rs` — the `pt`/`ptvblk` specs (e1000 `0x1000` at
  base 40, vblk `0x1800` at base 120 under `ptvblk`); the
  virtio_blk_driver spawn; the DQ-34-5 source-1 ledger.
- `kernel/logs/r34-k/NOTES.md` — the carried K legs + **34-K1** (the
  roadmap's N1/net milestone, still K-gated) + the discharged
  attach-under-K prerequisite record (the model for this phase's
  re-point); `kernel/logs/r34-3/` — the landed milestone evidence.
- `tools/run-r34-pt-tcg.sh` — the pt runner (grid N=3 ×
  `intremap`{0,1} × {`pt`,`ptvblk`}, marker-chain checker, the
  serial-interleave retry convention); the r35 runner is a copy with
  the phase's marker set.
- The roadmap's Phase-35 text (35.1–35.6 verbatim — `kernel/logs/
  r35-k/NOTES.md` 35-K1 records it run-ready, K-gated at the exit) +
  R-20-1 / G-19-1 (the dedicated-reclaim-context ruling — "deferred
  to the `iommu-program` phase"; that phase's adjacency is now, and
  its adjudication is DQ-35-2).

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) — trigger still unmet (no K box) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 | 32 | ALLOCATED |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | ALLOCATED |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | untouched |
| 77–79 | reserved | — | — | never allocate without an A-20-1 amendment |

**This phase proposes no new ABI row.** The recommended milestone
lands inside existing verbs: row 61's contract is already "the
cooperative quiesce" — the hardware arm is its intended body (§3.2
names the sequence; the snapshot shape was the stand-in); the
held-drain rides the existing `SYS_DMA_ATTACH_DEVICE` claim
authorization exactly as the 34.2 release did. If DQ-35-3(b) rules a
versioned consumer-quiesce handshake (a door the live consumer must
answer), it takes a 67–69 reserved row via an A-35-x amendment drafted
before its step lands — never silently.

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P35-R1 | Enter on the Phase-34 closure base `5dbf6ff` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7/P34-R1..R5 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails are bookkeeping). The K-park doctrine carries — every guest-observation leg is recorded run-ready in `kernel/logs/r35-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P35-R2 | **The quiesce arm is honest-or-absent.** `Quiesced`+`containment_confirmed` is written only when the whole sequence proved (every attached device's CE re-pointed + the domain-scoped flush + the closing drain pass); any failure keeps the existing terminal — `Quarantined`+unconfirmed, fail-closed, the R-16-3 fault-race abort unchanged. The software-model build's refusal shape is byte-identical (no `iommu-program` ⇒ the same `UnsupportedBackend`). The snapshot body's non-blocking contract is untouched — the hardware leg lives in the hardware-capable callers, never inside `kernel_quiesce_dma_domain_unlocked`. |
| P35-R3 | **The held-binding drain never approximates.** Where the disarm handshake can be proven (handoff entry reachable, queue disarmed, mappings revoked, the fault-probe observed or the armed-queue leg absent), a live capless held binding drains and the release lands; where any leg is unprovable the door keeps the P34-R2 typed refusal verbatim (`UnsafeToEnable`), side-effect-free per the M-34-1 lease discipline. The n-34-2 in-flight posted-write window is documented unfenceable — bounded-poll + fault-probe is the evidence posture, never a claim of a fence that does not exist. |
| P35-R4 | Lane discipline (P34-R4 shape carried): one commit per step `phase35 35.X:`; sidecar per step `kernel/logs/solo-integration/r35-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (35.1 `kernel/src/iommu/` + `virtio/handoff.rs`; 35.2 `kernel/src/cap/` + broker/syscall surface; 35.3 `vmm_smoke/` + init + runner/logs; 35.4 dispositions + logs; 35.5 docs/logs). |
| P35-R5 | The phase's exit gate is **35-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K legs pending never block close. |

## Amendments named by this plan (none consumed — conditional only)

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-35-x (conditional)** | 67–69 band | Only if DQ-35-3(b) lands the consumer-handshake arm: a cooperative consumer-quiesce verb takes one reserved row and is drafted before its step lands. The recommended arm (kernel-side disarm + fault-probe inside existing doors) touches no contract surface — no amendment. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | *named, not consumed* | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |
| **A-36-1 `SYS_VCPU_KICK` (row 76)** | — | Untouched (Phase-36 territory, per the roadmap + AD-3 §3). |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 35.1 | **The live-domain quiesce primitive + the held-drain legs (manager side).** `kernel/src/iommu/`: (i) `quiesce_domain_devices(domain)` (name TBD) — the cooperative-quiesce hardware leg over the `quarantine_domain` machinery: per-device CE→blocked-posture clear on every assignment naming `domain`, the 25.5 domain-scoped `flush_domain`, the closing state the door commits — assignments stay naming the domain (quiesce is transient; detach still resolves them) — versus `quarantine_domain`'s terminal posture, one parameterization not two sequences. (ii) The held-drain primitive `drain_held_binding(bdf, expected_did)` (name TBD): the `release_held_binding` lattice's live arm — the disarm handshake (handoff entry disarm — `queue_armed` cleared + the `dma_map_and_record` reader cut — only while active-and-armed), `revoke_domain_mappings(live_did)`, the deterministic fault-probe (`notify_queue` doorbell → `nonzero_fault_snapshot` poll → `drain_faults`, the `revoke_device` shape verbatim), then the shared `detach_and_deprogram` tail; every leg refusal → typed `Err` before any irreversible leg (a failed probe leaves the binding denied-but-intact: CE/flush legs still land the device blocked — the safe direction). Journal markers `[P35-QUIESCE]`/`[P35-DRAIN]`/`[P35-PROBE]` carrying `bdf`/`did`/cleared/observed. `virtio/handoff.rs`: the disarm leg (`queue_armed`→false + entry state the reader gates on) — the only second `queue_armed` writer. Host pins `r35_1` on `IommuManager` fixtures + `ECAM_TEST_SHADOW` devices: quiesce on attached+mapped domain → CEs cleared + flush + `Ok`; live-held drain end-to-end on the fixture (armed entry + mapped domain → drain → released → re-attach legal); probe-absent and probe-timeout refusals typed; unarmable-consumer refusal keeps the P34-R2 shape; AMD-Vi arm bookkeeping-only (the m-2/26.9 fail-safe precedent). | **H** | — |
| 35.2 | **The door arms** (`kernel/src/cap/`, not(test) `iommu-program`+`virtio`+`r02b-i1-logical-topology` arms). (i) `SYS_DMA_DOMAIN_QUIESCE`: the `has_attached_devices` arm gains the hardware leg — the door context already holds `CAP_SPACE` and takes `SMOKE_MANAGER` in the established order; `Quiesced`+`containment_confirmed` iff the primitive proved, `Quarantined`+false on failure (byte-identical terminal). (ii) The deferred-drain arm: `claim_drain_entry`'s quiesce step calls the same hardware leg at the ratified door-boundary drain points (`drain_pending_reclaim` runs at `SYS_PROCESS_EXIT`/`SYS_CNODE_REVOKE` — the `drain_faults` MMIO precedent makes the context legal; the DQ-35-2 ruling governs); a revoked domain carrying an attached device drains to `Quarantined`+confirmed → `complete_drain_entry` frees it — the permanent-wedge arm closes. (iii) The attach door's release arm generalizes per DQ-35-3: capless live-held → `drain_held_binding` → on `Ok` the existing release/attach sequence continues verbatim; on the handshake's typed refusal → `unprogram_irte_for_attach` + `unwind_issuance` + `Err` exactly as a release refusal today (M-34-1 lease discipline carries — the drain arm sits post-gate, so its refusals preserve pre-gate IRTEs). Host pins `r35_2` (the door lattice: quiesce-on-attached → lifecycle writes; drain-side free of a revoked attached domain; attach-on-live-held → drain fires or refuses clean; the `#[cfg(test)]` arm untouched). | **H** | 35.1, DQ rulings |
| 35.3 | **The TCG lifecycle verdict leg** (`tools/run-r35-pt-tcg.sh` — the r34 runner copied with the phase's marker set; grid per DQ-35-4). The milestone: under `ptvblk`+`intremap=1` the pt leg extends — `pt vblk attach=Ok` → **`pt vblk quiesce=Ok`** (device attached, domain mapped — the row-61 hardware arm serving the teardown's own Quiesce step) → `pt vblk detach=Ok` → the re-provision arc (the choreo's anchor-revoke with the re-claim leg reaching gen-2 → re-attach `Ok`). The live-held drain cell per DQ-35-4's ruled fixture — recorded verbatim whatever posture ships (a refused-live `UnsafeToEnable` byte-identical to today is the honest floor; a drained `attach=Ok` is the milestone's full shape). Under `intremap=0`: `rc=…f9` pre-release, binding byte-identical (side-effect-free pin carries). Under `pt`: the live domain-2 consumer posture byte-identical — zero drains, zero severs. Marker-chain updates + sidecars `kernel/logs/r35-3/` force-added. | **T** | 35.2 |
| 35.4 | **Dispositions + hygiene.** (i) n-34-2 lands: the drain design is its documented answer (bounded poll + fault-probe + refuse-unprovable); the residual stays named where it stays real. (ii) Any live-fixture posture the ruled DQ-35-4 arm needs (staging order / a feature flag) — dispositioned and documented, never silently. (iii) The ptvblk source-1 budget re-check if the grown leg retypes more (the 34.4 ledger is the baseline). (iv) Any 35.1–35.3 minors absorbed. Pins `r35_4` (structural). | **H** (+doc) | 35.1–35.3 |
| 35.5 | **r35-k record + carries + doc-tails sweep** (the 34.5 analog — doc-only + structural H pins). (i) `kernel/logs/r35-k/NOTES.md`: every parked leg carried verbatim (r30/r31/r32/r33/r34 sets + 34-K1) with per-leg deltas where the landed quiesce/drain touches expectations; **35-K1** records the roadmap's Phase-35 text verbatim — the 35.1 fault matrix, 35.2 service withdrawal, 35.3's guest-side re-serve, 35.5 teardown storms, 35.6 deferred-teardown — every leg's kernel prerequisite re-pointed at the landed mechanism, every guest-observing leg K-gated; R-LDD-8's "one LDD until Phase 35 proves re-provision" gets its H/T half here. (ii) Carries sweep — every open finding re-dispositioned incl. the drain semantics' edge cases (disarm-vs-fault race inside the drain window; re-arm after a refused drain; a second claimant mid-drain — all under `CAP_SPACE.lock()` reachability, the 34.5 pattern). (iii) Doc tails — `RING0_ROADMAP` Phase-34 close-out row + Phase-35 direction; `HYPERVISOR_STATE`/`IOMMU_STATE` status tails only. Pins `r35_5` (structural). | doc + **H** | 35.1–35.4 |
| 35-rev | **Internal adversarial + fidelity review** (the exit gate — P35-R5): the drain's authorization proof (can a forged/absent claim trigger a drain on a live binding? the disarm's own authority), the quiesce arm's honesty (containment only on proof; the Quiescing fault race), the held-drain's ordering vs the IRTE/probe windows, liveness completeness (what `mappings`+`queue_armed`+probe still cannot see — n-34-2's own words applied), `pt`-profile non-regression (the live consumer unreachable-by-sever, not just unsevered in the test), diff hygiene vs plan scope. | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `hypervisor-svm` where the Vm surface is
touched) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2167/0/19** at `5dbf6ff`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **Live-binding handoff** (drain + fault-probe transfer when the consumer/binding is live — the `revoke_device`-shaped sequence; `pt` profile's domain-2 use) | P34 carry; roadmap 35.3; n-34-2 | **Decided here — 35.1/35.2/35.3** — the milestone. (P34-R2's typed refusal stood through Phase 34; this phase lands the drain the refusal was holding open.) (Landed — confirmed at 35.5: `[P35-PROBE] observed=true` → `[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true revoked=1 probe=true` → `pt vblk attach=Ok` → `[P35-QUIESCE] did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` → `pt vblk gen2 quiesce=Ok`, 3/3 under `intremap=1` at `kernel/logs/r35-3/`; `release_held_binding` kept as the idle-binding delegate — `p34_release_count=0` on the drain cell is the DQ-35-4(a) shape.) |
| **The roadmap's Phase-35 text** (35.1 fault matrix, 35.2 service withdrawal, 35.3 re-provision, 35.5 teardown storms, 35.6 deferred teardown) | `PLAN-ROADMAP-PHASES-28-42.md` | **K-parked run-ready — 35-K1** verbatim at 35.5; the kernel prerequisites (the live quiesce + drain + reclaim un-wedge) are this phase's H/T legs; every guest-observing leg stays K-gated. (Recorded run-ready at 35.5 — `kernel/logs/r35-k/NOTES.md` 35-K1, the roadmap text verbatim, every kernel prerequisite re-pointed at the landed mechanism, K-gated; R-LDD-8's H/T half recorded there.) |
| **G-19-1 reclaim thread** (R-20-1: dedicated reclaim context, IF=1 — "deferred to the `iommu-program` phase") | P19/P20 | **Dispositioned via DQ-35-2** — the hardware-quiesce execution context lands here (door + door-boundary drain); the dedicated thread itself stays deferred unless the DQ rules otherwise. (Executed — DQ-35-2(a) ratified: door-boundary contexts (`SYS_PROCESS_EXIT`/`SYS_CNODE_REVOKE` + the attach door) carry the hardware quiesce; the dedicated thread stays deferred. Confirmed at 35.5.) |
| The roadmap's Phase-34 LDD `net` milestone (N1 contract, `vbridge` net export, NET-CONF, `netecho`) | roadmap 34.1–34.5; 34-K1 | **Unchanged — K-parked run-ready**, carried verbatim into `kernel/logs/r35-k/NOTES.md`. (Confirmed at 35.5 — 34-K1 carried verbatim, K-gated.) |
| `s5.1-ir` gate (IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — names INTx *delivery* under IR-on; no `IR_TABLE_MAX_SID` widening without an R0_6 amendment (Phase 37/HW decides). (Confirmed at 35.5.) |
| `containment_confirmed` | P26 | **Re-dispositioned via DQ-35-5** — the standing "stays `false`, T cannot prove IOMMU containment → Phase 37" meets the landed emulated-VT-d quiesce proof; the ruling governs whether the T-class proof sets it or the flag stays hardware-reserved. (Executed — DQ-35-5(a) ratified: the flag reports what the sequence proved on the emulated VT-d leg; the carry narrows to real-silicon containment → Phase 37. Confirmed at 35.5.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box). (Confirmed parked at 35.5.) |
| A-36-1 row 76 + rows 77–79 | allocation table | **Untouched** — no new ABI row this phase unless DQ-35-3(b) rules (then A-35-x drafted first). (Confirmed at 35.5 — DQ-35-3(a) ruled kernel-side disarm + fault-probe inside existing doors; A-35-x stayed conditional and unconsumed.) |
| MSI/MSI-X authoring + delivery; `SharedFrame`; in-process models; `SYS_VCPU_KICK`; async channel; trigger/polarity | R0_8 §7.1–7.3/§11; roadmap 36 (A-36-1..3) | **Phase 36** — unchanged; the pt profile's excised MSI/MSI-X caps stay excised (DQ-33-4 stands); a pull-forward would be an architect ruling, not a step (DQ-35-6). (Confirmed at 35.5 — DQ-35-6 confirmed; nothing pulled forward.) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open** — carried unchanged; F-15's substance stays the K leg, promoted in `kernel/logs/r35-k/NOTES.md`. (Confirmed at 35.5.) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K substrate / user-owned. (Confirmed at 35.5.) |
| F-22-12; F-22-1; G-19-2b | P22/P19 | **Left open** — roadmap 39/37–41 as before; G-19-1 separates out above. (Confirmed at 35.5.) |
| n-34-2 in-flight-DMA residual (VT-d invalidation does not fence posted writes) | 34-rev | **Dispositioned at 35.1/35.4** — the drain's bounded-poll + fault-probe posture is the designed answer; refuse-where-unprovable stands. (Confirmed at 35.5 — the 35.3 log's `drain pass … unresolved=1` FRCD record is the posture in evidence: observed, never claimed fenced.) |
| n-32-1 IOAPIC eoi/masked-edge semantics; n-32-2 straddling cfg writes; the flat-file IOAPIC access-shape question | 32-rev conventions | **Carried verbatim** — K-settled at first K boot, per the r35-k convention block. (Confirmed at 35.5.) |
| DQ-34-2(b) — boot provision claim-aware end-to-end vs §5.2 special-kind | P34 sign-off | **Re-opened via DQ-35-7** — the lifecycle rework it was deferred to is this phase; the ruling decides whether the boot binding registers into `PHASE2_BROKER` under a lifecycle state or stays the documented exception. (Executed — DQ-35-7(a) ratified: the boot provision stays §5.2 special-kind; the drain treats the held binding as capless exactly as the release does; (b) stays open for a later lifecycle rework. Confirmed at 35.5.) |
| Drain-semantics edge cases — disarm-vs-fault race inside the drain window; re-arm after a refused drain; a second claimant mid-drain | this phase's mechanism (35.1/35.2) | **Dispositioned at 35.5** — all under `CAP_SPACE.lock()` reachability. (i) Disarm-vs-fault: no door-side verb can interleave inside the drain window — the whole attach door body runs under the single `CAP_SPACE.lock()` hold (issuance → capless survey → drain → re-point → DID stamp); a *device-side* fault racing the window is what the bounded doorbell→FSTS probe + the closing `drain_faults` pass exist to observe (the 35.3 log's `unresolved=1` FRCD record) — n-34-2 documented-unfenceable. (ii) Re-arm after a refused drain: a pre-leg refusal is byte-identical side-effect-free; a post-leg refusal is denied-but-intact — `disarm_queue_for_bdf` already cut `iommu_domain`, and `mark_queue_armed` can re-set `queue_armed` but never re-stamps the domain, so a post-refusal re-arm cannot restore DMA (`dma_map_and_record`'s Some-check refuses on `None`) — only a claim-authorized attach re-stamps (`set_iommu_domain_for_bdf`). (iii) A second claimant mid-drain is unreachable — it serializes at the same `CAP_SPACE.lock()` hold that owns the whole door. |

## Design questions (provisional — flagged for architect disposition)

- **DQ-35-1 The milestone scope.** **(a) the live-quiesce + held-drain
  composite — recommended**: door quiesce arm + deferred-drain arm +
  held-binding drain + the TCG lifecycle leg — the roadmap-35.3 kernel
  half, every leg H/T-provable; **(b) the claim-side subset only**:
  door + deferred-drain quiesce arms land, the held-drain waits for a
  phase with a TCG-producible live held binding — smaller, but leaves
  the named P34 carry standing and the 35.3 arc incomplete;
  **(c) wider**: pull the pt INTx/MSI surface in — rejected on its
  face (A-36-2 is Phase-36's ratified amendment slot; see DQ-35-6).
- **DQ-35-2 The hardware-quiesce execution context (the G-19-1
  ruling).** **(a) door-boundary contexts carry it — recommended**:
  `SYS_DMA_DOMAIN_QUIESCE` and `drain_pending_reclaim` both run on
  syscall contexts that already do MMIO (`drain_faults` at the
  DMA-door boundary is the standing precedent — CAP_SPACE →
  SMOKE_MANAGER order, bounded budget); the dedicated reclaim thread
  R-20-1 named stays deferred until a genuine need lands (the 35.5
  storm evidence or a real async-reclaim caller); **(b) R-20-1 lands
  now**: the dedicated IF=1 thread is built and the drain's quiesce
  leg posts to it — architecturally cleaner for the storm shape, a
  scheduler-lane cost this phase's evidence doesn't require;
  **(c) snapshot-only deferred drain**: the queue stays
  software-shaped and attached domains stay wedged on revoke — the
  milestone shrinks to the door arm only.
- **DQ-35-3 The disarm handshake's proof shape.** What proves a
  capless held binding's consumer stopped initiating DMA? **(a)
  kernel-side disarm + fault-probe — recommended**: `queue_armed`
  cleared + `entry.iommu_domain` cut for the MAP reader +
  `revoke_domain_mappings` + the doorbell→FSTS probe — the
  `revoke_device` sequence, claim-authorized, no new contract
  surface; **(b) a versioned consumer-quiesce verb** (a door the
  live consumer must answer before the release proceeds) — explicit
  cooperation but a new ABI row (A-35-x) and a protocol the only
  in-tree consumer (the spawn-denied fixture path) cannot exercise;
  **(c) held-drain not landed**: the attach keeps refusing on live
  bindings; the door/deferred quiesce arms still land (35.3 arc's
  claim side is complete without it). Under (a), the residual the
  handshake cannot cover — posted DMA already in flight, n-34-2 —
  stays documented-unfenceable, bounded-polled, never claimed fenced.
- **DQ-35-4 The TCG fixture for a genuinely-live held binding.** The
  drain arm's T leg needs `mappings`/`queue_armed` live on a capless
  domain at the vmm's attach attempt: **(a) revoke-and-re-claim —
  recommended**: a pt-variant leg where the native consumer's claim is
  anchor-revoked while its binding is live (the GCP-6 cascade's own
  drain runs `revoke_device`'s shape on the way down), then the
  vmm's fresh claim attaches into the just-drained state — the
  roadmap-35.3 arc literally, on stock TCG; **(b) a boot-side fixture
  posture**: a build flag leaving domain-2 mapped+armed at boot —
  simplest to produce, weakest evidence (a fabricated liveness, not
  a consumer's); **(c) H-only**: the drain arm pins at host level, the
  T leg records the held-but-idle shape verbatim; recommended floor
  if (a)'s staging proves heavier than the plan reads it.
- **DQ-35-5 `containment_confirmed` under emulation.** The quiesce
  arm's proof is real MMIO on QEMU's emulated VT-d — **(a)
  recommended**: the flag reports what the sequence proved, with the
  T-vs-HW class recorded in the journal (`[P35-QUIESCE]` carries the
  posture) — the Phase-37 carry narrows to "real-silicon containment
  unproven", not "the flag never sets"; **(b) keep the carry
  verbatim**: `containment_confirmed` stays `false` until hardware —
  most conservative, but it makes the emulated quiesce report a lie
  by omission (proof landed, flag refuses).
- **DQ-35-6 The pt INTx/MSI surface.** Does any A-36-2 kernel leg
  pull forward into this phase? The plan's read: **no** — Phase 36
  owns MSI/MSI-X authoring, trigger/polarity, `VCPU_KICK` (AD-3 §3
  names it verbatim); the pt model's excision (DQ-33-4) stands; INTx
  hardening items are K-settled conventions. Flagged for
  confirmation, not silently assumed.
- **DQ-35-7 The boot provision's lifecycle kind (the DQ-34-2(b)
  deferral, now due).** **(a) §5.2 special-kind stands —
  recommended**: the drain arm treats the held binding as capless
  exactly as the release does; **(b) claim-aware**: PHASE4's
  provision registers into `PHASE2_BROKER` under a boot-held
  lifecycle state so drain/revoke/epoch machinery applies verbatim —
  cleaner ownership for the lifecycle phase's sake, at the cost of
  extending broker state for a transitionary artifact; (a) leaves the
  door open to (b) later.
- **DQ-35-8 Ordering vs K.** Does anything else gate on the AMD box
  for this phase? The plan's read: **no** — all phase evidence is
  H/T; the roadmap's 35.1/35.2/35.5/35.6 guest legs and 34-K1 stay
  K-parked run-ready (35-K1). Flagged for confirmation.

## Out of scope

Any guest instruction executing (all guest-observation legs K-parked,
run-ready — P35-R1); the roadmap Phase-35 guest-side legs themselves
(35-K1 recorded — K-gated: the fault matrix's LDD rows, registry
withdrawal as observed, Linux re-serve, `-smp 4` storms, deferred
teardown); `vbridge` + `tools/linux-guest/` (DQ-31-8 carry);
MSI/MSI-X authoring + delivery, trigger/polarity, `SYS_VCPU_KICK`,
async channel (36 — DQ-35-6); IOMMU containment on real silicon (37);
a ring-3 port-I/O door; Intel/VMX (41); hot-unplug beyond the
anchor-revoke cascade; a `vmm/` crate (DQ-31-2 doctrine); new ABI
rows unless DQ-35-3(b) rules (and then only via an A-35-x amendment);
a dedicated reclaim thread unless DQ-35-2(b) rules; `cargo fmt
--all`; `docs/ring0/` normative text (status tails excepted); ledger
rows in PLAN-PHASE34 (closed); PHASE4's private-broker manifest
composition (DQ-35-7 is a ruling, not a step).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 35-plan | **Plan draft — the live-binding lifecycle phase.** Read order executed: PLAN-PHASE34 in full (the format + ruling style + ledger convention; the P34-R2 liveness gate and its "the drain handoff stays 35.3" boundary) + its carries table; `REVIEW-INTERNAL-PHASE34-2026-09-21.md` (REVISE→corrective landed: M-34-1 `GateIrteLease`, m-34-1 park unstamp, m-34-2 orphan reclaim, n-34-1..4 — incl. n-34-2, the in-flight-DMA residual this phase owns); `kernel/logs/r34-k/NOTES.md` in full (the carried K legs, the discharged attach-under-K prerequisite record — the re-point model, 34-K1's verbatim-roadmap convention for the 35-K1 analog); `docs/ring0/RING0_ROADMAP.md` Phase-33 close-out + Phase-34 direction ("live-boot-binding drain + fault-probe handoff (35.3) and the G-19-1 reclaim thread (35.4)"); the roadmap's Phase-35 text verbatim from `PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77` (35.1–35.6 — "Lifecycle under live services", exit: 35.1 terminal states on T+K, 35.5 leak-free ≥50 cycles, G-19-1 closed); `ARCH-DECISION-3` R-LDD rules (R-LDD-8: "one LDD until Phase 35 proves device re-provision across LDD death" — this phase is that proof's kernel half; R-LDD-9 evidence honesty); `iommu/mod.rs` (`release_held_binding` :1052 + the liveness gate :1066; `detach_and_deprogram` :1117 the shared tail; `quarantine_domain` :1170 — the per-device CE-clear+flush the quiesce arm reuses; `attach_and_program_device` :1423; `GateIrteLease` :1474 + `unprogram_irte_for_attach` :1558 — the M-34-1 provenance the drain's refusals inherit; `revoke_domain_mappings` :1690; `drain_faults` :1759 — the door-boundary MMIO precedent; `nonzero_fault_snapshot` :1804); `cap/space.rs` (the quiesce chain :3602→:3668→:629 — the `has_attached_devices` refusal at :651 is the phase's primary seam; the deferred-reclaim machinery :465-:619 + `claim_drain_entry` :3697 + `complete_drain_entry` :3740 + `drain_pending_reclaim` :736 + its ratified call points `syscall/mod.rs:1192`/`:2011`; `dma_domain_attempt_quarantine` :4089 — the fault path's existing real-hardware quiesce; the release arm :4490-4500; `claim_binding` :3342); `dma_domain.rs` (lifecycle + `bind_iommu_did` + `claim_binding` + `containment_confirmed` semantics); `virtio/handoff.rs` (`revoke_device` :360 — the drain shape generalized; `mark_queue_armed` :324 — sole `queue_armed` writer; `entry.iommu_domain`/`record_window` — the consumer's live surface); `syscall/mod.rs` (`dma_map_and_record` :5560, `setup_queue_epilogue` :5604, `drain_faults` at :141); `vmm_smoke/src/pt/{mod,teardown,bookkeep,cfgshadow,barmirror}.rs` + `pt_leg.rs` (:833-873 the attach/detach pair the quiesce leg slots between; :1029 the GCP-6 choreo — revoke→death-probes→gen-2 — the re-provision arc's skeleton); `init/loader.rs` (pt/ptvblk specs; the DQ-34-5 ledger); `tools/run-r34-pt-tcg.sh`. Merged-tree findings the roadmap misses: (i) row 61 *refuses* attached devices outright — the snapshot body's `has_attached_devices` arm parks `Quarantined`+unconfirmed, and the deferred drain re-enqueues such a domain forever (a permanent wedge on revoke-while-attached, not just a refusal); (ii) the hardware machinery for the fix already exists — `quarantine_domain` + `dma_domain_attempt_quarantine` run real CE-clear+flush on the fault path, so the phase is plumbing an existing sequence into two new contexts, not authoring a new one; (iii) the drain contexts are already MMIO-legal — `drain_faults` does real VT-d MMIO at the door boundary; the G-19-1 "IF=1 context" constraint is about the snapshot body's no-CAP_SPACE/no-poll contract, which the hardware arm never enters; (iv) the held-drain's TCG fixture is the hard part — the only live held binding is `pt`'s domain-2 and the claim model's exclusivity denies a second claimant (DQ-35-4 frames the postures); (v) the P34-R2 posture carries: refuse-where-unprovable is the drain's refusal shape, n-34-2's posted-write window stays documented-unfenceable. Six steps + review row; rulings P35-R1..R5 PROPOSED; DQs DQ-35-1..8 flagged; carries re-dispositioned. No implementation in this commit. | done | `phase35 plan:` |
| 35.1 | **The live-domain quiesce primitive + held-drain legs (manager side) — landed.** `iommu/mod.rs`: `clear_domain_contexts` is the quarantine sequence's shared inner (`self.domain(domain)?` up front — absent DID refuses, no vacuous Ok(0)); `quarantine_domain` delegates. `quiesce_domain_devices(domain)` — the cooperative-quiesce leg over it (transient: assignments keep naming the domain; detach still resolves them), `Ok(cleared)` on proof, `[P35-QUIESCE] did cleared` — P35-R2's door-side `Quiesced`/`containment_confirmed` writes stay 35.2. `drain_held_binding(bdf, expected_did, space)` — release's live arm: gate prefix verbatim (absent→DomainNotFound, blocked→Ok, foreign→PermissionDenied) → liveness pair (single-hold `armed_notify_for_bdf` + mappings) → idle→release delegate → provability gate (`UnsafeToEnable` side-effect-free on armed-without-notify or no-probe build) → disarm handshake → `revoke_domain_mappings` → fault-probe (doorbell→4M-poll→`drain_faults`, revoke_device shape) → `detach_and_deprogram` ALWAYS (probe fail → blocked then HardwareTimeout — denied-but-intact). `space` threaded through so the closing drain pass rides the door's CAP_SPACE hold (method forms of `revoke_domain_mappings`/`drain_faults`/`nonzero_fault_snapshot`; free fns delegate). `handoff.rs`: `armed_notify_for_bdf` + `disarm_queue_for_bdf` (second `queue_armed` writer — clears armed+stamp on active-and-armed only). Host mirror arms per the detach precedent (the bookkeeping arm IS the AMD-Vi fail-safe shape). Pins `r35_1` ×12 + anchor maintenance r25_13b/r26_9 re-pointed at the inner. Suite 2167→2179/0/19; all four cfg-matrix checks clean. | done | `phase35 35.1:` |
| 35.2 | **The door arms — landed.** `cap/space.rs` (all new code under `all(not(test), iommu-program, virtio, r02b-i1-logical-topology)`): `DmaDomainClaim` gains `hardware_quiesce` — the claim-side verdict the drain consumes verbatim, never re-decides. `quiesce_attached_hardware_leg(claim, iommu_did, terminal)` is the one shared leg — `quiesce_domain_devices` on the stamped DID (`None` → mapped `DomainNotFound`, unprovable fails closed): `Ok` → `terminal`+`containment_confirmed`, any `Err` → byte-identical `Quarantined`+false (P35-R2/R3). (i) `kernel_quiesce_dma_domain`: attached AND `pre_lifecycle ∈ {Created,Active}` → leg with `Quiesced`; else + all non-milestone builds → the untouched unlocked transition (the hardware leg never lives inside it — pinned). (ii) `claim_drain_entry` runs the leg inside the claim's CAP_SPACE hold with `Quarantined` (CAP_SPACE→SMOKE_MANAGER, the `drain_faults` precedent — DQ-35-2(a)); a revoked attached domain drains to confirmed-Quarantined → `complete_drain_entry` frees it — the permanent-wedge arm closes; step (b) prefers the carried verdict, software fallback byte-identical. (iii) the attach door's capless survey calls `drain_held_binding(bdf, live_did, self)` — `release_held_binding` gone from space.rs (the drain's idle delegate); `Ok` → release/attach verbatim (`released_held` kept for the m-34-1 un-stamp), typed refusal → `unprogram_irte_for_attach`+`unwind_issuance`+`Err` word-for-word, post-gate per M-34-1 (DQ-35-3(a)). Pins `r35_2` ×7 + anchor maintenance r34_2/r34_5 ×4 re-pointed at the drain seat. Suite 2179→2186/0/19; all four cfg-matrix checks clean. | done | `phase35 35.2:` |
| 35.3 | **The TCG lifecycle verdict leg — landed; THE MILESTONE'S FULL SHAPE (drained attach, not the refused floor).** Grid N=3 × intremap{0,1} × {pt,ptvblk} — 12 boots, every chain `present_in_order`, zero serial-interleave retries. DQ-35-4(a) drain cell implemented literally: the gen-1 vblk claim DRIVES the PHASE4 capless binding live through its working handle (`virtio_dma_map` of the claim-authorized G3 window onto held did-1 — `[PHASE4] dma translation verified` — + `virtio_setup_queue` arm; `pt vblk live map`/`armed` verbatim) and never attaches gen-1; the choreo anchor-revokes that claim live (`[init-pt] vblk anchor revoked`, `pt vblk gen1 handle dead` — cap death clears only the mint latch); gen-2 re-claim re-mints the domain (the gen-1 cap died a CDT child of the claim authority) + re-maps + attaches. ptvblk+intremap=1 3/3 verbatim: `[P35-PROBE] … frcd=0x40020000:… observed=true records=1` → `[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true revoked=1 probe=true` → `pt vblk attach=Ok` → `[P35-QUIESCE] did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` → `pt vblk gen2 quiesce=Ok` (settle — cspace destroy refuses non-Quiesced domains). ptvblk+intremap=0 3/3: same live drive + revoke-live + re-claim, then `pt vblk attach refused rc=0xfffffffffffffff9` pre-drain — zero P35-DRAIN/QUIESCE/P34-RELEASE, zero sever on 00:03.0 (live-held binding untouched). pt both postures 3/3: byte-identical — zero vblk lines, zero drains/severs. Files: `vmm_smoke/pt_leg.rs` (vblk_live drive legs + vblk_arc drain leg + gen-1 death probe), `init/loader.rs` (vblk anchor sweep + gen-2 re-claim under ptvblk), `tools/run-r35-pt-tcg.sh` (r34 runner + P35 marker/verdict set), logs `kernel/logs/r35-3/` + sidecar `r35-3-tcg.cmd.txt`. Suite 2186/0/19 held. | done | `phase35 35.3:` |
| 35.4 | **Dispositions + hygiene — landed.** (i) **n-34-2 dispositioned**: the drain design is its documented answer — bounded poll (4M-iteration `nonzero_fault_snapshot` budget) + fault-probe (doorbell→FSTS→`drain_faults` under the caller's CAP_SPACE hold, the `revoke_device` shape) + refuse-where-unprovable (armed-without-notify / no-probe build → `UnsafeToEnable` pre-leg; probe-fail still lands the deny then `HardwareTimeout`). The posted-write window stays documented-unfenceable — VT-d invalidation does not fence DMA posted before the context clear; recorded where it stays real: the `drain_held_binding` doc comment + the probe-leg comment (observed, never claimed fenced). (ii) **DQ-35-4(a) fixture posture recorded**: the revoke-and-re-claim choreo on the existing `ptvblk` flag — no new feature flag (vmm legs DDENV-gated, init side on the 33.4 cfg); gen-1 drives the held binding live via the claim's working handle, the anchor sweep kills the claim live, gen-2 re-claims + re-mints + attaches (the drain leg); staging details dispositioned (gen-2 frame re-mint after the teardown free — landed fix; `vblk_arc_settle` leaves the domain Quiesced for the cspace-destroy gate). (iii) **source-1 budget re-check — DQ-34-5(a) stands**: the grown arc adds ZERO source-1 draws (frame re-mints are `cnode_copy` cap-space edits; the domain cap is a kernel registry mint — never retypeable; the vmm untyped copy is watermark-exhausted pre-leg); r35-3's exhaustion ledger byte-identical to baseline (slots 8/281/5, `free=0`, 12/12 boots). (iv) Minors absorbed: 35.3's leg-internal flags landed and pinned; nothing outstanding. Pins `r35_4` ×11 (structural). `init/loader.rs` comment records the re-check. Sidecar `r35-4-dispositions.cmd.txt`. Suite 2201→2212/0/19 (the stated 2186 baseline had already grown via earlier lanes' pins — never decreased). | done | `phase35 35.4:` |
| 35.5 | **r35-k record + carries + doc-tails sweep** (the 34.5 analog — doc-only + structural H pins). `kernel/logs/r35-k/NOTES.md` written: every parked leg carried verbatim with per-leg 35.5 deltas (K-1..K5 + §9.5 + 31-K1..K6 + F-22-9 + 32-K1..K5 + 33-K1..K3 + 34-K1); the live-binding drain prerequisite re-pointed — the r34-era open half discharged verbatim, the landed mechanism recorded (`quiesce_attached_hardware_leg` + `DmaDomainClaim.hardware_quiesce`; `claim_drain_entry` at the door-boundary drain points; `drain_held_binding`'s disarm→revoke→probe→detach lattice + `disarm_queue_for_bdf`) + the 35.3 milestone chain verbatim (live drive → anchor-revoke → gen-2 → `[P35-DRAIN]` → `attach=Ok` → `[P35-QUIESCE]` → `quiesce=Ok`/`detach=Ok` → gen-2 settle); downstream expectations updated (32-K3 vblk arm expects the drained chain; 33-K2 expects drain + real quiesce; `P34-RELEASE` kept as the idle-binding delegate); **35-K1** records the roadmap's Phase-35 lifecycle text verbatim as K-gated (35.1 fault matrix, 35.2 service withdrawal, 35.3 re-provision, 35.5 teardown storms, 35.6 deferred teardown — every kernel prerequisite re-pointed); R-LDD-8's H/T half recorded (kernel re-provision arc proven; across-LDD-death half stays K). Carries sweep: all 15 rows re-dispositioned + 1 new row — drain-semantics edge cases dispositioned (disarm-vs-fault unreachable for door-side verbs under the single `CAP_SPACE.lock()`; device-side fault is the probe's observation surface; refused-drain re-arm can't restore DMA — `mark_queue_armed` never re-stamps `iommu_domain`; a second claimant serializes at the same hold). Doc tails: `RING0_ROADMAP` Phase-34 close-out + Phase-35 direction; `HYPERVISOR_STATE` Phase-35 note; `IOMMU_STATE` Phase-35 status tail. Pins `r35_5` ×6 (structural). Gates: `cargo check` x86_64-unknown-none + iommu-program + milestone triple + host suite **2212/0/19** held. | done (doc + H) | `phase35 35.5:` |
| 35-rev | **Internal adversarial + fidelity review — SOUND, the exit gate (P35-R5).** `REVIEW-INTERNAL-PHASE35-2026-09-21.md` at review base `0d93375`: milestone chain reproduced verbatim from `r35-3/ptvblk/intremap-1/r{1,2,3}.log` raw (live drive → anchor-revoke → gen-2 → `[P35-DRAIN] old_did=1 new_did=0 disarmed=true revoked=1 probe=true` → `attach=Ok` → `[P35-QUIESCE] did=2` → `quiesce=Ok`/`detach=Ok` → gen-2 settle, 3/3; FRCD sid/iova name 00:03.0/0x40020000 verbatim); refusal cells honest (ptvblk+intremap=0 `…f9` pre-drain; `pt` 6/6 `…f8`-only, zero severs on domain 2). All 8 axes PASS: drain authorization (capless gate the only caller; `disarm_queue_for_bdf` reachable only through it; post-`issue_dma_attachment` + post-gate seat), quiesce honesty (confirmed-only-on-proof; R-16-3 Quiescing race serialized by CAP_SPACE), ordering (denied-but-intact verified — detach tail ALWAYS runs), liveness ("observed, never claimed fenced" verbatim everywhere), pt non-regression (domain-2 unreachable-by-drain — stamped DID skips the survey), wedge closure (hw leg inside the claim's CAP_SPACE hold; verdict reaches `hardware_quiesce`; `free_dma_domain` on proof), epoch/idempotence (blocked-DID no-op; re-arm can't re-stamp; second claimant serialized), hygiene (files-vs-declarations clean; `#[cfg(test)]` arm untouched; no ABI row consumed; suite **2218/0/19** +19 doctests re-measured — the 35.5-recorded 2212 grew via merged lanes' pins, never decreased). Findings 0c/0M/3m/3n: **m-35-1** probe `observed` not requester-scoped (`nonzero_fault_snapshot` any-unit any-fault — safe both directions, journaled frcd is auditable); **m-35-2** `disarm_queue_for_bdf` skips active-unarmed stamped entries — stale stamp keeps a map channel into the retired DID (ledger-plant, no DMA reach); **m-35-3** P35-R2's "closing drain pass" claimed but absent door-side — post-commit fault records churn proven Quiesced via `:4157`; **n-35-1** probe hardcodes queue index 0; **n-35-2** wedge closure scoped to Created|Active (Quarantined-unconfirmed retains forever — fail-closed); **n-35-3** transient attach refusal between anchor-death and reclaim processing (self-heals). Report-not-fix candidates for a later lifecycle pass; milestone verified end-to-end. Sidecar `r35-rev.cmd.txt`. | done | `phase35 35-rev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase35: PLAN-PHASE35 draft` |
| ARCHITECT (rulings P35-R1..R5, conditional A-35-x, DQ-35-1..8 dispositions) | **P35-R1..R5 RATIFIED.** DQ dispositions: **DQ-35-1 (a)** — the live-quiesce + held-drain composite is the milestone (the roadmap-35.3 kernel half; the named P34 carry lands here); **DQ-35-2 (a)** — door-boundary contexts carry the hardware quiesce (`drain_faults` MMIO precedent stands; the R-20-1 dedicated reclaim thread stays deferred until a real need — the storm evidence or an async caller — lands); **DQ-35-3 (a)** — kernel-side disarm + fault-probe inside existing doors; no ABI row; A-35-x not consumed; **DQ-35-4 (a)** — the revoke-and-re-claim choreo is the live-binding fixture (the roadmap-35.3 arc literally); (c) H-only stands as the recorded fallback if (a)'s staging proves heavier than the plan reads; **DQ-35-5 (a)** — `containment_confirmed` reports what the sequence proved, with the T-vs-HW class carried in the journal; the Phase-37 carry narrows to "real-silicon containment unproven", never "the flag never sets"; **DQ-35-6 confirmed** — no A-36-2 leg pulls forward; pt INTx/MSI stays Phase 36, DQ-33-4 excision stands; **DQ-35-7 (a)** — the boot provision stays §5.2 special-kind; the drain treats the held binding as capless exactly as the release does; (b) stays open for a later lifecycle rework; **DQ-35-8 confirmed** — nothing in the phase gates on the AMD box; 35-K1 carries the guest legs run-ready. |
| RE-REVIEWER | — |
