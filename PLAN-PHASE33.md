# PLAN-PHASE33 — the real-driver readiness phase: the §6.5 broker honest-unknowns retired by a join-time PCIe cap-chain walk (H+T), the e1000 pt surface made stock-driver coherent (full-extent BAR disposition, I/O-BAR verdict, curated guest-visible capabilities), every guest-observation leg recorded run-ready K-parked (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `1db55ec` (Phase-32 closure — the
32-rev SOUND 0C/0M/2m/4n verdict merged; host suite baseline
**2037/0/19** + 19 doctests).
**Track:** R0.8 Track-E — the sixth phase of
`PLAN-ROADMAP-PHASES-28-42.md`. The roadmap's own Phase-33 text is the
**LDD `blk` provider** milestone ("`vmm` claims `0000:00:03.0`
(Phase 32), Linux's stock `virtio_blk` drives it as `/dev/vda`,
`vbridge` exports it over vsock … `vfs` mounts it") written on the
premise that Phase 32 claimed virtio-blk. The merged tree claims
**e1000 `00:02.0`** instead (P32-R2/DQ-32-3), and `virtio_blk_driver`
still owns `00:03.0` in every profile. This plan therefore splits the
roadmap text into what is provable without the AMD box — the §6.5
evidence pipeline (the only thing between today's claim path and a
real attach) and a driver-coherent e1000 guest surface — and records
the K-gated remainder (guest drive + the blk-provider chain) run-ready
verbatim. The e1000's first real guest event stays the leading
observation leg (32-K1); the blk chain follows it under K.

**Why now:** Phase 32 delivered the passthrough host half —
claim→mint, `GMEM_MAP_IOMEM`, the `DEVICE_CFG` door, cfg-shadow +
BAR mirror + RAM IOAPIC + INV-PT-1 + teardown order. Two fences stand
between that mechanism and "Linux drives the device": (i) the §6.5
`IommuAssignmentInput` is built from honest-unknown literals
(`downstream_port_translates_p2p: false`, ACS/unsafe-caps/peer-group
`None` — `space.rs:4230`), so `may_be_assigned` is deterministically
`Blocked(DownstreamPortNoP2pTranslation)` on every platform — the gap
is kernel evidence-gathering, and it is fully H/T-pinnable; (ii) the
guest-visible device surface was deliberately minimal — 4 of BAR0's
32 pages declared, a fabricated declared-extent probe size, MSI/MSI-X
visible-but-inert, the I/O BAR recorded un-mirrored (DQ-32-6/8/10
residuals). A stock driver probe needs the coherence decisions. Both
fences are landable now without a guest; every leg that requires an
executing guest stays K-parked per the standing doctrine.

**What Phase 33 produces:**
1. The §6.5 evidence pipeline — a PCIe capability-chain walk (new
   kernel module per DQ-33-1) producing typed chain verdicts
   (`RootComplexIntegrated`/`TranslatedPort`/`UntranslatedPort{at}`/
   `ChainBreak{at}` + per-field evidence for ACS, unsafe caps, peer
   group), authored onto endpoint records at the join-time probe leg
   (the `collect_endpoint_*_probes` sibling, inside the
   `PHASE2_STATE` pre-publish window — INV-DD-11 preserved), consumed
   by the claim path in place of the honest-unknown literals, with a
   `P33-CHAIN`-class verdict journal.
2. The e1000 driver-coherence surface (per the DQ-33-2/3/4
   dispositions): full-extent BAR disposition for the real 128 KiB
   BAR0 (32 pages) plus the BAR1/BAR3 memory BARs the probe also
   recorded, the BAR2 I/O-port verdict, and the guest-visible
   capability policy (MSI/MSI-X excision vs pass-through — the
   fabricated-cap poison risk is a correctness question, not style).
3. The TCG pt-profile re-leg: chain verdicts journaled on real q35
   topology (both claimable endpoints are root-complex-integrated —
   the honest verdict shape for this topology), the grown claim set,
   and the attach-verdict progression recorded verbatim under both
   intremap postures — plus, iff DQ-33-5(b) rules, a vblk-claim
   profile variant where `DMA_ATTACH_DEVICE` can reach §5.1 and,
   under `intremap=1`, plausibly the first real `attach=Ok` on the
   merged tree (the covering unit's IR is armed on that posture —
   `intel_vtd.rs:1057`; vblk's sid `0x18` is far under
   `IR_TABLE_MAX_SID`).
4. The 32-rev corrective: m-32-1 (`author_bar_pages` wrap →
   `checked_add` → typed verdict) + m-32-2 (`unmap_bar` partial-
   failure wedge → surviving-suffix/residual record) + the n-32-2 /
   n-32-3 absorbs.
5. `kernel/logs/r33-k/NOTES.md` — every parked leg carried verbatim,
   32-K1..32-K5 promoted to this phase's exit-criteria set, and the
   roadmap's blk-provider chain recorded run-ready as 33-K legs; the
   n-32-1/n-32-2 conventions recorded in-file.

Rulings marked **PROPOSED** were ratified by the architect at merge — see the Sign-off block.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-5
  (INV-PT-1 VMM obligation; unmap order), R-LDD-6 (guest output
  hostile — every guest-visible fabrication is adversarial input
  surface; the cap-excision question is this rule applied to
  ourselves: the model must never offer a capability it cannot
  deliver), R-LDD-9 (H/T/K/HW; parked legs recorded pending, never
  absent), R-LDD-1 (e1000 = the passthrough fixture).
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §2 (`SYS_DEVICE_CLAIM` mints
  IoMem per declared window; singleton Interrupt; `DEVICE_DMA`
  Authority; `VirtioDevice` handle), §5/§11 (INTx-only; MSI/MSI-X
  deferred 36/39), §6.5 (the `IommuAssignmentInput` fields this phase
  makes real), §7.1 (`Npf` carries GPA+access-kind only — no data, no
  instruction decode: **an unmapped guest page cannot be served**;
  every guest-visible BAR page must be backed — real IoMem or real
  scratch — this constrains DQ-33-3), §9 (teardown order).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 60–66 (DMA block;
  `ATTACH_DEVICE` takes the device cptr in **R8**, `VirtioDevice`+READ
  required — the tagged-inert e1000 handle therefore refuses at
  handoff resolution *before* §6.5 regardless of the walk: the walk's
  attach payoff is exercised by **working-handle** claims only, or by
  a contract change this plan does not propose), rows 71/73
  ALLOCATED, 72 named-reserved parked (DQ-31-3 trigger still unmet —
  no K box), 74/75 ALLOCATED (Phase 32), 76–79 untouched.
- `kernel/src/cap/space.rs` — the claim path to modify: the §6.5
  literal site `~:4230` (the `#[cfg(all(not(test), iommu-program,
  virtio, r02b-i1-logical-topology))]` arm — live in the pt TCG build)
  reads record evidence after this phase; the `#[cfg(test)]` arm
  (`~:4528`, synthetic passing fixtures) keeps its shape for the
  policy pins; the 26.5 restrict at `:2686` (`len != 4096` →
  `ClaimError::Failed`) is the DQ-33-3 hinge.
- `kernel/src/platform/{wiring.rs,iommu_wiring.rs,device_tree.rs}` —
  `apply_dmar_inventory_with_probes` (`wiring.rs:641`) is the install
  site a chain-verdict leg joins (join → IRQ author → BAR author →
  chain verdicts → RMRR deny); `DeviceResources.mmio:
  [MmioWindow; MAX_MMIO_WINDOWS=4]` + `INVENTORY_MAX_MMIO=4`
  (`shared/src/inventory.rs:50`, static-asserted ≥ kernel bound) +
  `MAX_CLAIM_WINDOW=8` (`space.rs:929`) + pt `MAX_CLAIM_WINDOWS=4` —
  the bound chain DQ-33-3 resolves; the record gains a kernel-internal
  evidence field (no shared-contract change).
- `kernel/src/platform/broker/policy.rs:136` — `evaluate` order
  (RMRR → coverage → BDF → p2p → ACS → unsafe caps → peer group →
  Assignable): the walk's outputs must map 1:1 onto these fields —
  `RootComplexIntegrated`/translating-port verdicts feed
  `downstream_port_translates_p2p: true`, an absent-ACS integrated
  path feeds `acs.peer_forwarding_disabled: Some(true)` (vacuous — no
  forwarding mechanism exists), the endpoint's own ext-cap walk feeds
  the five `unsafe_*` bools, topology derivation feeds `peer_group`.
- `kernel/src/pci/{mod.rs,ecam.rs,topology.rs}` — the walk's raw
  material: `read_config_dump` (256 B image — covers the cap-list
  region `0x34..0xFF`; extended caps at `>0xFF` need a dword reader —
  `read_config_u32` is private today, `config_phys` already gates
  `≤0x0ffc` aligned), `PciTopology.devices[].secondary_bus/
  subordinate_bus` for bridge-parent resolution, `header_type` for
  type-1 detection, `ECAM_TEST_SHADOW` for host-fixture pinning. No
  parent/chain model exists today — the walk derives it.
- `kernel/src/iommu/{mod.rs,intel_vtd.rs,intel_ir.rs}` —
  `attach_gate_program_irte` (`mod.rs:1309`) → `program_device_irte`
  (`intel_vtd.rs:1174`): IR-off → `UnsafeToEnable`; IR-on → device-sid
  IRTE program + IEC + `attach_verdict` → `attach_and_program_device`
  (`mod.rs:1250` — Intel context write; AMD-Vi bookkeeping-only per
  F-15-2). `IR_TABLE_MAX_SID=2047`; the `s5.1-ir` sid bound names the
  *IOAPIC source* (`0xff00`), not the device attach.
- `vmm_smoke/src/pt/{mod.rs,cfgshadow.rs,barmirror.rs,ioapic.rs,
  bookkeep.rs,teardown.rs}` — the model surfaces 33.3 touches:
  `cfgshadow`'s 256 B image + cap walk (`CAP_WALK_BOUND=32`,
  `CAP_RECORD_MAX=16`, whitelist `PCI_COMMAND 0x0407`) is where
  DQ-33-4's excision lands; `barmirror`'s `derive_span`/`installed[]`
  is where DQ-33-3's extent lands; `ClaimSet{device_handle,
  windows[4], …}` is the claim-set bound that grows.
- `init/src/loader.rs` `DRIVER_DOMAINS` — the pt request
  (`{ns=0, 0x1000, GENERIC, 0x30, EXCLUSIVE, base_slot 40}` under
  `pt`); spec order resolves exclusive claims — vmm precedes
  `virtio_blk_driver` (0x1800), so a vblk pt-variant wins the record
  and the driver's request resolves `DeviceClaimed` in that profile
  only (DQ-33-5(b)).
- `kernel/logs/r32-k/NOTES.md` — the standing K-parked record this
  phase's `r33-k` extends (954 lines; 32-K1..32-K5 + runner delta +
  open items carried verbatim).
- `REVIEW-INTERNAL-PHASE32-2026-09-21.md` — m-32-1/m-32-2 corrective
  shapes + n-32-1..4 dispositions.
- `tools/run-r32-pt-tcg.sh` — the pt runner (TCG `qemu64,+svm,+npt`,
  `q35`, `intel-iommu,intremap={0,1}`, `-device e1000e,addr=2.0`,
  init `pt`); the r33 runner is a copy with the phase's marker set.
- Committed probe evidence (`kernel/logs/r32-4/intremap-0/
  r32-4-pttcg.r2.log:123`): `0000:00:02.0 bars=0xc10a0000 0xc1080000
  0x00006061 0xc10c0000 …` — BAR0 mem@0xc10a0000 (128 KiB),
  **BAR1 mem@0xc1080000** (a second memory BAR — DQ-32-10's "BAR1 is
  I/O" is wrong on the probed tree), **BAR2 I/O port 0x6060**, BAR3
  mem@0xc10c0000 (the MSI-X window BAR). `-device e1000e` = 82574L
  (`0x8086:0x10d3`) → Linux drives it with the **e1000e** driver,
  which selects `IORESOURCE_MEM` bars at probe (`pci_enable_device_
  mem`) — the I/O BAR is never enabled.
- The roadmap branch's `PLAN-PHASE33` text (Phase-33 section of
  `PLAN-ROADMAP-PHASES-28-42.md`) — adopted destination, staleness
  recorded in the carries table.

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

**This phase proposes no new ABI row.** The only conditional contract
surface is DQ-33-3's record-shape arm (an `INVENTORY_MAX_MMIO` growth
is a DDENV fixed-shape change → would need an A-33-x amendment drafted
at 33.3); the recommended arm (multi-page windows sliced at mint)
needs none — all touched bounds are kernel-internal or vmm-internal.

## Rulings

| ID | Ruling (RATIFIED — architect, `phase33 plan` ratification) |
|---|---|
| P33-R1 | Enter on the Phase-32 closure base `1db55ec` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails are bookkeeping). The K-park doctrine carries — every guest-observation leg is recorded run-ready in `kernel/logs/r33-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P33-R2 | **§6.5 evidence is read-only inventory authored at join.** The cap-chain walk runs inside the join-time probe leg (pre-`PHASE2_STATE` publication — INV-DD-11 preserved, same discipline as the 27.6/32.2 authors); its product is a verdict record stored on the endpoint's `DeviceResources` (kernel-internal, additive — no shared-contract change). The claim path consumes what the record declares; an endpoint without authored evidence keeps the honest-unknown fail-closed defaults — no silent posture change for unprobed surfaces. |
| P33-R3 | **The walk reads real config space via `pci::ecam` — never the guest shadow.** Kernel evidence and the guest-visible model read the same ECAM source but neither reads the other's view: the walk's verdicts describe the real device for the broker; the shadow's contents describe the curated device for the guest (DQ-33-4). Fabricating host-side evidence would lie to §6.5 (the P32-R9 rule applied again). |
| P33-R4 | **The guest-visible device surface is curated-honest** (R-LDD-6 self-applied): the model never advertises a capability it cannot deliver. MSI/MSI-X delivery is Phase 36/39 — a guest-visible but inert MSI-X cap is a silent wedge, not a feature. The DQ-33-4 disposition picks the excision/masking shape; the default this plan recommends is excision (the cap-list `next` links rewritten so the guest sees an INTx-only function). |
| P33-R5 | **e1000 `00:02.0` stays the pt fixture** (P32-R2 carried). A vblk-claim pt *variant* profile — vmm claims `0x1800`, `virtio_blk_driver` un-staged in that profile only — is the optional attach-progression leg per DQ-33-5; default and `pt` profiles' claim posture byte-identical otherwise. |
| P33-R6 | Lane discipline (P32-R10 shape carried): one commit per step `phase33 33.X:`; sidecar per step `kernel/logs/solo-integration/r33-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (33.1 `kernel/src/pci/` + inventory/claim surfaces; 33.2 `vmm_smoke/src/pt/` minors; 33.3 `vmm_smoke/src/pt/` model; 33.4 init/runner/logs; 33.5 docs/logs). |
| P33-R7 | The phase's exit gate is **33-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K legs pending never block close. |

## Amendments named by this plan (none consumed — conditional only)

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-33-x (conditional)** | — | Only if DQ-33-3 lands the record-shape arm: `INVENTORY_MAX_MMIO` growth is a DDENV fixed-shape change and needs an amendment drafted at 33.3 before that arm's step lands. The recommended arm (multi-page `MmioWindow` sliced into per-page IoMem caps at mint) touches no shared shape — no amendment. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | *named, not consumed* | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |
| **A-36-1 `SYS_VCPU_KICK` (row 76)** | — | Untouched. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 33.1 | **The §6.5 evidence pipeline — PCIe cap-chain walk + claim-path consumption.** New `kernel/src/pci/capchain.rs` (DQ-33-1(a) recommendation; placement ruling): derive each endpoint's upstream chain from `PciTopology` (bus-of-record → parent bridge via `secondary_bus`; bus-0/no-parent → root-complex integrated), ECAM-read the real capability sets (`read_config_dump` for `0x34..0xFF`; extended caps `>0xFF` via a bounded dword reader — `config_phys` already gates `≤0x0ffc`), produce typed `ChainVerdict` evidence: `RootComplexIntegrated` / `TranslatedPort{port_bdf}` / `UntranslatedPort{at}` / `ChainBreak{at}` plus per-field derivations (ACS cap present/enabled per downstream port on the path; the endpoint's own `PCI_EXP` devtype + ext-cap walk for SR-IOV/ARI/ATS/PRI/PASID → the five `unsafe_*` bools; same-segment same-bus function clustering → `peer_group` honesty). Author onto the record inside `apply_dmar_inventory_with_probes` (a `collect_endpoint_chain_probes` sibling + `author_endpoint_sec65`, pre-publish); claim path at `space.rs:4230` reads the record's evidence — fail-closed defaults retained for unprobed/absent records; verdict journal (`P33-CHAIN`-class) beside the IRQ/MMIO journals. Host pins `r33_1` on `ECAM_TEST_SHADOW`-seeded fixtures + authored DMAR inventories: integrated endpoint → translating verdict; bridge with ACS enabled/disabled/absent → each verdict; unsafe cap present → per-cap verdict; chain break (type-1 with no PCIe cap, bridge-invisible bus) → `ChainBreak@fn`; walk bounds honored; the claim-path input now reflects authored evidence (fixture asserting `IommuAssignmentInput` fields follow the record). | **H** (+T journal leg rides 33.4) | — |
| 33.2 | **32-rev corrective (m-32-1/m-32-2) + hygiene absorbs.** `iommu_wiring.rs:579-581`: `phys + page*0x1000` → `checked_add` → `BarUnaligned` or a new `BarRangeOverflow` typed verdict (pin near `r32_2::unaligned_memory_bar_refuses`); `barmirror.rs:267-282` `unmap_bar`: record the surviving suffix/residual or clear `installed[bar]` upfront so a retry can't wedge at page 0 (pin: partial-failure → retry converges, journal carries the residual); n-32-3 absorbs — `cap_ptr` walk gains the `≥0x40` lower bound + `read` gains the `Misaligned` gate. Pins `r33_2`. | **H** | — |
| 33.3 | **e1000 driver-coherence surface** (per DQ-33-2/3/4 dispositions). DQ-33-3 landing: full-extent BAR disposition — recommended arm lifts the 26.5 claim-time restrict for *declaration* (`len % 4096 == 0` multi-page windows; mint is `len/4096` per-page `size_bits==12` IoMem caps — map doors untouched) with `MAX_CLAIM_WINDOW` 8→36-class bump + mirror `derive_span`/`MAX_CLAIM_WINDOWS` growth; the record authors BAR0's real 128 KiB (32 pages); BAR1/BAR3 guest-visible per DQ-33-4's curated surface. DQ-33-2 landing: BAR2 I/O port deny-and-document (stays `BarIo`-recorded, un-mirrored; guest-visible dword served real from the shadow — the probe evidence says the stock e1000e driver never enables it). DQ-33-4 landing: curated cap surface — recommended arm excises MSI(`0x05`)+MSI-X(`0x11`) from the shadow's cap chain (`next`-link rewrite, `CapHidden` journal entry, BAR3 consistent with the excision), `PCI_EXP` content served real-and-read-only (the kernel walk reads ECAM directly — unaffected; P33-R3). `cfgshadow`'s `declared_len` per-BAR advertisement follows the ruling (real size + excised siblings, or declared extent — honesty recorded). The shadow build re-verifies against the real image; the drop histogram gains the excision class. Pins `r33_3`: multi-page declaration → N-cap mint on a mock door; excision walk output (guest cap chain without MSI/MSI-X, correct `next` rewiring, `PCI_EXP` intact); curated BAR program (guest writes BAR1 → drop-class; BAR0 rewrite semantics preserved); mirror span ≥4 pages. | **H** | 33.2 (diff hygiene on `barmirror.rs`), DQ rulings |
| 33.4 | **TCG pt re-leg** (`tools/run-r33-pt-tcg.sh` — the r32 runner copied with the phase's marker set; both `intremap` postures, N per convention). Markers: `P33-CHAIN` verdicts for `00:02.0`/`00:03.0` (expected `RootComplexIntegrated`-class on q35 — recorded verbatim whatever the topology yields); the grown claim set (IoMem count per the DQ-33-3 landing) in the DDENV corroborate; curated-shadow evidence (cap list as the guest will see it — MSI/MSI-X absent if excision rules); the `DMA_ATTACH_DEVICE` verdict under the evidence-fed §6.5 (e1000: still `InvalidState` at handoff resolution — upstream of §6.5, recorded verbatim; **vblk variant iff DQ-33-5(b)**: expected progression — `Blocked` → `UnsafeToEnable` under IR-off, and under IR-on the sid IRTE programs (`0x18 < 2047`) → `attach_verdict` → plausibly the first real `attach=Ok` — recorded verbatim either way, claim = the door's own verdict); teardown/re-claim chain re-pinned to the grown window set. Logs + sidecars force-added `kernel/logs/r33-4/`. | **T** | 33.1, 33.3 |
| 33.5 | **r33-k record + carries + doc-tails sweep** (the 32.7 analog — doc-only + structural H pins). (i) `kernel/logs/r33-k/NOTES.md`: every parked leg carried verbatim (r30/r31/r32 sets); 32-K1..K5 promoted into this phase's exit-criteria set (the bare-payload STATUS read, INTx E2E, attach-under-K typed verdict, UC-leaf read-back, teardown/re-claim under a live guest); **33-K1** stock-Linux `e1000e` probe under the curated model (modprobe → link up — the driver-grade leg the surface work buys); **33-K2** the roadmap blk-provider chain (vblk pt-variant claim → attach → DMA-identity → `virtio_blk` drives `/dev/vda` → `vbridge` export → D3 thread → `vfs` mount — the roadmap's literal milestone, K-gated verbatim); **33-K3** teardown/re-claim under the driver-grade model. Runner delta recorded (same r32-k block; init feature `pt` ± the vblk-variant flag). n-32-1 (IOAPIC EOI vector-match + masked-no-irr-latch) recorded as a K-leg convention; n-32-2 (straddling cfg writes partially commit uncounted) appended to `kernel/logs/r32-7/config-write-histogram.md` as the flag convention. (ii) Carries sweep — every open finding re-dispositioned. (iii) Doc tails — `RING0_ROADMAP` Phase-32 close-out row + Phase-33 direction paragraph; `HYPERVISOR_STATE` pt paragraph update (SVM rows stay "host-gated (K)" verbatim); status tails only. Pins `r33_5` (structural). | doc + **H** | 33.1–33.4 |
| 33-rev | **Internal adversarial + fidelity review** (the exit gate — P33-R7): walk verdicts vs real topology (incl. the integrated-endpoint semantics — vacuous-vs-evidenced translation honesty); claim-path consumption never fabricates (fail-closed defaults honored on unprobed records); the curated shadow vs R-LDD-6 (no undeliverable capability advertised; no real capability the guest can wedge on); bound-growth arithmetic (`MAX_CLAIM_WINDOW`/inventory/mirror consistency); the m-32-1/m-32-2 closures; K-record invocations executable-shaped; `git diff --stat` vs plan scope. | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `hypervisor-svm` where the Vm surface is
touched) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2037/0/19** at `1db55ec`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| §6.5 broker-evidence retirement (PCIe cap-chain walk / downstream-port topology) | DQ-32-5 named carry | **Decided here — 33.1** (confirmed at 33.5). The walk is the phase's kernel leg: typed verdicts authored at join, consumed by `space.rs:4230`; the honest-unknown literals become the unprobed fallback, not the product. |
| e1000 BAR0 full coverage (128 KiB > 4 windows) + I/O BAR + real BAR size in the shadow | DQ-32-6/DQ-32-10 residuals | **Decided here — 33.3** per DQ-33-2/3/4 (confirmed at 33.5); probe-verified BAR set recorded (BAR0/BAR1/BAR3 mem, BAR2 io@0x6060 — DQ-32-10's "BAR1" mislabel corrected). |
| m-32-1 (`author_bar_pages` wrap), m-32-2 (`unmap_bar` partial-failure wedge) | 32-rev | **Closed at 33.2** (corrective with pins) — confirmed closed at 33.5. |
| n-32-1 (IOAPIC EOI vector-match + masked-no-irr-latch), n-32-2 (straddling-write histogram convention), n-32-3 (cap_ptr ≥0x40 bound + Misaligned gate), n-32-4 (ioapic decode-only/u8 truncation cosmetic) | 32-rev | **Dispositioned at 33.5** — n-32-3 absorbed at 33.2; n-32-1 + n-32-2 recorded as conventions at 33.5 (K-leg convention + histogram flag commit — **executed**: `kernel/logs/r33-k/NOTES.md` K-leg conventions + `kernel/logs/r32-7/config-write-histogram.md` amendment); n-32-4 recorded no-action (cosmetic). |
| `s5.1-ir` gate (IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — names INTx *delivery* under IR-on, not device attach; no `IR_TABLE_MAX_SID` widening without an R0_6 amendment (Phase 37/HW decides). (Confirmed at 33.5.) |
| `containment_confirmed` | P26 | **Left open** — stays `false`: T cannot prove IOMMU containment → Phase 37. (Confirmed open at 33.5.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box). (Confirmed parked at 33.5.) |
| A-36-1 row 76 + rows 77–79 | allocation table | **Untouched.** (Confirmed at 33.5 — A-33-x stayed conditional and unconsumed; no new ABI row this phase.) |
| MSI/MSI-X delivery from real hardware; `SharedFrame`; in-process models; `SYS_VCPU_KICK`; async channel | R0_8 §7.1–7.3/§11 | **Phase 36/39** — unchanged; DQ-33-4's excision (if ruled) records the guest-visible absence — never a delivery claim. (Confirmed at 33.5 — DQ-33-4(a) ruled and landed at 33.3: MSI/MSI-X spliced from the guest cap chain, `CapHidden` journaled, `DropClass::Excised` recorded.) |
| The roadmap's Phase-33 blk-provider milestone (vbridge export, D3↔vsock thread, BLK-CONF-both-providers, manifest swap, latency) | roadmap 33.1–33.6 | **K-parked run-ready — 33-K2** verbatim; the roadmap premise "vmm claims `00:03.0` (Phase 32)" was stale (merged tree claims e1000 `00:02.0`; `virtio_blk_driver` owns vblk in every profile — the vblk pt-variant is DQ-33-5(b)). 33.5's CRIT-DECAY doc portion is landable doc work — the sweep may absorb it. `vbridge` daemon + `tools/linux-guest/` recipe stay carried per DQ-31-8 (trigger unmet — still no K box). (Recorded run-ready at 33.5 — `kernel/logs/r33-k/NOTES.md` 33-K2; the CRIT-DECAY doc portion is absorbed via this sweep's doc tails.) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9 (architect-owned AD-3 queue); 31.2/31.3 observed-behaviour pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open** — carried unchanged; n-31-6 stays pre-existing/adjacent-surface. (Confirmed at 33.5 — F-15's substance is 32-K2's end-to-end leg, promoted into the exit-criteria set in `kernel/logs/r33-k/NOTES.md`.) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K substrate / user-owned. (Confirmed at 33.5.) |
| F-22-12; F-22-1; G-19-1; G-19-2b | P22/P19 | **Left open** — roadmap 39/35/37–41 as before. (Confirmed at 33.5.) |
| 32-rev verdict + review doc | `REVIEW-INTERNAL-PHASE32-2026-09-21.md` | **Recorded** — SOUND 0C/0M/2m/4n; minors/notes dispositioned above. (Confirmed at 33.5 — conventions recorded in `kernel/logs/r33-k/NOTES.md` + `kernel/logs/r32-7/config-write-histogram.md`.) |
| Boot-attachment re-point refusal — `re-point 00:03.0 2→3 refused (not quiesced)` (PHASE4's boot-transport provision holds `00:03.0` in kernel DMA domain 2; no claim-side detach/quiesce protocol exists for the boot attachment) | 33.4b TCG evidence (`kernel/logs/r33-4b/ir1/` ×3) | **Carry named — Phase 34.** Recorded verbatim as the attach-under-K prerequisite in `kernel/logs/r33-k/NOTES.md`; no attach (TCG or K) can return `attach=Ok` until the boot-attachment quiesce/detach leg lands. |

## Design questions (provisional — flagged for architect disposition)

- **DQ-33-1 Walk location + scope.** (a) `kernel/src/pci/capchain.rs` —
  new module beside `ecam.rs`/`topology.rs`: config-space traversal is
  a pci/ concern; `platform/` keeps policy semantics — **recommended**;
  (b) `kernel/src/platform/` — co-locates with the inventory it feeds.
  Scope (either placement): read-only probe + typed verdict record
  stored on the record's `DeviceResources` — additive kernel-internal
  field, no shared-contract change; **no** mutable post-publish state
  (INV-DD-11). Verdict enum: `RootComplexIntegrated` /
  `TranslatedPort{port}` / `UntranslatedPort{at}` / `ChainBreak{at}` +
  per-field evidence flags.
- **DQ-33-2 The e1000 I/O BAR (BAR2, port 0x6060 — the probe-corrected
  label).** The fixture is `-device e1000e` (82574L) → the stock Linux
  driver is **e1000e**, which selects memory BARs only
  (`pci_enable_device_mem` / `pci_select_bars(IORESOURCE_MEM)`) — the
  I/O BAR is never enabled. **Recommend deny-and-document**: `BarIo`
  verdict + un-mirrored + the shadow serves the real dword read-only;
  a guest write is a histogrammed drop. The IO_INTERCEPTS arm is
  rejected as fabricated behaviour — an `Io` exit lets the vmm
  *observe* port traffic but it has no door to perform the real port
  access; emulating the 82574's indirect-register window without the
  device is a fictional device, not passthrough. A `SYS_PORT_IO`-class
  door is a Phase-36+ amendment question if a future device needs it.
- **DQ-33-3 Full-extent claim.** e1000e presents ~208 KiB of memory
  BARs (BAR0 128 KiB / BAR1 / BAR3). §7.1 forces a hard rule: every
  guest-visible BAR page must be *mapped* — `Npf` cannot serve data.
  Arms: **(a) multi-page `MmioWindow` sliced at mint — recommended**:
  lift the 26.5 `len != 4096` restrict to `len % 4096 == 0` for
  declaration (a 128 KiB window mints 32 per-page `size_bits==12`
  IoMem caps — map doors untouched); `MAX_CLAIM_WINDOW` 8→36-class
  bump + mirror bounds grow (kernel/vmm-internal only — no DDENV
  shape change, no amendment); paired with the DQ-33-4 curated BAR
  set so the total stays ≤40 slots; **(b) per-page windows +
  `INVENTORY_MAX_MMIO` 4→32+** — DDENV fixed-shape change → needs an
  A-33-x amendment + wider cascade; **(c) prefix-real + scratch-tail
  hybrid** — claim ≤4 real pages, map a zeroed guest-RAM frame at
  tail GPAs; cheapest but leaves an honesty split (tail registers
  silently no-op — fine only if the excised BARs/registers are
  provably dead for the stock driver). If (b) or (a) is ruled for
  all memory BARs, the claim-slot/mirror bounds must cover 52 pages;
  the recommended pairing is (a) for BAR0 + guest-excised BAR1/BAR3.
- **DQ-33-4 Guest-visible capability + BAR policy.** The shadow today
  serves the real cap chain verbatim — including MSI/MSI-X, which the
  model cannot deliver (Phase 36/39): a guest enabling MSI-X and
  never receiving an interrupt is a silent wedge (R-LDD-6 applied to
  ourselves). Arms: **(a) curated excision — recommended**: the
  cap-walk rewrites `next` links to hide MSI(`0x05`)+MSI-X(`0x11`)
  (journal `CapHidden`; BAR3 — the MSI-X window BAR — excised or
  inert-shadowed consistently; BAR1 the same per the DQ-33-3 ruling);
  `PCI_EXP` stays real-and-read-only (the driver consults it for
  device discovery — fabricating it is the poison risk the parent
  flagged); the guest sees a clean INTx-only function the model fully
  serves; **(b) pass-through-with-mask** — status quo, rejected for
  the wedge; **(c) full MSI-X emulation** — Phase-36 scope, not this
  phase. The kernel-side walk (33.1) always reads real ECAM space —
  excision is guest-facing only (P33-R3).
- **DQ-33-5 Claim scope + sequencing.** e1000's tagged-inert handle
  refuses at `with_entry` *before* §6.5 — the walk can never make
  e1000 attach under the current contract (row 64 requires a
  `VirtioDevice` handle). Arms: **(a) e1000-only — base posture**:
  the walk's T evidence is the verdict journal on real topology +
  the honest progression record; working-handle §6.5 consumption is
  H-pinned on fixtures; **(b) + optional vblk-claim pt variant** —
  recommended alongside (a): a second init feature arms a vmm request
  for `0x1800` and un-stages `virtio_blk_driver` in that profile only
  (its request resolves `DeviceClaimed` — recorded verbatim; blk
  evidence absent in that profile only); under TCG the claim path
  then genuinely exercises §6.5→§5.1 — `UnsafeToEnable` under IR-off,
  and plausibly the first real `attach=Ok` under IR-on. Cost: an
  init-table composition change + a profile where blk is absent —
  architect's call; **(c) defer attach entirely** to Phase 34/37 —
  rejects the phase's headline evidence. Sequencing inside the phase:
  the walk (33.1) precedes the model work because the K legs and the
  (b) T leg both consume its verdicts; the corrective (33.2) precedes
  `barmirror` edits for diff hygiene. Nothing else in the phase gates
  on K (VMRUN semantics is not on the 33.1/33.3 critical path — the
  K legs' runnability is unaffected by execution order).

## Out of scope

Any guest instruction executing (all guest-observation legs K-parked,
run-ready — P33-R1); the blk-provider milestone itself (33-K2
recorded — K-gated); `vbridge` + `tools/linux-guest/` (DQ-31-8
carry); MSI/MSI-X delivery (36/39 — only the guest-visible
*excision* is in scope); IOMMU containment (37); a ring-3 port-I/O
door (no amendment proposed); Intel/VMX (41); SR-IOV/ARI multi-
function *claims* (the walk only records their presence as unsafe-cap
verdicts); hot-unplug; a `vmm/` crate (DQ-31-2 doctrine); new ABI
rows; `cargo fmt --all`; `docs/ring0/` normative text (status tails
excepted); ledger rows in PLAN-PHASE32 (closed).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 33-plan | **Plan draft — the K-gated reconciliation of the roadmap's real-driver phase.** Read order executed: the roadmap branch's Phase-33 text (LDD blk-provider milestone — premise "vmm claims `00:03.0`" stale), PLAN-PHASE32 in full + REVIEW-INTERNAL-PHASE32 (SOUND; m-32-1/m-32-2 + n-32-1..4 dispositioned), `r32-k/NOTES.md`, R0_8 §2/§5/§6.5/§7.1/§9 + R0_E1 rows 60–79, ARCH-DECISION-3 (R-LDD-1/5/6/9), `space.rs` claim path (the `with_entry`→§6.5→§5.1 ordering + honest-unknown literals at `:4230` + the 26.5 restrict), `broker/policy.rs`, `iommu/{mod,intel_vtd}.rs` (IR arm → `mark_enabled`; the IRTE path), `pci/{mod,ecam,topology,device}.rs` (no chain model exists), `platform/{wiring,iommu_wiring,device_tree}.rs` (probe-author pattern + bound chain), `vmm_smoke/src/pt/*` (all six modules), `init/loader.rs` specs (spec-order claim resolution), `shared/src/{syscall_abi,inventory}.rs`, `tools/run-r32-pt-tcg.sh`, the committed r32-4 probe log. Merged-tree findings the roadmap misses: (i) e1000 on q35 is a **root-complex-integrated endpoint** (pcie.0, no downstream port — the walk must emit an integrated/vacuous-translation verdict, not a port walk); (ii) e1000 attach refuses at `with_entry` before §6.5 — the walk's attach payoff needs a working-handle claim (DQ-33-5(b)); (iii) under TCG `intremap=1` IR actually arms (`intel_vtd.rs:1057`) — a working-handle attach can plausibly succeed, the strongest T leg available; (iv) the I/O BAR is **BAR2**@0x6060 (BAR1/BAR3 are memory — DQ-32-10's label wrong); QEMU's e1000e(82574L) is driven by `e1000e` — `IORESOURCE_MEM` only, I/O BAR never enabled; (v) §7.1 `Npf` carries no data — every guest-visible BAR page must be mapped (constrains DQ-33-3); (vi) `INVENTORY_MAX_MMIO=4` is a shared-contract fixed shape — a per-page bound bump is an amendment, a multi-page-window arm is not. Six steps + review row; rulings P33-R1..R7 PROPOSED; DQs DQ-33-1..5 flagged; carries re-dispositioned. No implementation rows. | done (doc) | `phase33 plan:` |
| 33.2 | **32-rev corrective (m-32-1/m-32-2) + n-32-3 absorbs.** `iommu_wiring::author_bar_pages`: the per-page slice address is `checked_add`-chained into `MmioWindow::new` — a top-of-u64 BAR base (`≥ ~0xFFFF_FFFF_FFFF_D000`) journals the authored prefix then the new `EndpointMmioVerdict::BarRangeOverflow{bar, phys}` terminal (the honest class — the base is aligned, the RANGE overflows) instead of wrapping to a low phys. `barmirror::unmap_bar`: `Installed` gains the surviving-suffix `pages` count — a door refusal means the leaf is already absent, so the BAR keeps residual `p+1..` installed and journaled (`installed_leaves`, `Overlap` honor the shrunken run); a retry converges instead of wedging on freed leaves. `cfgshadow`: cap walk enforces `CAP_MIN_OFF (0x40)` (header-pointing chains truncate); `read` gains the write path's `Misaligned` gate. n-32-4 confirmed no-action (cosmetic, disclosed). Pins `r33_2` (6 tests) + mod decl union-merge. Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2043/0/19** (+6) + 19 doctests. | done | `phase33 33.2:` |
| 33.1 | **The §6.5 evidence pipeline — PCIe cap-chain walk + claim-path consumption.** New `kernel/src/pci/capchain.rs` (DQ-33-1(a)): `probe_endpoint` derives the upstream chain from `PciTopology` (parent = same-segment device with `secondary_bus` covering the current bus — bus-0/covering-entry `start_bus` with no parent → `RootComplexIntegrated`; bridge-invisible bus → `ChainBreak{at}`), ECAM-reads real capability sets — `read_config_dump` for the `0x34..0xFF` standard list + the new bounded `pci::ecam::read_config_dword` for extended caps `>0xFF` (`config_phys` gates ≤0x0ffc aligned; 64-hop bound + visited-set, malformed→UNKNOWN never fabricated-absent) — and emits typed `ChainVerdict` evidence: root port → `TranslatedPort` (vacuous); switch DSP arbitrated on ACS cap+ctrl → `TranslatedPort`/`UntranslatedPort{at}`; endpoint devtype + SR-IOV/ARI/ATS/PRI/PASID ctrl words → the five `unsafe_*` Option<bool>s; multifunction siblings → `peer_group`. Authored onto `DeviceResources.sec65` at join via `author_endpoint_sec65` — a sibling call inside the same pre-publish `install_from_madt` block (the pinned `apply_dmar_inventory_with_probes` call shape untouched; endpoint BDF set extracted to `dmar_endpoint_bdfs`) — journalling `Authored`/`AlreadyDeclared`/`Unprobed`/`Conflict`/`RecordAbsent` into the new `ENDPOINT_SEC65_VERDICTS` + `P33-CHAIN` serial markers. Claim path (`space.rs` not(test) iommu-program arm) consumes `Sec65Assignment` from the record — `FAIL_CLOSED` for unprobed/absent records keeps the exact honest-unknown posture (no silent change); the cfg(test) arm keeps synthetic fixtures. Host pins `r33_1` ×31: every verdict class, ACS arbitration, unsafe-cap presence/absence/malformed→UNKNOWN, peer-group clustering, authoring idempotence/conflict/unprobed, claim-input-follows-record ×5, source pins ×5. Suite **2068/0/19** (+19 doctests); cargo check both tiers green. Caveat for 33.4: `mod pci` is `cfg(feature="pci")` — capchain only compiles under the feature tier; the collector enumerates its own `PciTopology` (pre-`pci::probe` ordering — double enumeration is by design, read-only). | done (H; journal leg rides 33.4) | `phase33 33.1:` |
| 33.3 | **The e1000 driver-coherence surface** (DQ-33-2 deny-and-document + DQ-33-3(a) per-page mint + DQ-33-4(a) curated excision + P33-R4). `cap/space.rs`: restrict lifted to `len % 4096 == 0`, plan mints `len/4096` per-page `size_bits==12` IoMem caps; bounds grown to the real program — `MAX_CLAIM_IOMEM_PAGES=72`, `MAX_CLAIM_WINDOW=76`, `MAX_DEVICE_BINDINGS=128`, `pt::MAX_CLAIM_WINDOWS=72` (`ClaimedWindow` is per-page); `INVENTORY_MAX_MMIO=4` unchanged (one window per BAR at real extent — no amendment). Real extents: main.rs collect leg arms all-ones → reads masks → restores; `EndpointBarProbe.masks`; `bar_extent` decode → `BarUnsized` on zero mask; `author_bar_window` atomic at the whole extent (BarRangeOverflow names the base). `ddenv::device_window_len`/`corroborate` take the slice / step by pages. `cfgshadow`: cap-chain splice hides MSI(0x05)+MSI-X(0x11) (`hidden_caps` = CapHidden journal, `excised_dwords` mask), curated mem BARs (declared_len==0) zeroed+excised, I/O BAR dword read-only drop, `DropClass::Excised` = 8 classes; `MsixShadowed` verdict superseded. `barmirror::derive_span` binds `declared_len/4096` pages (32-page BAR0 span); `pt_leg` expands DDENV per-page + `PT_CURATED_BARS=(1<<1)|(1<<3)` + hidden-cap print. **Contradiction flagged:** plan's "36-class"/"≤40 slots" assumed BAR0-only — the real record is 68 pages (32+32+4); the e1000 claim window is now `40..110`, inside which the pt spec's doorbell/leg slots 48–55 sit — init spec relocation is a 33.4 precondition (loader.rs comments at ~:1086/:1095/:2285 also stale). Pins `r33_3` (7 tests) + fixture updates r24_3/r24_6a/r24_8a/r26_5/r27_6/r32_2/r32_3/r33_2. Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2055/0/19** (+12). | done | `phase33 33.3:` |
| 33.4 | **The TCG pt re-leg on the grown claim window** (33.3 precondition + DQ-33-5(b) vblk variant). `init/loader.rs`: VMM_SYNC doorbells relocated 48/49 → 112/113; vmm spec leg slots → DmaDomain@115, frames 116/117, IOAPIC 118, scratch 119 (disjoint from claim window 40..110 and every spec band); pt choreo finds the e1000 request by `r.record_id == 0x1000` (`requests.last()` was the vblk request under ptvblk — latent wrong-anchor bug); stale comments rewritten. `ptvblk = ["pt"]` feature arms the third request — `DomainDeviceRequest{0x1800, base_slot:120}` — and stages `virtio_blk_driver` (its claim resolves `DEVICE_CLAIMED` verbatim; blk evidence absent in that profile only). `pt_leg`: relocated consts + `PT_VBLK`, ddenv prints the 0x1800 corroborate first, dma_phase tail runs raw attach/detach on vblk and records verdicts verbatim; `ClaimSet.inventory_mmio` bounds `cfg_phase`'s consecutive-run extent (BAR3 is phys-contiguous with BAR0 — the naive run advertised 36 pages → `OutsideAperture`; bound → 32 leaves). Runner `tools/run-r33-pt-tcg.sh`, N=3 × intremap{0,1} × {pt,ptvblk} — all marker chains OK. TCG verdicts verbatim: P33-CHAIN `00:02.0`/`00:03.0` → `RootComplexIntegrated`; e1000 attach `VirtioDevice entry not found` rc=0xfffffffffffffff8 both postures; **vblk intremap=0**: `interrupt remapping is a precondition for device assignment and the covering unit refused the device's IRTE` rc=0xfffffffffffffff9; **vblk intremap=1**: `device attachment issuance refused by broker` rc=0xfffffffffffffff8 — the first real `attach=Ok` did NOT materialize (issuance gate refuses upstream of IRTE); shadow `hidden=2 excised@0x0xd0 excised@0x0xa0`, mirror `leaves=32`, teardown order byte-identical, re-claim gen=3/gen=4. Pins `r33_4` (5). Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2091/0/19** (+36). | done | `phase33 33.4:` |
| 33.4b | **The claim→broker-issuance gap — diagnosed + bridged (disposition b).** Diag run (ptvblk, intremap=1) with the new `P33-ATTACH` refusal-site marker names the class verbatim: `err=InvalidStateTransition lifecycle=Some(Unprovisioned)` — `find_index` succeeds, `may_be_assigned` passes Unprovisioned, and issuance fails closed because `device_claim` never provisions PHASE2_BROKER (the only in-tree `provision_device` caller is the boot selftest's private §5.2 broker). Bridge in `issue_dma_attachment`: `Unprovisioned`/`Revoked` admit iff a LIVE claim covers the device AND the presenting domain's `claim_binding` names a claim held by the SAME owner root at its recorded generation — the claim-minted `Authority(DeviceDma)` verified as the domain binding; `Failed` stays terminal; the `Provisioned/Bound/Active` arm, §6.6 single-issuance, F-10 presented-token and scoped clear are byte-identical (option (a) is dead — `deliver_dma_domain` sets `issued_dma`, which `may_be_assigned` refuses upstream). TCG ptvblk intremap=1 N=3 (`kernel/logs/r33-4b/ir1/`, all marker chains OK): issuance now SUCCEEDS (`authorized guest-candidate domain id=3`, no P33-ATTACH) — the refusal moved one honest gate deeper: `re-point 00:03.0 2→3 refused (not quiesced)` (PHASE4's boot-transport provision already holds the device in kernel DMA domain 2; a quiesce/detach protocol for the boot attachment is Phase 34 scope, recorded verbatim, `attach` still rc=0xfffffffffffffff8). e1000 tagged-inert refusal unchanged at `with_entry`. pt sanity: `marker_chains=OK` (first attempt flaked on a serial-print interleave of the ddenv corroborate line — kept at `pt-ir1-interleaved/`). Pins `r33_4b` (10). Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2101/0/19** (+10) + 19 doctests. | done | `phase33 33.4b:` |
| 33.5 | **r33-k record + carries + doc-tails sweep** (the 32.7 analog — doc-only + structural H pins). `kernel/logs/r33-k/NOTES.md` written: r30/r31/r32 parked sets carried verbatim with per-leg 33.5 deltas (grown claim window 40..110, curated shadow `hidden=2`, 32-leaf mirror, `ptvblk` runner delta — virtio-blk-pci@3.0 + staged `virtio_blk_driver.elf` + base_slot 120, `gen=4` re-claim); **32-K1..K5 promoted** into the phase's exit-criteria set verbatim; **33-K1..K3** recorded run-ready (stock `e1000e` probe under the curated model; the literal blk-provider chain verbatim bound by the prerequisite; teardown/re-claim under the driver-grade model). The honest frontier recorded verbatim as the **attach-under-K prerequisite**: `re-point 00:03.0 2→3 refused (not quiesced)` → `VT-d unit failed its enable guards` — PHASE4's boot-transport provision holds `00:03.0` in kernel DMA domain 2; boot-attachment quiesce/detach = Phase-34 scope, no `attach=Ok` before it. n-32-1 recorded as K-leg convention; n-32-2 appended to `kernel/logs/r32-7/config-write-histogram.md` (flag convention + 8th `Excised` class). Carries sweep: all 14 rows re-dispositioned + 1 new carry (boot-attachment re-point refusal → Phase 34). Doc tails: `RING0_ROADMAP` Phase-32 close-out + Phase-33 direction; `HYPERVISOR_STATE` Phase-33 note; `ARCH-DECISION-3` R-LDD-6 status tail. Pins `r33_5` (structural) + mod decl union-merge. Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2109/0/19** (corrected — the row recorded the count before r33_5's own pins landed; sidecar r33-5 records the true 2109) + 19 doctests. | done (doc + H) | `phase33 33.5:` |
| 33-rev | **Internal adversarial + fidelity review (P33-R7 exit gate; 32-rev precedent, review-only).** `REVIEW-INTERNAL-PHASE33-2026-09-21.md` — verdict **SOUND** (0C/0M/2m/4n). All ten axes walked: every spot-checked marker exists verbatim in the committed r33-4/r33-4v/r33-4b raw logs under both intremap postures × both `pt`/`ptvblk` profiles (N=3 each — `P33-CHAIN` RootComplexIntegrated ×7 BDFs, DDENV `dev=0x1000 gen=2 mmio=68` per-page 40..107 + `irq@108 dma@109 handle@110`, `hidden=2 excised@0xd0/0xa0`, `leaves=32`, attach progression verbatim `VirtioDevice entry not found` → `…IRTE precondition` rc=…f9 → issuance-bridged → `re-point 00:03.0 2→3 refused (not quiesced)` — never `attach=Ok`; `marker_chains=present_in_order` ×11; teardown line md5-identical across all runs; `gen=3`/`gen=4` re-claim). Walk correctness verified (1:1 verdict→input map, FAIL_CLOSED literal + pin, bounded hops, peer-group multifunction-only); claim lift (`len%4096`, per-page mint, preflights); curated shadow (chain rewire + `CapHidden` + Excised counting + unassigned-zero BARs); relocation disjointness pinned; bridge admission edges all pinned; diff inside lanes; r33-k record executable-shaped with the attach-under-K prerequisite verbatim. Findings: **m-33-1** `device_claim` plan tail `let _ =` pushes silently drop Interrupt/DeviceDma/DeviceHandle on 74–76-page records (truncated install set vs the all-or-nothing contract; the named 72-page bound unenforced); **m-33-2** `walk_upstream` transits devtype-7 PCIe→PCI bridges — a conventional endpoint inherits `TranslatedPort`/`p2p=Some(true)` while same-conventional-bus P2P bypasses the IOMMU and `unsafe=ALL_INACTIVE`+`peer_group=None` leave it assignable (unreachable on q35); **n-33-1** this row's sibling 33.5 records suite 2101 but HEAD measures 2109 (+8 = r33_5's own pins; sidecar correct); **n-33-2** `Revoked` bridge arm unpinned + "byte-identical" teardown phrasing (identical across the 11 33.x runs, not to r32-6's literal); **n-33-3** BAR mask-probe arms all-ones without explicit `COMMAND.MSE/BME` mask (transient, pre-decode) + u32-saturated journal labels; **n-33-4** `pt_leg` inventory lookup `unwrap_or(u32::MAX)` fails open on a stale/foreign DDENV record. Minors carry to Phase 34. Suite **2109/0/19** (+19 doctests) unchanged — doc-only. Sidecar `r33-rev`. | done (doc) | `phase33 33-rev:` |
| 33.6 | **The 33-rev corrective** (SOUND, 2m+4n — the 31.10/27.8 analog: close the minors, pin the notes). **m-33-1** `cap/space.rs`: `MAX_CLAIM_IOMEM_PAGES` enforced on the WHOLE IoMem set (`mmio_pages` accumulates across windows → `ClaimError::Failed` before any page lands), and every tail push — IoMem pages, Interrupt, DeviceDma, DeviceHandle, plus the namespace-2 authority push — propagates `?` instead of `let _ =`; over-bound refuses typed with nothing minted/journaled, at-72 mints the full 73-cap tail. **m-33-2** `pci/capchain.rs`: `walk_upstream` returns a third slot `conventional_bus` set when the FIRST-hop parent is devtype-7 — `probe_endpoint` authors it as the §6.5 `peer_group` key `seg<<16|bus<<8|0xFF` (bus-wide domain preferred over multifunction; impossible device field avoids collision); `TranslatedPort` still reserved for genuinely-PCIe terminators (root port / switch DSP), devtype-8 transit unmarked, deeper devtype-7 marks nothing. §6.5 then enforces co-assign-or-`Blocked(PeerGroupNotCoAssigned)`. Unreachable on q35 — ECAM-shadow pins only. **n-33-2** pinned: Revoked+stale-gen → `InvalidStateTransition`; revoked-then-reclaimed admits only at the live gen. **n-33-3** `main.rs::collect_endpoint_bar_probes` reordered: read COMMAND+STATUS dword → mask MSE\|BME → arm all-ones → read masks → restore BARs → restore the full dword; command-read/mask-write failure skips the arm (BarUnsized, honest); `BarWindow.pages` saturation documented as journal-label-only. **n-33-4** `pt_leg.rs`: inventory lookup fail-closed — miss journals `inventory miss base=0x…` and skips the advertisement (no `u32::MAX` sentinel). **n-33-1**: the 33.5 row's count corrected 2101 → 2109 `(corrected)`. Pins `r33_6` (12) + mod decl union-merge. Gates: `cargo check` x86_64-unknown-none + milestone triple + host suite **2121/0/19** (+12) + 19 doctests. | done | `phase33 33.6:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase33: PLAN-PHASE33 draft` |
| ARCHITECT (rulings P33-R1..R7, conditional A-33-x, DQ-33-1..5 dispositions) | **P33-R1..R7 RATIFIED.** DQ dispositions: **DQ-33-1 (a)** — `kernel/src/pci/capchain.rs`, read-only probe + typed verdict on `DeviceResources` (config traversal is a pci/ concern; `platform/` keeps policy); **DQ-33-2 deny-and-document** — BAR2 I/O stays `BarIo`-recorded un-mirrored, real dword served read-only, guest writes histogrammed (verified: `e1000e` selects IORESOURCE_MEM only; the IO_INTERCEPTS arm is rejected — an `Io` exit without a door to the real port is a fictional device); **DQ-33-3 (a)** — multi-page `MmioWindow` sliced at mint: lift the 26.5 restrict to `len % 4096 == 0` at *declaration*, mint `len/4096` per-page `size_bits==12` IoMem caps, `MAX_CLAIM_WINDOW` 8→36-class, mirror bounds grow; BAR0 real 128 KiB authored; **no A-33-x amendment consumed** — INVENTORY_MAX_MMIO unchanged (one 128 KiB window, not 32); **DQ-33-4 (a) curated excision** — MSI(`0x05`)+MSI-X(`0x11`) excised from the shadow's cap chain via `next`-link rewrite + `CapHidden` journal; BAR1/BAR3 shadowed unassigned (all-zero — unimplemented BAR reads 0, not fabricated extent); `PCI_EXP` served real-and-read-only (the kernel walk reads ECAM directly — unaffected, P33-R3); **DQ-33-5 (a)+(b)** — e1000 stays the default pt fixture AND the vblk-claim pt *variant* profile lands: vmm requests `0x1800`, `virtio_blk_driver` un-staged in that profile only (its request resolves `DeviceClaimed`, recorded verbatim); under `intremap=1` the sid `0x18 < 2047` IRTE can program → target the first real `attach=Ok` on the merged tree; the door's own verdict is the claim, whatever it returns. Conditional A-33-x not consumed. |
| RE-REVIEWER | — |
