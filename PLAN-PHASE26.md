# PLAN-PHASE26 — first production driver domain under the claim model (R0.8 Track-E continuation)

**Base:** `hoplite/parion-f1e092d0` @ `f1bf987` (post-merge of the
full 25.13 corrective wave: 25.13a encodings, 25.13b attach/quarantine
control-surface, 25.13c DMAR-join minors).
**Track:** R0.8 → Track-E — Ring-3 services build-out on the driver-domain
claim model (RING0_ROADMAP: R0.7/R0.8 are the last Ring-0 surface
contracts before the R0.12 ABI-freeze gate).

**Why now:** Phase 24 delivered the claim machinery + DDENV + Authority
caps + TCG evidence on a *declared platform test device* (tcg_driver,
ns=1 id=0); Phase 25 delivered VT-d programming + the broker-provisioned
virtio-blk handoff under the emulated IOMMU (25.11). The two surfaces
have never been joined: a claim on a real PCI device mints an Authority
cap + a *decorative* `VirtioDevice` handle that cannot drive any
`SYS_VIRTIO_*` verb (adversarial F-9 note). The milestone — a production
driver domain claiming its device through DDENV and doing end-to-end
block I/O under TCG — is exactly the join.

**What Phase 26 produces:** `virtio_blk_driver` spawned via
`spawn_driver_domain` (not the legacy `spawn_virtio_driver`/`SYS_VIRTIO_BIND`
path), claiming the DMAR-joined PCI record for the emulated virtio-blk
(`0000:00:03.0`, namespace 0), receiving a *working* claim-bound
`VirtioDevice` handle + `Authority(DEVICE_DMA)`, corroborating its DDENV
block through both delivery doors, and completing a block read/write
round-trip through the emulated device under translated DMA.

Rulings marked *(provisional — architect owns)* are this plan's best
read of the contract + audit; they need architect confirmation before
implementation steps start.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — the contract: §2 claim op/window,
  §3.1 DDENV schema + §3.2 inventory publication, §4 lifecycle, §5 IRQ
  singleton rule (MSI sources deliver no cap), §6 authority model,
  §8 INV-DD-1..14, §10 evidence classes, §11 deferrals.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 40–48 (`SYS_VIRTIO_*`),
  47 claim-equivalence, 60 (`DMA_DOMAIN_CREATE` ← `Authority(DEVICE_DMA|
  VM_HOSTING)`), 70 (`SYS_DEVICE_CLAIM`), §4 CapType table, §5 boot slots.
- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §5.1 IR precondition, §5.2 G3
  documented bypass, §6.1–6.6 assignment predicates.
- `REVIEW-EXTERNAL-PHASE24-{ADVERSARIAL,FIDELITY}-2026-09-19.md` and
  `REVIEW-INTERNAL-PHASE25-2026-09-19.md` — residuals this phase picks up
  (per-step in the Carries table).
- `PLAN-PHASE24.md` / `PLAN-PHASE25.md` — format + lane discipline.

## Rulings

| ID | Ruling (provisional unless ratified) |
|---|---|
| P26-R1 | The contract is normative. No `docs/ring0/` text is rewritten by implementation lanes; divergences are flagged to the architect (R-24-6 carried). |
| P26-R2 | One commit per step, sidecar per step (`kernel/logs/solo-integration/r26-*-*.cmd.txt`), ledger rows here only — no rows in PLAN-PHASE24/25. No `cargo fmt --all` (R-24-5 carried). |
| P26-R3 | No hardware claims. TCG evidence proves the emulated path only (§10). QEMU's DMAR scopes the emulated virtio-blk — that is the authoring source for the claim target, not real enumeration. |
| P26-R4 | **Ratified.** The claim↔handoff join is opt-in by provenance: a PCI claim target with a registered `VIRTIO_DEVICES` entry mints the working handle (`object_ref` = table index, claim-bound); a PCI target without an entry keeps today's tagged-inert encoding. |
| P26-R5 | **Ratified.** The claim-minted working handle consumes the `handed_off` latch (claim exclusivity makes a subsequent `SYS_VIRTIO_BIND` on the same BDF fail closed — symmetric with the existing `claim_state` check). DQ-26-2 resolved: the latch is **released on claim teardown** — gen-N's handle dies by construction, gen-N+1 must mint cleanly. |
| P26-R6 | **Ratified.** The milestone run profile is the union `r02b-i1-logical-topology,pci-program,iommu-program-confirm` — the first run to compose the R0.8 inventory path with the R0.7 programming path. Composition must be verified (by `cargo check` under the triple) before lane work fans out. |
| P26-R7 | **Ratified.** The PCI endpoint record's `PciMsi` source stays an MSI source: per §5 it delivers no Interrupt cap, and the DDENV entry publishes `non_isa_irq_count=1`. DQ-26-1 resolved: **no fabricated ISA line** this phase — INTx→GSI discovery (cfg 0x3C/0x3D + _PRT) is deferred; IRQ evidence stays on tcg_driver's declared ISA line. |
| P26-R8 | **Ratified.** When a `DRIVER_DOMAINS` spec claims the same ELF that `find_file("virtio_blk_driver.elf")` feeds to the legacy spawn, the domain spec wins and the legacy `SYS_VIRTIO_BIND` spawn is suppressed for it (DQ-26-7 resolved: suppress, don't remove — other profiles stage the ELF without a spec). |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 26.1 | **Claim↔handoff join (kernel).** In `device_claim`'s plan builder (`cap/space.rs`): PCI target whose BDF matches an active `VIRTIO_DEVICES` entry → `ClaimSlot::DeviceHandle` mints `object_ref = index` (working handle) bound to `(DeviceId, gen)`; `mark_handed_off` on install; absent/mismatched entry keeps `packed_target\|CLAIM_HANDLE_TAG`. New `handoff::entry_index_for_bdf` accessor. Host pins: join mint + `SYS_VIRTIO_GET_STATUS` via claimed handle; VIRTIO_BIND-after-claim denied; claim-after-bind denied; revoke sweeps the working handle; absent-entry inert fallback. | host | — |
| 26.2 | **Init domain spec for `virtio_blk_driver` (init).** New `DRIVER_DOMAINS` entry: namespace `DEVICE_NS_PCI_BDF`, `record_id` = PCI-packed `00:03.0` (`3<<11` = `0x1800`), `class = DDENV_CLASS_GENERIC`, `class_tag = 0x30` (`DMAR_ENDPOINT_TYPE_TAG`), `EXCLUSIVE`, fresh `base_slot` window; new cnode/tcb pair (270/271), `anchor_base` 416, and a staging band audited free of `AGENT_MEM_GRANT_SLOT`=490 and the choreo/validate slots (450..464). Suppress the legacy `spawn_virtio_driver` dispatch for a spec-claimed ELF (P26-R8). File-disjoint from 26.1 — parallel-capable; merged result only functions with 26.1. | host | 26.1 (semantic) |
| 26.3 | **virtio-blk driver DDENV corroboration (crate).** `crates/virtio-blk-driver` reads the DDENV block through the initial-RDI door (24.8c carry — the entry-register convention) and corroborates `SYS_THREAD_ARG0` equality; resolves its device entry and uses `handle_slot`/`dma_authority_slot` from DDENV instead of the hardcoded `CHILD_CSPACE_VIRTIO_DEVICE_SLOT`=320; identical `SYS_VIRTIO_*` protocol thereafter. Optional evidence leg: `SYS_DMA_DOMAIN_CREATE` with the claim-delivered `Authority(DEVICE_DMA)` — CREATE succeeds under TCG; attach stays §5.1-gated (DQ-26-4). | host | 26.1, 26.2 |
| 26.4 | **tcg_driver initial-RDI corroboration (24.8c carry).** Extend the TCG fixture to read the initial-RDI door and assert `RDI == arg0 == DDENV_MAP_VADDR` before `corroborate_ddenv` — closes the residual the 24.8c lane explicitly left out of lane. | host (TCG-visible) | — (parallel) |
| 26.5 | **Pow2 multi-page IoMem residual (24.8a).** Resolve the claimable-but-unmappable class: either restrict claims to `size_bits==12` windows (reject larger declared windows fail-closed at plan time — recommended, minimal diff) or implement map-slice decomposition in `VSPACE_MAP_FRAME`. Touches `cap/space.rs` — serialize after 26.1 for file hygiene. | host | 26.1 (file ownership) |
| 26.6 | **`map_domain_page` read:true disposition (F-20).** Document the hardware-constrained always-R SLPT leaf in `intel_vtd.rs`/`intel_encoding.rs` (+ audit note), or refuse W-only authorize requests — recommend document (VT-d cannot express W-without-R; matches Linux). | host | — (parallel) |
| 26.7 | **TCG milestone evidence run.** New runner `tools/run-r26-*-tcg.sh` modeled on `run-r25-11-tcg.sh` + `run-r24-6b-tcg.sh`: kernel features `r02b-i1-logical-topology,pci-program,iommu-program-confirm` (P26-R6 — verify the triple composes via `cargo check` first), initramfs stages `virtio_blk_driver.elf` (domain-spawned; keep `registry.elf` excluded — wedge workaround stands) and optionally `tcg_driver.elf` for regression. Ordered marker chain: claim → DDENV corroborated (both doors) → working handle → `virtio_get_status` → `SYS_VIRTIO_DMA_MAP` → sector write+read round-trip PASS through the emulated virtio-blk under translated DMA. `.cmd.txt` sidecars per run. | emulated (TCG) | 26.1, 26.2, 26.3 |
| 26.8 | *(optional stretch — architect decides)* Second PCI device claim domain: claim-only stub domain on the e1000 NIC (`0000:00:02.0`, also a DMAR endpoint scope) proving multi-PCI-device claiming — claim + DDENV corroborate + exit, no driver work. | host+TCG | 26.1, 26.2 pattern |
| 26-rev | Internal adversarial + fidelity review of the phase (24.7/25-rev precedent). | review | 26.1–26.7 |

Step numbering is provisional — the architect may re-scope. Lane
discipline: disjoint file ownership per step (26.1/26.5 share
`cap/space.rs` and are sequenced; the rest are disjoint), `git pull
--rebase` before push, ledger rows appended at table end.

## Carries — open deferrals dispositioned per step

| Deferral / finding | Origin | Disposition |
|---|---|---|
| TCG fixture reads `arg0` only — initial-RDI door unverified | PLAN-PHASE24 ledger 24.8c | **Closed by 26.3 + 26.4** (production driver and fixture both corroborate both doors) |
| Claim-installed `VirtioDevice` handle inert on `SYS_VIRTIO_*` (`object_ref` tagged) | REVIEW-EXTERNAL-24 adversarial F-9 (note) | **Closed by 26.1** for handoff-registered PCI devices; tagged encoding remains for unprovisioned targets |
| Pow2 multi-page IoMem windows claimable but unmappable | 24.8a residual + adversarial F-3 | **Resolved by 26.5** — restrict or decompose per P26 ruling |
| `map_domain_page` hardcodes `read: true` (W-only silently gains R) | REVIEW-INTERNAL-25 F-20 | **Closed by 26.6** — document or refuse |
| TCG-side leftovers: `irq_count` honesty for non-ISA sources; non-pow2 declarations | coordinator note | **Folded:** DDENV `non_isa_irq_count` publication verified in 26.7's marker chain; non-pow2 residual is 26.5 |
| REGISTRY wedge (Phase-11.4 doomed-client stall) | r24-6b runner note | **Left open** — no fix commit at head `a5b5292` (`git log --all` clean); 26.7 runner keeps the stage-only-needed-ELFs workaround |
| `SYS_VIRTIO_*` use-verbs don't check OwningRoot on the handle | adversarial F-7 note | **Left open / DQ-26-3** — becomes live once 26.1 mints real handles |
| Internal F-3/F-4/F-5 (map-record-after-hw leak, quarantine stub, §5.1 gate unreachable) + F-10/F-11 (fences, IR bookkeeping) | REVIEW-INTERNAL-25 majors | **Closed by 25.13b** (merged `b1c3b57` — live-IR gate, domain-wide CE quarantine, record pre-reserve) |
| Internal F-7/F-8/F-9 (register_iommu over-deny, scope_to_bdf phantoms, one-page VtdRegs::map) | REVIEW-INTERNAL-25 minors | **Closed by 25.13c** (merged `f1bf987`) |
| Internal F-12 (no IEC invalidation after IRTE writes), F-13..F-19/F-21 notes | REVIEW-INTERNAL-25 minors/notes | **Left open** — hardware-relevant only |
| MSI/MSI-X door, IRQ trigger/polarity/destination, shared-IRQ semantics, Shared-access shapes, SharedFrame, async VMM channel, `Failed` hardware-reset, real-inventory authoring | contract §11 named deferrals | **Left open** — unchanged |
| Per-domain VMM surface beyond `vmm_smoke`'s VM_HOSTING claim | milestone question | **Not owed this phase** — `vm_create` under TCG is backend-absent; DQ-26-6 records the boundary |
| Second driver domain | milestone question | **Optional 26.8** — architect decides |
| Real-hardware evidence (attach under real IR, real PCI enumeration feeding inventory) | §10 hardware-gated | **Left open** — user-owned per roadmap |

## Design questions (provisional rulings — evidence may revise)

- **DQ-26-1 IRQ leg on the production device:** the DMAR-joined record
  for `00:03.0` declares only `PciMsi{bdf,0}` — §5 delivers no Interrupt
  cap, so the production claim's IRQ-bind leg is structurally empty and
  IRQ evidence stays on `tcg_driver`'s ISA line. The emulated device
  asserts INTx (no MSI-X programming exists), so a `LegacyIsaLine{gsi}`
  *could* be authored — but the PCI INTx→GSI route under q35 needs a
  discovery read (PCI cfg 0x3C/0x3D + _PRT) and risks colliding with the
  declared test device's line 11 (shared-IRQ is a §11 deferral).
  Recommend: no fabricated line this phase; architect rules whether the
  discovery leg is worth a stretch step.
- **DQ-26-2 `handed_off` on claim-minted handles:** does a claim-set
  latch persist across the claim's own revoke→re-claim cycle (blocking
  gen-2's working handle), or is the latch released in the sweep?
  Recommend: release on claim teardown — gen-N handle unusable by
  construction, gen-N+1 must mint cleanly.
- **DQ-26-3 OwningRoot on use-verbs:** now that claim mints a real
  handle, should `SYS_VIRTIO_*` arms verify the caller root is the
  handle's claim OwningRoot? Recommend no — cap possession is the check,
  identical to the bind path; the binding table confines it to the
  claiming generation. Flag for architect.
- **DQ-26-4 DEVICE_DMA authority exercise:** the milestone delivers
  `Authority(DEVICE_DMA)` into the domain; `SYS_DMA_DOMAIN_CREATE` works
  but `SYS_DMA_ATTACH` is §5.1-IR-gated and stays unreachable under TCG
  (25.13b made the gate read the live unit state — the emulated unit
  still can't enable IR: QEMU IOAPIC sid > table max). Is
  CREATE+MAP evidence desired in-driver, or authority-delivery
  sufficient? Recommend delivery + CREATE evidence; attach stays
  hardware/deferred-lane.
- **DQ-26-5 boot-time pre-attach:** `boot_selftest` attaches `00:03.0`
  to a manager-level domain and authorizes the G3 window *before* the
  domain claims it. Under TCG this stays required (the §5.2-documented
  G3 path is the only reachable DMA route — §5.1 remains IR-gated even
  post-25.13b). Flag: on the claim-model world the attach arguably
  belongs to the claiming domain — architect note for the Track-E
  write-up, not a blocker.
- **DQ-26-6 PCI record class/tag:** the spec must name
  `GENERIC`/`0x30` (the DMAR-join tag) because `resolve()` joins on
  (class, class_tag). Should the join author richer classes from the
  probed PCI topology (00:03.0 is class 01/00 = Storage)? Probed PCI
  data arrives after inventory freeze in today's ordering — recommend
  keep `0x30` and record the authoring-fidelity question for Track-E.
- **DQ-26-7 legacy spawn path:** suppress on spec-collision (P26-R8)
  vs. remove `spawn_virtio_driver` outright. Recommend suppress — other
  profiles still stage the ELF without a domain spec.

## Out of scope

Real-hardware steps (user-owned: 25.12 hardware run); MSI/MSI-X door and
IRQ trigger/polarity (§11); shared-IRQ semantics; REGISTRY wedge fix
(other lane — workaround stands); VT-d corrective internals covered by
in-flight 25.13b/c; VMM build-out beyond the existing vmm_smoke claim;
raw-MMIO driver model (claim would need declared BAR windows + driver
transport rewrite — mediated `SYS_VIRTIO_*` is the TCG-demonstrable
path); contract text edits.

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 26.1 | claim↔handoff join: `device_claim` on a PCI-BDF target naming an ACTIVE `VIRTIO_DEVICES` entry mints the working `VirtioDevice` handle (`object_ref` = table index, bound via existing publication); install consumes the mint-once latch (`mark_handed_off`), the sweep's `release_swept_handoff_latch` frees it on teardown so gen-N+1 re-claim mints cleanly; `handoff::entry_index_for_bdf` + `release_handed_off` added; entry-less/inactive targets keep tagged-inert encoding. Host pins: r26_1 (7 tests) — mint+resolution+binding, bind↔claim mutual exclusion, revoke→latch release→re-claim, inert fallback, exact index, verb-arm source pin. | ✅ done (host) | this branch |
| 26.6 | F-20 doc: `map_domain_page` doc comment states the VT-d SLPT leaf cannot express write-without-read (hardware constraint, matches Linux) — read is hardwired in `encode_slpt_leaf_entry`; no behavior change. | ✅ done | this branch |
| 26.2 | init `DRIVER_DOMAINS` spec for `virtio_blk_driver.elf` (ns=PCI_BDF, record_id `0x1800` = `bus<<16\|dev<<11\|fn<<8` for `00:03.0`, `DDENV_CLASS_GENERIC`, class_tag `0x30`=`DMAR_ENDPOINT_TYPE_TAG`, EXCLUSIVE, child `base_slot` 64 → Authority(DEVICE_DMA)@64 + working VirtioDevice handle@65 via the 26.1 join); domain pair 270/271, `anchor_base` 416 (band tail, 4-request headroom), staging band 342..399 — all audited disjoint from every existing init-root allocation (audit in sidecar). P26-R8: `spec_claims_elf` gates the legacy `spawn_virtio_driver`/`SYS_VIRTIO_BIND` dispatch — spec-claimed ELF suppresses the legacy spawn (unconditional once spec'd: under no-r02b profiles the domain spawn fails closed on absent inventory); ELF stays staged, domain loop untouched. Host pins: r26_2 (9 tests) — two-slot window resolve+corroborate on a DMARD fixture, fail-closed neighbours, BDF packing + 0x30 tag pins, spec/helper/suppression source pins, slot-audit disjointness. TCG: **blocked upstream of init** — current head wedges before init in every profile (r02b: silent stall inside `install_from_madt` post-"topology frozen"; r25-11 profile: #PF write at `0xFEC00000` in `init_interrupts` = the flagged C-1 `DIRECT_MAP_OFFSET` ioapic regression); canonical `run-r24-6b-tcg.sh` repro wedges identically, so the regression postdates this morning's r24-6b evidence and predates/lives in today's merges — not attributable to this lane (init never loads; zero kernel/src edits). | ✅ done (host); TCG blocked by upstream boot regression | this branch |
| 26.3 | `crates/virtio-blk-driver` DDENV consumption: Rust `_start` replaced by the 24.8c `global_asm!` prologue — raw `rdi` captured into `ENTRY_RDI` before any Rust runs, `jmp rust_entry`; both doors corroborated (`VBLK_RDI_MATCH`/`VBLK_RDI_MISMATCH`; mismatch = terminal contract breach, no fallback); DDENV parsed through the rdi-delivered address, own entry resolved by the spec identity tuple (ns=PCI_BDF, record_id `0x1800`, GENERIC/`0x30`, EXCLUSIVE) → `VBLK_DDENV_CORROBORATED`; `handle_slot`/`dma_authority_slot` replace the hardcoded `CHILD_CSPACE_VIRTIO_DEVICE_SLOT`=320 — the `SYS_VIRTIO_*` sequence is byte-identical after the slot swap; DQ-26-4 leg: `SYS_DMA_DOMAIN_CREATE` on the claim-delivered `Authority(DEVICE_DMA)` installs DmaDomain at `handle_slot+1` (`VBLK_DMA_DOMAIN_CREATED`), `SYS_DMA_ATTACH` never attempted — `VBLK_ATTACH_GATED` records the §5.1-IR boundary; RDI==0 or unresolved DDENV → `VBLK_LEGACY_MODE` + legacy slot (P26-R8: spec-less profiles keep working). Host pins: r26_3 (7 tests) — prologue capture, door corroboration, spec-identity resolve, slot-source selection, evidence-leg verbs (no `dma_attach_device`), marker ordering, frozen-schema asserts. Suite 1548/0/19. TCG: deferred to 26.7 (upstream boot wedge noted in 26.2 row stands). | ✅ done (host) | this branch |
| 26.9a | p26/e C-1: ioapic MMIO derefs through physmap (`IOAPIC_PHYS + DIRECT_MAP_OFFSET` via `ioapic_virt_base()`); raw-phys base removed from all three sites; r26_9 host pin. | ✅ done | this commit |
| 26.9b | p26/e M-1: DMAR type-2 scope claims `secondary..=subordinate` behind the bridge (path-walked through PCI topology), never the parent `start_bus`; parser records full scope path; inventory under-claims to `Exact(bridge)` pre-probe; r25_13c/r25_7 pins corrected. | ✅ done | this commit |
| 26.9c | p26/e M-2: IEC invalidation via queued-invalidation ring (IQA→GCMD.QIE→GSTS.QIES, IECTL masked) — global IEC+Wait at IR arm, index-selective IEC+Wait at every IRTE program/drop; ECAP.QI=0 refuses IR (fail closed); r26_9 pin. | ✅ done | this commit |
| 26.9d | p26/e m-1: `note_sid` claims the sid slot before the volatile IRTE writes — CapacityFull can no longer orphan a live, untracked IRTE; r26_9 ordering pin; r25_13b pin re-pinned to record→write order (the old pin encoded the buggy order). | ✅ done | this commit |
| 26.9e | p26/e m-2: AMD-Vi covering units no longer wedge quarantine/detach — quarantine skips them (no Intel CE), detach still re-points the assignment to the blocked domain; r26_9 pin. | ✅ done | this commit |
| 26.9f | p26/e m-3: framebuffer hint declares the aligned covering span (base down, end up, pow2-preserved) — an unaligned GOP base no longer fails `MmioWindow::new` and kills install; r26_9 pin. | ✅ done | this commit |
| 26.9g | p26/e m-4: SYS_INTERRUPT_BIND dedupe+insert+program run under one CAP_SPACE hold (order CAP_SPACE→BOUND_INTERRUPTS) with a cap_usable recheck on the Notification cap + CDT-edge liveness on the Interrupt cap — the reap↔insert zombie window is closed; r26_9 pin. | ✅ done | this commit |
| 26.5 | pow2 multi-page IoMem residual (24.8a/F-3), ratified **restrict**: the claim plan's IoMem gate now admits exactly one shape — `phys % 4096 == 0 && len == 4096` (`size_bits == 12`, the only extent `SYS_VSPACE_MAP_FRAME` serves) — every other declared window refuses the whole claim at plan time as `DEVICE_FAILED` (the terminally-unsatisfiable declare-time defect class, recorded nowhere; not `CLAIM_INVALID`, which names caller encodings); no map-slice decomposition. Host pins: r26_5 (10 tests) — pow2 multi-page/non-pow2 refused with zero residue, mixed-record whole-claim refusal, error-class pin, framebuffer-shaped window refused, one-page claim shape/order/binding unchanged. **Inventory violation flagged:** the declared framebuffer record (ns=1 id=1, `fb.size.next_power_of_two()` = 4 MiB on TCG) is now unclaimable — init's console claim (`init/src/main.rs`) fails DEVICE_FAILED and the console's slot-21 retypes are denied (fb output dead under TCG; serial unaffected). Architect to disposition: trim declaration vs. per-window exception — left unchanged per file ownership. Fixture trims: r24_3/5b/5c/6a dev1 windows 0x2000→0x1000 (extent was never asserted; the minted cap was the F-3 dead cap). | ✅ done (host) | this branch |
| 26.9irq | **gen2 irq_ack defect (lane J).** `[TCG-DRIVER] FAIL gen2 irq_ack arm` ("IRQ 11 is not bound", `syscall/mod.rs:4072`) on the first `--with-registry` boot to reach gen-2. Root cause is fixture-side, not the 26.1 join: tcg_driver's gen-2 stage assumed the IRQ binding survives claim turnover — falsified by 24.8b/F-2, which keys every `BOUND_INTERRUPTS` entry to its claim (`binding_of` at BIND) and sweeps dead claims' lines via `kill_claim_edges`→`unbind_irq_lines_for_claim` (`cap/space.rs:5429`); `irq_ack_allowed` is generation-exact so a kept stale entry could never arm the new generation anyway. Fix: gen-2 stage re-binds through the fresh Interrupt singleton (`interrupt_bind` before `irq_ack`) — the notification object survives (driver-owned), the claim-keyed binding does not. Zero kernel edits. Host pins: r26_j (3 tests) — real claim→bind→revoke→re-claim→re-bind→re-revoke lifecycle, gen-1 non-regression (dead generation's cap can never arm the line), fixture source pin. TCG: `--with-registry` run reaches PASS with the full gen-2 marker chain (re-claim gen=2 → irq bound gen=2 → fired/notified/acked gen2). Suite 1567/0/19 (post-rebase onto 5964f0e; evidence re-run on the merged base). | ✅ done | p26/j-gen2irq |

| 26.9s7 | S7 PMM/boot-stack landmine killed. Root cause refined (vs S7-BLOCKER.md): not PMM re-import — freeze_from_madt legitimately exceeds 1 MiB stack (~1.06 MiB measured); the 1 MiB BSP stack underflowed ~60 KiB into the loader page tables UEFI parks directly below it (live PTs at 0xd742000-0xd748000 under base 0xd749000 — diag2 dump) → pd_kernel[0] dies → text unmapped → ifetch-#PF storm → #DF → triple fault; coin-flip = OVMF placement. Fix: (1) bootloader allocates [2 MiB guard][4 MiB stack] as ONE LOADER_DATA block (adjacency guaranteed; underflow lands on dead pages); (2) mm::init stack reservation fail-closed — BootInfo handoff, else %rsp-probe reserving [rsp_phys-16MiB,+4MiB]; (3) lock-free emergency UART + cr2/rip/rsp at #PF/#DF entry (serial_print deadlocked inside its own locked window — why S7 stalls were silent) + live-table-vs-free-list audit (13 frames, clean). Evidence: baseline 5/5 S7 stalls at d703abb; post-fix 10/10 deterministic at beb15ca+lane — all pass install_from_madt/init_interrupts/AP-startup, zero #PF/#DF, identical terminal marker `gen2 irq_ack arm` (pre-existing cap-lane bug — bare beb15ca attribution run fails identically). Logs kernel/logs/r26-g/. | ✅ done | this branch |
| 26.9td | **domain-exit teardown defect (lane M).** Every tcg_driver boot ended `SYS_PROCESS_EXIT` with `root CNode still referenced after teardown`, then a ring-3 #GP at the exit stub's `hlt` dead-man loop (refused exit = wedged thread). Instrumented refuse names the survivor: `cnode=1 slot=260` — init's own bookkeeping cap that `spawn_driver_domain` retyped into init's root at `spec.cnode_slot`; its edge roots in init's space outside the destroyed tree and is never claim-bound, so neither the Phase-2b tree revoke nor the OwningRoot `claim_binding_keys` revoke ever reached it. Fix: `ReclaimScope.sever_inbound_root_edges` — the domain-death entries (`SYS_PROCESS_EXIT`'s `destroy_cspace`, spawn rollback's `destroy_cspace_handle`) additionally revoke every live foreign edge naming the destroyed root during Phase 2b; the total sweep collects corpses + cascades. Strict `destroy_cspace` keeps the fail-closed refuse (r19_b4 B-3 pin untouched; REV-05 retain-on-foreign-ref for interior objects unchanged). Host pins: r26_m (4 tests) — exit sever + full claim/IRQ resolution, derived-cap cascade, strict-refuse preservation, routing source pin. TCG: `[TCG-DRIVER] PASS` → `[A3] process exit: thread 7 exiting`, no refuse, no #GP (kernel/logs/r26-m/). Suite 1571/0/19. | ✅ done | p26/m-teardown |
| 26.7 | **Milestone evidence** — `tools/run-r26-milestone-tcg.sh` (new): P26-R6 triple `r02b-i1-logical-topology,pci-program,iommu-program-confirm` on QEMU/TCG; initramfs stages `virtio_blk_driver.elf` (DRIVER_DOMAINS spawn) + `tcg_driver.elf` (r24-6b regression) + `registry.elf` (doomed-client wedge test). Ordered chains verified per run: kernel/init spine (manifest frozen → DMAR/PCI join → program-confirm: caps→RTADDR/SRTP→invalidate→TE → PHASE3 selftest → broker provision → suppression P26-R8 → domain spawns), registry leg (spawn → `[REG] reply-failure tolerated: PASS`), vblk leg (`VBLK_RDI_MATCH` rdi=arg0=DDENV_MAP_VADDR → `VBLK_DDENV_CORROBORATED` gen=2 handle=65 dma_auth=64 → `VBLK_DMA_DOMAIN_CREATED` id=1 slot=66 → `VBLK_ATTACH_GATED` §5.1-ir → `virtio_get_status` on claim-minted handle → `SYS_VIRTIO_DMA_MAP` → `[PHASE4] single round-trip PASS` → revoke+flush → deterministic `dma-to-unmapped-iova` fault → clean-shutdown PASS), tcg leg (claim gen=1 → iomem → irq bind/arm → real GSI-11 edge → ack → revoke → re-claim → gen2 irq → `TCG-DRIVER PASS`). **5/5 consecutive runs PASS, all chains `all_present_in_order`, zero fail patterns — re-verified on merged base (lane-M teardown fix landed mid-lane; post-PASS now exits clean, no #GP).** Logs `kernel/logs/r26-7/run-{1..5}/`, narrative `kernel/logs/solo-integration/r26-7-milestone.cmd.txt`. **Real finding reported (not fixed — kernel lane):** under `intremap=on` the M-2 QI arm now succeeds on QEMU 6.2 and QEMU then refuses register-based CCMD/IOTLB invalidation → `HardwareTimeout` cascade (selftest map fail → attach-context fail → `DriverSession` drop-bomb panic halt); TCG evidence therefore stands on `--intremap 0` IR-absent posture (the posture every prior lane used); repro in `kernel/logs/r26-7/ir-on/`. | ✅ done (TCG, IR-absent posture); IR-on kernel defect open | this branch |
| 26.8 | **stretch: second PCI-device claim domain** — claim-only stub `e1000_claim_stub.elf` (new `crates/e1000-claim-stub`: 24.8c-style `global_asm!` RDI prologue → `E1000_RDI_MATCH` → DDENV corroborate via spec tuple → `E1000_HANDLE_PROBE inert` (P26-R4: e1000 has no VIRTIO_DEVICES entry → `entry_index_for_bdf`=None → tagged-inert handle, probed via `SYS_VIRTIO_GET_STATUS`→`u64::MAX`) → `E1000_CLAIM_OK gen=N` → clean exit; no driver work). Target = QEMU's default q35 NIC e1000e (8086:10d3) at `0000:00:02.0` — verified in r25-11 log + this lane's boots; DRHD type-1 endpoint scope authors `bus=0x00 dev=0x02 fn=0` (packed id `0x1000` = `bus<<16\|dev<<11\|fn<<8`). Spec (4th `DRIVER_DOMAINS`, `init/src/loader.rs`): ns=PCI_BDF, id `0x1000`, GENERIC/`0x30`, EXCLUSIVE, child `base_slot` 32 → Authority(DEVICE_DMA)@32 + inert handle@33; pair 280/281, `anchor_base` 445 (new band 445..449 before choreo 450..453), staging 282..299 — audited disjoint (sidecar slot audit). Host pins: r26_8 (9 tests) — two-scope DRHD fixture: both endpoints resolve in one inventory, two-slot window + corroborate(base=32), no-handoff-entry pin, fail-closed neighbours, packing pin, spec/source pins, slot disjointness. TCG (`tools/run-r26-n-e1000.sh`, `intremap=off`): **3/3 iterations marker_chains=present_in_order** — both claims coexist (blk gen=1 handle=65/dma_auth=64 @00:03.0; e1000 gen=2 handle=33/dma_auth=32 @00:02.0), DMAR scopes authored for both BDFs, PHASE3 roundtrip + PHASE4 provision pass; e1000 claim does not disturb the blk claim. **Capacity: none hit** — two live EXCLUSIVE claims coexist. **Upstream wedge flagged (not this lane):** HEAD under `iommu-program-confirm` on QEMU 6.2 enables IR+QI → QEMU ignores register-based invalidation → deterministic `[PHASE3] HardwareTimeout` → broker-provision panic (`broker/session.rs:41`); reproduces on r25-11 cmdline shape and without r02b-i1 (logs kernel/logs/r26-n/); the green r25-11 evidence ran IR-absent (`UnsafeToEnable`) — IR/QI enablement landed since. Variant pins `intremap=off` only (DMAR scopes identical; claims install no Interrupt caps); canonical runners untouched. Suite 1580/0/19. | ✅ done | p26/n-e1000 |
| 26-rev | Read-only adversarial+fidelity review of all merged phase26 work → `REVIEW-INTERNAL-PHASE26-2026-09-19.md` (verdict: **SOUND** — 0 critical / 0 major / 2 minor / 6 notes; minors: vblk resolved-failed DDENV falls back to a dead legacy slot instead of terminating like the MISMATCH arm `crates/virtio-blk-driver/src/main.rs:953`, and `SYS_INTERRUPT_BIND` reads `binding_of` outside the CAP_SPACE hold — a racing rebind could mis-attribute the registry entry's claim key `kernel/src/syscall/mod.rs:2697`; every fidelity axis holds: R4 join both directions, R5 latch lifecycle on all teardown paths, 26.5 plan gate covers the only window source, a2 scrutinee sweep clean in `syscall/`+`ipc/`, s7 covers guard+stack in both handoff regimes, m severs on both domain-death entries, 26.9g lock order consistent everywhere). Sidecar `kernel/logs/solo-integration/r26-rev-internal-review.cmd.txt`. | review | p26/rev |
| 26.10a | **QI↔register-invalidation mixing fixed (p26/o-qi defect 1).** Once GCMD.QIE latches (26.9c), QEMU 6.2 ignores register-based CCMD/IVA/IOTLB writes (strict end of the spec — QI units invalidate via the ring) → every post-arm `run_invalidate_plan` timed out. `intel_encoding`: `cc_inv_dsc` (global/domain/device, DID[31:16]/SID[47:32]/FM[49:48]) + `iotlb_inv_dsc` (G[5:4], DW=6, DR=7, DID[31:16]; page qw1 = `encode_iva` layout verbatim) + `qi_iqh_index`/`qi_iqt_tail` byte-offset helpers, reserved fields masked to QEMU 6.2's RSVD masks. `intel_vtd`: `qi_submit_sync` — stateless IQH-derived write position, per-index mod-256 wrap, drain Wait (SW status write; IECTL stays masked) polled to HardwareTimeout before returning; `qi_iec_sync` is now a wrapper; `IntelInvQueue` is stateless (tail/marker dropped). `run_invalidate_plan` dispatches on `tables.intel_invq` — Some→ring, None→register (the only path QI-absent units have; ECAP.QI=0 still refuses IR, fail closed). TCG `--intremap 1` ×3 (`kernel/logs/r26-10/ir-on/`): all chains A+Ar+B+C present in order, PHASE3 map/unmap/fault legs complete via `invalidate(QI)` — **zero HardwareTimeout** — `broker provisioned virtio-blk` (attach-context succeeds), `VBLK_ATTACH_GATED attach=never gate=s5.1-ir` (gate verdict recorded — QEMU IOAPIC sid>IR_TABLE_MAX_SID boundary legitimately still gates SYS_DMA_ATTACH). Host pins r26_10 (6 tests). Suite 1577/0/19. | ✅ done (TCG, IR-on posture proven) | p26/o-qi |
| 26.10b | **boot_selftest provisioned-session leak fixed (p26/o-qi defect 2).** Eight early-return arms after `provision_device` (mem-id, dom-id, att-id, identity, auth, manager-authority, domain-open, attach-context) returned without `release_provisioned` → `DriverSession` drop-bomb panic → `[FATAL] System halted` whenever the attach leg failed (defect 1's HardwareTimeout was the trigger). All eight now exit through the F-11 legal release — fail-soft, never halt. Audit: `broker_session` is the only session in the leg; pre-provision returns mint nothing, post-release legs (authorize_range/set_iommu_domain) are already legal. TCG `--intremap 1` ×3: cascade gone — runs reach clean shutdown PASS; `--intremap 0` ×3: no regression, all chains in order (`kernel/logs/r26-10/ir-{on,off}/`). r26_10 pin locks release-before-return on every named arm. | ✅ done | p26/o-qi |## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase26: PLAN-PHASE26 draft` |
| ARCHITECT (rulings + step acceptance) | **Ratified 2026-09-19** (coordinator session): R1–R8 ratified. Step dispositions: 26.5 = **restrict** claims to `size_bits==12` IoMem windows, fail-closed at plan time (no map-slice decomposition this phase); 26.6 = **document** hardware-constrained always-R SLPT leaf (VT-d cannot express W-without-R; matches Linux). DQ-26-3 resolved: **no** OwningRoot check on `SYS_VIRTIO_*` use-verbs — cap possession is the check, confined to the claiming generation by the binding table. DQ-26-4 resolved: in-driver `Authority(DEVICE_DMA)` delivery + `SYS_DMA_DOMAIN_CREATE` evidence; `DMA_ATTACH` stays §5.1-gated (unreachable under TCG — recorded boundary). DQ-26-5 recorded as Track-E note, not a blocker. DQ-26-6 resolved: keep `0x30`; richer-class authoring deferred. 26.8 = stretch, launches only if slots allow post-26.7. |
| RE-REVIEWER | — |
