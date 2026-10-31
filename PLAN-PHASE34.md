# PLAN-PHASE34 — the boot-attachment handoff phase: a claim-authorized quiesce+detach of PHASE4's boot-transport DMA binding, so a claimed device can leave kernel DMA domain 2 and attach under the claiming domain — `attach=Ok` exercised verbatim on TCG ptvblk under `intremap=1` (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `c9e6a28` (Phase-33 closure — the
33.6 corrective merged: fail-closed claim bounds + conventional-bus
peer-group ruling; host suite baseline **2121/0/19** + 19 doctests).
**Track:** R0.8 Track-E — the seventh phase of
`PLAN-ROADMAP-PHASES-28-42.md`. The roadmap's Phase-34 text is the LDD
`net` provider milestone (N1 frame-service contract + `vbridge` net
export + NET-CONF against a stock-Linux-driven NIC) — every leg of it
is guest-observing and therefore K-parked. What the roadmap text
*presumes* and the merged tree does not yet have is the endgame gate
33-K2 names verbatim: **a device claimed by a guest domain can detach
its boot DMA binding and re-attach to the guest's DMA domain.** Phase
34 is that gate — the last fence before any K leg can claim "Linux
drives the device". The milestone candidate: **boot-attachment
quiesce + claim-attach composability**, exercised on TCG `ptvblk`
under `intremap=1` — target `pt vblk attach=Ok` as a typed result the
door actually returns (recorded verbatim whatever it yields).

**Why now:** 33.4b bridged claim→broker issuance (`issue_dma_attachment`
admits `Unprovisioned`/`Revoked` under a live same-owner claim binding);
the refusal then moved one honest gate deeper and stopped at the last
one: `re-point 00:03.0 2→3 refused (not quiesced)` — PHASE4's
boot-transport provision (`virtio::boot_selftest`, the §5.2 documented
exception) already holds `00:03.0` in kernel DMA domain 2, and
`assign_device` (`iommu/mod.rs:932`) refuses any live attached→attached
re-point between distinct non-blocked domains. `SYS_DMA_DETACH_DEVICE`
cannot reach the boot binding — it is end-to-end implemented but its
authority is `WRITE` on a *CSpace* `DmaDomain` cap plus a matching
`attached_devices` record, and domain 2 is a manager-internal
`DmaDomainId` with no CSpace object and no record (the boot attach ran
`attach_and_program_device` directly). `SYS_DMA_DOMAIN_QUIESCE` is
unreachable for the same reason. The release primitive itself already
exists and is proven by the door path: `detach_and_deprogram_device`
(`iommu/mod.rs:1362`) — covering-unit resolve → assignment must name the
domain → `unprogram_device_context` (CE re-point to blocked + IRTE drop
+ domain-scoped invalidate) → `set_blocked_domain` re-keys the record to
the blocked domain, from which a re-point is legal. What is missing is
the *authorized* path that runs it for a claimed device.

**The binding's liveness is profile-conditional.** Under `ptvblk` the
native consumer never exists: `virtio_blk_driver`'s `0x1800` claim
resolves `DEVICE_CLAIMED` → spawn denied → no `SYS_VIRTIO_DMA_MAP` ever
ran → domain 2's `mappings` stay empty and the handoff entry's
`queue_armed` stays false — held-but-idle. Under `pt` the blk driver
claims `0x1800`, spawns, and DMAs through `entry.iommu_domain = 2` — the
binding is genuinely live there and nothing in this phase may sever it.
The handoff the phase needs is "release a held binding", not "drain a
live consumer" — the drain + fault-probe transfer for a live consumer
(the `revoke_device` sequence's shape) is the Phase-35 lifecycle
problem the roadmap already names (35.3), and the release gate must
*refuse* on live bindings rather than approximate them.

**What Phase 34 produces:**
1. The boot-held-binding release: detection ("the live assignment's
   domain is neither the blocked domain nor any `DmaDomainObject`'s
   stamped DID" = capless boot-held), claim-authorization (the 33.4b
   predicate — the presenting domain's `claim_binding` names a live
   claim by the same owner root), fail-closed liveness gate (mapped
   ranges or an armed queue on the handoff entry refuse), then
   `detach_and_deprogram_device` to the blocked domain — hardware
   strictly before bookkeeping, the proven order.
2. The claim-attach composition inside `SYS_DMA_ATTACH_DEVICE` — the
   release placed so every refusal reachable before it leaves the boot
   binding byte-identical (an IR-off `rc=…f9` refusal must not sever
   the boot service), and so the release's own IRTE drop cannot strand
   the gate's evidence (`unprogram_device_context` drops the sid IRTE;
   `attach_and_program_device` re-programs it when IR is armed —
   `iommu/mod.rs:1265`).
3. The TCG `ptvblk` verdict: under `intremap=1` the attach reaches
   `Ok` (the `pt vblk attach=Ok` / `pt vblk detach=Ok` verbatim pair —
   the leg is already wired in `pt_leg.rs:858`); under `intremap=0`
   the IRTE gate still refuses first (`rc=…f9`) *and* the boot binding
   is observed intact — the refusal-is-side-effect-free pin.
4. The dispositions: the `e1000_claim_stub` `Failed to allocate TCB`
   death under `ptvblk` (init's bootstrap untyped — one 4 MiB buddy
   block at `BOOTSTRAP_UNTYPED_ORDER=10`, the buddy maximum —
   `free=0` under the extra staged ELF + third claim; real-capacity vs
   fixture-artifact H-diagnosed, then bounded per DQ-34-5), the
   `pt-ir1-interleaved` serial-interleave flake's retry convention,
   and the r34-k record carrying every parked leg verbatim.
5. `kernel/logs/r34-k/NOTES.md` — the parked-leg record extended; the
   attach-under-K prerequisite re-pointed from "Phase-34 scope" to the
   landed mechanism, and every K leg's expectation updated (an
   `attach=Ok` under K is now the milestone's own evidence shape, not
   a finding).

Rulings marked **PROPOSED** were ratified by the architect at merge — see the Sign-off block.

## Normative inputs (binding)

- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §3.2 (kernel-enforced quiesce:
  CE re-point → blocked posture, IOTLB flush, completion proof;
  `Quiescing` is transient, failure → `Quarantined`), §6.6 (A16-D-13:
  re-assignment requires quiesce+detach; `detach_device` is the inverse
  of `attach_device` — blocked-context re-point + domain-scoped flush +
  record removal), §6.4.1/§6.4.2 (issuance + broker-token epochs),
  A-19-1 (kernel-initiated deferred quiesce on last-cap revoke).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 60–66 (the DMA block:
  `ATTACH`/`DETACH` carry the device cptr in R8 and gate on
  `DmaDomain`+WRITE / `VirtioDevice`+READ; `QUIESCE` row 61 is the
  cooperative pre-verb on a *domain cap* — no row can name the boot
  domain, which owns no CSpace object; rows 67–69 stay reserved —
  never allocate without an amendment), the MAX-6 refusal row.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §2 (claim minting + ownership
  ledger), §6.5 (the assignment evidence — 33.1's authored
  `ChainVerdict`s, consumed), §9 (teardown order — the release must
  compose with the claim-anchor revoke cascade: post-handoff the
  device sits in a CSpace-owned domain and the drain/revoke machinery
  applies unchanged).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-5/6/9
  (unmap order; guest output hostile; H/T/K/HW discipline — parked
  legs recorded pending, never absent).
- `kernel/src/virtio/boot_selftest.rs:31-300` — the PHASE4 leg: the
  private `DeviceBroker` (NOT `PHASE2_BROKER` — its `states`,
  `attachment_issued`, `attachment_domain`, `attachment_epoch` for
  `00:03.0` are all untouched; `find_index` resolves through the
  shared device-tree manifest), `open_authorized_domain` →
  `attach_and_program_device(2, bdf)` → `handoff::register_device` +
  `set_iommu_domain(handle, 2)`.
- `kernel/src/iommu/mod.rs` — `assign_device`'s re-point legality
  (`:932` — same-domain / out-of-blocked / into-blocked only, else
  `UnsafeToEnable` + the verbatim `not quiesced` marker);
  `attach_and_program_device` (`:1250` — IRTE program when IR armed,
  then attach + context program + `set_iommu_domain_for_bdf` stamp);
  `detach_and_deprogram_device` (`:1362` — the proven release
  sequence); `attach_gate_program_irte` (`:1309` — §5.1 gate on live
  unit state); `unprogram_irte_for_attach` (`:1333` — post-gate
  unwind); `revoke_domain_mappings` (`:1451` — the live-binding drain
  shape, Phase-35 territory); `quarantine_domain` (`:997` — the
  domain-wide quiesce precedent).
- `kernel/src/cap/space.rs` — `dma_domain_attach_device`
  (`:4156-4472` — the not(test) production arm: §6.6 CSpace-side
  already-attached sweep → §6.5 authored evidence → `may_be_assigned`
  → `attach_gate_program_irte` → `issue_dma_attachment` →
  `open_authorized_domain` → `attach_and_program_device` → DID stamp +
  `attached_devices` + `lifecycle=Active`; every failure unwinds
  issuance via `clear_dma_attachment`); `dma_domain_detach_device`
  (`:4691`); `dma_domain_quiesce` (`:3602`); `device_claim`
  (`:2572`); `claim_binding` authored at `dma_domain_create`
  (`:3338`); the claim↔handoff join `claim_handoff_index` (P26-R4 —
  the claim mints the *working* handle onto the PHASE4 handoff entry
  itself, `entry.iommu_domain` stamp included).
- `kernel/src/platform/broker/broker.rs` — `issue_dma_attachment`
  (`:224`, the 33.4b claim-admission arm), `clear_dma_attachment`
  (`:311` — (device, domain, generation)-scoped retire + epoch bump),
  `may_be_assigned` (`:87` — `Failed` terminal, `issued_dma` refuse).
- `vmm_smoke/src/pt_leg.rs:858` — the vblk attach/detach verbatim leg
  (a committed attach is detached at once — the milestone's marker
  pair already exists).
- `init/src/loader.rs` — the `ptvblk` third request
  (`DomainDeviceRequest{0x1800, base_slot:120}`) + `virtio_blk_driver`
  staged (claim resolves `DEVICE_CLAIMED` verbatim); slot map:
  doorbells 112/113, vmm leg DmaDomain@115, frames 116/117, IOAPIC
  118, scratch 119 — all disjoint from the claim windows 40..110/120.
- `kernel/logs/r33-k/NOTES.md` — the attach-under-K prerequisite
  record (the verbatim refusal chain + "an `attach=Ok` before
  Phase 34 is a finding, not a success" — this phase is that
  finding's leg); `kernel/logs/r33-4b/ir1/` ×3 — the frontier
  evidence.
- `tools/run-r33-pt-tcg.sh` — the pt runner (TCG `qemu64,+svm,+npt`,
  `q35`, `intel-iommu,intremap={0,1}`, N=3, marker-chain checker with
  content-pinned ddenv line); the r34 runner is a copy with the
  phase's marker set.
- The roadmap branch's Phase-34 text (N1 net provider) — carried
  K-parked as 34-K legs; this phase is the handoff prerequisite the
  milestone presumes.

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

**This phase proposes no new ABI row.** The recommended milestone arm
lands the release *inside* the existing `SYS_DMA_ATTACH_DEVICE` door —
the claim binding already carried by the call is the authorization, and
the release is not a separately-callable verb. If DQ-34-3 rules the
new-door arm instead, the door takes a row from the 67–69 reserved band
and an A-34-x amendment is drafted at 34.2 before the step lands —
never silently.

## Rulings

| ID | Ruling (RATIFIED — architect, `phase34 plan` ratification) |
|---|---|
| P34-R1 | Enter on the Phase-33 closure base `c9e6a28` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails are bookkeeping). The K-park doctrine carries — every guest-observation leg is recorded run-ready in `kernel/logs/r34-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P34-R2 | **The boot-binding release is claim-authorized, hardware-first, and refusal-clean.** A release runs only when (i) a live claim covers the device and the presenting domain's `claim_binding` names that claim's owner root and generation (the 33.4b predicate — issuance already proven at that point), (ii) the live assignment names a domain no `DmaDomainObject` claims (capless = boot-held; the blocked domain is excluded — already-detached is a no-op), and (iii) the boot binding is quiesceable — the manager-side domain holds no mappings and the handoff entry's `queue_armed` is false; a live binding refuses, never approximates (the live-consumer drain+fault-probe is Phase-35's 35.3 shape). Hardware strictly before bookkeeping; `unprogram_device_context` → blocked re-point → then the claim-domain attach. Every refusal reachable before the release point leaves the boot binding byte-identical — a refused attach is side-effect-free on the boot service. |
| P34-R3 | **The handoff entry's `iommu_domain` stamp follows the attach, not the release.** Between release and re-attach the stamp stays stale-but-inert (a `SYS_VIRTIO_DMA_MAP` in the window writes a disconnected domain's SLPT — never a device-visible translation); the completed attach re-stamps via `set_iommu_domain_for_bdf` (existing call inside `attach_and_program_device`). No silent stamp-clearing — the recorded DID and the real binding diverge only inside the door's own unwound-failure window. |
| P34-R4 | Lane discipline (P33-R6 shape carried): one commit per step `phase34 34.X:`; sidecar per step `kernel/logs/solo-integration/r34-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (34.1 `kernel/src/iommu/`; 34.2 `kernel/src/cap/` + broker surface; 34.3 init/runner/logs; 34.4 init/loader + runner conventions; 34.5 docs/logs). |
| P34-R5 | The phase's exit gate is **34-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K legs pending never block close. |

## Amendments named by this plan (none consumed — conditional only)

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-34-x (conditional)** | 67–69 band | Only if DQ-34-3 lands the new-door arm: a `SYS_DMA_*` release verb takes one reserved row and is drafted before 34.2 lands. The recommended arm (attach-door-internal release) touches no contract surface — no amendment. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | *named, not consumed* | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |
| **A-36-1 `SYS_VCPU_KICK` (row 76)** | — | Untouched. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 34.1 | **The boot-held-binding release primitive.** `kernel/src/iommu/`: a manager-side accessor resolving a device's live assignment (`assignment_domain(bdf) → Option<DmaDomainId>`) plus the release entry — `release_held_binding(bdf, expected_did)` (name TBD at implementation) wrapping `detach_and_deprogram_device`: refuse when the assignment is absent, names the blocked domain (already-detached — a no-op Ok), or names a domain the caller did not prove capless; the liveness gate (mappings empty AND the handoff entry's `queue_armed` false — a live binding refuses typed) enforced at the door side per P34-R2. `unprogram_device_context`/`set_blocked_domain` order unchanged — this is a caller, not a new sequence. Journal marker `P34-RELEASE` class carrying `bdf`, `old_did`, `new_did=blocked`. Host pins `r34_1` on `IommuManager` fixtures + `ECAM_TEST_SHADOW`-seeded devices: release → record re-points to blocked; re-attach out of blocked legal; release on absent/blocked/foreign-domain records refused; live-binding (non-empty `mappings` / armed queue) refused; AMD-Vi arm keeps the bookkeeping-only shape (no DTE writer — the blocked re-point still lands). | **H** | — |
| 34.2 | **The claim-attach composition inside `SYS_DMA_ATTACH_DEVICE`** (the not(test) `iommu-program`+`virtio`+`r02b-i1-logical-topology` arm of `dma_domain_attach_device`, `space.rs:4156`). Recommended placement per DQ-34-1/3: **after** `issue_dma_attachment` succeeds (the claim authorization is transitively proven there — same-owner claim binding at the live generation) and **after** `open_authorized_domain` resolves/binds the target DID, **immediately before** `attach_and_program_device` — every upstream refusal (`with_entry`, §6.6 sweep, §6.5 policy, IRTE gate, issuance, domain open) keeps its byte-identical side-effect-free posture, and the release's IRTE drop is re-programmed inside the attach leg itself (`mod.rs:1265`). On release refusal → `unprogram_irte_for_attach` + `unwind_issuance` + `Err` (the existing post-gate unwind, verbatim); on post-release attach failure → same unwind + the device stays parked in the blocked domain (the fail-closed terminal — DQ-34-4 frames restore-vs-park). The release predicate is the conjunction of (i) live assignment naming a capless domain (not blocked, not any `DmaDomainObject.iommu_domain`) and (ii) the P34-R2 liveness gate. Host pins `r34_2`: the predicate lattice (capless vs CSpace-stamped vs blocked), ordering (release strictly precedes re-point attempt), unwind paths (release-refusal unwinds issuance; attach-failure leaves parked). The e1000 arm is untouched — `with_entry` refuses upstream, no release ever attempted on a handle-less entry. | **H** | 34.1, DQ rulings |
| 34.3 | **The TCG ptvblk verdict leg** (`tools/run-r34-pt-tcg.sh` — the r33 runner copied with the phase's marker set; N=3 × `intremap`{0,1} × {`pt`,`ptvblk`}). The milestone: under `ptvblk`+`intremap=1` the attach progression now runs `IRTE programmed+IEC` → issuance → `P34-RELEASE` (`2→blocked`) → `attach_and_program_device` (assignment `blocked→3`, context programmed, `entry.iommu_domain` re-stamped) → **`pt vblk attach=Ok`** → **`pt vblk detach=Ok`** (pt_leg's existing immediate-detach — the full claim→attach→detach round trip on one leg). The verdict is NOT pinned — recorded verbatim whatever the door returns; an `attach=Ok` is now the milestone, not a finding. Under `intremap=0`: refused at the IRTE gate (`rc=0xfffffffffffffff9`) *and* the boot binding observed intact (the release must never have fired — a side-effect-free-refusal marker: no `P34-RELEASE` line for the refused attempt). Under `pt`: byte-identical claim posture (e1000 `InvalidState` at `with_entry`; `virtio_blk_driver` claims `0x1800` and drives domain 2 — the release path never fires on a claim-bound-elsewhere device). Marker-chain updates + sidecars `kernel/logs/r34-3/` force-added. | **T** | 34.2 |
| 34.4 | **Dispositions + hygiene.** (i) The `e1000_claim_stub` TCB death: H-diagnose the bootstrap-untyped ledger — `source=1` is init's single 4 MiB buddy block (`BOOTSTRAP_UNTYPED_ORDER=10`, the buddy maximum — the pool cannot grow); enumerate what the `ptvblk` program draws before the stub's `retype_tcb` (each staged ELF's page frames, per-spawn TCB+CNode+VSpace, the third claim's spawn structure) and pin whether the exhaustion is the profile's true demand or a relocatable draw (agent-mem pools sit at `AGENT_MEM_UNTYPED_SLOTS`, disjoint from source 1). Land the DQ-34-5 disposition. (ii) The `pt-ir1-interleaved` serial-interleave flake: disposition per DQ-34-6 — record the retry convention (or the chain-checker tolerance) in the runner; the r33-4b flake is already kept verbatim at `kernel/logs/r33-4b/pt-ir1-interleaved/`. (iii) Any 34.1–34.3 minors absorbed. Pins `r34_4` (structural). | **H** (+doc) | 34.1–34.3 |
| 34.5 | **r34-k record + carries + doc-tails sweep** (the 33.5 analog — doc-only + structural H pins). (i) `kernel/logs/r34-k/NOTES.md`: every parked leg carried verbatim (r30/r31/r32/r33 sets); **the attach-under-K prerequisite is re-pointed** — r33-k's binding note ("no `attach=Ok` before Phase 34 … is a finding") resolves into the landed mechanism, and every downstream leg's expectation updates (33-K2's chain now expects `attach=Ok` before `virtio_blk` probe evidence; 34-K1 records the roadmap's N1/net-provider milestone verbatim as K-gated — the roadmap Phase-34 text, deferred: N1 contract, `vbridge` net export, NET-CONF, `netecho`); the vbridge/vsock legs (31-K2/31-K3) carry verbatim — they consume the attach downstream, they do not gate this phase. (ii) Carries sweep — every open finding re-dispositioned incl. the new release semantics' edge cases (claim-revoke between release and attach; re-attach to the boot domain's identity is impossible post-handoff — domain 2 stays a kernel-held artifact). (iii) Doc tails — `RING0_ROADMAP` Phase-33 close-out row + Phase-34 direction; `HYPERVISOR_STATE`/`IOMMU_STATE` status tails only. Pins `r34_5` (structural). | doc + **H** | 34.1–34.4 |
| 34-rev | **Internal adversarial + fidelity review** (the exit gate — P34-R5): the release's authorization proof (can a forged/absent claim trigger a boot-release? the predicate's edge cases — claim-dead-mid-window, stale generation, non-boot capless domains), ordering vs the IRTE drop/re-program churn, the liveness gate's completeness (is `mappings`+`queue_armed` the whole live-binding surface — G3 window authorize vs actual maps), epoch correctness (no epoch mutation on a boot-held release — the broker never issued one), `pt`-profile non-regression (the live native driver must be unreachable-by-sever, not just unsevered in the test), diff hygiene vs plan scope. | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `hypervisor-svm` where the Vm surface is
touched) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2121/0/19** at `c9e6a28`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **Boot-attachment re-point refusal** — `re-point 00:03.0 2→3 refused (not quiesced)` (PHASE4's boot-transport provision holds `00:03.0` in kernel DMA domain 2; no claim-side detach/quiesce protocol reaches the capless binding) | 33.4b TCG evidence (`kernel/logs/r33-4b/ir1/` ×3); PLAN-PHASE33 carries | **Decided here — 34.1/34.2/34.3** — the milestone. (Landed — confirmed at 34.5: `pt vblk attach=Ok`/`detach=Ok` 3/3 under `intremap=1`, `[P34-RELEASE] old_did=2 new_did=0` → `context programmed did=3`, `kernel/logs/r34-3/`.) |
| The roadmap's Phase-34 LDD `net` milestone (N1 contract `shared/src/n1_contract.rs`, `vbridge` net export, `vmm` N1 provider thread, NET-CONF vs LDD provider, `netecho`) | roadmap 34.1–34.5 | **K-parked run-ready — 34-K1** verbatim at 34.5; every leg is guest-observing. This phase lands the prerequisite the milestone presumes. (Recorded run-ready at 34.5 — `kernel/logs/r34-k/NOTES.md` 34-K1, the roadmap text verbatim, K-gated at the exit.) |
| `s5.1-ir` gate (IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — names INTx *delivery* under IR-on, not device attach; no `IR_TABLE_MAX_SID` widening without an R0_6 amendment (Phase 37/HW decides). (Confirmed at 34.5.) |
| `containment_confirmed` | P26 | **Left open** — stays `false`: T cannot prove IOMMU containment → Phase 37. (Confirmed open at 34.5.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box). (Confirmed parked at 34.5.) |
| A-36-1 row 76 + rows 77–79 | allocation table | **Untouched** — no new ABI row this phase unless DQ-34-3 rules the new-door arm (then A-34-x drafted first). (Confirmed at 34.5 — DQ-34-3(a) ruled attach-internal release; A-34-x stayed conditional and unconsumed.) |
| MSI/MSI-X delivery from real hardware; `SharedFrame`; in-process models; `SYS_VCPU_KICK`; async channel | R0_8 §7.1–7.3/§11 | **Phase 36/39** — unchanged. (Confirmed at 34.5.) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9 (architect-owned AD-3 queue); 31.2/31.3 observed-behaviour pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open** — carried unchanged; F-15's substance stays 32-K2's end-to-end leg, promoted in `kernel/logs/r34-k/NOTES.md`. (Confirmed at 34.5.) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K substrate / user-owned. (Confirmed at 34.5.) |
| F-22-12; F-22-1; G-19-1 (reclaim thread — roadmap 35.4); G-19-2b | P22/P19 | **Left open** — roadmap 39/35/37–41 as before. (Confirmed at 34.5.) |
| Live-boot-binding handoff (drain + fault-probe transfer when the native consumer is alive — the `revoke_device`-shaped sequence; `pt` profile's domain-2 use) | this phase's scope decision | **Phase 35** (roadmap 35.3 lifecycle) — the P34-R2 liveness gate refuses rather than approximates; `pt` profile's live domain-2 use is the non-regression pin, not a target. (Confirmed at 34.5 — the gate (`mappings` empty AND `queue_armed` false) shipped at 34.1 typed; the drain handoff stays 35.3.) |
| `e1000_claim_stub` `Failed to allocate TCB` under `ptvblk` (bootstrap untyped `free=0`) | 33.4/33.4b runs | **Dispositioned at 34.4** — H-diagnose the source-1 ledger, then DQ-34-5's bound. (Executed at 34.4 — DQ-34-5(a) accepted: budget overflow under the designed r30-2 drain, not a leak; source-1 ledger enumerated in `loader.rs`; `AGENT_MEM_UNTYPED_SLOTS` untouched; deterministic 12/12 ptvblk.) |
| `pt-ir1-interleaved` serial-interleave flake | 33.4b (`kernel/logs/r33-4b/pt-ir1-interleaved/`) | **Convention at 34.4** — DQ-34-6 retry/tolerance ruling recorded in the runner. (Executed at 34.4 — DQ-34-6(i): the `serial_interleave_suspect` signature triggers one re-run under `iter{i}r_*` keys; broken attempts kept verbatim.) |
| 33-rev verdict + review doc | `REVIEW-INTERNAL-PHASE33-2026-09-21.md` | **Recorded** — SOUND 0C/0M/2m/4n; m-33-1/m-33-2 + n-33-1..4 all closed at 33.6 (the review's "carry into Phase-34" note predates the corrective — nothing open lands here). (Confirmed at 34.5 — conventions ride `kernel/logs/r34-k/NOTES.md`.) |
| Release-semantics edge cases — claim-revoke inside the release→attach window; re-attach to the boot domain's identity post-handoff | this phase's mechanism (34.1/34.2) | **Dispositioned at 34.5** — (i) claim-revoke mid-window is **unreachable**: the whole door body runs under the single `CAP_SPACE.lock()` (issuance → capless survey → release → attach → DID re-stamp), so no claim/revoke verb can interleave; a revoke *after* a completed attach composes with the claim-anchor cascade verbatim (R0_8 §9). (ii) Re-attach to domain 2 is **impossible by construction**: the boot domain has no `DmaDomainObject` — no door can ever name it (the same caplessness that made it releasable); domain 2 stays a kernel-held artifact (the §5.2 documented exception, DQ-34-2(a)). |

## Design questions (provisional — flagged for architect disposition)

- **DQ-34-1 The release's initiator + placement.** Who drives the
  boot-binding off the device: **(a) the claimer's attach door,
  atomically — recommended**: `SYS_DMA_ATTACH_DEVICE` performs the
  release between issuance and the hardware re-point — the claim
  binding already carried by the call IS the authorization (the 33.4b
  predicate proven at `issue_dma_attachment`), no new ABI surface, one
  handoff point, refusals upstream stay side-effect-free; **(b) init
  at claim time**: `SYS_DEVICE_CLAIM` detaches the boot binding
  atomically with the claim — makes claim the transfer point, but
  severs the *live* `pt`-profile consumer (the blk driver claims
  `0x1800` then DMAs through `entry.iommu_domain=2` via
  `SYS_VIRTIO_DMA_*` — a claim-time release strands it mid-boot), so
  (b) needs a claimer-awareness carve-out that re-implements (a)'s
  predicate anyway; **(c) the broker at issuance**:
  `issue_dma_attachment` is bookkeeping-only — the hardware leg would
  still live in the door, splitting the handoff across two owners for
  no gain. Whichever arm rules, the release ordering against the IRTE
  gate is fixed by mechanism: detach drops the sid IRTE
  (`unprogram_device_context`), so the release must sit either before
  the gate (gate re-programs fresh — but then an IR-off refusal severs
  the boot binding, violating P34-R2's refusal-clean rule) or after
  it, pre-`attach_and_program_device` (attach re-programs the IRTE at
  `mod.rs:1265` — the recommended placement).
- **DQ-34-2 Boot provision: claim-aware end-to-end, or a special
  binding kind forever?** **(a) special binding kind — recommended for
  this phase**: PHASE4's private-broker provision stays a documented
  §5.2 artifact; the release is the named bridge (the 33.4b pattern
  again); **(b) claim-aware**: PHASE4 registers into `PHASE2_BROKER`
  under a boot-held lifecycle state so release composes with
  revoke/epoch machinery — cleaner ownership story but extends the
  broker lifecycle for a transitionary artifact, and (a) leaves the
  door open to (b) at Phase 35's lifecycle rework.
- **DQ-34-3 The verb shape.** **(a) attach-internal release — no
  separate verb — recommended**: the release is a step inside the
  existing door, never callable alone — smallest surface, no ABI row;
  **(b) reuse `SYS_DMA_DETACH_DEVICE` with widened authority** (device
  cap + claim binding suffices when the live assignment is capless):
  reuses a row but mutates the row-65 authority contract — an
  amendment either way, and it makes "detach from a domain you cannot
  name" a first-class verb with a fuzzy target; **(c) a new door in
  the 67–69 reserved band** (`SYS_DMA_BOOT_RELEASE`-class): explicit
  and auditable, costs an A-34-x amendment + a row for a one-time
  transition — justifiable only if the release must be
  independently-invokable (no caller needs that today).
- **DQ-34-4 The released-then-failed terminal.** If the release lands
  and the claim-domain attach then fails (context program, table-page
  capacity): **(a) park in blocked + journal — recommended**: the
  device ends denied to everyone — fail-closed, honest, and matches
  the blocked-domain boot posture; **(b) restore to domain 2** —
  re-point `blocked→2` is a legal `assign_device` move and would
  preserve a live boot consumer, but adds a second hardware leg to the
  failure path and silently resurrects a binding the claim just
  retired; under `ptvblk` no consumer exists to protect. If (b) is
  ruled, it lands only as best-effort inside the existing unwind.
- **DQ-34-5 The stub TCB bound.** After 34.4's ledger diagnosis:
  **(a) accept the pinned-death under `ptvblk` — recommended pending
  diagnosis**: the e1000 double-claim evidence rides the `pt` runs and
  the `ptvblk` DEVICE_CLAIMED evidence is already carried by
  `virtio_blk_driver`'s denied claim — the stub's death removes no
  unique evidence; **(b) re-source the draw**: the stub's retypes (and/or
  the ELF staging) move to the agent-mem untyped pool
  (`AGENT_MEM_UNTYPED_SLOTS`) or the frame untyped — an init-only
  change, recoverable evidence if (a) is judged too lossy. If the
  diagnosis shows a genuine leak rather than a budget overflow, it is
  a finding, not a bound.
- **DQ-34-6 The serial-interleave convention + K ordering.** (i) The
  `pt-ir1-interleaved` flake: **recommended** — record a
  "serial-interleave is a retriable infrastructure artifact"
  convention in the runner (one re-run on a chain-breaking interleave,
  the flake kept verbatim as now) rather than kernel-side line
  discipline; alternative: extend content-pinning to the affected
  chains. (ii) Ordering vs K: does anything else gate on the AMD box
  for this phase? The plan's read: **no** — all phase evidence is
  H/T; the K legs (33-K1..K3, 34-K1) only consume the landed mechanism
  downstream and stay parked. Flagged for confirmation, not silently
  assumed.

## Out of scope

Any guest instruction executing (all guest-observation legs K-parked,
run-ready — P34-R1); the roadmap Phase-34 N1/net milestone itself
(34-K1 recorded — K-gated); the live-boot-binding drain+fault-probe
handoff (Phase 35's 35.3 — the liveness gate refuses); `vbridge` +
`tools/linux-guest/` (DQ-31-8 carry); MSI/MSI-X delivery (36/39); IOMMU
containment (37); a ring-3 port-I/O door; Intel/VMX (41); hot-unplug;
a `vmm/` crate (DQ-31-2 doctrine); new ABI rows unless DQ-34-3 rules
(and then only via an A-34-x amendment); `cargo fmt --all`;
`docs/ring0/` normative text (status tails excepted); ledger rows in
PLAN-PHASE33 (closed); PHASE4's private-broker manifest composition
(DQ-34-2(b) is a ruling, not a step).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 34-plan | **Plan draft — the boot-attachment handoff.** Read order executed: PLAN-PHASE33 in full + its carries table; the roadmap branch's Phase-34 text (N1 net provider — K-gated, carried as 34-K1; the handoff prerequisite the milestone presumes is this phase); `r33-k/NOTES.md` (the attach-under-K prerequisite record, verbatim chain, "attach=Ok before Phase 34 is a finding"); `REVIEW-INTERNAL-PHASE33` (SOUND 0C/0M/2m/4n — all minors closed at 33.6); `boot_selftest.rs` (PHASE4's private-broker provision → domain 2 via `attach_and_program_device` — the §5.2 exception, PHASE2_BROKER untouched); `iommu/mod.rs` (`assign_device` re-point legality :932 — the refusal site; `detach_and_deprogram_device` :1362 — the release primitive already exists and is door-proven; `attach_and_program_device` :1250 re-programs IRTE internally; `quarantine_domain` :997 precedent); `cap/space.rs` (attach arm :4156-4472 — §6.6 sweep → §6.5 → gate → issuance → open → attach order; detach :4691 — unreachable on boot domain: needs a CSpace domain cap + `attached_devices` record that never existed; quiesce :3602 same reachability hole; `claim_binding` at :3338); `broker.rs` (`issue_dma_attachment` :224 — the 33.4b claim arm; `clear_dma_attachment` :311 epochs); `pt_leg.rs:858` (the attach/detach verbatim pair already wired); `init/loader.rs` (ptvblk third request base=120, staged blk driver); `tools/run-r33-pt-tcg.sh` (marker chains + the stub TCB pinning); `create_root_cspace` :1612 (bootstrap untyped = one 4 MiB buddy block, order-10 maximum); r33-4b logs ×3 + the pt-ir1-interleaved flake log. Merged-tree findings the roadmap misses: (i) the boot domain is **capless** — no `DmaDomainObject`/`attached_devices` record exists, so neither detach nor quiesce door can ever name it; the release must be claim-authorized inline or a new verb; (ii) PHASE4's broker is private — `PHASE2_BROKER` lifecycle/issuance/epoch state for `00:03.0` is untouched, the 33.4b arm already admits the claim — no broker change needed; (iii) the binding is live-under-`pt` (the blk driver's `SYS_VIRTIO_DMA_*` rides domain 2) but idle-under-`ptvblk` (spawn-denied) — the release must fail-closed on live bindings, not approximate; (iv) `unprogram_device_context` drops the sid IRTE — release placement vs `attach_gate_program_irte` is constrained, not free (DQ-34-1); (v) the claim mints a *working* handle onto PHASE4's own handoff entry (P26-R4) — `set_iommu_domain_for_bdf` re-stamps it at attach, the `SYS_VIRTIO_DMA_*` readers follow for free; (vi) e1000's tagged-inert handle still refuses at `with_entry` upstream — untouched, unchanged. Six steps + review row; rulings P34-R1..R5 PROPOSED; DQs DQ-34-1..6 flagged; carries re-dispositioned. No implementation in this commit. | done | `phase34 plan:` |
| 34.1 | **Boot-held-binding release primitive (manager side).** `kernel/src/iommu/mod.rs`: `assignment_domain(bdf) → Option<DmaDomainId>` ledger read + `release_held_binding(bdf, expected_did)` with the P34-R2 lattice — absent → `DomainNotFound`, blocked → no-op `Ok` (plan-preferred), `expected_did` mismatch → `PermissionDenied` (the caller's capless proof is the expected DID — refuse on mismatch), live binding → `UnsafeToEnable` — all refusals land before any side effect; success runs `detach_and_deprogram` (the 25.10 tail hoisted out of `detach_and_deprogram_device`, which now delegates — one sequence, two callers) then journals `[P34-RELEASE] bdf= old_did= new_did=blocked`. Capless-DID-2 story resolved: PHASE4's `open_authorized_domain` populates a real `DmaDomain` — caplessness is the absent CSpace `DmaDomainObject`, not an absent record — so the liveness gate honestly lives at manager level (`mappings` empty AND `queue_armed` false, read via `entry_index_for_bdf` + `with_entry`; virtio-less kernel builds have no armed queue by construction). Host detach arm mirrors the production AMD-Vi shape (assignment-names-domain + `set_blocked_domain`; no covering-unit resolve — `device_backend` is program-gated). `amd_vi` amd_encoding imports cfg-gated. Harness mounts the REAL `iommu/mod.rs` under cfg(test) (shim kept for non-test) + `AcpiTables`/`PhysAddr::is_aligned` mirrors. Pins `r34_1.rs` ×9 (release→blocked re-point; re-attach out of blocked legal via `attach_device`; absent/foreign/mappings/armed-queue typed refusals; unarmed-entry + already-blocked no-op releases; tail/lattice/marker source shape) — r25_10/r26_9/r27_7 pins re-anchored to the moved tail. Suite 2130/0/19 (+9). | done | `phase34 34.1:` |
| 34.2 | **Claim-attach release composition inside `SYS_DMA_ATTACH_DEVICE`** (door side). `kernel/src/cap/space.rs` not(test) arm only: one block between `iommu_did` resolution (bound DID / `open_authorized_domain`) and `attach_and_program_device` — the DQ-34-1(a) seat: after `issue_dma_attachment` (claim authorization transitively proven — the 33.4b live-same-owner-generation binding) and before the re-point. Predicate is door-side per P34-R2: `assignment_domain(bdf)` returns `Some(live_did)` AND `dma_domain_by_iommu_did(live_did.0).is_none()` (capless = no `DmaDomainObject` stamps it — the pre-existing CSpace survey) → `release_held_binding(bdf, live_did)` with `expected_did` = observed live DID; the {blocked} exclusion rides inside the manager's already-blocked no-op `Ok` arm (no new accessor — `kernel/src/iommu/` stays 34.1's lane). Release refusal → `unprogram_irte_for_attach` + `unwind_issuance` + `Err` verbatim (no detach — the assignment never moved); post-release attach failure → same unwind, device parked blocked + journal (DQ-34-4(a) fail-closed, no restore); release's IRTE drop re-armed inside attach; `set_iommu_domain_for_bdf` re-stamps on success (P34-R3). e1000 arm untouched (refuses at `with_entry`); `#[cfg(test)]` arm unchanged. Pins `r34_2.rs` ×11 (live-manager ×7: capless release→attach lands blocked + re-attach legal; stamped DID skips release → re-point refuses `UnsafeToEnable`; blocked no-op `Ok` → legal attach; release refusal preserves binding + clears issuance; post-release attach failure parks blocked; claim-gate stale-gen/absent/unclaimed ×3 never reach release; armed-queue `UnsafeToEnable` — plus structural ×4: seat/order pins on the production arm slice, post-gate unwind verbatim, release absent from the test arm, handoff stamp follows attach). Suite 2141/0/19 (+11). | done | `phase34 34.2:` |
| 34.3 | **The TCG ptvblk verdict leg — MILESTONE: `pt vblk attach=Ok` deterministic 3/3.** `tools/run-r34-pt-tcg.sh` (r33 copy + phase-34 marker set): per-iter serial-numbered `iter{N}_p34_evidence` captures (`P34-RELEASE`, IRTE program/clear, context clear/program, re-point on 00:03.0), `p34_release_count`, posture pins — zero release + zero sever side-effects asserted under `pt` and under ptvblk+intremap=0; the milestone cell records the verdict verbatim (`p34_verdict=attach_ok release_at attach_at detach_at`), pinned only for consistency (attach-without-prior-release and missing-detach = chain break). Grid N=3 × intremap{0,1} × {pt,ptvblk}, all 12 iterations `marker_chains=OK`. **ptvblk+intremap=1, 3/3 verbatim order:** e1000 `VirtioDevice entry not found` rc=...f8 → `IRTE programmed+IEC 00:03.0` → `authorized guest-candidate domain id=3` → `IRTE cleared+IEC` + `context cleared did=Some(2)` → `[P34-RELEASE] bdf=0000:00:03.0 old_did=2 new_did=0` → IRTE re-programmed + `domain id=3 backend=IntelVtd` + `context programmed did=3` → `pt vblk attach=Ok` → `IRTE cleared` + `context cleared did=Some(3)` → `pt vblk detach=Ok` (release_at<attach_at<detach_at = 513/518/522, 515/520/524, 515/520/524). ptvblk+intremap=0, 3/3: `interrupt remapping is a precondition … refused the device's IRTE` → `pt vblk attach refused rc=0xfffffffffffffff9`, release_count=0, boot binding bound to domain 2 byte-identical. pt both postures, 6/6: claim posture byte-identical, e1000 f8 refusal, ZERO `P34-RELEASE` (the live-binding non-sever pin). Infra note recorded verbatim in the sidecar: first attempt staged the `pt`-built init into ptvblk ESPs (shared `target/` is last-writer-wins across parallel feature builds — third claim never issued, driver self-claimed 0x1800, chains broken); both ptvblk cells wiped + rerun on the ptvblk init; a `pipefail` gap in the new verdict block fixed (`|| true` on the pattern lookups). Serial-interleave flake did not recur. Evidence `kernel/logs/r34-3/{pt,ptvblk}/{intremap-0,intremap-1}/` (r{1,2,3}.log + out.txt + cmd.txt) + sidecar `r34-3-tcg.cmd.txt`. Suite 2141/0/19 held. | done | `phase34 34.3:` |
| 34.4 | **Dispositions + hygiene.** DQ-34-5 → **(a) accepted**: the `e1000_claim_stub` `Failed to allocate TCB` under ptvblk is a budget overflow, not a leak. Source-1 ledger enumerated in `init/src/loader.rs` (stub spec comment): registry endpoint + init-tx battery + vmm_smoke spawn (~100 KiB: TCB + radix-12 CNode carve + 22 staged frames + sync pair) + PT choreo TCB + the denied virtio_blk_driver spawn (~46 KiB consumed before its DEVICE_CLAIMED unwind — `untyped.rs` watermark is monotone, `reset()` only on full revoke) + vmm_smoke's r30-2 window, designed to retype 4 KiB frames until the grant exhausts (923 landed ≈ 3.78 MiB of the 4 MiB source — the DQ-30-6 ceiling probe). The ptvblk third request mints caps only — zero untyped draw; `AGENT_MEM_UNTYPED_SLOTS` (24..28) untouched (no agent ELF staged). Deterministic 12/12 ptvblk boots (r33-4v + r34-3); no unique evidence lost — the stub's DEVICE_CLAIMED rides the `pt` runs, the ptvblk denial is carried by virtio_blk_driver. DQ-34-6(i) recorded in `tools/run-r34-pt-tcg.sh`: `serial_interleave_suspect` (mid-line foreign-tag splice, domain↔kernel classes; adjacent compounds like `[IOMMU][VT-d]` excluded — 2/2 splices on the r33-4b flake log, 0 false positives across all r34-3 + r33-4v/r33-4b clean logs) → one re-run under `iter{i}r_*` keys + `…r{i}.retry.log`, the broken attempt's log + sidecar rows verbatim. Minor absorbed: shared `CARGO_TARGET_DIR` last-writer-wins across parallel feature-variant builds documented at `build_disk`. Pins `r34_4.rs` ×10 (ledger shape, monotone watermark, drain-by-design, spec order, runner convention). Sidecar `r34-4-dispositions.cmd.txt`. Suite 2151/0/19 (2141 +10). | done | `phase34 34.4:` |
| 34.5 | **r34-k record + carries + doc-tails sweep** (the 33.5 analog — doc-only + structural H pins). `kernel/logs/r34-k/NOTES.md` written: r30/r31/r32/r33 parked sets carried verbatim with per-leg 34.5 deltas (K-1..K5 + 31-K1..K6 + 32-K1..K5 + 33-K1..K3); the attach-under-K prerequisite re-pointed — r33-k's binding note discharged verbatim, the landed mechanism recorded (claim-authorized `release_held_binding` inside `SYS_DMA_ATTACH_DEVICE`, liveness gate, park-in-blocked, DID re-stamp) + the 34.3 milestone chain verbatim; downstream expectations updated (32-K3 vblk arm now expects the landed chain; 33-K2 expects `attach=Ok` before the `virtio_blk` probe evidence); **34-K1** records the roadmap's N1/net-provider milestone verbatim as K-gated (N1 contract, `vbridge` net export, NET-CONF, `netecho`). Carries sweep: all 14 rows re-dispositioned + 1 new row — release-semantics edge cases dispositioned (claim-revoke mid-window unreachable under `CAP_SPACE.lock()`; domain-2 re-attach impossible post-handoff — capless kernel-held artifact). Doc tails: `RING0_ROADMAP` Phase-33 close-out + Phase-34 direction; `HYPERVISOR_STATE` Phase-34 note; `IOMMU_STATE` Phase-34 status tail. Pins `r34_5.rs` ×6 (structural). Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2157/0/19** (+6). | done (doc + H) | `phase34 34.5:` |
| 34-rev | **Internal adversarial + fidelity review (P34-R5, exit gate).** Verdict **REVISE — 0C/1M/2m/4n**. Milestone claim reproduced verbatim from raw r34-3 evidence: `ptvblk`+`intremap=1` 3/3 full chain (gate IRTE → issuance → `context cleared did=Some(2)` → `P34-RELEASE 2→0` → IRTE re-program + `context programmed did=3` → `attach=Ok` → `detach=Ok`; release<attach<detach = 513/518/522, 515/520/524, 515/520/524); zero `P34-RELEASE` in ptvblk+ir0 and both `pt` postures (9/9 refused cells byte-identical). Release seat at `space.rs:4474` verified strictly post-issuance/pre-attach; capless predicate + expected-DID re-check + liveness gate + shared detach tail + epoch discipline all sound; claim-dead-mid-window unreachable under `CAP_SPACE.lock()`; host suite re-measured 2157/0/19. **M-34-1**: the post-gate unwind (`unprogram_irte_for_attach` → `unprogram_device_irte`) clears sid-programmed IRTE slots unconditionally — a refused release on a live boot-held binding leaves the assignment byte-identical but the device's boot-provisioned MSI route destroyed (inherited §6.6 unwind shape; r33-4b shows the same clear on refused attach; unreachable on committed fixtures). m-34-1: stale `entry.iommu_domain` on the park-blocked path lets `SYS_VIRTIO_DMA_MAP` plant into capless domain 2's dead SLPT ledger. m-34-2: `create_authorized_domain` leaks an orphan `DmaDomain` record per post-open refusal — `MAX_DMA_DOMAINS=8` loops to a global attach `CapacityFull`. n-34-1..4: triple IRTE program/clear churn; domain-scoped liveness over-breadth + the deferred 35.3 in-flight-DMA surface; partial-detach record/hardware split (self-healing); `unwind_issuance` `let _ =` silent-wedge class. Report `REVIEW-INTERNAL-PHASE34-2026-09-21.md`; sidecar `r34-rev.cmd.txt`. | done — REVISE | `phase34 34-rev:` |
| 34.6 | **34-rev corrective — sever-by-refusal provenance landed.** M-34-1 fix shape: `GateIrteLease` token (the report's lease option — type-enforced provenance; the unwind cannot run without the gate's record) — `attach_gate_program_irte` captures `slot_preexisted = ir.sid_programmed(sid)` BEFORE `program_device_irte`'s `note_sid`, returns `Ok(lease)`; the gate's refused-verdict arm tears down only `!slot_preexisted`; `unprogram_irte_for_attach(lease)` early-returns journaling `IRTE preserved … (refused clean)` when the slot pre-dated the gate (same sid ⇒ identical encode ⇒ preserve = restore — a refused release on a live boot-held binding keeps the MSI route). Door (`space.rs` prod arm): `irte_lease` threads all three post-gate unwind sites. m-34-1 landed: `handoff::clear_iommu_domain_for_bdf` + `released_held`-gated call in the attach-fail park arm — parked = denied at `dma_map_and_record`'s `Some`-check (field/init/`IommuDomainId` import widened `any(iommu-program, test)`; revoke's "detach leaves the stamp" contract preserved — the clear never fires without a completed release). m-34-2 landed: `create_authorized_domain` reclaims the orphan GuestCandidate record (same `authority.domain_token()` — new pub(crate) accessor — GuestCandidate + unmapped + unassigned → rebind fresh authority, return existing DID); `MAX_DMA_DOMAINS` stops being a refused-attach-loop drain to global `CapacityFull` — the reclaim observed live in TCG (`reclaimed orphan guest-candidate domain id=1` — PHASE4's own double-open of the vblk token; boot-held DID 2→1, claim DID 3→2). n-34-3 landed: `[P34-RELEASE-FAIL]` journal on the release's `detach_and_deprogram` Err arm (substring-safe vs `grep -cF '[P34-RELEASE]'`). n-34-4 landed: `unwind_issuance` `let _ =` carries the token-equality invariant. n-34-1 disposition: kept — the release leg's clear→program window is fail-closed, the lease gates refusal unwinds only. n-34-2 disposition: fail-closed by design — domain-scoped liveness over-deny stays; in-flight DMA = the documented 35.3 surface. Pins `r34_6.rs` ×10 (live: lease capture provisioned/unprovisioned/foreign-sid, refused-release-keeps-`sid_programmed`+byte-identical record, unstamp on `VIRTIO_DEVICES`, orphan reclaim incl. authority rebind; source: capture-before-program, `!slot_preexisted` teardown gating (regression), 3× `(irte_lease)` sites + no `(bdf)` survivor, `released_held` gating + `Some`-check refusal, FAIL-marker ordering + count-safety, `let _ =` invariant). Anchors re-pinned for the signature: r25_10:379 / r25_13b:292 / r34_2:851 `(bdf)`→`(irte_lease)`, r34_1:426 `?;`→`map_err` form, r34_2 stamp pin doc updated. Gates: `cargo check` ×3 (plain / iommu-program / milestone triple) EXIT:0; host suite **2167/0/19** (+10, none removed); TCG ptvblk+ir1 ×3 **attach_ok 3/3** (`P34-RELEASE` count=1, chains present_in_order; release/attach/detach = 513/518/522, 512/517/521, 513/518/522 — byte-for-byte the 34.3 chain modulo the reclaimed DIDs); ptvblk+ir0 ×3 refusal leg **byte-identical** (`attach refused rc=…f9` ×3, release_count=0, chains present_in_order — zero sever side-effects). Sidecar `r34-6-corrective.cmd.txt`; evidence `kernel/logs/r34-6/`. | done | `phase34 34.6:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase34: PLAN-PHASE34 draft` |
| ARCHITECT (rulings P34-R1..R5, conditional A-34-x, DQ-34-1..6 dispositions) | **P34-R1..R5 RATIFIED.** DQ dispositions: **DQ-34-1 (a)** — the release runs inside `SYS_DMA_ATTACH_DEVICE`, after `issue_dma_attachment` + `open_authorized_domain`, immediately before `attach_and_program_device` (the claim binding proven at issuance IS the authorization; every upstream refusal stays side-effect-free — an IR-off `rc=…f9` never severs the boot binding); **DQ-34-2 (a)** — PHASE4's private-broker provision stays a documented §5.2 special binding kind; the release is the named bridge (claim-aware end-to-end may return at Phase-35 lifecycle rework); **DQ-34-3 (a)** — attach-internal release, no separate verb, no ABI row, A-34-x not consumed; **DQ-34-4 (a)** — released-then-failed → park in blocked domain + journal, fail-closed (no best-effort restore — a resurrected binding after a retired claim is dishonest); **DQ-34-5** — diagnose first: budget overflow → (a) accept the pinned stub death under `ptvblk` (no unique evidence lost); genuine leak → it is a defect, fix it in-lane; **DQ-34-6 (i)** — serial-interleave recorded as retriable infrastructure artifact in the runner (one re-run; flakes kept verbatim); **(ii) confirmed** — nothing in the phase gates on the AMD box. |
| RE-REVIEWER | — |
