# PLAN-PHASE39 — the R0.11 hardening + Ring-0 device-model removal phase: the THREAT_MODEL refresh that names the LDD an adversary, the external adversarial audit brief over the `vmm` exit-dispatch / virtqueue / D3-N1 / `GMEM_MAP_IOMEM`+INV-PT-1 / `VCPU_KICK` / MSI-X surfaces, the committed-corpus fuzz plan under `conformance/fuzz/`, the **removal of the Phase-7-era in-kernel emulation set** (`hypervisor-linux-smoke` + `linux-guest-*` + `guest-control` + the embedded payload — `svm.rs`/`vmx.rs` shrinking to the R0_5 mechanism surface) with the pin-accounting convention made honest, the F-22-12/F-22-1 dispositions, and the lifecycle fault-injection campaign's TCG half — every hardware/guest-executing leg recorded run-ready and parked per the park doctrine (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `a30cbb5` (Phase 38 substantially
landed — the A-38-1 machinery + DDENV v2 + the PS-bit leaves + the
`0x30` ROM probe at 38.1; the TCG `ptgpu` grid at 38.2 (7/7 cells
green, `attach refused Door rc=0xfffffffffffffff8` `VirtioDevice
entry not found` verbatim — the **38.2b attach-completion lane in
flight**); the `r38_3` contract pins; the `r38-hw`/`r38-k` run-ready
records; the `tools/linux-guest/` Buildroot recipe host-built to
completion; the 38.5/38.7 doc tails — while 38.2b, 38.8 and 38-rev
stay in flight at branch time). Host suite at base: **2515/0/19 +
19 doctests** (the count never decreases — see P39-R3 for the
removal phase's honest accounting of that convention).

**Track:** R0.11 + RING0_SCOPE compliance — the twelfth phase of
`PLAN-ROADMAP-PHASES-28-42.md` (row 39; the file is absent at HEAD by
construction — read verbatim from `487ce77`). TCG/box-executable
halves land evidence class H/T as they can; every guest-executing or
silicon leg records run-ready (`kernel/logs/r39-k/NOTES.md` /
`kernel/logs/r39-hw/NOTES.md`, self-labeled "not evidence") — DQ-29-1's
answer stands verbatim (no guest executes under TCG —
MissingInvariantTsc), and no AMD/Intel silicon exists on this box.

**Why now (the roadmap's own words):** *"the attack surface has a new
shape — a whole Linux guest, driven by the network, sits behind
`vmm`'s exit handlers, virtqueue parsers and the passthrough window,
and the kernel still carries the Phase-7-era in-kernel device
models."* Phase 38 put the last device class behind the claim →
DDENV → shadow → mirror → domain → attach → MSI-X chain; what the
kernel still carries is the *other* era's answer to the same
objective — an in-kernel Linux-boot stack (payload, layout, zeropage,
launch loop) plus a full set of invented guest-visible devices
(16550 UART, CMOS, PCI-CF8 config, ACPI-PM, MTRR-MSR reads) plus the
Phase-5 VGCP port — none of which a guest may ever see under the LDD
architecture (R-LDD-1/R-LDD-3: guests get claimed real devices and
the vmm's models, never kernel-served emulation). RING0_SCOPE's
migration table names the surface verbatim; 30.6 already marked it
frozen/deprecated; 39.4 is the removal the freeze promised.

**The removal boundary is the phase's ruling, not a delete list.** The
roadmap names *in-kernel device models* — the inventory below splits
the emulated surface into four honest classes: **(kernel-model)** the
guest-serving emulation inside `svm.rs`/`vmx.rs` + the
`guest_control` port + the payload machinery — removal territory
verbatim; **(kernel-mechanism)** the R0_5 backend (VMCB/VMCS,
intercept maps, NPT/EPT incl. the PS leaves, `svm_vmrun_stub`,
`vmexit_stub`, host-state save/restore, CPUID probe, SVME/HSAVE) + the
door layer (`vm.rs`) + the claim/IOMMU/driver-domain machinery + the
in-kernel virtio transport core (`kernel/src/virtio/` — the
handoff table the attach door resolves through and the PHASE4 boot
provisioning the native driver rides — mechanism, never a
guest-serving model) — **stays**; **(domain-side)** `vmm_smoke` — a
Ring-3 crate (deps: `libveridian` only) already outside the scope
violation, carrying the pt/virtio/vb1/boot models the TCG milestones
exercise — the phase dispositions it (keep-as-test-infrastructure vs
fold) but never pretends Ring-3 code is a Ring-0 removal; **(test
tooling)** the `init` `pt`/`ptvblk`/`ptgpu` profile features +
`tools/run-*-tcg.sh` runners + `tools/linux-guest/` — host-side or
spec-side test infrastructure. Every surface lands a named verdict
in the milestone's accounting table — removed / relocated-to-X /
kept-mechanism / kept-test-infrastructure — never a silent delete
(DQ-39-1, P39-R2).

**The suite-count convention collides with removal — the accounting
must be honest.** The "count never decreases" floor exists so
coverage never silently shrinks; it was never meant to immortalize
code the roadmap orders removed. The verified arithmetic at base:
the r01a-host suite (2515) holds **zero** references to the
removal-surface symbols (`launch_linux_guest_smoke`, `LinuxPayload`,
`SvmLinux*`, `guest_control` — grep-verified) but **13** source-path
references into `svm.rs`/`vmx.rs` (mechanism pins whose line anchors
drift when regions die); the kernel crate's *own* unit tests inside
`guest_control/` (~89 `#[test]` bodies across `state.rs`/`wire.rs`/
`fuzz_harness.rs`) retire with the module. The convention's honest
form is the **delta table** (P39-R3): every removed test named with
the reason it died (subject removed), every re-anchored source pin
named with its new anchor, the before/after counts recorded in the
ledger — the number may move *down* only through named rows, never
through silence.

**The audit is a brief; the CONFORMANT is the cycle's output, not the
phase's claim.** Roadmap 39.2 classes the audit "doc → HOLD/CONFORMANT
cycle" — the phase authors the brief (the attack surface as the new
shape names it) and enters the HOLD; the external adversarial pass
and its verdict are the cycle's work, recorded verbatim whatever they
return. The internal adversarial review (`39-rev`) stays the exit
gate per the per-phase convention — it reviews the phase's own
honesty, never substitutes for the external cycle.

**What Phase 39 produces:**

1. The THREAT_MODEL refresh (39.1): the LDD-as-adversary row —
   guest-RAM TCB honesty, the compromised guest's reach (its devices'
   DMA within its `DmaDomain`, its vsock peer, the services it
   publishes) and its boundary (everything else) — the doc row the
   audit brief then cites.
2. The external adversarial audit brief (39.2): `vmm` exit dispatch,
   virtio-pci/virtqueue models, D3/N1 translation, `GMEM_MAP_IOMEM` +
   INV-PT-1, `VCPU_KICK` races, the MSI-X table intercept — scoped,
   evidence-linked, HOLD entered.
3. The fuzz plan executed (39.3): harnesses under
   `conformance/fuzz/` over the named surfaces (D3, N1, vsock frames,
   virtqueue descriptors, PCI config writes), the corpus committed,
   green on the host.
4. **The removal (39.4):** the roadmap's named set gone — the
   `hypervisor-linux-smoke`/`linux-guest-*`/`guest-control` features,
   `kernel/src/guest_control/` (~16.6 KLOC), the svm.rs/vmx.rs
   linux-guest regions (~1.7K/~1.5K lines at base), the embedded
   payload machinery + its `build.rs` generator — `svm.rs`/`vmx.rs`
   shrunk to the R0_5 mechanism surface; `RING0_COMPONENT_INVENTORY` +
   `UNSAFE_INVENTORY` refreshed; the TCB line count before/after
   recorded; the pin-accounting delta table landed; the surviving TCG
   grid re-run byte-identical as the non-regression floor.
5. The F-22-12 residual + F-22-1 dispositions (39.5) — the roadmap's
   named pair, dispositioned this phase.
6. The lifecycle fault-injection campaign (39.6): the Phase-35
   matrix under adversarial timing — the TCG-executable half lands
   on the emulated backend; the live-guest/storm half parks K
   verbatim.
7. The Navi33 policy relocation + doc tails + carries sweep (39.7):
   the DQ-38-7 carry reaches its owner phase — `pci/topology.rs`'s
   machine-specific candidate-discovery policy leaves the kernel per
   RING0_SCOPE; `IOMMU_STATE`/`HYPERVISOR_STATE`/`RING0_ROADMAP` tails;
   every open carry re-dispositioned.
8. Dispositions + hygiene (39.8) + the `39-rev` exit gate.

Rulings marked **PROPOSED** await architect ratification — see the
Sign-off block.

## Normative inputs (binding)

- The roadmap's Phase-39 text verbatim
  (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 510–533 — file
  absent at HEAD): *"Phase 39 — R0.11 security hardening + Ring-0
  device-model removal. Track: R0.11; RING0_SCOPE compliance. Why
  now: the attack surface has a new shape — a whole Linux guest,
  driven by the network, sits behind `vmm`'s exit handlers,
  virtqueue parsers and the passthrough window, and the kernel still
  carries the Phase-7-era in-kernel device models."* — **39.1**
  "THREAT_MODEL refresh: LDD as an adversary (guest-RAM TCB honesty
  row; what a compromised guest *can* reach — its devices' DMA
  within its `DmaDomain`, its vsock peer — and what it cannot)"
  (doc); **39.2** "External adversarial audit brief for: `vmm` exit
  dispatch, virtio-pci/virtqueue models, D3/N1 translation,
  `GMEM_MAP_IOMEM` + INV-PT-1, `VCPU_KICK` races, MSI-X table
  intercept" (doc → HOLD/CONFORMANT cycle); **39.3** "Fuzz plan
  executed: D3, N1, vsock frames, virtqueue descriptors, PCI config
  writes — harnesses under `conformance/fuzz/`, corpus committed"
  (H); **39.4** "**Remove** `hypervisor-linux-smoke`,
  `linux-guest-*`, `guest-control` in-kernel device models, embedded
  payload; `svm.rs`/`vmx.rs` shrink to R0_5 mechanism;
  RING0_COMPONENT_INVENTORY + UNSAFE_INVENTORY refreshed; TCB line
  count before/after recorded" (H+T); **39.5** "F-22-12 residual (no
  gs-relative access in syscall-exit-window handlers) and F-22-1
  (register-only replies) dispositioned" (H); **39.6**
  "Fault-injection campaign on lifecycle (Phase 35 matrix under
  adversarial timing)" (T+K). **Exit:** "audit CONFORMANT; in-kernel
  models gone; fuzzers green over a committed corpus; Tier claims
  unchanged (R0.11 forbids Tier 1 claims by itself)."
- The roadmap's 30.6 text verbatim (same file, row 222): *"Kernel
  side: `hypervisor-linux-smoke` and in-kernel device models marked
  **frozen/deprecated** in RING0_COMPONENT_INVENTORY; no new code
  there; removal is Phase 39"* — the freeze this phase executes.
- The roadmap's Phase-40/41/42 text (rows 534–596, same reach — read
  so 39 never swallows it): **40** is the ABI/wire freeze (syscall
  table final review incl. the ratification sweep, wire freeze for
  D3/N1/DDENV/`slot_layout`/`vbridge` v1, the `libveridian`
  wrapper-fidelity audit v2 closing F-22-9, the ABI-FREEZE-1.0
  snapshot + CI guard — 39 hardens and removes but never freezes);
  **41** is the Intel/AMD matrix (K-Intel/HW-Intel + the regression
  grid — nothing in 39 produces a Tier claim or runs Intel);
  **42** is Kernel-1.0 readiness (the gate audit, the TCB statement
  — 39.4's before/after count is *input* to 42.2, never a
  substitute; release engineering stays 42's).
- `docs/ring0/RING0_ROADMAP.md:25` — the R0.11 row verbatim:
  *"R0.11 | Security hardening | threat tests/fuzz plan | Tier 1
  claims"* (the blocker column: no Tier 1 claims out of this track
  alone); and :960 — *"the relocation of the machine-specific
  Navi33 candidate-discovery policy out of the kernel is
  Phase-39/R0.11 territory (DQ-38-7(a))"* — the carry's own doc
  names this phase its home.
- `docs/ring0/RING0_SCOPE.md` — the scope contract: the migration
  table rows ("Device emulation / Linux management: Temporário →
  Ring 3"; "Interrupts/APIC/timers: Topologia/policy fora"; "ACPI/PCIe:
  Política → serviço fora") and the explicit candidates list verbatim
  (:30–33): "Política Navi33: `kernel/src/pci/topology.rs:8-13`,
  símbolo `discover_gpu_candidates`; Framebuffer e serial:
  `kernel/src/framebuffer.rs`, `kernel/src/serial.rs`; Emulação
  UART/CMOS/PCI/ACPI PM guest: `vmx.rs:1930-2200` e
  `svm.rs:2046-2464`; Gestão payload Linux: `vmx.rs:1200-1608`,
  reutilizada por SVM em `svm.rs:1523-1555`" (line numbers are the
  audit baseline's; the base tree's equivalent regions are the
  removal surface — DQ-39-1's inventory).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-4's
  hostile-input rule verbatim (:85–90): *"The kernel therefore treats
  data crossing from the LDD (D3/N1 replies, virtqueue contents) as
  hostile input"* — the threat posture 39.1 lands as the named row,
  and the audit brief's D3/N1/virtqueue scope verbatim.
- `docs/ring0/THREAT_MODEL.md` — the current shape: assets,
  adversaries, trust boundaries, the R0.6 DMA attack-surface section
  (:30+) — 39.1 appends the LDD-as-adversary row to this surface
  (status tail convention; the file's normative body is never
  rewritten).
- `docs/ring0/IOMMU_STATE.md` — the gates table post-38: ownership
  (Partially — attach never reached under ptgpu, the 38.2b lane in
  flight), lifecycle (Partially), map/unmap (Partially — `iommu-program`
  gate), IOTLB (Partially — per-domain design-gated), **fault handling
  (Implemented — TCG-proven end-to-end, emulated VT-d, Phase 37)**,
  interrupt remapping (Missing), reset/quarantine (Partially),
  recovery (Missing), controlled HW test (Partially — host-gated).
  The F-15-x list: F-15-2/F-15-12 implementation/hardware-gated —
  nothing in 39 promotes a hardware gate.
- `docs/ring0/HYPERVISOR_STATE.md` — the parity matrix + every
  phase's status note (Phase-38 tail records the PS-bit leaf
  machinery landed-svm/compile-twin-vmx, DDENV v2, zero ABI rows);
  the doc 39.7 tails.
- `docs/ring0/UNSAFE_INVENTORY.md` — refreshed by 39.4 (the removal
  deletes the linux-guest regions' unsafe surface; the count is part
  of the TCB before/after record).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the provisional-row
  table (rows 71–79) — the phase consumes **zero** rows (P39-R5);
  rows 67–69 keep `SYS_ERR_DMA_UNSUPPORTED` per DQ-37-2(a), row 72
  stays A-30-1-parked (DQ-31-3 trigger unmet — no K box), rows 78–79
  reserved.
- The kernel-side removal-surface inventory (verified at base
  `a30cbb5`): `kernel/Cargo.toml` features `guest-control` (:100),
  `hypervisor-smoke` (:104 — boundary-adjacent, DQ-39-2),
  `hypervisor-linux-smoke` (:105), `linux-guest-debug` (:106),
  `linux-guest-embedded-payload` (:107); `kernel/src/main.rs`
  `:1394` the `launch_linux_guest_smoke` dispatch + `:1367` the
  `hypervisor` probe gate (the probe stays — R0_5 mechanism);
  `kernel/src/guest_control/` — `mod.rs` (20 lines), `state.rs`
  (12010), `wire.rs` (4325), `fuzz_harness.rs` (221,
  `#[cfg(test)]`), `wire-registry.toml` — the Phase-5 VGCP port,
  sealed source `veridian-guest-control-proto-sandbox @ b82993ae`,
  ~89 kernel-crate unit tests retire with it;
  `kernel/src/arch/x86_64/svm.rs` (4160 lines) — the linux-guest
  region ~:1900–3570: `launch_linux_guest_smoke` (:1901),
  `SvmLinuxUart`/`SvmLinuxUartEvent` (:1986–2190 — the 16550 model),
  `SvmLinuxPioState` (:2202–2316 — CMOS `0x70/0x71`, PCI `0xcf8`,
  ACPI-PM `0xc000..0xc00b`), `SvmLinuxMsrState` (:2316–2361),
  `SvmLinuxGuest` (:2361–2676 — `emulate_pio`/`read_msr`/`write_msr`),
  `SvmLinuxRunState` (:2798–2979), `prepare_vmcb_linux_guest`
  (:2979), `run_svm_linux_guest` (:3038 — the exit loop),
  `handle_svm_linux_{cpuid,ioio,msr,npf}_exit` (:3178–3417),
  `advance_svm_linux_guest_rip` (:3417), `svm_emulate_linux_cpuid`
  (:3435), `svm_cmos_value` (:3525), `svm_pci_config_absent_value`
  (:3544), `svm_is_mtrr_msr` (:3554), `svm_decode_first_marker`
  (:3562) — plus the consts (:171–205) and `LINUX_ASID` (:148);
  `kernel/src/arch/x86_64/vmx.rs` (4096 lines) — `MOCK_BZIMAGE`
  (:321+), `LinuxPayload`/`LinuxPayloadSource`/`embedded_linux_payload`
  (:1500–1560, `include!(OUT_DIR/linux_guest_payload.rs)`),
  `BzImageHeader`, `write_linux_boot_params` (:1609),
  `LinuxPayloadRange` + the validators (:1662–1823),
  `linux_cmdline_text` (:1823), `LinuxGuestLayout` (:1828),
  `PreparedLinuxGuest` (:1844), `prepare_linux_guest` (:1872),
  `prepare_real_linux_guest_for_backend` (:1896),
  `build_prepared_linux_guest` (:1911), the guest-emulation models
  (~:1930–2200 per RING0_SCOPE), `launch_linux_guest_smoke`
  (:2441–2532), the linux arms inside `handle_vmexit` (:2881);
  `kernel/build.rs` (:32–79) the embedded-payload generator;
  `tools/run-qemu-linux-kvm.sh:477` + `tools/validate_phase5_guest_
  control.sh` — the only tool surfaces touching the doomed features
  (DQ-39-4's dead-script disposition).
- The mechanism surface that **stays** (the boundary's kept half,
  verified at base): `svm.rs`/`vmx.rs`'s R0_5 machinery — the VMCB/
  VMCS builders, intercept bitmaps (`SvmInterceptBitmaps` :4082+),
  NPT/EPT walks incl. the A-38-1 PS leaves (`NPT_PS`/`map_ps_leaf`),
  `svm_vmrun_stub` (:3913 — the shared run stub `vm.rs:2161` calls),
  `vmlaunch_entry` (:3633), host-state save/restore
  (VMSAVE/VMLOAD), the CPUID/VM_CR probe (:1276–1364),
  `enable_svme`/`write_vm_hsave_pa`, `ensure_bsp_host_svm` (:4014),
  the guest-segment setters (:1429–1560), the exitcode readers
  (:1561–1573); `kernel/src/vm.rs` — the Vm/vcpu/Gmem objects, the
  `Vcpu::run` fold, the `VCPU_KICK` machinery (36.1), the `ModelOnly`
  host-test seam (`cfg(test)`-only — a door-test seam, not a device
  model); `kernel/src/virtio/` (9300 lines — core/queue/device/
  transport/`handoff.rs`/`boot_selftest.rs`): the Phase-4
  transport-neutral VirtIO port — the claim-authorized attach table
  (the 38.2b lane's live surface — boundary-named, never removed)
  and the PHASE4 boot provisioning the native `virtio_blk_driver`
  recovery path rides; `kernel/src/iommu/selftest.rs` — the gate-9
  controlled-test surface (mechanism, not a guest model);
  `kernel/src/pci/topology.rs` — relocation, not removal
  (DQ-39-5).
- The domain-side surface (verified at base): `vmm_smoke/` — Ring-3
  crate, deps `libveridian` only; `src/pt/` (mod + cfgshadow +
  barmirror + ioapic + msi + bookkeep + teardown — the invented
  passthrough models), `src/virtio/` (pci + queue + console + vsock
  + guestmem — the LDD virtio models), `src/vb1/` (codec + connector
  + pipe + session — the `vbridge` v1 codec), `src/boot/` (acpi +
  bzimage + entry + gdt + zeropage — the domain-side guest-boot
  machinery), `pt_leg.rs`, `main.rs`; `init/Cargo.toml` features
  `pt`/`ptvblk`/`ptgpu` (spec arming — `pt` byte-identical under
  each variant); `tools/run-*-tcg.sh` ×28 + `run-qemu-linux-kvm.sh`;
  `conformance/` (assist, blk, blk-tcg-client — **no `fuzz/` at
  base**); the kernel feature set the TCG milestones actually build
  (`r02b-i1-logical-topology,pci-program,iommu-program-confirm,
  hypervisor-svm` — verified in `tools/run-r38-2-tcg.sh:76` and
  `run-r37-2-tcg.sh:79`): **the milestones never consume the doomed
  features** — the removal's non-regression floor is the surviving
  grid re-run byte-identical.
- The host-test accounting at base (verified): r01a-host **zero**
  references to `launch_linux_guest_smoke`/`LinuxPayload`/`SvmLinux*/
  `guest_control` symbols; **13** source-path references into
  `svm.rs`/`vmx.rs` (mechanism pins — re-anchor candidates, never
  silently broken); `guest_control`'s ~89 `#[cfg(test)]` bodies
  retire with the module; `cargo check -p veridian-kernel --target
  x86_64-unknown-none` must stay clean on every step.
- `kernel/logs/r38-k/NOTES.md` + `kernel/logs/r38-hw/NOTES.md` — the
  parked inventory 39 inherits verbatim (see Carries): the promoted
  K set (K-1..K-5, §9.5, F-22-9, 31-K1..6, 32-K1..5, 33-K1..3,
  34-K1, 35-K1, 36-K1..4, K-36-1/2, 37-K1/2, 38-K-1..4) and the
  38-HW-1..4 campaign legs (the RX 7600 provisioning flag front and
  center — P38-R6 carries verbatim).
- `kernel/src/arch/x86_64/syscall.rs:143,194` + `context.rs:270` —
  F-22-12's invariant sites verbatim ("no gs-relative access in the
  syscall-exit-window handlers"); `docs/ring0/R0_E1_RING3_ABI_
  CONTRACT.md:530` — F-22-1's formal deferral (ADR-0010
  register-only replies) — 39.5's named subjects.
- `tools/linux-guest/` — **landed at 38.6** (Buildroot recipe,
  host-built to completion, `bzImage` sha256 `b04fa054…`,
  `initramfs.cpio` `2241508d…`, linux 7.1.13) — the boot leg stays
  38-K-2; the recipe is build tooling, never an in-kernel model
  (the 38-plan's recorded distinction — the removal boundary keeps
  it clean).

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) — trigger still unmet (no K box) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 + A-38-1 | 32/38 | ALLOCATED — contract text amended by A-38-1 (chunk mint {12,21,30} + leaf levels; DDENV v2) |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | ALLOCATED |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | ALLOCATED |
| 77 | `SYS_INTERRUPT_MSI_BIND` | A-36-2 | 36 | ALLOCATED |
| 78–79 | reserved | — | — | never allocate without an amendment |

**Zero ABI rows consumed.** The phase deletes kernel-internal
surface only — no door changes, no new verbs, no contract text. If a
removal leg ever reaches a door signature it stops and files an
amendment — the boundary ruling (P39-R2) makes that a hard refusal,
never a silent edit. Rows 67–69 stay `SYS_ERR_DMA_UNSUPPORTED`
verbatim; row 72 stays named-reserved; rows 78–79 stay reserved.

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P39-R1 | Enter on the Phase-38-substantially-landed base (`a30cbb5` or later — 38.2b/38.8/38-rev in flight at branch time; the base advances to whatever `hoplite/parion-f1e092d0` carries at implementation time). P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7/P34-R1..R5/P35-R1..R5/P36-R1..R6/P37-R1..R8/P38-R1..R8 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails excepted). The park doctrine carries — every HW/guest-executing leg is recorded run-ready in `kernel/logs/r39-hw/NOTES.md` / `kernel/logs/r39-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P39-R2 | **The removal boundary is verdict-named, per-surface.** Every surface inside the audited inventory lands a row in the milestone's accounting table with one of four verdicts — **removed** / **relocated-to-X** (target named) / **kept-mechanism** / **kept-test-infrastructure** — and the row records the reason. Nothing is deleted silently, nothing survives silently: the roadmap's named set (`hypervisor-linux-smoke`, `linux-guest-debug`, `linux-guest-embedded-payload`, `guest-control`, the embedded payload + its generator, the svm.rs/vmx.rs linux-guest regions) is removal verbatim; the boundary-adjacent surfaces (`hypervisor-smoke`'s synthetic guest, `iommu/selftest`, `virtio::boot_selftest`, the kernel virtio transport core, `pci/topology.rs` policy, `framebuffer.rs`/`serial.rs`) each land their own verdict under DQ-39-1/DQ-39-2 — the 38.2b in-flight handoff machinery (`kernel/src/virtio/handoff.rs` + `vmm_smoke`) is mechanism, never inside the boundary, and the removal lane never touches it. |
| P39-R3 | **The suite-count convention records, never immortalizes.** The "count never decreases" floor means coverage is never silently lost — its honest form under a removal phase is the **delta table**: every retired test named with its subject's removal, every source pin re-anchored to the post-removal file:line (the 13 svm/vmx path references get new anchors, never stale ones), the kernel-crate unit tests inside `guest_control/` (~89 bodies) retire with their module and are named, and the before/after counts land in the ledger verbatim. A pin may never be kept green against code that no longer exists; a count may move down only through named rows. The r01a-host floor re-baselines at the removal commit with the delta published — downstream phases compare against the new floor honestly. |
| P39-R4 | **Class honesty per R-LDD-9.** Removal is **H**-verified (the features die, `cargo check` stays clean, the inventories refresh, the suite re-baselines under P39-R3) and **T**-verified where the surviving surface re-runs — the `pt`/`ptvblk`/`ptgpu` TCG grid on the surviving feature set (`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm`) proves the kept mechanism byte-identical, and 39.6's lifecycle matrix runs its emulated half. No guest executes under TCG (MissingInvariantTsc — DQ-29-1's answer stands); every guest-executing or silicon leg is K/HW-parked run-ready verbatim; a leg never promotes by class. |
| P39-R5 | **Zero ABI rows; zero contract text.** The phase removes kernel-internal surface and refreshes inventories — the door table is untouched. If any leg reaches a door signature, a wire shape, or a contract clause it refuses and files the finding — 40 owns the freeze, 39 never pre-stages it. Rows 67–69/72/78–79 stay verbatim. |
| P39-R6 | **The fuzz plan is executed, not authored.** `conformance/fuzz/` gains harnesses over the roadmap's named surfaces — D3, N1, vsock frames, virtqueue descriptors, PCI config writes — every harness host-executable on this box, every corpus committed, every run green. `guest_control`'s own `fuzz_harness` corpus knowledge is mined for cases before the module dies (the wire format dies; the hostile-input cases that apply to surviving parsers carry). A harness that cannot run here is a doc row — never claimed. |
| P39-R7 | Lane discipline (P38-R7 shape carried): one commit per step `phase39 39.X:`; sidecar per step `kernel/logs/solo-integration/r39-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (39.1 `docs/` + `kernel/docs/` status tails; 39.2 doc; 39.3 `conformance/fuzz/` + host harness; 39.4 `kernel/src` + `kernel/Cargo.toml` + `kernel/build.rs` + `tools/` dead-script dispositions + inventories; 39.5 `kernel/src/arch/x86_64/syscall.rs`/`context.rs` region + pins; 39.6 `vmm_smoke` + runners + logs; 39.7 `kernel/src/pci/` relocation + `docs/` tails; 39.8 dispositions). |
| P39-R8 | The phase's exit gate is **39-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* the H/T legs green; K/HW legs pending never block close. The roadmap's "audit CONFORMANT" exit cell is the *external cycle's* verdict — this phase delivers the brief and the recorded HOLD honestly; a CONFORMANT is only ever claimed when the external cycle returns it. |

## Amendments named by this plan

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | named, not consumed | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |
| — none consumed — | — | The phase consumes zero ABI rows; no amendment is drafted. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 39.1 | **THREAT_MODEL refresh — the LDD-as-adversary row (doc).** `docs/ring0/THREAT_MODEL.md` gains the Phase-39 status section (status tail convention — never a rewrite of the normative body): the LDD named as an adversary class verbatim per the roadmap — the guest-RAM TCB honesty row (what the kernel must never trust about guest RAM: it is the adversary's own address space — the door layer's reads of DDENV/virtqueue/cfg contents are hostile-input verbatim per R-LDD-4), the compromised guest's reach (its devices' DMA within its `DmaDomain` — INV-PT-1's bookkeeping is the containment the fault verdict exercises; its vsock peer; the services it publishes) and its boundary (other domains' memory, undelegated caps, the kernel, other devices — the 39.2 brief cites this row as the adversary definition). Cross-references: the 37.2 containment verdict (the emulated proof that the boundary's DMA half holds), the audit brief's scope. | doc | — |
| 39.2 | **The external adversarial audit brief (doc → HOLD/CONFORMANT).** The brief authors the roadmap's scope verbatim: `vmm` exit dispatch (the domain-side exit handlers + the door layer's `VCPU_RUN` fold — what a guest-controlled exit stream can ask for), the virtio-pci/virtqueue models (`vmm_smoke/src/virtio/` — the split-queue descriptor walk under hostile indices/lengths), the D3/N1 translation (the wire surfaces the LDD publishes — the hostile-input rule's concrete form), `GMEM_MAP_IOMEM` + INV-PT-1 (the IoMem claim → guest-NPT-map → identity-DMA triangle — what a lying record or racing unmap buys the adversary), `VCPU_KICK` races (the 36.1 latch/IPI/fold surface under adversarial timing), the MSI-X table intercept (the claimed-IoMem table walks — row-77 binds over adversary-written tables). Each scope item cites its file:line + the pins/logs that already cover it + the named gaps. The brief lands as a doc artifact (e.g. `docs/audits/AUDIT-BRIEF-PHASE39-39.2.md` or the audit surface's convention); the HOLD state is recorded; the CONFORMANT cycle is the external pass — never fabricated (P39-R8). | doc | 39.1 |
| 39.3 | **The fuzz plan executed (H).** `conformance/fuzz/` authored (absent at base): host-side harnesses over the roadmap's named surfaces — the D3 wire decode (the blk/service wire the LDD consumes), the N1 net-provider surface, vsock frames (`vmm_smoke/src/virtio/vsock.rs` — r31_4's pinned parser is the corpus's seed), virtqueue descriptors (the `virtio/queue` chain/desc/layout machinery — descriptor-table hostile shapes), PCI config writes (the cfg-shadow's write-whitelist/drop-histogram surface). Corpus committed per harness; each harness runs green in the host suite or as a named standalone runner (`tools/` convention). `guest_control`'s `fuzz_harness` (221 lines, `#[cfg(test)]`) is read for transferable corpus cases before 39.4 retires it — wire-format dies, hostile-input cases over surviving parsers carry. Findings land as findings (a red fuzz run is a defect report, dispositioned — never fixed silently inside a fuzz step). | **H** | — |
| 39.4 | **The removal (H+T) — the roadmap's named set executed under P39-R2/P39-R3.** Delete the named set: `kernel/Cargo.toml` drops `guest-control`, `linux-guest-debug`, `linux-guest-embedded-payload`, `hypervisor-linux-smoke` (and `hypervisor-smoke` per DQ-39-2's disposition); `kernel/src/guest_control/` removed whole (16,576 lines + `wire-registry.toml`); `kernel/src/main.rs` drops the `hypervisor-linux-smoke` dispatch arm (:1394–1420) and the `guest_control` module declaration (:42–44); `kernel/build.rs` drops the embedded-payload generator (:32–79); `svm.rs` loses the linux-guest region (~:1900–3570 — the launch machinery, `SvmLinuxUart`/`SvmLinuxPioState`/`SvmLinuxMsrState`/`SvmLinuxGuest`/`SvmLinuxRunState`, `prepare_vmcb_linux_guest`, `run_svm_linux_guest`, the `handle_svm_linux_*` exits, the `svm_*` linux helpers) + the UART/CMOS/PCI/ACPI consts + `LINUX_ASID`, shrinking to the R0_5 mechanism list verbatim; `vmx.rs` loses `MOCK_BZIMAGE`, the `LinuxPayload`/`embedded_linux_payload` machinery, the layout/validators/`prepare_*_linux_guest` surface, the guest-emulation models, `launch_linux_guest_smoke`, and the linux arms inside `handle_vmexit`. `RING0_COMPONENT_INVENTORY` + `UNSAFE_INVENTORY` refreshed (status tails — the VMX/SVM rows' unsafe counts drop verbatim); the TCB line count before/after recorded per file. The **pin delta table** lands: the retired kernel unit tests named, the 13 svm/vmx source-path pins re-anchored, the r01a-host floor re-baselined. The **T half**: the surviving TCG grid (`pt`, `ptvblk`, `ptgpu` × `intremap`{1,0}) re-runs byte-identical on the surviving feature set — the kept-mechanism non-regression proof; the dead tool scripts' disposition lands per DQ-39-4. | **H+T** | 39.1–39.3 (the pins/fuzz seeds they establish), DQ-39-1/2 dispositions |
| 39.5 | **F-22-12 + F-22-1 dispositioned (H).** The roadmap's named pair: **F-22-12** — the residual invariant ("no gs-relative access in the syscall-exit-window handlers", `syscall.rs:143,194` + `context.rs:270` sites) gets its terminal disposition: either pinned host-structural (a source pin over the exit-window region proving the no-gs-relative reach) or dispositioned documented-accepted with the residual named verbatim — never silently carried again; **F-22-1** — the register-only-replies deferral (ADR-0010, `R0_E1:530`) dispositioned: it stays a formal deferral *named at its owner* (the ABI freeze's venue is 40.2's wire review — this phase records the deferral's disposition and its owner row, it does not change the ABI). Both land as ledger verdicts + pins where pinnable. | **H** | — |
| 39.6 | **The lifecycle fault-injection campaign (T+K).** The roadmap's "Phase 35 matrix under adversarial timing" — the lifecycle surface under injected faults: refused/mid-fail drain legs (the 35.1/35.2 chain — `release_held_binding`/`drain_held_binding`/`disarm_queue_for_bdf`/`revoke_domain_mappings`/bounded probe/`detach_and_deprogram`), quiesce refusals (`Quarantined` not quiesceable — 37.2's verdict), gen-2 re-claim races, teardown-under-fault orderings — the emulated VT-d backend drives what TCG can (door-level refusal lattices, the fault-probe shapes); the adversarial-timing cells that need real concurrency or a running guest park verbatim into `r39-k` (the storm evidence stays TCG-unreachable — `-smp`/MissingInvariantTsc, the same bound 37-K1/37-K2 carry). | **T+K** | 39.4 (the grid it re-runs survives removal) |
| 39.7 | **Navi33 relocation + doc tails + carries sweep (doc + structural H pins).** (i) **The DQ-38-7 carry's owner phase**: `kernel/src/pci/topology.rs`'s machine-specific policy surface (`NAVI33_DEVICE_IDS`, `discover_gpu_candidates`, `GpuConfidence`, `MAX_GPU_CANDIDATES`) relocates out of Ring 0 per RING0_SCOPE — destination per DQ-39-5 (a host-side tool/the platform-adapters edge/wherever its consumer lives); the kernel keeps mechanism only (BDF enumeration, the claim surface); `HARDWARE_SUPPORT_POLICY`'s Phase-38 record updates to the post-relocation truth. (ii) `IOMMU_STATE`/`HYPERVISOR_STATE` Phase-39 status tails (the removed surface + the re-baselined suite + zero rows; no gate disposition flips — hardware gates stay verbatim). (iii) `RING0_ROADMAP` Phase-38 close-out + Phase-39 direction sentence. (iv) Carries sweep — every open row re-dispositioned (the carries table). Pins `r39_7` (structural). | doc + **H** | 39.4 |
| 39.8 | **Dispositions + hygiene.** (i) 39.1–39.7 minors absorbed verbatim; (ii) the 38-in-flight rows (38.2b attach-completion, 38.8, 38-rev) noted verbatim at whatever state the branch carries; (iii) the orphaned linux-guest K legs' re-point records land per DQ-39-9; (iv) ledger completeness sweep. Pins `r39_8` (structural). | **H**+doc | 39.1–39.7 |
| 39-rev | **Internal adversarial + fidelity review** (the exit gate — P39-R8): the removal's honesty (does every removed line have a verdict row? does anything guest-serving remain behind a surviving feature? do the svm.rs/vmx.rs remnants contain only R0_5 mechanism — VMCB/VMCS/intercepts/NPT-EPT/run-stub/host-state?); the accounting's honesty (the delta table's rows all real; no stale anchors; the count's movement fully named); the fuzz corpus's honesty (harnesses actually run; committed corpus non-empty; findings never laundered); the audit brief's scope fidelity (every roadmap-named surface present; no claimed CONFORMANT); the boundary verdicts' honesty (mechanism kept because it's mechanism — never because removing it was hard). | review | 39.1–39.8 |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `virtio`/`hypervisor-svm` where the leg
needs it) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2515/0/19 + 19 doctests** at
`a30cbb5`; the suite count's honest accounting is P39-R3 (the delta
table — never a silent move).

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| The promoted K-leg inventory (K-1..K-5, §9.5, F-22-9, 31-K1..6, 32-K1..5, 33-K1..3, 34-K1, 35-K1, 36-K1..4, K-36-1/2, 37-K1/2, 38-K-1..4) | r38-k promotion chain | **Carried verbatim** — the r39-k record re-promotes the full inventory; the legs whose subject machinery dies at 39.4 (the in-kernel linux-guest legs, where they exist) get re-point records per DQ-39-9 — re-pointed at the domain-side path or closed-as-moot, each named. (Re-dispositioned at 39.7 — carried verbatim: the r39-k re-promotion belongs to 39.6's lane; the DQ-39-9 re-point records are 39.8's named deliverable; nothing claimed, no leg dropped.)  (Re-dispositioned at 39.8 — **landed this row** — the DQ-39-9(a) re-point records appended verbatim at the END of `kernel/logs/r37-k/NOTES.md` + `kernel/logs/r38-k/NOTES.md` (6 legs closed-as-moot, 11/12 re-pointed per inventory; r39-k's table stands as the promoted twin). No leg points at deleted machinery) |
| The 38-HW campaign (38-HW-1..4: RX 7600 provisioning flag, the GPU claim surface on silicon, `amdgpu`+monitor+xHCI, the reset-behaviour policy) | r38-hw / roadmap 38.3 | **HW-parked verbatim** — cross-referenced to `r37-hw`, the P38-R6 provisioning flag carried front and center (no leg ever plans a run that takes the owner's display); nothing in the removal touches a hardware leg's subject. (Re-dispositioned at 39.7 — HW-parked verbatim: run-ready stands; the 39.7 relocation names the campaign the policy's consumer (`tools/navi33_candidates.py` exists for its GPU-selection step) — the legs themselves stay unrun; P38-R6 front and center.)  (Re-dispositioned at 39.8 — HW-parked verbatim — unchanged; run-ready stands; P38-R6 front and center) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box); the append point stays reserved. (Re-dispositioned at 39.7 — parked: trigger unmet; row 72 untouched.)  (Re-dispositioned at 39.8 — parked — trigger unmet (still no K box); row 72 untouched) |
| Rows 67–69 / 78–79 | DQ-37-2(a) / allocation table | **Reserved verbatim** — zero rows consumed this phase (P39-R5). (Re-dispositioned at 39.7 — held: 39.1–39.7 consumed zero ABI rows.)  (Re-dispositioned at 39.8 — held — the whole phase consumed zero ABI rows; P39-R5 kept through 39.8) |
| `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening — IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — an R0_6 amendment; the HW campaign decides whether IR space ever exceeds sid space. (Re-dispositioned at 39.7 — unchanged verbatim.)  (Re-dispositioned at 39.8 — unchanged verbatim — an R0_6 amendment; the HW campaign decides) |
| G-19-1 reclaim thread (dedicated reclaim context; storm evidence) | P19/P20; DQ-35-2(a) | **Carried, unchanged** — the storm evidence cannot exist on this box (TCG MissingInvariantTsc; `-smp` unreachable); K/HW-parked. (Re-dispositioned at 39.7 — carried unchanged: the substrate bound stands.)  (Re-dispositioned at 39.8 — carried unchanged — the substrate bound stands (TCG MissingInvariantTsc; `-smp` unreachable)) |
| m-36-2 — the MSI(`0x05`) dead letter | 36-rev corrective | **Still closed verbatim** — the ptgpu set carried no `0x05` cap (38.7's confirmed record); re-opens only when a device requires the MSI message-write path — the silicon reading is the 38-HW leg's subject. (Re-dispositioned at 39.7 — still closed: sealed verbatim.)  (Re-dispositioned at 39.8 — still closed — sealed verbatim) |
| MSI delivery on real silicon | roadmap 36 exit / 37.5 / 38.7 | **Carried verbatim** — the TCG arm recorded; delivery never observed (DQ-36-7 floor); 38-K-3/38-HW stay run-ready. (Re-dispositioned at 39.7 — carried verbatim: the DQ-36-7 floor stands.)  (Re-dispositioned at 39.8 — carried verbatim — the DQ-36-7 floor stands; 38-K-3/38-HW stay run-ready) |
| F-15 — the AMD-Vi backend gap (blocked-DTE `Ok(())`, no event-log drain, no `IntRemapEn`; `amd_vi.rs` targets QEMU-10.x) | prior | **Unchanged** — the parked campaign's verbatim substance; nothing in 39 promotes a hardware gate. (Re-dispositioned at 39.7 — unchanged: no hardware gate promoted this phase.)  (Re-dispositioned at 39.8 — unchanged — no hardware gate promoted this phase) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13; 28.6 deferrals; F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open — carried unchanged**; the removal surface touches none of them. (Re-dispositioned at 39.7 — left open unchanged: nothing ratified them.)  (Re-dispositioned at 39.8 — left open unchanged — nothing ratified them) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K/HW substrate / user-owned. (Re-dispositioned at 39.7 — unchanged verbatim.)  (Re-dispositioned at 39.8 — unchanged verbatim — same missing K/HW substrate / user-owned) |
| **F-22-12** (`DmarHwSmoke` — the gs-relative exit-window residual) | P22 / roadmap 39.5 | **Dispositioned this phase — 39.5's named subject** (terminal disposition: pinned host-structural or documented-accepted, never silently carried). (Re-dispositioned at 39.7 — **discharged at 39.5, terminal**: verdict (a) landed — the no-gs-relative invariant pinned host-structural over the exit-window sites + the reachable-set sweep; `r39_5` pins hold.)  (Re-dispositioned at 39.8 — discharged at 39.5, terminal — the pin stands) |
| **F-22-1** (register-only replies, ADR-0010) | P22 / roadmap 39.5 | **Dispositioned this phase — 39.5's named subject** (stays a formal deferral named at its owner — the freeze is 40's venue). (Re-dispositioned at 39.7 — **landed-in-39.5, carried-to-40.2**: the ADR-0010 deferral stands verbatim, named at the ABI freeze's wire review; zero contract text touched.)  (Re-dispositioned at 39.8 — **closed at its named owner** — 40.2's wire review discharged it ratified-as-is (DQ-40-2(a)); the carry resolved inside the owner phase it was carried to) |
| **G-19-2b** | P19 | **Left open** — same venue as before (39.5's sweep may note it; it is not the roadmap's named pair). (Re-dispositioned at 39.7 — left open unchanged: not the named pair; same venue.)  (Re-dispositioned at 39.8 — left open unchanged — same venue) |
| n-32-1/n-32-2 (IOAPIC eoi/masked-edge; straddling cfg writes; flat-file IOAPIC shape) | 32-rev | **Carried verbatim** — K-settled at first K boot. (Re-dispositioned at 39.7 — carried verbatim.)  (Re-dispositioned at 39.8 — carried verbatim — K-settled at first K boot) |
| n-34-2 in-flight-DMA residual (VT-d invalidation does not fence posted writes) | 34-rev | **Unchanged** — documented-unfenceable; the bounded-poll + fault-probe posture stands. (Re-dispositioned at 39.7 — unchanged: documented-unfenceable accepted verbatim.)  (Re-dispositioned at 39.8 — unchanged — documented-unfenceable accepted verbatim) |
| Claim-window/claim-span contract class | P33-R4 / 36.2 | **Held** — 38.2's `VMM_CLAIM_SPAN` 32..160 re-declaration is the contract machinery doing its job; the removal touches no spec surface. (Re-dispositioned at 39.7 — held: 39.7's relocation touches no spec surface either.)  (Re-dispositioned at 39.8 — held — nothing this phase touched spec surface) |
| **Navi33 policy surface** (`pci/topology.rs` — `NAVI33_DEVICE_IDS`/`discover_gpu_candidates`/`GpuConfidence`/`MAX_GPU_CANDIDATES` — machine-specific, must leave the kernel per RING0_SCOPE) | RING0_SCOPE / DQ-38-7(a) / RING0_ROADMAP:960 | **Reaches its owner phase** — 39.7 relocates the policy out of Ring 0 (destination per DQ-39-5); the kernel keeps mechanism only. (Re-dispositioned at 39.7 — **discharged, relocated** per DQ-39-5(a): `tools/navi33_candidates.py` is the policy's home — the r38-hw campaign's GPU-selection step is the named consumer, so relocation (not deletion) is the verdict; the kernel keeps BDF enumeration + the claim surface only.)  (Re-dispositioned at 39.8 — discharged at 39.7, relocated — stands) |
| The `vbridge` daemon source (authored-but-unexecutable is the DQ-30-3 dead-code shape) | DQ-31-8 / DQ-30-3 | **Carried** — the recipe half discharged at 38.6; the daemon source still does not exist (`VBRIDGE_ELF` staging supported in-tree, the absence recorded verbatim); authoring it unexercised stays the DQ-30-3 shape — rides to the first K-capable phase (38-K-2's peer). (Re-dispositioned at 39.7 — carried: the source stays absent, `VBRIDGE_ELF` staged never fabricated.)  (Re-dispositioned at 39.8 — carried — the source still absent; `VBRIDGE_ELF` staged never fabricated; rides to the first K-capable phase) |
| The in-init fb+PS/2 shell (the display-profile fixture — the input/display-adjacent carry) | TRACK-U / 36.7 sweep | **Carried** — the display-profile fixture verbatim (ARCH-DECISION-5's U4 row); input/display never exported over the vsock/LDD surface (the 38.5 record); never a consumer of an exported guest display. (Re-dispositioned at 39.7 — carried: the display-profile fixture verbatim.)  (Re-dispositioned at 39.8 — carried — the display-profile fixture verbatim) |
| **38.2b — the ptgpu attach-completion** (the milestone's `attach refused Door rc=0xfffffffffffffff8` / `VirtioDevice entry not found` — `kernel/src/virtio/` handoff registration + `vmm_smoke/`) | 38.2 flag / in flight at base | **In flight at base — carried verbatim** — the parallel lane owns that file set; this phase's removal boundary never covers the handoff machinery (P39-R2: mechanism, not a guest-serving model); the plan never claims `attach=Ok` before the lane lands it. (Re-dispositioned at 39.7 — **landed, closed**: `fe000f6e`, merged `150a230c` — `attach=Ok`/`detach=Ok` on the ptgpu set; in base at this lane's branch.)  (Re-dispositioned at 39.8 — landed, closed — `fe000f6e`/`150a230c` stand) |
| **38.8 + 38-rev** (the phase-38 dispositions + internal review) | in flight at base | **Noted, not gated** — recorded verbatim at whatever state the branch carries; 39's plan is independent of their landing order (P39-R1). (Re-dispositioned at 39.7 — **landed, closed**: 38.8 `0978ca22` + 38-rev SOUND `256bbef8` (0c/0M/2m/2n) — both in this lane's base.)  (Re-dispositioned at 39.8 — landed, closed — `0978ca22` + SOUND `256bbef8` stand) |
| The linux-guest K legs orphaned by the removal (the in-kernel `hypervisor-linux-smoke` legs — 31-K*'s original form) | the removal itself | **Re-pointed per DQ-39-9** — the guest-boot legs the LDD still owns live under the domain-side path (`vmm_smoke` booting the `tools/linux-guest` image — 38-K-2's form); the records name each leg's disposition, never silently drop one. (Re-dispositioned at 39.7 — carried: the DQ-39-9 re-point records are 39.8's named deliverable (iii); nothing dropped here.)  (Re-dispositioned at 39.8 — **landed this row** — (ii) executed: the per-leg DQ-39-9(a) tables appended verbatim at r37-k + r38-k END; every orphaned leg named at its surviving carrier or closed-as-moot; nothing silently re-carried) |
| `hypervisor-smoke` (the synthetic real-mode guest — `launch_smoke_guest`/`prepare_vmcb_*_smoke`/`run_svm_smoke_guest` + the vmx twin) | the inventory | **Boundary-named — DQ-39-2** — not in the roadmap's verbatim set; dispositioned at 39.4 with its own verdict row, never silently kept or silently removed. (Re-dispositioned at 39.7 — **discharged, removed-with-the-era at 39.4** per DQ-39-2(a): the synthetic real-mode guest + its exit arms are gone; the verdict row is recorded in `r39-4-removal.cmd.txt`.)  (Re-dispositioned at 39.8 — discharged, removed-with-the-era at 39.4 — stands) |
| The dead tool scripts (`tools/run-qemu-linux-kvm.sh:477`'s doomed features; `tools/validate_phase5_guest_control.sh`) | the removal | **Dispositioned at 39.4 per DQ-39-4** — retire or re-point at the domain-side machinery; a runner that exercises dead features cannot stay. (Re-dispositioned at 39.7 — **discharged at 39.4** per DQ-39-4(a): `validate_phase5_guest_control.{sh,ps1}` retired; `run-qemu-linux-kvm.sh`/`run-qemu.ps1` re-pointed.)  (Re-dispositioned at 39.8 — discharged at 39.4 — stands) |
| **The external audit cycle** (39.2's brief → the HOLD/CONFORMANT pass) | 39.2 / DQ-39-7(a) | **Carried — HOLD stands** (row added at the 39.7 sweep): `docs/audits/AUDIT-BRIEF-PHASE39-39.2.md` delivered; the external pass returns CONFORMANT or findings — never fabricated (P39-R8); the exit cell records "audit: brief delivered, cycle pending" honestly.  (Re-dispositioned at 39.8 — carried — HOLD stands verbatim; the exit gate is 39-rev's venue (audit: brief delivered, cycle pending)) |
| **`IPC_TIMEOUT_ARMED` COM1 print throttle** (the kernel's armed-wait print floods COM1 under TCG IPC) | TRACK-U disp. 4 / PLAN-PHASE38 38.8 | **Carried-to-39.8 verbatim** (row added at the 39.7 sweep — 38.8 named this phase's sweep its owner): a debug-output throttle, not mechanism; the shell-side RX_POLL self-throttle stands; 39.8 owns the functional question.  (Re-dispositioned at 39.8 — **DISCHARGED — landed-closed `1b09b7e1`**: the armed line emits once per door at the IPC door's own boundary carrying `door=<name> ep=<cptr> domain=<vspace-root>` verbatim — named-honest: the domain's name lives in init's proc table, unreachable without a `SYS_DEBUG_*` door (R-U-6), so the tag is the arming thread's VSpace root (the kernel-side domain identity) + the door + the EP cptr the dispatcher resolves; TCG-proven on the r28-svc scripted leg (evidence in the r39-8 sidecar); repeat arms through the same door throttle silent; REFUSED stays per-event; the shell-side RX_POLL self-throttle record stands) |
| **`is_address_in_usable_ram`'s unchecked `phys+size` add** (a wrapping retype phys panics debug builds before the invalid-window belt) | 38.3 observation / 38-rev fidelity note | **Carried-to-39.8 verbatim** (row added at the 39.7 sweep): the 38-rev record (SOUND, `256bbef8`) keeps it a fidelity note — never fixed silently in a doc lane; 39.8's minor-absorption sweep owns it.  (Re-dispositioned at 39.8 — **DISCHARGED — landed-closed `1b09b7e1`**: the window end is `checked_add` — a wrapped end is not-usable, never the false-positive window; r38_3's stale comment updated verbatim) |
| **F-40-1-5** (`SYS_VIRTIO_DMA_UNMAP` never clears the recorded `entry.window` — `virtio/handoff.rs:317` `get_or_insert` residual) | Phase-40.1 audit / ABI-FREEZE-1.0:332 known-divergence clause | **Carried-to-owner at 39.8** — the 41.x follow-up the freeze doc's known-divergence clause already names verbatim (pinned as-is inside the freeze; a corrective row may rewrite the residual's lifecycle in a later phase) + the 40.4 flag's verbatim name |
| **F-40-3-1** (`tcb_configure` can't express the frozen R9=`initial_rdi` — init's private `tcb_configure_rdi` at `init/src/runtime.rs:533` is a live bypass) | Phase-40.3 audit | **Carried-to-owner at 39.8** — the 40.4 flag names it verbatim: amendment-or-fix-lane work (a `tcb_configure_rdi`-style sibling or a widened wrapper — a post-freeze 41.x row) |
| **F-40-3-3** (`ipc_send` returns `()` — the row-1 wake/copyout RAX out codes swallowed; F-40-3-4's `print` fold-in rides with it) | Phase-40.3 audit | **Carried-to-owner at 39.8** — same owner the 40.4 flag names: amendment-or-fix-lane work, a post-freeze 41.x row |
| **m-38-2** (DDENV corroborate keys `dma_authority_slot` on `has_dma_scope` — `ddenv.rs:351-355`, `inventory.rs:267-271` — while the claim mints it on `dma_scope && dma_covered` at `space.rs:2909`; the one-slot occupancy swap on an uncovered-but-scoped record) | 38-rev minor | **Carried-to-owner at 39.8** — **Phase 41 DQ-41-3 (41.5)** verbatim (the owner 40.7's sweep named — amendment-class: the DDENV schema froze verbatim at 40.2, so the fix rides the amendment gate; fail-closed downstream at `ddenv-window-incomplete`, unreachable on TCG, pre-existing v1 shape) |
| **FINDING-39-6-1** (the attach door's missing lifecycle gate — Created\|Active attachable) | 39.6 audit leg | **Landed-closed — `0fb6ee8`** (39.6-corr, in this lane's base); recorded verbatim at 39.8's sweep |
| **FINDING-39-6-2** (`post_containment_confirmed` seeding on the quiesce door) | 39.6 audit leg | **Landed-closed — `0fb6ee8`** (39.6-corr, in this lane's base); recorded verbatim at 39.8's sweep |
| **m-38-1** (`HYPERVISOR_STATE.md`:445-448's "128 × 2 MiB chunks" arithmetic misattached to the TCG-exercise sentence) | 38-rev minor | **Record-only at 39.8** — the prose disposition landed on this sweep's HYPERVISOR_STATE tail touch; the arithmetic stands recorded in the tail verbatim |
| **The r39_7 END-pin stale-refresh** (the 39.6-corr ledger row landed after `| 39.7 |` without a pin refresh — `doc_tails_and_carries_record_the_39_7_state` failed at this lane's base) | this phase's merge ordering | **Record-only at 39.8** — refreshed at `1b09b7e1` per the 37.6 stale-pin convention (later-step rows only may follow 39.7's); flagged for 39-rev verbatim |

## Design questions (provisional — flagged for architect disposition)

- **DQ-39-1 The removal boundary — the exact set.** **(a) the
  roadmap-verbatim set — recommended**: `hypervisor-linux-smoke`,
  `linux-guest-debug`, `linux-guest-embedded-payload`, `guest-control`
  (features + `kernel/src/guest_control/` whole + the embedded
  payload + its `build.rs` generator + the `main.rs` dispatch arms)
  and the svm.rs/vmx.rs linux-guest regions (the launch machinery,
  the guest-serving device models — UART/CMOS/PCI-CF8/ACPI-PM/MTRR,
  the payload machinery incl. `MOCK_BZIMAGE`, the `handle_*_linux_*`
  exit arms) — svm.rs/vmx.rs shrink to the R0_5 mechanism list
  verbatim. **(b) the extended set** — additionally removes
  `hypervisor-smoke`, `iommu/selftest`, `virtio::boot_selftest`,
  the kernel virtio transport core — rejected as over-reach: none
  is a guest-serving device model (the smoke guest is a synthetic
  guest harness; the selftest is the gate-9 surface; boot_selftest +
  handoff are the boot-transport/attach mechanism the claim doors
  ride — 38.2b's live surface); RING0_SCOPE's complaint is
  guest-serving emulation, not kernel mechanism. **(c) the narrow
  set** — features/payload stay, only `guest_control` dies —
  rejected: the roadmap's own list names the wider set verbatim.
- **DQ-39-2 `hypervisor-smoke`'s disposition.** The synthetic
  real-mode smoke guest (`launch_smoke_guest`,
  `prepare_vmcb_{minimal,synthetic}_smoke`, `run_svm_smoke_guest`,
  the `handle_svm_{cpuid,ioio,npf}_exit` arms) — the roadmap names
  `hypervisor-linux-smoke`, never `hypervisor-smoke`; but it is the
  same era's in-kernel guest-running scaffolding and its exit
  handlers contain device-shaped emulation. **(a) boundary-named
  with its own verdict — recommended**: dispositioned at 39.4 as
  either removed-with-the-era (it shares the linux machinery's
  table surface) or kept-mechanism-justified (if a surviving leg
  cites it — recorded honestly, not silently kept); **(b) fold into
  the removal set** — the cleanest reading of "shrink to R0_5
  mechanism" (a synthetic guest the vmentry contract no longer
  needs is scaffolding, not mechanism); the plan leans (a)→removed
  but the architect ratifies the verdict.
- **DQ-39-3 The test-pin accounting convention.** **(a) the delta
  table — recommended**: retire-with-machinery + re-anchor +
  re-baseline — the retired kernel unit tests named (~89 inside
  `guest_control/`), the 13 svm/vmx source-path references
  re-anchored to post-removal locations, the r01a-host floor
  re-baselined at the removal commit with the delta published in
  the ledger; the count never *silently* decreases and dead code is
  never pinned alive. **(b) frozen-revision pins** — keep tests
  asserting against a recorded pre-removal revision — rejected:
  tests that read a git sha are not coverage of the tree.
  **(c) exempt the phase entirely** — removal drops whatever it
  drops, no table — rejected: the audit trail is the point.
- **DQ-39-4 The domain-side test surface's disposition.**
  **(a) keep-as-test-infrastructure — recommended**: `vmm_smoke`
  (the pt/virtio/vb1/boot models), the `init` `pt`/`ptvblk`/`ptgpu`
  features, and the `tools/run-*-tcg.sh` runner fleet stay — they
  are Ring-3 or host-side already; RING0_SCOPE's violation is
  Ring-0 residence, and the TCG evidence floor + every K-leg's
  re-point machinery live in this surface. The two dead scripts
  (`run-qemu-linux-kvm.sh`'s doomed-features arm,
  `validate_phase5_guest_control.sh`) retire or re-point at the
  domain-side path — a runner that exercises removed features
  cannot stay. **(b) relocate `vmm_smoke` under `tools/`** —
  rejected: it is a spawned domain crate (init stages
  `vmm_smoke.elf`), not a host tool. **(c) remove the pt selftest
  machinery too** — rejected: it would orphan the TCG evidence
  floor and every carried K-leg's prerequisites; the roadmap's
  removal is Ring-0-exact.
- **DQ-39-5 The Navi33 policy's relocation target.**
  **(a) relocate to the platform-adapters/host-tool edge —
  recommended**: `pci/topology.rs`'s candidate-discovery policy
  (`NAVI33_DEVICE_IDS`, `discover_gpu_candidates`, `GpuConfidence`,
  `MAX_GPU_CANDIDATES`) moves to a non-Ring-0 surface — the device
  enum stays mechanism, the "which AMD card is the display
  candidate" policy moves to wherever the campaign consumes it
  (a `tools/` inventory helper or the platform layer's non-kernel
  edge); the kernel keeps only what a claim needs (BDF, class,
  BARs). **(b) delete outright** — the only consumer is the
  candidate-discovery print; if no domain or tool consumes the
  verdict, deletion is the honest end (the 38-HW record keeps the
  ids verbatim for the bench). **(c) carry to 40+** — rejected:
  RING0_SCOPE compliance is this phase's track verbatim.
- **DQ-39-6 What R0.11 hardening concretely covers on TCG.**
  **(a) the roadmap's own legs verbatim — recommended**: threat-model
  row (doc), audit brief (doc→cycle), fuzz plan (H), the removal
  (H+T), the F-22 pair (H), the lifecycle fault matrix (T+K-parked).
  **(b) expanded sweep** — general kernel audit work — rejected:
  40 owns the ABI/freeze audit, 41 the matrix; scope creep steals
  their exit cells.
- **DQ-39-7 The audit brief's venue + the HOLD/CONFORMANT reading.**
  **(a) the brief is the deliverable; HOLD is entered — recommended**:
  the phase authors the scoped brief (artifact under `docs/` per the
  22.3 brief's convention — `AUDIT-BRIEF-PHASE22-22.3.md` precedent)
  and records the cycle's state verbatim; the external pass returns
  CONFORMANT or findings — the phase never fabricates either; if the
  external cycle cannot run, the exit cell records "audit: brief
  delivered, cycle pending" honestly. **(b) the internal 39-rev
  substitutes for the external audit** — rejected: the roadmap's
  text separates them (the xx-rev gate is the phase's own; the
  external adversarial audit is the named exit).
- **DQ-39-8 The fuzz corpus's home + `guest_control`'s harness.**
  **(a) `conformance/fuzz/` with committed corpus — recommended**
  (the roadmap's own path): harnesses are host-executable pure-
  parser drivers over the domain-side wire surfaces; guest_control's
  `fuzz_harness` corpus is mined for transferable hostile-input
  cases before the module retires (the VGCP wire dies; generic
  length/index/sequence attacks on surviving parsers carry).
  **(b) kernel-crate fuzz scaffolding** — rejected: Ring 0 should
  not carry fuzz harnesses; the parsers under test live in
  `vmm_smoke`/`shared`/`virtio` anyway.
- **DQ-39-9 The orphaned linux-guest K legs.**
  **(a) re-point, never silently drop — recommended**: the r39-k
  record walks every K leg whose original subject was the in-kernel
  linux-guest machinery and dispositions it — re-pointed at the
  domain-side equivalent where one exists (`vmm_smoke/src/boot/` +
  the `tools/linux-guest` image is the LDD-shaped guest boot — the
  38-K-2 form), or closed-as-moot where the leg's entire subject was
  the deleted mechanism (an in-kernel UART model's guest-visible
  behaviour has no domain-side twin — it is deleted, and the record
  says so). **(b) close all as moot** — rejected: it would launder
  real coverage intent (the guest-boot legs are still the roadmap's
  K legs in their domain-side form).
- **DQ-39-10 Ordering vs the in-flight 38 rows.** Does anything here
  gate on 38.2b/38.8/38-rev? The plan's read: **no** — the removal
  surface is disjoint from the attach-completion machinery
  (`handoff.rs` + `vmm_smoke` — mechanism, P39-R2); the base takes
  whatever `hoplite/parion-f1e092d0` carries at implementation time
  and the carries table records the in-flight rows verbatim.
  Flagged for confirmation, not silently assumed.

## Out of scope

Any guest instruction executing (all guest-observation legs
K-parked run-ready — DQ-29-1's answer stands; P39-R4); any hardware
execution (the 38-HW campaign + every silicon leg — parked
run-ready, never claimed); the boot GPU as a run target (P38-R6
carries verbatim); any ABI/wire change or freeze work (Phase 40's
subject — P39-R5: zero rows, zero contract text; the F-22-1
deferral's *disposition* lands, its *contract* stays 40.2's); the
wrapper-fidelity audit v2 / F-22-9's coverage deferral close (40.3's
named subject — the K-leg record carries it verbatim); the Intel
matrix and any multi-platform regression work (Phase 41); Kernel-1.0
release engineering, the 1.0 boundary statement, and the post-1.0
note (Phase 42 — 39.4's TCB count is *input* to 42.2, never a
substitute); GPU sharing between guests, native rendering, audio
(the roadmap 38 out-of-scope rows carried verbatim); a second LDD or
per-class split (R-LDD-8 — a 1.x topic); Tier claims of any kind
(R0.11's own exit clause: the track forbids Tier 1 claims by
itself); `vmm_smoke`/`init`/`tools` relocation or removal beyond the
two dead-script dispositions (DQ-39-4); the `framebuffer.rs`/
`serial.rs` migration (RING0_SCOPE candidates, but the phase's named
set is the guest-serving emulation — the fb/serial pair is
bootstrap-owned surface, carried as a scope-candidate note, never
silently folded); new fuzz findings' *fixes* (39.3 lands harnesses +
corpus + named findings — a red run is a defect report, dispositioned
per the findings lane, never silently patched inside a fuzz step);
`cargo fmt --all`; `docs/ring0/` normative text (status tails
excepted); ledger rows in PLAN-PHASE38 (its own lanes'); a PR (the
lane branch is the deliverable; the architect ratifies at merge).

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 39-plan | **Plan draft — the R0.11 hardening + Ring-0 device-model removal phase.** Read order executed: the roadmap verbatim via `git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md` (file absent at HEAD by construction) — Phase 39 rows 510–533 quoted verbatim in Normative inputs (39.1 THREAT_MODEL LDD-as-adversary doc; 39.2 external audit brief doc→HOLD/CONFORMANT; 39.3 fuzz plan H under `conformance/fuzz/`; 39.4 the removal H+T — `hypervisor-linux-smoke`/`linux-guest-*`/`guest-control`/embedded payload, svm/vmx shrink to R0_5 mechanism, inventory refresh, TCB before/after; 39.5 F-22-12/F-22-1 dispositions H; 39.6 lifecycle fault-injection T+K; exit "audit CONFORMANT; in-kernel models gone; fuzzers green over a committed corpus; Tier claims unchanged") + row 222's 30.6 freeze verbatim + Phase-40/41/42 rows read (freeze/matrix/1.0 stay out); `docs/ring0/RING0_SCOPE.md` full (the migration candidates verbatim — the removal surface's normative frame); `docs/ring0/RING0_ROADMAP.md` (R0.11 row + :960 — the Navi33 carry's own doc names Phase-39 its home); `PLAN-PHASE38.md` full (the format + the carries — DQ-LDD-4 resolved Buildroot, DQ-38-7(a) names Phase-39 the policy-relocation home, 38.2b/38.8/38-rev in flight); `docs/ring0/IOMMU_STATE.md` + `HYPERVISOR_STATE.md` (the gates — fault-handling TCG-proven post-37; IR/recovery Missing; no hardware gate promotes); `kernel/logs/r38-k/NOTES.md` + `r38-hw/NOTES.md` (the inherited K/HW inventory verbatim); the TCG/removal-boundary inventory verified at base `a30cbb5`: kernel-side removal surface = `guest_control/` 16,576 lines (state 12010 + wire 4325 + harness 221 + ~89 unit tests) + svm.rs linux region ~:1900–3570 (UART/CMOS/PCI-CF8/ACPI-PM/MTRR models + launch + exit arms) + vmx.rs twin (~:1500–2532 incl. `MOCK_BZIMAGE`/`LinuxPayload`/embedded generator `build.rs:32–79`) + features `kernel/Cargo.toml:100,104–107` + `main.rs:42–44,1394–1420`; domain-side stays (`vmm_smoke` Ring-3 libveridian-only; init `pt/ptvblk/ptgpu`; the TCG grid never consumes the doomed features — verified `run-r38-2-tcg.sh:76`); mechanism boundary named (`kernel/src/virtio/` 9300 lines incl. `handoff.rs` — the 38.2b live surface, never inside the boundary); dead scripts (`run-qemu-linux-kvm.sh:477`, `validate_phase5_guest_control.sh`); host suite verified this lane **2515/0/19 + 19 doctests** (zero r01a-host references to removal-surface symbols; 13 svm/vmx path references are re-anchor candidates). Milestone + P39-R1..R8 + DQ-39-1..10 drafted PROPOSED. | done | `phase39 plan:` |
| 39.1 | **THREAT_MODEL refresh — the LDD-as-adversary row landed (doc).** `docs/ring0/THREAT_MODEL.md` gains the Phase-39 status tail (the doc's own convention — appended after the Phase-13 tail, before `## Known-open gaps`; normative body untouched): the **LDD named as an adversary class** per the roadmap row verbatim — the **guest-RAM TCB honesty row** (guest RAM is the adversary's own address space; the door layer's reads of DDENV/virtqueue/cfg contents are hostile-input — R-LDD-4 quoted verbatim: *"The kernel therefore treats data crossing from the LDD (D3/N1 replies, virtqueue contents) as hostile input — the same rule that already binds `virtio-core` consumers (EN-03, typed errors, no silent success)"*; the R0_8 §7.3 trust class quoted verbatim — guest-RAM TCB for held frames + DMA TCB of its `DmaDomain`; never kernel/capability/other-domain TCB), **the compromised guest's reach** (guest RAM, DMA within its `DmaDomain` — `vmm_smoke/src/pt/bookkeep.rs`'s INV-PT-1 `dma_map == gmem_map` attach gate named as the containment the fault verdict exercises; vsock peer `vmm`; published services' accepted input) and **its boundary** (other domains' memory, undelegated caps, the kernel, other devices — quoted verbatim). **Cross-references verbatim**: the 37.2 containment verdict — `[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000` → `quarantine domain=2 … containment_confirmed=true` → `lifecycle Active -> Quarantined` (`kernel/logs/r37-2/ptvblk-ir1/`, QEMU 6.2 `intel-iommu` TCG — the emulated proof the boundary's DMA half holds); the named **forward-reference** — the 39.2 external audit brief cites this row as its adversary definition (its scope surfaces listed: `vmm` exit dispatch, virtio-pci/virtqueue, D3/N1, `GMEM_MAP_IOMEM`+INV-PT-1, `VCPU_KICK` races A-36-1 `vm.rs`:1523+ / `syscall/mod.rs:5138`, MSI-X table intercept `SYS_INTERRUPT_MSI_BIND` A-36-2 row 77 `syscall/mod.rs:5402` + `vmm_smoke/src/pt/msi.rs`). **TCG-vs-K honesty per P39-R4/R-LDD-9**: emulated-VT-d proof only, no guest executes under TCG (MissingInvariantTsc — DQ-29-1 stands), K/HW legs parked run-ready never claimed. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean (untouched — verify); host suite count held (doc-only). Sidecar `kernel/logs/solo-integration/r39-1-threatmodel.cmd.txt`. | done | `phase39 39.1:` |
| 39.2 | **The external adversarial audit brief landed (doc → HOLD).** `docs/audits/AUDIT-BRIEF-PHASE39-39.2.md` — self-contained for an auditor who has not read the repo (22.3 convention: engagement header with pinned HEAD `0978ca22`, mission, adversary, orientation, scope-with-file:line, exclusions, axes, pre-filed, method, output contract, rules). **Adversary definition = the 39.1 tail verbatim** (R-LDD-4 quotes reproduced in §2: guest-RAM TCB honesty, reach — own RAM / `DmaDomain` DMA (INV-PT-1) / vsock peer `vmm` / published-services input — boundary; the 37.2 verdict cross-referenced TCG-classed). **Six scope items authored verbatim from the roadmap row**, each with surface file:line + what a hostile stream can ask + coverage matrix + named gaps: (1) `vmm` exit dispatch — `syscall/mod.rs:5069` VCPU_RUN arm → `space.rs:6139` `vcpu_run_prepare` → `vm.rs:1346` fold → `svm_vcpu_run` `:2085` + total `svm_exitcode_to_vmexit` `:1962` (`Unknown{raw}` sanctioned passthrough named; real-hostile-vmrun K-parked, P29-R5 pass-by-refusal; exit-rate kernel-unbounded, `MAX_EXITS` smoke-local); (2) virtio-pci/virtqueue `vmm_smoke/src/virtio/` — `queue.rs` walk_chain `:767`/indirect `:846`/bitmap cycles/`pop_avail` no-advance-on-Err; TOCTOU multi-read, guest-aliased descriptor→queue-metadata writes, `SETUP_QUEUE` u16 truncation + raw GPAs into device cfg (SLPT the only fence); `conformance/fuzz/` named absent — 39.3 pending, coverage-in-progress; (3) D3/N1 `shared/` — `d3_contract.rs` op table + `d3_session.rs` bounded table; decoders spread across `vfs_server` + `virtio-blk-driver` provider loop; eager `count*512` compute-then-check; **N1 absent verbatim** — `shared/src/n1_contract.rs` does not exist, 34-K1 K-parked wholesale (`r36-k`/`r37-k` NOTES); (4) `GMEM_MAP_IOMEM` + INV-PT-1 — claim mint `space.rs:2727`/chunk enum `:2860` (`ddenv::iomem_chunk_size_bits` `{30,21,12}`, `MAX_CLAIM_IOMEM_MINTS` 192, `MAX_CLAIM_IOMEM_PAGES` 72), door `:4984`→`gmem_map_iomem` `:5857` (P32-R7 one-extent↔one-gmem), `map_iomem` `vm.rs:701` EXEC-refused UC leaf, `SYS_GMEM_UNMAP` no attach gate, `dma_map_and_record` `:5754`, `bookkeep.rs:282` attach-time-only gate — post-attach divergence, unmap-vs-SLPT race, n-34-2 unfenceable posted writes named; (5) `VCPU_KICK` races — `syscall/mod.rs:5138`→`space.rs:6219`→`vm.rs:1523` (try_lock dying read, flag Release + `resident_cpu` Acquire → `send_vcpu_kick_ipi` `smp.rs:2356` vec 254), consume-at-entry `:1385` + fold `:2197`; per-call IPI though flag coalesces (P36-R2), resident_cpu staleness, TCG can't observe concurrency (37-K1/K2 bound); (6) MSI-X table intercept — `syscall/mod.rs:5402` row-77 bind (dead-binding reap pre-hold, table_index ≤0x7FF, m-36-1 dedupe recheck `:3442`), `pt/msi.rs` bind `:150`/program `:179`/notify `:194` (injects guest-programmed vector never IRTE's), cfgshadow msg-ctrl door mask `0xC000_0000`, `pt_leg.rs` authored-pair volatile writes `:1752`/`:2606`; delivery never observed (DQ-36-7 floor, 38-K-3/38-HW parked), guest table rewrite post-bind, m-36-2 dead letter. **HOLD recorded verbatim in the brief header + this row: `audit: brief delivered, cycle pending`** — CONFORMANT never fabricated (P39-R8/DQ-39-7(a); the cycle's verdict is its own). Exclusions (docs/ring0 normative, guest_control removal set, general sweep, silicon legs, bounded-by-design availability) + pre-filed carries (n-34-2, F-30-05-3, n-31-6, MissingInvariantTsc, 34-K1, DQ-36-7, m-33-1/m-36-1/m-36-2) named. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean (untouched); host suite count held (doc-only — ZERO kernel/src, ZERO vmm_smoke). Sidecar `kernel/logs/solo-integration/r39-2-auditbrief.cmd.txt`. | done | `phase39 39.2:` |
| 39.3 | **The fuzz plan executed (H) — `conformance/fuzz/` landed, 104-case committed corpus green, zero findings.** Five host-side pure-parser drivers (`conformance/fuzz/src/harness/`, crate `r39-fuzz`, own `[workspace]`, `veridian-shared` path-dep; runner `tools/run-r39-3-fuzz.sh` → `(cd /tmp && cargo run --manifest-path … --bin fuzz-run)`, neutral cwd for the root `build-std`): **d3-wire** 17 cases over `D3SessionTable` (`shared/src/d3_session.rs:51` — `bind:67`/`release:96`/`pull_next:155`/`arm_pull:136`/`lapse_pull:145`/`add_fd:110`/`owns_fd:101`/`drop_fd:124`) + `d3_vfs_err`/`d3_vfs_is_err`/`d3_vfs_err_code`/`d3_vfs_val_payload` codecs (`shared/src/d3_contract.rs:241,249`), the `[op,tid,a2..a7]` mailbox over the 0x30..0x4F op space incl. `D3_OP_HELLO`(0x30)+`D3_VFS_HELLO`(0x40) both binding; **n1-vb-wire** 16 cases over `codec::try_decode` (`vmm_smoke/src/vb1/codec.rs:33`), `Session::feed_bytes` (`session.rs:515`), `Connector::feed_bytes` (`connector.rs:494`), `contract::decode_header`/`validate_frame`/`op_min_payload` (`shared/src/vbridge_contract.rs:251`) — **N1 deferral named honest**: `shared/src/n1_contract.rs` absent at base (34-K1 carry), the VB1 FUNC-class net export is the surviving net-provider wire an N1 LDD would ride; **vsock-frames** 23 cases over `VsockDevice::service_doorbell`→`on_tx_chain`/`on_tx_pkt` (`vmm_smoke/src/virtio/vsock.rs` ~:1180–1700 — armed r31_4-style with BARs+INDIRECT/EVENT_IDX/VERSION_1+3 queues; record stream `[q,split,fl,len]+payload` against conn-table `MAX_CONNS=8`/`VSOCK_RX_CAP=4096` credit/inbound-shut/dead-tuple RST absorb); **virtq-desc** 33 cases over `QueueLayout::compute` (`vmm_smoke/src/virtio/queue.rs:283`), `pop_avail`/`walk_chain` (`:909`/`:767`), `vring_need_event` (`:1006`) — chain loops/OOB/addr+len wraps/unknown flag bits/indirect shells (not-negotiated, NEXT-set, len-0, misaligned, OOB, nested)/avail jumps; **pci-cfg-write** 15 cases over `CfgShadow::new`+`write` (`vmm_smoke/src/pt/cfgshadow.rs:752`, `MockDoor`) — BAR whitelist (probe/program/partial/IO/ROM/excised), authored MSI/MSI-X caps (door-forward vs drop + the 0xC0000000 msgctrl door mask), cap-chain loops/runaway/<0x40, drop histogram. **guest_control `fuzz_harness` transfers** (the module dies in 39.4): random-bytes decode totality → every sweep; valid-then-corrupt mutation → all five corpora; packed-field policy → VB1 class/op/tag + vsock op×flags + desc flag bits + PCI size/align; length/index/sequence attacks → VB1 `len` lies, vsock `hdr.len` vs gathered, desc next indices, avail jumps, cap-chain loops; **SplitMix64 verbatim** → `conformance/fuzz/src/prng.rs`. **Findings: NONE** — 104 corpus + 85 000 sweep inputs (20k×4 + 5k vsock — corrected at 39-rev-corr: measured 85,000, was "105 000") ran without panic/hang/OOB; every hostile input lands typed-error/refusal/RST; six contract-consistent behaviors dispositioned in `conformance/fuzz/FINDINGS.md` (double `Closed` on BYE, `REQ_UNKNOWN` tag-2 kill, RST-as-Ok refusal, zero-desc decode, `AreaOutOfRange`-subsumed wrap, Mem64 base fold). Coverage bounds named honestly (TotalBytesOverflow >2^32 unreachable via in-RAM descs; `AreaOverflow` ordering lands as `AreaOutOfRange`; `d3_session` slot-index precondition mirrored). Structural pins `kernel/tests/r01a-host/src/r39_3.rs` (6 tests: module+manifest registration, corpus inventory 17/16/23/33/15 + hex stems≡expected stems, textual bound, FINDINGS/README needles, runner, mining record). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the 11-package feature check clean; host suite **2536/0/19 + 19 doctests** (+6 over the 2530 post-rebase baseline = the r39_3 pins; corpus not pin-counted). `conformance/fuzz/tools/gen_corpus.py` committed for deterministic corpus regeneration/audit. Sidecar `kernel/logs/solo-integration/r39-3-fuzz.cmd.txt`. | done | `phase39 39.3:` |

| 39.4 | **THE REMOVAL executed (H+T) — the Phase-7-era in-kernel device-model set is gone from Ring 0; mechanism survives.** **Removed** (roadmap-verbatim + DQ-39-2(a) removed-with-the-era): `kernel/Cargo.toml` features `guest-control`, `linux-guest-debug`, `linux-guest-embedded-payload`, `hypervisor-linux-smoke`, **`hypervisor-smoke`** (survivors `hypervisor{,-common,-svm,-vmx}` kept); `kernel/src/guest_control/` whole (5 files, **16,823 lines** measured — the plan's 16,576 was the earlier snapshot — incl. `wire-registry.toml` + **84** retired-named `#[cfg(test)]` tests: wire 20/state 63/harness 1/mod 0); `kernel/build.rs` deleted (159 lines — the whole file was the embedded-payload generator); `main.rs` module decl + `hypervisor-linux-smoke`/`hypervisor-smoke`/linux-guest arms (1773→1716); `hypervisor/mod.rs` all four `launch_*_smoke_guest` arms (152→96 — corrected at 39-rev-corr: measured 96, was "97"); **svm.rs 4160→1604** (smoke island, `SvmInitReport`, `SvmHost.vmcb`+`ensure_vmcb`, `SvmPage.fill/copy_from`, `VmcbPage` smoke methods, the contiguous launch block incl. `prepare_vmcb_{minimal,synthetic}_smoke`/`launch_{smoke,linux_guest}_guest`/`run_svm_smoke_guest`/`handle_svm_*_exit`, `read_tsc`, dead `SvmError` variants, all SMOKE_/LINUX_/UART/PIC/PIT/CMOS/PS2/PC_SPEAKER/PCI_CONFIG/ACPI_PM consts); **vmx.rs 4096→1610** (SMOKE_/LINUX_* consts+statics, `MOCK_BZIMAGE`, `GuestPage`, `GuestKind`/`LinuxGuest*`/`VirtualUart16550`/`PortIoExit`/`LinuxMsrState`/`LinuxPioState`, `GuestRamRegion`/`GuestMemory`, `LinuxPayload*`/`embedded_linux_payload`, `BzImageHeader`/`write_linux_boot_params`/layout/`PreparedLinuxGuest`/`prepare_*`, `emulate_linux_cpuid`, linux msr/pio/cmos/pci emulation, `launch_*`, `configure_vmcs_{guest,linux_guest}_state`, `handle_port_io_exit`, `vmlaunch_linux_entry`, `read/write_u{16,32,64}`, `read_tsc`, six `VmxHost` guest fields, dead `VmxError` variants) — `handle_vmexit` reduced to the `vmexit_stub`→handler contract skeleton (context read + serial + `VmExitAction::Stop`). **Kept-mechanism** (P39-R2 verdict rows, never silently kept): vmentry contract (`svm_vmrun_stub`/`vmexit_stub`/`vmlaunch_entry`/`vmxoff_bsp`/`vmresume_failed`), VMCB/VMCS setup (`VmcbPage` minus smoke methods, `set_guest_boot_real_mode` chain, `provision_vcpu_state` + DQ-30-1(b) vcpu-create boot call, `configure_vmcs_{host_state,execution_controls}`), exit dispatch (`svm_exitcode_to_vmexit` + the skeleton), probe machinery (`init_bsp_probe`, `check_vmx_feature_control`, `SVM_FEATURE_NRIP` decode), VMXON lifecycle (`init_bsp_vmxon`/`prepare_bsp_for_vmxon`/`vmxoff_bsp`/`restore_bsp_controls_locked` — provisioned, uncalled post-removal), NPT/EPT leaf machinery verbatim (incl. UC-leaf `NPT_PWT|NPT_PCD`/`NPT_PERM_MEM_UC`), msr/cr wrappers, `SvmInterceptBitmaps`/`MSRPM_RANGE_*`, `svm_err_to_vmm`, `validate_vm_cr`/`write_vm_hsave_pa`/`lapic_exit_vector`. **Kept-test-infrastructure** (DQ-39-4(a)): `kernel/payloads/linux/` (domain-side `vmm_smoke` bzImage — wrongly git-rm'd mid-lane, restored; r30_3's pins prove it is the domain surface), `tools/linux-guest/` recipe + README re-pointed to the "retired by Phase 39.4 … kept-test-infrastructure" record (dead consumer never pinned alive). **Dead scripts**: `run-qemu-linux-kvm.sh` re-pointed 510→383 (doomed arms dropped; `hypervisor-probe`+`userland-kv-smoke` kept); `run-qemu.ps1` re-pointed 557→~435 (`-HypervisorProbe` kept); `validate_phase5_guest_control.{sh,ps1}` retired (subjects gone). **Delta table (P39-R3)**: retired-named `r05_vmexit_decode` (6 tests — the R0.5-B2 mirror's subjects died) + the 84 kernel-side tests; re-anchored 3/13 source-path pins (`r29_3` nrips-refusal → `vm.rs` door gate `:2100`; `r39_3` mining record → `conformance/fuzz/src/prng.rs` SplitMix64; `r38_6` consumer needle → the retirement record); remaining pins verified-unchanged (r29_3 NRIPS decode, r29_4 SVM_EXIT_* twin drift, r29_7 SVME/efer audit, r30_1 VMCB + relocation pin, r32_1 UC-leaf, r38_1+r38_3 leaf machinery). **Floor**: r01a-host **2536→2530** at the `fc2da91` base; post-rebase onto `4e21bcf9` (upstream +29 from other lanes) **2565→2559** — the −6 named delta holds verbatim; 0 silent. **TCB before→after**: svm.rs 4160→1604, vmx.rs 4096→1610, hypervisor/mod.rs 152→96 (corrected at 39-rev-corr: measured 96, was "97"), main.rs 1773→1716, Cargo.toml 143→136, build.rs 159→0, guest_control 16,823→0, run-qemu-linux-kvm.sh 510→383, run-qemu.ps1 557→~435, validate_phase5 pair →0. **Inventories**: UNSAFE VMX 82fn/17blk, SVM 40/6 (prior 47 baseline stale — measured 53 at checkout, refreshed honestly) + line refs re-anchored (vmx.rs:890/1163, svm.rs:1318/1359); RING0_COMPONENT_INVENTORY counts drop verbatim — "39.4 removal" status tails, zero normative rewrites. **T half**: the six-cell TCG grid re-ran on the surviving feature set — `marker_chains=present_in_order` every iteration of every cell; mechanism markers byte-identical vs `kernel/logs/r38-2b/` baselines (position prefixes normalized — serial interleave), **attach=Ok/detach=Ok verbatim at ptgpu-ir1**; evidence re-run verbatim at the merge tip (`4e21bcf9` upstream advanced mid-lane). Named residuals, same GETFAULT settle-poll class (fault-delivery latency, never mechanism): ptvblk-ir0 iter3 preattach 8→7; ptvblk-ir1 recorded-none 1/1/4→0/0/0 + journal 6→7 (baseline's own iterations span 1–4; the fault arc itself byte-identical); ptgpu-ir0's pre-rebase attempt ate the accepted `serial_interleave_suspect` flake — clean 3× at the merge tip. kernel.bin 8081448 B sha256-identical — the removed code was cfg'd out of this feature set all along; byte-identity is the expected non-regression. **Gates**: `cargo check` clean bare + the 11-package surviving-feature-set check clean; host suite **2559/0/19 + 19 doctests** at the merge tip (one mid-lane contamination run excluded — 76 PoisonError cascade off a timing-flaked xcpu test under 6-way QEMU load; clean re-run 2559/0). Evidence `kernel/logs/r39-4-tcg/` (cmd.txt + r1-3.log per cell); sidecar `kernel/logs/solo-integration/r39-4-removal.cmd.txt`. Commits `phase39 39.4:` ×3 (removal / pins+delta / docs+sidecar). | done | `phase39 39.4:` |
| 39.5 | **F-22-12 + F-22-1 dispositioned (H) — terminal verdicts + pins.** **F-22-12 — verdict (a) pinned host-structural:** the residual invariant "no gs-relative access in the syscall-exit-window handlers" (`syscall.rs:143,194` + `context.rs:270` — sites verified verbatim at base `4c8f27f`: the slowpath restore tail `:140–153`, the fastpath `20:` tail `:189–199`, `fastpath_resume_trampoline` `:266–277`) is pinned over bounded windows — each `F-22-12 invariant` marker → the following `"sysretq"` contains exactly `swapgs`/`sysretq` and nothing else (zero `gs:` in-window), and the reachable-handler side is gs-free end to end: `isr_common_stub` carries zero `gs:` and its two `swapgs` each sit behind a contiguous Ring-3 CS test (a kernel-CS in-window delivery never swaps — a handler sees the user's GS only through gs-free Rust); the reachable vector set is exactly the IST-stacked entries {2 NMI, 8 #DF, 18 #MC} — every other `set(` passes ist 0 — dispatching to `nmi_handler`/`double_fault_handler`/`machine_check_handler` whose bodies name no `gs:`/`swapgs`/`usercopy`/`CPU_LOCAL` site, in a file (`interrupts.rs`) carrying zero `gs:` overrides; the IF=0 premise pinned (`IA32_FMASK` `0x47700` masks bit 9); and a kernel-wide sweep proves `gs:[` lives only in `syscall.rs` (entry + fastpath-mid, all pre-window) + `mm/usercopy.rs` (recovery windows, mid-syscall — never in-window reachable), `swapgs` only in {`context.rs`, `idt.rs`, `syscall.rs`}, `mov gs,` selector loads only in {`gdt.rs`, `smp.rs`} — any new site anywhere an in-window handler could transitively reach fails the whitelist. **F-22-1 — dispositioned, stays a formal deferral named at its owner:** the ADR-0010 register-only-replies deferral (`R0_E1_RING3_ABI_CONTRACT.md:530`, the Phase-22.4e record) stands verbatim; the owner row named — the ABI freeze's venue, **Phase 40.2's wire review**; the deferral's home doc's own record convention gains the `### Recorded dispositions (Phase 39.5)` status tail; **zero ABI rows, zero contract text** (P39-R5 — the provisional-row table and every door signature untouched). Pins `r39_5` ×5 landed (`kernel/tests/r01a-host/src/r39_5.rs` + `lib.rs` mod). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the milestone multi-crate check clean; host suite **2549/1/19 + 19 doctests** — the 1 is `track_u10::u10_manifest_members` pre-existing red at base `fbb68be1` (corr2's manifest growth 14→17 outran its pin — proven on the clean base; outside this lane's file set); r39_5's 5 pins all green, pins only ever added. Sidecar `kernel/logs/solo-integration/r39-5-f22.cmd.txt`. | done | `phase39 39.5:` |
| 39.6 | **The lifecycle fault-injection campaign executed (T+K) — 12 host cells green, the ptvblk fault2 arc byte-verbatim on TCG, two live FINDINGS, 5 K legs parked run-ready.** Host cells `kernel/tests/r01a-host/src/r39_6.rs` (12 tests, all green): quiesce refusal lattice under injected postures (planted Quarantined/Quiescing/Faulted each refuse `InvalidState("DmaDomain not quiesceable")` verbatim, lifecycle unmoved; second-quiesce confirmed no-op); the faulted + wedged refusal pair (UnsupportedBackend wedge → Quarantined+unconfirmed → re-quiesce still refuses — a wedge never becomes a silent quiesce, 37.2's verdict re-proven); map's lifecycle gate verbatim on the Quarantined domain; the gen-2 reclaim lattice under a recorded fault (`SYS_ERR_DEVICE_CLAIMED` → `SYS_ERR_DEVICE_INDETERMINATE` → re-claim Ok at gen2=gen1+1 → `SYS_ERR_DEVICE_FAILED`); teardown orderings with a delivered fault (drain frees the confirmed entry; the unconfirmed one Retains + re-enqueues, `pending_reclaim_len()==1`); the drain/release/disarm chain's typed refusals (`UnsafeToEnable` byte-identical state, blocked re-drain `Ok(())`, foreign-DID refused after the blocked check, `DomainNotFound`, disarm clears every stamp / tolerates unarmed); the mid-leg failure SHAPES pinned flat-string on source (revoke/probe/detach legs in order, `tail?;` precedes `Err(HardwareTimeout)`, the idempotent-tail comment verbatim). TCG `tools/run-r39-6-tcg.sh` cells `kernel/logs/r39-6/ptvblk-ir{0,1}/` (3×300s each, `marker_chains=OK` every iteration): ir1 `pt fault2 map refused rc=0xfffffffffffffff8` → **`attach=Ok` on the still-Quarantined domain (FINDING-39-6-1 live)** → `detach=Ok`/`settle quiesce=Ok` on the resurrected domain → domain cptr=128 minted+mapped+`reattach=Ok` → `armed bogus=0x8400000` → `recorded reason=262 iova=0x8400000 id=25`/`refault` → `quiesce refused`/`re-detach=Ok`/`settle quiesce refused rc=0xfffffffffffffff8`; ir0 the backend-masked pair (`attach refused rc=0xfffffffffffffff9`, `settle quiesce=Ok`). **FINDING-39-6-1**: `dma_domain_attach_device` (space.rs:4802–5198) never reads `domain.lifecycle` before unconditionally writing `Active` at :5198 — a Quarantined domain resurrects on attach; source pin + the ir1 attach=Ok cell prove it. **FINDING-39-6-2**: refused `dma_domain_quiesce` on Quarantined+`containment_confirmed` commits `post_containment_confirmed: false` — strips the monotonic flag, leaves the domain teardown-ineligible forever; live-verified, the test records today's shape verbatim. Both reported for corrective disposition, never fixed in-lane. K-park `kernel/logs/r39-k/NOTES.md` authored — the r38-k inventory promoted verbatim, the DQ-39-9(a) disposition table (31-K1..6 closed-as-moot; 32-K1..5/33-K1..3/34-K1/35-K1/36-K1/38-K-1 re-pointed at the domain-side carrier), and this phase's own legs **39-K-1** (drain, device dies mid-leg) **39-K-2** (bounded probe vs still-armed queue, real timing) **39-K-3** (gen-2 re-claim racing an in-flight drain) **39-K-4** (teardown storm under recorded faults) **39-K-5** (Quiescing + fault in the door's transient window) — each named with trigger + carrier + verdict family, run-ready on the phase-39 KVM carrier. vmm_smoke `pt fault2` arc shares helpers with the r37_2 arc (pinned names + call sites byte-identical; `.text` 0x29fac → demand 58 = the span's pre-lane bound). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the 11-package feature check clean; host suite **2606/0/19 + 19 doctests** at the merge tip (the upstream-advanced base carries the other lanes' pins; 2571/0 at the pre-rebase lane tip = 2559 floor + 12 r39_6 pins — the row sits before 39.7's so the ledger-at-END pin holds). Sidecar `kernel/logs/solo-integration/r39-6-faultcampaign.cmd.txt`. | done | `phase39 39.6:` |

| 39.7 | **Navi33 relocation + doc tails + carries sweep (doc + structural H pins).** **(i) DQ-39-5(a) verdict: RELOCATED — `tools/navi33_candidates.py`.** The consumer hunt found a live one: the r38-hw bench campaign's GPU-selection step (`kernel/logs/r38-hw/NOTES.md` records `discover_gpu_candidates`/`GpuConfidence` as its candidate-resolution surface for 38-HW-1..4) — every in-kernel use was observability-only (the `gpu_candidates={}`/`gpu_blocked={}` print tokens, the `gpu_candidates_blocked` report field, the per-candidate block loop redundant against the every-device program, `log_gpu_coverage`/`coverage_for_bdf`), so relocation — never DQ-39-5(b)'s deletion — is the honest end; `platform-adapters` does not exist in-tree, `tools/` is the edge. The tool carries the surface verbatim (the 8-id Navi33 set, `AMD_VENDOR_ID=0x1002`, display class `0x03`, `GpuConfidence` ×4, `MAX_GPU_CANDIDATES=16`, dedup-by-BDF, cap-truncation, `[GPU]` lines) reproducing the verdict from the kernel's kept `[PCI] device` print. **Kernel = mechanism only**: `pci/topology.rs` shrinks to `MAX_PCI_DEVICES=64` + `PciTopology`/`push_device`; the `gpu-discovery` feature + its `ecam` call site gone (`iommu-smoke` chains `iommu` alone); the IOMMU adjacencies (`gpu_candidates_blocked`, `gpu_blocked=`, the block loop, `log_gpu_coverage`/`coverage_for_bdf`) out; `covers`/`IommuCoverage`/`UnitScope::covers` cfg-gated to the `all(test, not(feature = "iommu-program"))` quiesce arm — `resolve_covering`/`CoveringResolution` untouched; `run-qemu.ps1` `-GpuDiscovery` re-pointed to `pci`. **(ii)–(iii) Doc tails landed** — IOMMU_STATE `Atualização da Phase 39` + HYPERVISOR_STATE `Phase-39 status note` (the removed surface + suite re-baselined 2536→2530 at `fc2da91` → 2565→2559 post-rebase, every movement named per the 39.4 delta table; zero ABI rows; no gate disposition flips) + RING0_ROADMAP `Phase-38 close-out and Phase-39 direction` (38 CLOSED: 38.2b `fe000f6e`/`150a230c`, 38.8 `0978ca22`, 38-rev SOUND `256bbef8` 0c/0M/2m/2n) + HARDWARE_SUPPORT_POLICY `## Phase 39` (the post-relocation record, no silicon-tier claim — r38_7's Phase-38 needles verbatim) + RING0_SCOPE's relocation tail. **(iv) Carries sweep — 28 rows**: every open row re-dispositioned at 39.7 (Navi33 → discharged-relocated; 38.2b/38.8/38-rev → landed-closed; F-22-12 → discharged-39.5-terminal; F-22-1 → landed-39.5-carried-40.2; hypervisor-smoke + dead scripts → discharged-39.4; K inventory + orphaned legs → carried verbatim to their 39.6/39.8 owners; all K/HW-parked rows confirmed unchanged) + the phase's own items appended (the audit HOLD — cycle pending, never fabricated; `IPC_TIMEOUT_ARMED` + `is_address_in_usable_ram` carried-to-39.8 per 38.8's ownership record). **Historical logs verbatim** — committed `gpu_blocked=0`/`gpu_candidates=` tokens stay as past-run records, never rewritten. Pins `kernel/tests/r01a-host/src/r39_7.rs` ×5 landed (mechanism-only topology + absent symbols; the tool's verbatim surface + named consumer; IOMMU adjacency removal + the harness-gated covers chain; doc-tail needles + the 39.7-marked carries table + ledger-at-END; the sidecar record). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the 11-package surviving-feature-set check clean (the removal-orphaned covers chain gated to its caller — warning delta zeroed, 1019→1016); host suite **2564/0/19 + 19 doctests** (2559 + 5 r39_7 pins). Sidecar `kernel/logs/solo-integration/r39-7-navi33.cmd.txt`. | done | `phase39 39.7:` |

| 39.6-corr | **The corrective for the 39.6 campaign's two containment-relevant findings landed (H+T).** **FINDING-39-6-1 — the attach door's lifecycle gate (closed):** `dma_domain_attach_device` never read `domain.lifecycle` and unconditionally committed `Active` — a Quarantined domain resurrected (the campaign's ir1 `attach=Ok`→`detach=Ok`→`settle quiesce=Ok` chain verbatim). The map door's gate now stands verbatim on BOTH the production and `#[cfg(test)]` arms, right after the domain cap resolves and before any state write (the middle no-feature arm kept byte-identical — its `UnsupportedBackend` posture can't write Active): `Created`/`Active` attachable; `Quiescing`/`Quiesced`/`Faulted`/`Quarantined` refuse typed `InvalidState("DmaDomain not in an active lifecycle")` → `SYS_ERR_DMA_DENIED`. Quarantined is containment-terminal for attach — quiesce→teardown is the exit; re-activation is the reclaim path's verdict. **FINDING-39-6-2 — the monotonic flag's clear-side hole (closed):** `kernel_quiesce_dma_domain`'s claim seeded `post_containment_confirmed: false` and committed whenever the lifecycle was unmoved — a refused quiesce stripped `containment_confirmed` and wedged the domain teardown-ineligible forever. The claim now seeds from the live flag (the drain-side idiom; `process_fault`'s `|=` made set-side monotonic in 37.2) — a refusal's commit is byte-identical; only the body's transition arms rewrite it. **Host cells:** `r39_6.rs` re-aimed — `refused_quiesce_on_confirmed_quarantine_preserves_the_flag` (was `…records_the_flag`; the refused call leaves flag `true`) + `attach_door_lifecycle_gate_on_source` (was `…carries_no_lifecycle_gate_on_source`; the span now pins gate-read→refusal→commit) + header posture updated; `r39_6c.rs` ×6 landed (attach refuses on every non-attachable lifecycle verbatim on a valid device cap; Created/Active admit + the §5.1 IR refusal alphabet preserved in order; `as_return_code()==SYS_ERR_DMA_DENIED`; refused-quiesce flag + teardown-eligibility chain; the gate's both-arms source pin; the snapshot→seed→commit source pin). **TCG `kernel/logs/r39-6-corr/ptvblk-ir{0,1}/` ×3 each (`marker_chains=present_in_order` every iteration, exit 0):** ir1 `map refused rc=…f8` → **`attach refused rc=0xfffffffffffffff8`** (the resurrection cell flipped to the map door's verbatim refusal — `[DMA] SYS_DMA_ATTACH_DEVICE: DmaDomain not in an active lifecycle`) → domain 2 `reattach=Ok`→`recorded`→`settle quiesce refused` chain byte-unchanged; ir0 `attach refused` flips `…f9`→`…f8` (Quiesced hits the gate before the backend legs), `reattach refused …f9` unchanged on the Created domain. **Non-regression:** `ptvblk-ir1` + `ptgpu-ir1` legs (leg naming corrected at 39-rev-corr: `pt vblk attach=Ok` lives only in the ptvblk fixture — pt-ir1's own log carries no vblk lines) — `pt vblk attach=Ok`, `pt gpu`/`kbd`/`tab attach=Ok`, `gen2 live` — every Created/Active attach in the normal flow lands; ptgpu landed on the DQ-34-6(i) serial-interleave retry (the split `e1000_claim_stub` marker kept verbatim at `iter1_*`). Gates: both cargo checks clean; host suite **2612/0/19 + 19 doctests** (2606 + 6 r39_6c). Sidecar `kernel/logs/solo-integration/r39-6-corr.cmd.txt`. | done | `phase39 39.6-corr:` |

| 39.8 | **The final dispositions + carries sweep + orphaned K-leg re-points (doc + structural H pins) — the phase's named carry discharged.** **(i) `IPC_TIMEOUT_ARMED` discharged at `1b09b7e1`:** the armed line emits ONCE PER DOOR at the IPC door's own boundary — first armed wait a domain takes through a given IPC door prints `idx={} deadline={} door={} ep={} domain={:#x}` verbatim; repeat arms through the same door throttle silent (the `IPC_ARMED_DOORS` [128] dedup — a debug-output throttle, never mechanism; a full table fails verbose). Named-honest tag: the domain's NAME lives in init's proc table — unreachable from the scheduler without a `SYS_DEBUG_*` door (R-U-6) — so the line carries what the kernel has: `door=<name>`/`ep=<cptr>` resolved at the door boundary (`syscall_num` + `frame.rdi` — `frame.rax` is already clobbered at the Blocked-arm site) and `domain=<vspace-root>` — the arming thread's VSpace root, the kernel-side domain identity (a recycled root aliases — throttle heuristic, never an identity claim). `IPC_TIMEOUT_REFUSED` stays per-event — a refused arm is evidence. TCG-proven on the r28-svc scripted leg (multi-domain vblk+vfs+registry+tcg_driver): attributed ARMED lines present on COM1, dedup holds, zero `SYS_DEBUG_*` doors. **(ii) The orphaned K-leg re-points landed** — the DQ-39-9(a) per-leg record tables appended verbatim at the END of `kernel/logs/r37-k/NOTES.md` + `kernel/logs/r38-k/NOTES.md`: 31-K1..31-K6 closed-as-moot (subjects were the deleted in-kernel model stack); 32-K1..32-K5 re-pointed carrier-changed at the phase-39 launch block (the r30-k carrier shape on `tools/run-r39-6-tcg.sh`'s pt/ptvblk initramfs build); 33-K1..3/34-K1/35-K1/36-K1 (+38-K-1 in r38-k) re-pointed subject-re-formed at the Buildroot/`tools/linux-guest` image through the surviving claim + vmm surface (the 38-K-2 carrier); K-1..5/§9.5/F-22-9/K-36-1/2/36-K2..4/37-K1/2 (incl. 38-K-2/38-K-3/38-K-4 in r38-k) unchanged — mechanism/silicon legs never guest-dependent. Leg bodies verbatim; the tables are the authoritative records. **(iii) The full carries sweep** — all 28 open rows re-dispositioned verbatim at 39.8 (`IPC_TIMEOUT_ARMED` + `is_address_in_usable_ram` discharged-closed at `1b09b7e1`; F-22-1 closed at its named owner 40.2 ratified-as-is; the audit HOLD stands named at 39-rev; every parked/carried row confirmed verbatim) + the phase's own findings appended: F-40-1-5 → the 41.x follow-up its known-divergence clause + the 40.4 flag name; F-40-3-1/F-40-3-3 → the post-freeze 41.x amendment-or-fix lane; m-38-2 → **Phase 41 DQ-41-3 (41.5)** verbatim (the owner 40.7's sweep named — amendment-class, schema froze verbatim at 40.2); FINDING-39-6-1/2 → landed-closed `0fb6ee8`; m-38-1 → record-only (prose disposition on this sweep's HYPERVISOR_STATE tail); the r39_7 stale-pin refresh → record-only, flagged for 39-rev. **`is_address_in_usable_ram` discharged at `1b09b7e1`** — `checked_add` window end (a wrapped end is not-usable, never the false-positive window). **(iv) Phase-close tails** — RING0_ROADMAP Phase-39 close-out (all substantive rows landed; 39-rev named the exit gate; the audit HOLD recorded verbatim) + IOMMU_STATE/HYPERVISOR_STATE final Phase-39 tails + TRACK-U's disp.4/close-(1) discharge tail. **(v) `r39_8` pins** — structural: the K-leg re-point tables' needles, the attribution's source presence, the ledger-completeness machine-check, the 39.8 sweep marks, the sidecar. Stale-pin refresh per the 37.6 convention: `r39_7`'s END pin re-aimed (later-step rows only may follow) + its carries check tolerates 39.8 marks; `r28_3`/`r28_8`/`r38_3` re-aimed for the new signature verbatim. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the 11-package feature check clean; host suite **2649/0/19 + 19 doctests**. Sidecar `kernel/logs/solo-integration/r39-8-dispositions.cmd.txt`. | done | `phase39 39.8:` |
| 39-rev | **Internal adversarial + fidelity review — SOUND, the phase closes.** The exit-gate lane (read+pin only, zero functional edits): every claimed marker reproduced verbatim from raw artifacts at head `7f82d184`. Boundary verdicts true — `guest_control/` absent with zero references outside historical docs; svm.rs/vmx.rs re-measured 1604/1610 exact at `b0379add` and head; the kept-mechanism list compiles-and-is-referenced (VMCB/VMCS offsets, intercept bitmaps, NPT/EPT leaf machinery, `hypervisor/mod.rs` probe-only — no launch arms); the five dropped features absent from Cargo.toml AND every `--features` site in tools/CI/docs; zero surviving dependency on the removed surface (the `linux_guest` hits are the manifest `ExecutionBackend` enum, a different surface). Delta-table integrity: `fc2da910`..head deletes exactly `r05_vmexit_decode.rs` (the 6 named tests + 6 helpers — 12 `fn` lines total, zero silent); all 3/13 re-anchors resolve (r29_3 → vm.rs `MissingCapability("nrips")` door gate; r39_3 → prng.rs SplitMix64; r38_6 → the retirement record). Non-regression grid real: `kernel/logs/r39-4-tcg/` six cells ×3 `marker_chains=present_in_order`. 39.6+39.6-corr minimal and real: the lifecycle gate stands on BOTH attach arms (production :4826-4843 + cfg(test) :5250-5270, mid arm byte-identical), `post_containment_confirmed` seeds live (:4229) under the `lifecycle == pre_lifecycle` commit guard (:4279-4281); the third-hole hunt (detach/re-attach, `assign_device`) comes up empty — no same-class hole open; the TCG flips are verbatim in raw logs (ir1 `attach=Ok`→`refused f8`; ir0 `f9`→`f8`; `reattach …f9` unchanged on Created; ptgpu's broken→`iter1r` retry recorded openly). Navi33 whole-policy relocation verified byte-for-byte against `b0379add~1` topology.rs; kernel retains BDF+claim only; the r38-hw consumer resolves live. 39.8 verbatim: attributed ARMED lines on COM1 (:378/:461/:584 — distinct domain/door/ep triples, dedup holding), the 29-leg DQ-39-9(a) tables appended at r37-k/r38-k END, 38 carries rows all sweep-marked, the r28-svc chain break recorded not hidden (`iter1_chainA=broken`). Fuzz re-derived live: 104/104 corpus cases green, sweeps 85,000 inputs at seed `0x123456789abcdef0`. Ledger/doc honesty: all rows done+committed; every 39.x doc delta is a self-labeled END status tail; zero conflict markers; the audit HOLD stands unclaimed. Findings 0c/0M/**2m**/**4n** — m-39-1 the sweep count overstates (105 000 claimed vs 85,000 measured — the row's own formula sums to 85,000); m-39-2 the corr row attributes `pt vblk attach=Ok` to pt-ir1 (emitted only by ptvblk-ir1); n-39-1 `tools/gen_corpus.py` → `conformance/fuzz/tools/`; n-39-2 dead `IA32_MTRR_*` consts survive svm.rs:41-42 + vmx.rs:27-28; n-39-3 r38-hw/NOTES.md:52 cites the pre-relocation topology.rs (consumer still resolves); n-39-4 hypervisor/mod.rs TCB says 152→97, measured 96. Gates: host suite **2687/0/19 + 19 doctests** (≥2687); `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; `tools/check-abi-freeze.sh` PASS exit 0. Pins `kernel/tests/r01a-host/src/r39_rev.rs` ×6 landed (boundary absence + kept-mechanism + both-arms gate + attribution machinery + committed corpus + this row at END). Report `REVIEW-INTERNAL-PHASE39-2026-09-22.md`; sidecar `kernel/logs/solo-integration/r39-rev.cmd.txt`. | done | `phase39 rev:` |
| 39-rev-corr | **The 39-rev findings dispositioned — six record corrections, zero normative rewrites.** **m-39-1 (fixed):** the 39.3 row's sweep count reads 85 000 — "(20k×4 + 5k vsock — corrected at 39-rev-corr: measured 85,000, was \"105 000\")"; the identical verdict-line figure corrected in `conformance/fuzz/FINDINGS.md`:9 under the same convention; run-records stay verbatim. **m-39-2 (fixed):** the 39.6-corr non-regression leg re-named `pt-ir1` → `ptvblk-ir1` — `pt vblk attach=Ok` emits only under the ptvblk fixture (`ptvblk-ir1/r39-6-pttcg.cmd.txt`:26/:144/:262 + `r{1,2,3}.log`); pt-ir1 carries no vblk lines (its own note states it); the slip recorded in the row's parenthetical. **n-39-1 (fixed):** `tools/gen_corpus.py` → `conformance/fuzz/tools/gen_corpus.py` at every living cite — the 39.3 row + `conformance/fuzz/README.md`:42-43 (the doc's repo-root-relative convention); historical run-records keep the shorthand verbatim. **n-39-2 (fixed):** the dead MTRR-MSR consts removed — `IA32_MTRR_CAP`/`IA32_MTRR_DEF_TYPE` deleted at svm.rs:41-42 + vmx.rs:27-28 after a tree-wide zero-reference sweep (the surviving `iommu/intel_encoding.rs` `VT_D_MTRR*` register map is a different surface, untouched); svm.rs/vmx.rs now measure 1602/1608. **n-39-3 (annotated):** `kernel/logs/r38-hw/NOTES.md` keeps its verbatim body and gains an END-appended `## Recorded corrections (Phase 39-rev-corr)` — the :52 `kernel/src/pci/topology.rs` cite is pre-relocation; the policy's post-39.7 home is `tools/navi33_candidates.py` and the record's discovery flow still resolves on the kernel's kept `[PCI] device` print. **n-39-4 (fixed):** the 39.4 row's `hypervisor/mod.rs` TCB count reads **152→96** at both cites (the Removed enumeration + the TCB table) — measured 96 at `b0379add` and at head; the same figure corrected in `docs/ring0/IOMMU_STATE.md`'s Phase-39 tail (:431, pt-BR convention). Structural pins `kernel/tests/r01a-host/src/r39_rev_corr.rs` ×7 landed (each corrected needle + the marker-fixture evidence + the dead-const absence + the measured 96 + this row at END); `r39_7`/`r39_rev` ledger-tail pins re-aimed for the allowed rev-corr tail per the `8e48e997` precedent. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean bare + `--features hypervisor-svm` + `--features hypervisor-vmx` + the 11-package feature check clean; host suite **2722/0/19 + 19 doctests**; `tools/check-abi-freeze.sh` PASS exit 0. Sidecar `kernel/logs/solo-integration/r39-rev-corr.cmd.txt`. **Flags:** `docs/ring0/RING0_COMPONENT_INVENTORY.md`'s dated 39.4 tail cites "svm.rs/ 1604 lines, vmx.rs 1611" — historical at its date, now further stale post-corr (1602/1608); a future inventory sweep refreshes — recorded, not silently rewritten. | done | `phase39 rev-corr:` |


| 39.2-cycle | **The external adversarial audit CYCLE delivered — verdict `findings-filed` (0c/2M/0m), the HOLD discharged.** The commissioned cycle ran read-only at HEAD `4955721` against `docs/audits/AUDIT-BRIEF-PHASE39-39.2.md` verbatim (adversary R-LDD-4; six §4 surfaces walked door→cap-space→object→backend; §6 axes applied to each; §7 pre-filed not re-filed; §5 exclusions not reported). **Per-surface dispositions:** 4.1 vmm exit dispatch + `VCPU_RUN` fold **CONFORMANT** (marker-before-CAP_SPACE ordering, `VcpuInFlight` prepare→run window cover, currency only on `entered_backend`, dual kick consume; `vmx.rs:3244` handle_vmexit dead post-`720ca22` — moot-post-removal recorded, skeleton :1149 + unwired 41.2 model :2148-2329); 4.2 virtio queue engine **CONFORMANT** (snapshot validate-consume identity, every bound pre-use; SETUP_QUEUE raw GPAs fenced by SLPT→Quarantined — sanctioned bounded gap); 4.3 D3/N1 wire **F-39-2-B**; 4.4 triangle **F-39-2-A**; 4.5 VCPU_KICK **CONFORMANT** (no latch-spin, flag-on-dead-slot harmless, staleness bounded to spurious BSP IPI); 4.6 MSI-X intercept **CONFORMANT** (dedupe twice, band-before-route, guest vector recorded-not-reread, kernel-band mint — no cross-domain path). **Findings:** **F-39-2-A (MAJOR, static-only)** — `SYS_VIRTIO_DMA_MAP` (`mod.rs:4739`→`validate_dma_window`:5580→`dma_map_and_record`:5769→`map_domain_iova`:1859) installs SLPT IOVA→HPA from a one-shot PTE snapshot with zero frame retention — asymmetric with `SYS_DMA_MAP`'s `dma_ref_count` pin (`space.rs:4077`); reclaim/`destroy_vspace`/`gmem_unmap` never consult the SLPT → retype while device maps → DMA into another owner's frame; owner suggestion: retain resolved frames for the SLPT record's life or HPA-sweep SLPT at reclaim. **F-39-2-B (MAJOR, static-only)** — blk `D3_OP_STORE_CHUNK` `off + D3_CHUNK_BYTES > 2048` wraps for `off ≥ 2^64-48` → `stage[off..]` slice panic in ALL builds at both consume sites (`main.rs:1949` mailbox, `:2139` door — door reachable by any ride-along tid while a session is open); a single wire word panics the provider (typed-ERR bound defect); same-axis eager `count*512` debug-panic legs noted (:1918/:2086/:1964/:2154); owner suggestion: checked-arithmetic corrective row. **Context register** (documented/sanctioned/bounded — not findings per §10): exit-rate kernel-unbounded (MAX_EXITS is domain policy; scheduler-share + INTR-intercept bounded), `Unknown{raw}` + host LAPIC vector passthroughs (sanctioned P29-R6/DQ-29-8), TOCTOU/aliasing/used-forgery all bounded to guest RAM, total_bytes comparison-only, INV-PT-1 attach-time-only gate (P32-R5 shape), `unmap_iova` phantom-record nit (fail-closed direction), blk ride-along + bare-ERR taxonomy nits, resident_cpu spurious-IPI bound. **Anchor drift table** in the report (§A): all pins re-derived at HEAD — kernel +15/+41 line shifts, domain files verbatim, `MAX_CLAIM_IOMEM_PAGES`→`MINTS` rename = sanctioned A-38-1 drift. **Reproduction:** host suite **2821/0/19 + 19 doctests** reproduced verbatim (≥2821 gate); `tools/check-abi-freeze.sh` PASS exit 0; both cargo checks clean. Report `docs/audits/AUDIT-REPORT-PHASE39-39.2.md`; pins `r39_2_audit` ×5 (coverage + §9 fields + anchor re-derivation + drift/moot record + this row at END); stale-pin refresh per the 37.6 convention re-aimed `r39_5`/`r39_7`/`r39_8`/`r39_rev`/`r39_rev_corr` tail assertions for this row. Sidecar `kernel/logs/solo-integration/audit-39-2.cmd.txt`. The HOLD cell discharges: `audit: cycle delivered — findings-filed (0c/2M/0m)`. | done | `audit 39-2:` |
| 39.2-corr | **The corrective for the 39.2 audit cycle's two findings landed (H+T+corpus).** **F-39-2-A — SLPT frame retention (closed, ruling (a) verbatim):** the SLPT record now mirrors `SYS_DMA_MAP`'s `dma_ref_count` — `space.rs` gains the phys-keyed retention pair `dma_retain_phys_range`/`dma_release_phys_range` (`#[cfg(any(iommu-program,test))]`: page-walked, one `checked_add(1).unwrap_or(u32::MAX)` bump per DISTINCT covering object, fail-closed hole → rollback, no parallel counter); `dma_map_and_record` retains the resolved HPA range under one CAP_SPACE hold spanning retain→install→record (retain-Err and install-Err both `u64::MAX`, install-Err unwinding only this call's own bump — the "failure arms decrement nothing" clause); `unmap_iova` returns the retired record (`Result<Option<DmaMapping>,_>` both cfg arms) and `SYS_VIRTIO_DMA_UNMAP`'s arm takes CAP_SPACE ahead of VIRTIO_DEVICES — the established order — so the release (`removed.hpa.0/.len`, not `entry.window.hpa`: non-windowed mappings free too) retires in the SAME hold as `clear_window_on_unmap`; `revoke_domain_mappings` releases per record through the caller's space hold (drain arm threads `space`; the free wrapper locks CAP_SPACE→SMOKE_MANAGER itself). **Gate-trace — all three surfaces caught-by-gate, NO fallback:** retype via `has_dma_ref`/`PinReason::DmaRefCount` (EXERCISED host-side: retain→revoke→`orphan_sweep` PINS the frame → release→sweep frees); `destroy_vspace` via the cap-owned-leaf consult (`vmm.rs:1379/:1410`); `gmem_unmap` frees nothing (translations only). **F-39-2-B — checked arithmetic (closed):** both STORE_CHUNK consume legs (`req[1]` mailbox, `out[5]` door) take `off.checked_add(D3_CHUNK_BYTES).is_none_or(|e| e>2048)` → typed `oversized-range` refusal; all four `count*512` sites bound `count` before the multiply; the adjacent same-class svc-readback echo bound (`echo.len()`) closed in the same file (documented, not a new finding). **Corpus feed:** d3-wire gains STORE_CHUNK/STORE_RANGE harness legs + four committed cases (018..021 — wrap off≥2^64−48 class, boundary 2000/2001/2048, no-session, count=2^55); fuzz-run **21 cases 0 mismatches**; 010/014 verdicts re-pinned honestly (ops no longer `unknown`). **Amendment verdict: NONE** — no wire change (MAP already installs, UNMAP already unmaps; retention is internal bookkeeping): manifest byte-identical, `tools/check-abi-freeze.sh` PASS exit 0. **BOUND NAMED:** no in-tree TCG consumer writes a wrap-boundary STORE_CHUNK — the ptvblk legs drive ordinary I/O, so no verbatim TCG refusal line; refusal is host-pinned (corpus verdicts + exercised-cell pins). TCG ptvblk non-regression re-run `kernel/logs/p39-corr-2/ptvblk-ir1/`: `iter1_marker_chains=present_in_order`, `attach=Ok`/`reattach=Ok`, `pt dma_map iova=0x8000000 ok`/`unmap head+tail+interior ok` — MAP/UNMAP exercised live, device works end-to-end. **Stale-pin refresh** per the 37.6 convention: `r27_4` (marker count 3→5), `r35_1` (revoke threads `space`), `r39_2_audit` (wrap band → checked-add re-derivation), `r39_3` (d3-wire 17→21), `r41_corr` ×2 (the unmap call's Option shape) re-aimed. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the r02b feature bundle + `virtio-blk-driver` check clean; host suite **2864/0/19 + 19 doctests**. Pins `kernel/tests/r01a-host/src/r39_2_corr.rs` ×11 (per-find anchors, retention bump/decrement symmetry, gate-trace verdicts per surface, both legs' checked path, corpus entries, no-amendment invariant, ledger-row-at-END, sidecar). Sidecar `kernel/logs/solo-integration/r39-2-corr.cmd.txt`. | done | `phase39 39-2-corr:` |
## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase39: PLAN-PHASE39 draft` |
| ARCHITECT (rulings P39-R1..R8, DQ-39-1..10 dispositions) | **RATIFIED** — P39-R1..R8 binding. DQ dispositions: DQ-39-1 **(a)** roadmap-verbatim removal set; DQ-39-2 **(a)** `hypervisor-smoke` boundary-named — **removed-with-the-era** (the plan's lean accepted: same-era scaffolding whose exit handlers are device-shaped emulation; a surviving leg citing it may re-raise honestly at 39.4); DQ-39-3 **(a)** delta-table accounting — the floor re-baselines at the removal commit, every movement named; DQ-39-4 **(a)** domain-side test surface kept as test infrastructure, the two dead scripts retired or re-pointed; DQ-39-5 **(a)** Navi33 policy relocates to the non-Ring-0 edge (tools/ helper or platform-adapters — the lane names the consumer; deletion only if none exists); DQ-39-6 **(a)** roadmap legs verbatim; DQ-39-7 **(a)** brief delivered + HOLD entered, CONFORMANT never fabricated; DQ-39-8 **(a)** `conformance/fuzz/` + committed corpus + `guest_control` corpus mined before retirement; DQ-39-9 **(a)** orphaned K legs re-pointed or closed-named; DQ-39-10 **confirmed** — nothing gates on the in-flight 38 rows. |
| RE-REVIEWER | — |
