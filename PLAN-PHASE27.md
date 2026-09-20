# PLAN-PHASE27 — the claim-model block service + milestone-under-IR disposition (R0.8 Track-E continuation)

**Base:** `hoplite/parion-f1e092d0` @ `1e8d0f1` (post-merge of the
full Phase-26 wave including the 26-rev minors `BIND` hold fix +
vblk unresolved-DDENV termination; the **26.10 corrective — QI-ring
invalidation for QI-armed units + `boot_selftest` attach-fail leak —
is in flight, not yet at this base**).
**Track:** R0.8 → Track-E — Ring-3 services build-out on the
driver-domain claim model (RING0_ROADMAP: R0.8 is the last Ring-0
surface contract before the R0.12 ABI-freeze gate).

**Why now:** Phase 26 proved the claim model end-to-end — a production
driver domain (`virtio_blk_driver`) spawned via `spawn_driver_domain`,
claiming the DMAR-joined PCI endpoint `0000:00:03.0`, corroborating
DDENV through both doors, driving a working claim-minted
`VirtioDevice` handle through a sector round-trip under translated
DMA (26.7, 5/5 IR-absent posture), plus a second coexisting PCI claim
(e1000 stub, 26.8). Two open edges remain on that evidence: (a) the
driver owns the device but exposes **no service boundary** — the
existing `blk` provider role (ADR-0009 §4 / 10.6 addendum, D3 wire
contract) only runs on the *legacy* spawn because the claim spawn
provisions a Minimal root with no registry/service endpoints; (b)
every TCG run stands on `--intremap 0` because QI-armed units wedge
under QEMU 6.2 — the in-flight 26.10 corrective may finally make the
`VBLK_ATTACH_GATED` boundary reachable end-to-end.

**What Phase 27 produces:** the `blk` block service on the claim'd
domain — registry-published service, provider thread serving the D3
chunk protocol over the claim-minted handle, `vfs` mounted through it,
multi-request read **and** write legs, and a named ERR taxonomy — plus
the milestone-under-IR disposition (real attach or a named gate
refusal), an IRQ-delivery leg on the production device, and a
dispositioned sweep of the 26-rev notes + F-12..F-21 hardware notes.

Rulings are marked **RATIFIED (architect-signed)** — confirmed at
plan acceptance.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §1.5 shared shapes, §2 claim
  op, §3.1 DDENV (frozen schema) + §3.2 inventory publication, §4
  lifecycle, §5 IRQ singleton/declared-source rules + named IRQ
  deferrals, §6 authority model, §7.3 SharedFrame disposition, §8
  INV-DD-1..14, §10 evidence classes, §11 carried deferrals.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 32/36 (Interrupt
  singleton rules), 40–48 (`SYS_VIRTIO_*`), 60–66 (DMA family incl.
  64/65 attach/detach on the pure device handle), 70 (claim),
  `SYS_ERR_DEVICE_*`/`CLAIM_INVALID`, CapType 18.
- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §5.1 IR precondition, §5.2 G3
  documented bypass, §5.4 IR sequence, §6.1–6.5 assignment predicates
  (cap-mediated presentation per A-18-1/§6.4.1).
- `shared/src/d3_contract.rs` — the frozen D3 wire contract
  (`D3_OP_HELLO/LOAD_RANGE/CHUNK/STORE_CHUNK/STORE_RANGE/DONE/ERR`,
  `D3_VFS_HELLO/OPEN/READ/CLOSE`, 48-byte chunks over SEND+RECV).
- `shared/src/slot_layout.rs` — frozen child-CSpace slots (registry@1,
  self-EP@3, provider-TCB@4, client-EP@5, device@320 — the *agent*
  shape; the domain Minimal shape fills 0/1 differently).
- `PLAN-PHASE26.md` + `REVIEW-INTERNAL-PHASE26-2026-09-19.md` — format
  precedent + the 26-rev findings this phase must disposition.
- `REVIEW-INTERNAL-PHASE25-2026-09-19.md` — F-12..F-21 carried notes.
- `kernel/logs/solo-integration/r26-7-milestone.cmd.txt` — the IR-on
  defect narrative the 26.10 corrective targets.

## Rulings

| ID | Ruling (RATIFIED — architect) |
|---|---|
| P27-R1 | The contract is normative. No `docs/ring0/` text is rewritten by implementation lanes; divergences are flagged to the architect (R-24-6 carried). `shared/src/d3_contract.rs` and `shared/src/slot_layout.rs` are contract-frozen files — additive-only edits, no renumbering. |
| P27-R2 | One commit per step, sidecar per step (`kernel/logs/solo-integration/r27-*-*.cmd.txt`), ledger rows here only. No `cargo fmt --all` (R-24-5 carried). |
| P27-R3 | No hardware claims. TCG evidence proves the emulated path only (§10). QEMU's DMAR scopes + PCI config space are the authoring sources for PCI-derived facts — never fabricated records. |
| P27-R4 | The service evidence runs on the **existing D3 contract unchanged** — HELLO/LOAD_RANGE/CHUNK/STORE_CHUNK/STORE_RANGE/DONE/ERR and the VFS ops. ERR taxonomy evidence = provider-side typed markers; the wire's single-word `D3_OP_ERR` stays unless the architect amends (DQ-27-3). |
| P27-R5 | Service plumbing reaches a claim-spawned domain by **spec extension + loader mint**, not DDENV (frozen schema, INV-DD-11) and not slot reuse (domain slot 1 is bootstrap Untyped — `CHILD_CSPACE_REGISTRY_SLOT`=1 cannot carry the registry EP there). New domain-shape `DOMAIN_SERVICE_*` slot constants are additive to `slot_layout.rs` (24.5's `VMM_AUTHORITY_SLOT` precedent). DQ-27-1 carries the alternatives. |
| P27-R6 | The service milestone profile composes the existing surfaces: kernel `r02b-i1-logical-topology,pci-program,iommu-program-confirm` + driver `storage-d1` + initramfs `registry.elf` + `vfs_server.elf`. No new kernel feature flag unless evidence shows the composition conflicts (DQ-27-2). |
| P27-R7 | The IRQ leg is authored, never fabricated: `LegacyIsaLine` for a PCI endpoint may only be minted from probed config space (pin + firmware-routed line), fail-closed when the line is absent/zero or collides with an already-declared singleton — shared-IRQ stays a §11 deferral (DQ-27-5). |
| P27-R8 | 26.10's outcomes are consumed, not presumed: 27.1 records the disposition evidence first; 27.2's real-attach leg runs only when the recorded gate chain actually reaches attach under TCG. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 27.1 | **26.10 intake — milestone under IR.** On the merged base carrying the QI-invalid + attach-fail corrective: `tools/run-r26-milestone-tcg.sh --intremap 1 --repeat 5 --run-root ...`. Record per layer: (i) QI-armed units no longer `HardwareTimeout` on context/IOTLB invalidation; (ii) `boot_selftest` attach-failure fails soft (no `DriverSession` drop-bomb panic); (iii) the claim'd-domain `SYS_DMA_ATTACH_DEVICE` reaches its first refusing gate (§6.5 evidence / §5.1 verdict / success). Disposition (a): attach reachable → 27.2 activates. Disposition (b): still gated → the ledger names the refusing gate (e.g. `Blocked(DownstreamPortNoP2pTranslation)`/`UnknownAcsState`/`UnknownUnsafeCapabilityState`) and `VBLK_ATTACH_GATED` stands. Runner default note: keep evidence posture explicit — `--intremap 0` runs remain the baseline comparison (5x each posture if (a)). | emulated (TCG) | 26.10 merged |
| 27.2 | **(conditional — 27.1 outcome a) claim-domain attach.** The driver's `dma_evidence_leg` attempts `SYS_DMA_ATTACH_DEVICE(domain@handle+1, device@handle)` — the §6.4.1 cap-mediated presentation — preceded by the missing §6.3/§6.5 evidence gather: a PCI capability-chain walk (ECAM `read_config_*` exists) filling `IommuAssignmentInput` {acs, unsafe sriov/ari/ats/pri/pasid, peer group} + a ruling on root-complex-attached `downstream_port_translates_p2p` semantics (DQ-27-4 — QEMU's virtio-blk-pci is root-complex-attached: no ACS cap, no peer path). On attach success: `SYS_DMA_MAP` a frame into the claim-created domain and run the sector round-trip through *that* domain's IOVA — the first non-G3 DMA path under TCG (§5.2 bypass superseded in evidence). Markers: `VBLK_ATTACH_REAL`/`VBLK_ATTACH_REFUSED gate=<name>` + domain-DMA round-trip chain. Host pins for the gatherer + verdict mapping. | host + TCG | 27.1(a) |
| 27.3 | **Domain service plumbing (init/loader).** `DriverDomainSpec` gains an optional `service` block (name + slot set): the loader mints — into new `DOMAIN_SERVICE_*` child slots (P27-R5) — a copy of the registry endpoint (WRITE), a self endpoint (RW|GRANT — the service's receive door), a provider TCB, and a client endpoint (RW), mirroring the legacy `spawn_virtio_driver` injections at `CHILD_CSPACE_*` slots. Wired on the `virtio_blk_driver.elf` spec first; shape must stay orthogonal to `requests`/`sync`. Slot-audit disjointness pin against every existing band (claims@64/65, anchors 416.., staging 342..399, choreo 450.., grant 490). Host pins. | host | — |
| 27.4 | **vblk `blk` service on the claim'd handle.** Under the domain spawn (RDI door), the driver takes the provider role: register `blk` through the minted registry EP, spawn the provider thread on the service EP, serve the D3 protocol over the claim-minted handle (`SYS_VIRTIO_*` unchanged — already proven on claim handles by 26.7). ERR surface exercised: unknown op → `D3_OP_ERR`; oversized range → `D3_OP_ERR`; request-before-HELLO → `D3_OP_ERR`; provider-side typed markers name the cause (`[D3] ERR op=… reason=…`). Main thread becomes the service evidence client: `vfs` HELLO → OPEN `multisector.bin` → READ chunk stream → byte-verify vs device-level truth → CLOSE; **plus the write leg the storage-d1 profile never exercised** — STORE_CHUNK/STORE_RANGE through `blk`, then read-back verify (a device write through the service boundary). DDENV-slot sourcing unchanged (handle from corroborated entry, never 320). Host pins + source pins. | host | 27.3 |
| 27.5 | **Service evidence runner + TCG runs.** New `tools/run-r27-svc-tcg.sh` on the 26.7 runner: kernel triple (P27-R6), driver `--features storage-d1`, initramfs stages `registry.elf` + `vfs_server.elf` + the domain ELFs, `build_d1_disk.py` image. Ordered chains: boot spine → domain spawn → RDI/DDENV → `[D3] blk provider registered` → provider thread → `[D3] vfs server: mount ok` → `[VFS] registered` → client read PASS → write leg PASS → named ERR legs → PHASE4 revoke tail + clean-shutdown PASS; tcg_driver regression chain retained. N=5 `--intremap 0` (and `--intremap 1` alongside when 27.1(a) holds). `.cmd.txt` sidecars per run; failure-pattern scan includes `VBLK_LEGACY_MODE`/`MISMATCH`/`spawn denied`/`<unimplemented-ERR>`. | emulated (TCG) | 27.3, 27.4 |
| 27.6 | **IRQ leg on the production device (§11-adjacent: real-inventory authoring slice).** The DMAR-join authors, for each type-1 PCI endpoint scope, `LegacyIsaLine{gsi}` from probed config space — ECAM `read_config_*` on `0x3C` (firmware-routed line) gated on `0x3D` pin ≠ 0 — fail-closed on absent/zero/collision with a declared ISA singleton (P27-R7). The vblk record then delivers a singleton Interrupt cap (window grows one slot → DDENV assert + spec window update); the driver binds it and runs request completion through the bound Notification + `IRQ_ACK` instead of the poll loop. Under q35/TCG, virtio-blk INTx routes via PIRQ to GSIs 16–23 (no collision with the fixture's GSI-11 UART — the DQ-26-1 caution re-scoped). Ordering: authoring runs at join time inside `install_from_madt`; the ECAM read path at that point is a doability check (DQ-27-5). Host pins + TCG leg showing an interrupt-driven completion marker. **Largest step — architect may descope to its own phase.** | host + TCG | — (parallel-safe vs 27.3–27.5: disjoint files) |
| 27.7 | **Residuals sweep — 26-rev notes + F-12..F-21 dispositions.** Per-item dispositions in the Carries table; code/pin legs only where named: F-4 follow-up pin (deferred latch-release window), F-5 spawn-rollback unwind (bounded — unwind steps 2–5 of `spawn_driver_domain`), F-15 storm-bound pin, F-16 ND=7 `did_supported` clamp, F-17/F-18 manager-entry documentation pins. All others → documented deferral with reason. | host | — |
| 27-rev | Internal adversarial + fidelity review of the phase (24.7/25-rev/26-rev precedent). | review | all |

Step numbering is provisional — the architect may re-scope. Lane
discipline: disjoint file ownership (27.3 `init/` + `shared/slot_layout.rs`;
27.4 `crates/virtio-blk-driver/` + `shared/d3_contract.rs` docs only;
27.5 `tools/` + `kernel/logs/`; 27.2 `kernel/src/iommu|platform/broker` +
driver touch — sequence after 27.4 on the driver file; 27.6
`kernel/src/platform|acpi|pci` + `init/` spec window — sequence against
27.3 on `loader.rs`), `git pull --rebase` before push, ledger rows
appended at table end.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| Claim-spawned domain has no registry/service endpoints, provider TCB, or client EP | this plan's analysis (Minimal root vs `CHILD_CSPACE_*` agent shape) | **Closed by 27.3** (P27-R5 spec-extension + loader mint) |
| `blk` provider role exists only under the legacy spawn | `crates/virtio-blk-driver` `#[cfg(storage-d1)]` d3b module | **Closed by 27.4** |
| Write leg never exercised over the D3 service boundary | storage-d1 evidence (read-only client) | **Closed by 27.4/27.5** (STORE_* + read-back) |
| ERR taxonomy: single-word `D3_OP_ERR`, no typed wire codes | `d3_contract.rs` frozen wire | **Partially closed** — 27.4 names typed provider-side markers; wire codes stay single-word absent an architect amendment (DQ-27-3) |
| `--intremap 1` wedge: QI-armed unit refuses register invalidation; attach-fail drop-bomb panic | 26.7/26.8 ledger + 26-rev F-9 | **26.10 in flight → consumed by 27.1**; both postures recorded |
| `SYS_DMA_ATTACH` unreachable under TCG — §5.1 gate; deeper: §6.5 honest-unknown inputs (`acs=None`, unsafe caps `None`, `p2p=false`) → `Blocked` | DQ-26-4 + `policy.rs` gather at `cap/space.rs:~4076` | **Consumed by 27.1**; real attach only via 27.2 conditional + architect ruling on root-complex semantics |
| 26-rev F-3 (`entry_index_for_bdf` skips `handed_off`) | REVIEW-INTERNAL-26 note | **No code** — defense-in-depth documented |
| 26-rev F-4 (latch release deferred on `kill_claim_edges`-only teardown) | note | **27.7** — follow-up pin names the window |
| 26-rev F-5 (no spawn rollback of pre-claim objects) | note | **27.7** — unwind steps 2–5 or documented bound |
| 26-rev F-6 (r26_3/r26_9 source-shape pins can't see code motion) | note | **27.7** — documented; TCG legs carry behavior |
| 26-rev F-7 (`CDT_NODE_NONE` sever skip is dead code) | note | **Documented** — no funnel produces one (verified) |
| 26-rev F-8 (fb console dead under TCG from 26.5 restrict) | note — architect-owned | **DQ-27-8** — trim declaration vs per-window exception |
| REVIEW-INTERNAL-25 F-12 (no IEC invalidate after IRTE writes) | note | **Closed by 26.9c** (QI IEC landed) — verify + record |
| F-13 (lost-fault window needs IRQ-driven drain) | note | **Deferred** — IRQ-driven drain is itself a §5/§11 IRQ-door item |
| F-14 (only first fault per domain recorded) | note | **27.7** — pin documents the bound |
| F-15 (`did=None` → per-record global invalidate, ≤8/pass) | note | **27.7** — storm-bound pin |
| F-16 (ND=7 `cap_did_width`>16-bit CE field) | note | **27.7** — clamp fix, host pin |
| F-17 (manager-level `attach_and_program_device` lacks §5.1 check) | note | **27.7** — document the boundary (G3 exception is deliberate) |
| F-18 (`assign_device` silently re-points existing records) | note | **27.7** — document or manager-side quiesce check |
| F-19 (ARI fn≥8 sid aliasing) | note | **Documented** — unreachable via unsafe-caps policy |
| F-21 (drain lock order) | note | **Documented** — verified safe, no action |
| MSI/MSI-X door; IRQ trigger/polarity/destination; shared-IRQ semantics; Shared-access shapes (§1.5); SharedFrame (§7.3); async VMM channel/exit deadline; `Failed` hardware-reset | contract §11 named deferrals | **Left open** — evaluation recommends the INTx authoring slice (27.6) over MSI door (contract-amendment-class) and VMM items (Track-E-orthogonal); shared-IRQ and the rest unchanged |
| Real-inventory authoring sources (Phase-24 deferral) | §11 + DQ-26-6 | **Partially consumed by 27.6** — PCI cfg authoring for the IRQ field only; richer class authoring still open |
| REGISTRY wedge workaround (Phase-11.4) | carried | **Watch item** — a1 fix merged (`14a3eb7`); registry is default-on in the 26.7 runner and required by the service profile |
| `SYS_VIRTIO_*` OwningRoot check on use-verbs | DQ-26-3 ratified no | **Left open** — unchanged; binding-table confinement stands |
| Real-hardware evidence (attach under real IR, real PCI inventory) | §10 hardware-gated | **Left open** — user-owned per roadmap |

## Design questions (provisional rulings — evidence may revise)

- **DQ-27-1 Service plumbing shape:** the domain Minimal root occupies
  slots 0 (self CNode) and 1 (bootstrap Untyped), while the agent
  contract puts registry@1, self-EP@3, provider-TCB@4, client-EP@5 —
  the same ELF cannot name both layouts. Options: (a) new frozen
  `DOMAIN_SERVICE_*` constants in `slot_layout.rs` + a `service` block
  on `DriverDomainSpec` (recommended — additive, mirrors the legacy
  injections, keeps DDENV untouched); (b) DDENV schema bump carrying
  service slots (INV-DD-11 allows versioned extension but couples the
  device block to IPC plumbing — rejected); (c) child self-provisioning
  from its Untyped (endpoints/TCB are retypeable, but the registry EP
  copy must be init-minted regardless and TCB needs its own VSpace
  identity — half the plumbing still needs the loader).
- **DQ-27-2 Feature composition:** the `storage-d1` driver feature
  today implies the legacy evidence shape (client truth + d3b split).
  Options: reuse `storage-d1` and accept its marker family under the
  claim profile (recommended — the D1/D3 markers are evidence labels,
  not contract), vs a new `claim-svc` feature duplicating the gate.
  Kernel-side `storage-d1` adds only marker prints — composing it with
  the milestone triple is the doability check.
- **DQ-27-3 ERR taxonomy reach:** the D3 wire's `D3_OP_ERR` is a
  single-word terminator; `VfsError`'s typed codes stay in-proc.
  Delivering typed wire errors is a `d3_contract.rs` amendment — flag
  to architect; the step otherwise proves typed *markers* on the
  provider side and `D3_OP_ERR` on the wire (P27-R4).
- **DQ-27-4 Root-complex attach semantics:** a TCG attach needs the
  §6.5 predicates fed — QEMU's `virtio-blk-pci` at `00:03.0` is
  root-complex-attached (no downstream port → no p2p path; no ACS cap;
  no SR-IOV/ARI/ATS/PRI/PASID). Does the platform author vacuous-truth
  evidence (policy ruling — contract-visible) or does the capability
  walker return `Some(false)` per field (honest probing)? Recommend the
  walker; the vacuous-truth ruling is architect-owned.
- **DQ-27-5 IRQ authoring trust + ordering:** authoring
  `LegacyIsaLine{gsi}` from cfg `0x3C` trusts firmware routing (OVMF
  programs it under UEFI boot); `0x3D` pin==0 or `0x3C`==0 → declare
  nothing. The alternative (_PRT AML parsing) is a project, not a
  step — rejected. Ordering: the join runs inside `install_from_madt`
  before the `iommu-program` PCI probe pass — doability check that
  ECAM reads are legal at join time; if not, the authoring moves to a
  post-probe amendment hook (contract-visible — flag to architect).
- **DQ-27-6 Revoke-under-service:** should the vblk spec gain a
  tcg-style `sync` choreography to exercise claim teardown with a live
  service (revoke → provider thread observes dead caps → gen-2 re-claim
  → service continuity)? Recommended as a stretch leg on 27.5 —
  lifecycle evidence the milestone lacks.
- **DQ-27-7 VFS write surface:** the provider-level STORE_* path is
  wired; `vfs_server` exposes no client write op (`D3_VFS_*` carries
  OPEN/READ/CLOSE only). Keep client-side read-only this phase
  (recommended — write evidence sits at the `blk` boundary) vs adding
  `D3_VFS_WRITE` (contract amendment).
- **DQ-27-8 Framebuffer collateral:** F-8's dead console under the
  26.5 restrict still needs its ruling — trim the declared window to
  4 KiB vs a per-window exception; architect-owned, carried open.
- **DQ-27-9 Second service evaluation:** recorded — the e1000 claim is
  a stub by construction (tagged-inert handle: no `SYS_VIRTIO_*`
  surface; a real NIC path needs the raw-MMIO driver model, P26
  out-of-scope); `vfs` *is* the second service once 27.4/27.5 land.
  The deferral leg (27.6) outranks another service stub this phase.

## Out of scope

Real-hardware steps (user-owned); MSI/MSI-X door + trigger/polarity/
destination + shared-IRQ semantics (§11 — evaluated, deferred);
SharedFrame + async VMM channel + `Failed` hardware-reset (VMM-track
or hardware-gated); rich PCI class authoring beyond the IRQ leg
(DQ-26-6 stays open); raw-MMIO driver model (a real e1000 driver needs
declared BAR windows + a non-virtio transport — P26 out-of-scope,
unchanged); `docs/ring0/` text; `D3_VFS_WRITE`/`d3_contract.rs` wire
changes (amendment-class); REGISTRY wedge internals (fix already
merged — failures are findings, not this lane's scope).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows; the planning lane records no ledger row) | — | — |
| 27.3 | Domain service plumbing: `DriverDomainSpec.service` (`DomainServiceSpec{ name + init-root staging slots }`) + `DOMAIN_SERVICE_*` child band 96..99 in `slot_layout.rs` + `spawn_driver_domain` mints the legacy four-cap set (registry EP copy WRITE@96, service EP RW|GRANT@97, provider TCB WRITE@98, client EP RW@99) — wired on the `virtio_blk_driver.elf` spec only; staged through init-root 272..274 (the 270/271 stride tail). Disjointness vs every contract constant + claim/stage/choreo/grant band proven by `r27_3` (7 pins); host 1593/0/19. Sidecar `r27-3-svcplumb`. | done (host) | `phase27 27.3:` |
| 27.7 | **Residuals sweep** — every Carries item dispositioned as ruled. 26-rev F-4 **pinned** (r27_7): `release_swept_handoff_latch` fires only inside `note_swept_cap` (sweep time); `kill_claim_edges` kills edges + flags `mark_orphan_work` but releases no latch — the deferred window is bounded by the flagged next pass; re-claim unaffected (mint marks, never consults), only `SYS_VIRTIO_BIND` sees a transient `AlreadyHandedOff` — fail-closed. 26-rev F-5 **closed (bounded)**: `spawn_unwind` in `init/src/loader.rs` rolls back every post-mint spawn object — anchors (claim release cascade), sync-notification pair, stage frames (unmap-then-free clears child PTEs), `tcb_delete` for the bound thread, child-root cap CDT cascade — wired at every post-`vspace_create` abort incl. the 27.3 service-mint legs (coverage-pinned); documented residual the ring-3 ABI cannot reach: the VSpace object (no SYS_VSPACE_DESTROY) + retyped TCB object (SchedulerManaged) — one orphaned pair per failed spawn. REV-25 F-12 **verified** (IEC after every IRTE program/clear — 26.9c holds; ordering pinned). F-14 **pinned** (first-fault-per-domain deliberate: `fault_log` keeps the post-mortem record, `fault_count` keeps the total). F-15 **pinned** (8/pass budget, `stats.deferred` truncation marker, PPF held while residue remains). F-16 **closed** (`intel_caps::probe` clamps `did_width` ≤16 — ND=7 can no longer describe 18-bit DIDs). F-17 **documented** (boundary comment on `attach_and_program_device`: the §5.1-gated path is the claim-domain `attach_gate_program_irte`; the manager-level bypass serves only the G3 boot selftest — §5.2 exception). F-18 **closed** (`assign_device` refuses a live attached→attached re-point `UnsafeToEnable`; legal re-keys: same-domain, unpark-from-blocked, park-into-blocked — detach quiesces first). One-liners for F-3/F-6/F-7/F-8 (DQ-27-8 documented deferral, no code)/F-13/F-19/F-21: `kernel/logs/solo-integration/r27-7-residuals.cmd.txt`. Host pins r27_7 (8 tests). Suite 1601/0/19 + 19 doctests (post-rebase over 27.3); cargo check green (kernel default + milestone triple; shared/init/libveridian/vmm_smoke). | ✅ done (host) | p27/h-residuals |
| 27.4 | vblk `blk` service on the claim'd handle: `rust_entry` splits into `(cap_cptr, domain_arm)` — corroborated DDENV → `(dev.handle_slot, true)`, no-RDI → `(320, false)` unchanged. `d3b` extended (not forked): `ServiceSlots` selects `DOMAIN_SERVICE_*` 96..99 vs `CHILD_CSPACE_*` on the arm; provider serves the minted door with the typed ERR taxonomy (`[D3] ERR op=… reason=no-hello|unknown-op|oversized-range|device-io`, wire keeps `D3_OP_ERR`; pre-HELLO requests latch `PENDING_ERR`, flushed on the first deposit). Domain-arm order is spawn → own-door session → register → vfs leg (the single `REQUESTER_EP` makes pre-registration the only race-free window). Write leg real-wired: STORE_RANGE → `write_sectors` → `VIRTIO_BLK_T_OUT` on the claim handle; client streams STORE_CHUNK→STORE_RANGE→LOAD_RANGE read-back verify into `scratch.bin`. vfs leg stays read-only (DQ-27-7). `r27_4` (11 pins); host 1612/0/19 +19 doctests (post-rebase over 27.7); TCG sanity (`run-r26-milestone-tcg.sh`, intremap=on): `domain service 'blk' plumbed` → corroborated handle=65 → round-trip PASS → clean-shutdown PASS, all chains in order. Sidecar `r27-4-svcblk`. | done (host + TCG sanity) | `phase27 27.4:` |
| 27.1 | **26.10 intake — milestone under IR (merged base `07f8d8c`).** `tools/run-r26-milestone-tcg.sh --intremap 1 --repeat 5` → `kernel/logs/r27-1/ir-on/`, `--intremap 0` ×5 → `ir-off/`. IR-on 5/5: all chains A+Ar+B+C `all_present_in_order`; QI-armed unit completes every post-arm context/IOTLB invalidation via `invalidate(QI)` (8/run — PHASE3 Domain(1) legs, Domain(2) attach-context, revoke unmap+flush, fault-scoped drain; the lone register-path line is the pre-arm `Global(BootSetup)`) — **zero `HardwareTimeout`**, zero QEMU QI/register-mixing warnings, `IRTE programmed+IEC sid=0x18 index=24` rides the ring; `boot_selftest` attach-context SUCCEEDS — `[PHASE4] broker provisioned virtio-blk` 10/10 across postures, zero `DriverSession` drop-bomb / `[FATAL]` / panic; `VBLK_DMA_DOMAIN_CREATED id=1 slot=66` → round-trip PASS → `dma-to-unmapped-iova` fault leg → clean-shutdown PASS; tcg_driver regression chain intact. IR-off 5/5 unchanged (`ECAP.IR=0` → register-path `invalidate caig/iaig`, no regression). Gate evidence verbatim, every run: `[VBLK] VBLK_ATTACH_GATED attach=never gate=s5.1-ir`. **Disposition (b) — still gated:** the §5.1-IR boundary stands (QEMU IOAPIC type-3 scope bus=0xff → sid 0xff00 > `IR_TABLE_MAX_SID`=2047 — IOAPIC-sourced interrupts can never hold an IRTE under TCG); `SYS_DMA_ATTACH_DEVICE` never issued (`attach=never`, DQ-26-4 recorded boundary) → **27.2 does not activate**. In-syscall ordering note: §6.5 `may_be_assigned` (honest-unknown `acs=None`/unsafe=`None`/`p2p=false` → `Blocked`) precedes the live §5.1 leg — neither exercised this lane. Disposition doc `kernel/logs/r27-1/DISPOSITION.md`; sidecar `kernel/logs/solo-integration/r27-1-intake.cmd.txt`. Host suite 1586/0/19 (+19 doctests); `cargo check` milestone triple green. | ✅ done (TCG; disposition (b) — gated at s5.1-ir) | this branch |

| 27.6 | IRQ leg authoring slice (**authoring only — domain-side bind/completion deferred to 27.5**; P27-R7 + DQ-27-5). Doability: join-time ECAM is legal (collector runs inside `r02a1_observe_before_smp` after `acpi::probe`/before `pci::probe` — no post-probe amendment point). `collect_endpoint_irq_probes` reads cfg `0x3C`/`0x3D` via new `ecam::read_intx_route`; `apply_dmar_inventory_with_irq` (journal `ENDPOINT_IRQ_VERDICTS`, probe-free `apply_dmar_inventory` wrapper preserved) + `author_endpoint_irqs` gate per type-1 scope: pin!=0 / line!=0 / <120 / no ISA-singleton collision — fail-closed, authored never fabricated. TCG q35: QEMU routed 00:02.0+00:03.0 INTx to GSI-11 (not the predicted 16..23) → `IsaCollision` vs the declared UART fixture — refused, honest markers; `Authored{10}` on 00:1f.2 proves the mint leg; `[loader] claim delivered … irq=11@33` proves Interrupt-cap delivery in-window. vblk window audit 64..67 disjoint (DDENV enlarged-window shape corroborated host-side). r27_6 17 pins; host 1610/0/19; TCG chains all present_in_order. Sidecar `r27-6-irqleg`. Collateral flag: `crates/e1000-claim-stub` corroborate moved to the §2.2 window-order formula (stale fixed-shape asserts). | done (host+tcg) | `phase27 27.6:` |
| 27.5 | Service evidence runner + TCG runs. `tools/run-r27-svc-tcg.sh` (26.7-derived): kernel triple, `storage-d1` driver, `registry.elf`+`vfs_server.elf`+domain ELFs staged, `build_d1_disk.py` image; CHAIN_A/Ar/B/C ordered scans + `VBLK_LEGACY_MODE`/`RDI_MISMATCH`/`spawn denied`/`D3_OP_ERR` failure-scan. **Wire shape (evidence-driven):** the P27 kernel's endpoint-queue recv decays late-boot and armed IPC deadlines never lapse, so the service wire is reply-bound — SYS_CALL request (8 words) / SYS_REPLY_RECV single-word reply / bulk streams one u64 per `D3_OP_NEXT` (0x38, additive). init runs a per-domain bridge thread forwarding the staged vfs's mailbox ops onto the door EP, plus a `sync` choreography thread (pacing on BLK_LIVE, `vfs` registration, revoke, re-claim). **DQ-27-6 stretch leg: PASS** — revoke under live service → provider typed `reason=device-io` (Notify-class) on dead caps → init re-claims gen=4 → domain resets the device (backend virtqueue indices persist across generations — without reset NOTIFY no-ops) + re-inits `VirtioBlkDriver` on the re-minted window → gen-2 door DONE + second vfs client leg PASS → `service continuity resumed`. **IRQ leg: exercised, honestly ABSENT** — 27.6 merged at rebase (`89e16f0`); the driver evaluates `dev.irq_count` and binds the minted Interrupt cap (IRQ notification @102, seventh service mint @277) when authored — but under this TCG fixture QEMU routed 00:03.0 INTx to GSI-11 → the kernel journal shows `verdict=IsaCollision { line: 11 }` vs the declared UART singleton → authoring refused → no cap minted → `VBLK_IRQ_ABSENT reason=no-authored-line` on all 10 runs. `VBLK_IRQ_DRIVEN` is implemented (bind → IRQ_ACK arm-before-notify → bounded notification wait → ack → verify) for any posture that authors a line. Results: **intremap=0 5/5, intremap=1 5/5**, all chains present_in_order, zero fail-pattern hits, 50/50 detail_found per posture. Kernel IPC findings: kernel zeroes r13 + writes r8/r10 on IPC delivery → all syscall asm uses `inout(_)=>_` for r8–r15 inputs + explicit r13 clobber (plain `in()` let LLVM cache live pointers the kernel then corrupts — was the page-fault + zeroed-extra-words root cause). Pins r27_5 incl. `driver_irq_leg_pinned` (+r26_2/r27_3/r27_4 updates); host **1640/0/19** + 19 doctests; cargo check green all crates. Logs+sidecars `kernel/logs/r27-5/intremap-{0,1}/` + `solo-integration/r27-5-svc-tcg-intremap{0,1}.cmd.txt`. | done (host + TCG) | `phase27 27.5:` |

| 27-rev | **Internal adversarial + fidelity review (read-only lane `p27/rev`).** Audit of the merged phase surface (`af424a3^..3317101`, 25 commits incl. 26.10a/b) against ratified P27-R4/R5/R6/R7 + DQ-27-5/27-6; architect fix `1e8d0f1` verified an ANCESTOR of the range (audited as base). **Verdict REVISE — 0 critical, 4 major, 8 minor, 3 notes.** Majors: F-1 phase-B door loop serves LOAD/STORE/NEXT with NO HELLO gate — pre-HELLO `STORE_RANGE` commits disk writes, violating the ratified 27.4 request-before-HELLO → `D3_OP_ERR` row (vblk `main.rs:1990–2106` vs phase-A gate `:1892`); F-2 IPC asm fix incomplete — `in()` on kernel-written regs / undeclared r8–r12 persists on receive-class helpers incl. NEW code (vblk 2306/2333, vfs 425, loader 1854/1879/2001/2036; pre-existing main.rs 812/1683) — the same miscompile class; F-3 `spawn_unwind` omits req/rsp/irq notif slots 275..277 → orphans + wedges respawn, and the 27.7 ledger/r27_7 pin overclaim "every post-mint spawn object" (loader.rs:1162–1183 vs mint :1584–1610); F-4 authored-line shape ⇒ `dma_evidence_leg` dest=handle+1=67 collides `child_i2d_slot` — latent under TCG (every line IsaCollision/PinAbsent); r27_6 disjointness pin omits the sync band. Killed axes: cross-domain cap leak (WRITE-only registry EP, no foreign CNode), `qi_submit_sync` concurrency+wrap (SMOKE_MANAGER serialization, IQH-derived stateless head, drain-Wait), ECAM-0xFF (→ Unbindable, journaled), stale gen-N handles, STORE bounds/torn writes, unwind double-free/interrupted-unwind, assign_device attached→attached refusal, did_width clamp. Honest notes: IRQ bind/ack leg never exercised under TCG (all 10 runs `VBLK_IRQ_ABSENT`); vfs idx 4→3 + `[:768]` fixture fix are real latent repairs; ledger carries a committed `||||||| parent of c2c284c` conflict-residue line. Evidence: `cargo check` clean both tiers; host suite **1640/0/19** + 19 doctests. Report `REVIEW-INTERNAL-PHASE27-2026-09-20.md`; sidecar `kernel/logs/solo-integration/r27-rev-internal-review.cmd.txt`. | done (read-only review; host + shipped-TCG-log audit) | p27/rev |
| 27.8 | **Review majors corrective (27-rev dispositions).** F-1 (27.8a): phase-B door loop gains the 27.4 HELLO gate — `session_open` latched on HELLO; pre-HELLO non-ERR-adjacent ops → typed `no-hello` marker + `D3_OP_ERR`, never commit (phase-A/B parity pinned in r27_8). F-2 (27.8b): IPC asm audit tree-wide — 54 asm!-syscall blocks across 14 userspace files; every kernel-written reg on delivery (rdi/rsi/rdx/r8/r9/r10/r12 RECV+REPLY_RECV, +r13/r14 CALL) now `inout(_)=>_` or declared clobber, never `in()`; r13 clobbered everywhere — fixed vblk/vfs/loader/init/registry_srv/libveridian/test-crate helpers; r27_8 grep-pin scans every block: zero `in("r8..r15")`. F-3 (27.8c): `spawn_unwind` covers the complete minted set — added req/rsp/irq notif revokes (275..277); r27_7 coverage pin renamed + needle list names all svc slots. F-4 (27.8d): `dma_evidence_leg` dest off `handle+1` — new `DOMAIN_DMA_EVIDENCE_SLOT=69` (slot_layout, additive; first free above sync pair 67/68, below svc band); r27_6 pin rewritten — disjoint vs claim window + sync pair + service/notif bands + all occupied rows, and asserts no `handle+1` arithmetic. Minors F-5..F-12 → documented deferrals to next residuals sweep (incl. F-12 pacer = load-bearing workaround for a kernel LAPIC-oneshot liveness defect — flagged for its own disposition); F-13 recorded positive; F-14 ledger conflict-marker fragment deleted; F-15 honesty record (IRQ bind/ack never exercised — all lines IsaCollision/PinAbsent). TCG: `run-r27-svc-tcg.sh` ×2 runs per posture — **intremap-0 2/2, intremap-1 2/2, all chains all_present_in_order, zero fail-pattern hits**; `reason=no-hello` gate marker + `VBLK_DMA_DOMAIN_CREATED … slot=69` exercised on every run (detail marker updated 66→69). Host **1642/0/19** (+2 r27_8 pins) + 19 doctests; cargo check green (kernel default + milestone triple; driver plain + storage-d1; shared/init/libveridian/vmm_smoke/vfs_server). Sidecar `kernel/logs/solo-integration/r27-8-review-majors.cmd.txt`; logs `kernel/logs/r27-8/intremap-{0,1}/`. | done (host + TCG) | p27/f-corrective |


## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase27: PLAN-PHASE27 draft` |
| ARCHITECT (rulings + step acceptance) | **RATIFIED** — P27-R1..R8 confirmed; step order as drafted. DQ dispositions: DQ-27-1→(a) `DOMAIN_SERVICE_*` + spec block; DQ-27-2→reuse `storage-d1`; DQ-27-3→single-word `D3_OP_ERR` + typed markers, no amendment; DQ-27-4→capability walker (honest probing, fail-closed on un-probeable) — vacuous-truth rejected; DQ-27-5→`0x3C` gated on pin≠0 + no ISA collision; join-time ECAM doability checked in-lane, else post-probe amendment point; DQ-27-6→yes, revoke-under-service stretch leg on 27.5; DQ-27-7→client read-only, write evidence at the `blk` boundary; DQ-27-8→documented deferral, no code (serial is the evidence channel; the pixel path is independent of the anchor); DQ-27-9→`vfs` is the second service, 27.6 outranks another stub |
| RE-REVIEWER | — |
