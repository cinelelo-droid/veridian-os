# Hypervisor state
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Ser a referência factual única para VMX/EPT e SVM/NPT, separando código, compilação, histórico e runtime atual.

## Estado e âmbito

VMX e SVM são **Experimental** e feature-gated. Os gates hypervisor-vmx, hypervisor-svm, hypervisor-smoke e hypervisor-linux-smoke estão em kernel/Cargo.toml:8-21; o dispatch de boot está em kernel/src/main.rs:278-341.

## AMD SVM/NPT

- CPUID e VM_CR: svm.rs:1276-1364.
- EFER.SVME e HSAVE: enable_svme em svm.rs:3483-3497; write_vm_hsave_pa em 3500-3510.
- VMCB, IOPM/MSRPM, ASID e NPT: svm.rs:895-1264; Linux usa LINUX_ASID=2 em linha 148.
- Linux: launch_linux_guest_smoke, svm.rs:1523-1555, exige payload, NPT e NRIPS.
- Exits: CPUID, IOIO, MSR, NPF, HLT e shutdown; run_svm_linux_guest em svm.rs:2649.
- Uma vCPU, sem guest SMP, reboot, ABI Ring 3 ou cleanup comprovado de SVME/HSAVE.

### Evidência Linux

**Historical evidence only:** output.log:1611 contém Linux version 6.6.36. O mesmo run contém VMRUN, exits CPUID/I-O/MSR e milhares de VM-exits. Contudo output.log:3973 termina com linux_version=false init=false. Portanto:

> O backend SVM/NPT possui evidência histórica de execução do kernel Linux até à impressão da versão. O marcador /init não está comprovado pelo run auditado e permanece Unknown até reprodução atual.

linux-run2.log:12415 mostra outro run que termina antes de Linux version. Os logs não são reconciliados silenciosamente.

## Intel VMX/EPT

- Discovery: vmx.rs:2258 init_bsp_probe.
- VMXON: vmx.rs:2310; smoke sintético: 2350.
- EPT 4 KiB: Ept::map_4k, vmx.rs:986.
- Linux: launch_linux_guest_smoke, vmx.rs:2441-2532.
- VM-exit: handle_vmexit, vmx.rs:2881; stub asm, 3199; cleanup VMXOFF, 3350.
- Não há VPID/INVEPT, VMX em AP, guest SMP, reboot, ABI Ring 3 ou prova atual em Intel.

## Matriz de paridade

| Área | VMX | SVM |
| --- | --- | --- |
| Inicialização/state | Partially implemented | Partially implemented |
| Per-CPU, VM e vCPU objects | Missing/Scaffold | Missing/Scaffold |
| EPT/NPT e memória guest | Partially implemented | Partially implemented |
| Invalidation/ASID/VPID | Missing | Partially implemented |
| CPUID/I-O/MSR/HLT exits | Partially implemented | Partially implemented |
| Interrupt injection/APIC/timer/SMP | Missing | Missing |
| Shutdown/reboot/lifecycle | Partially implemented cleanup | Missing cleanup |
| Scheduler/Ring 3 interface | Missing | Missing |
| Linux boot | Unknown | Historical evidence only |
| Linux init/estabilidade | Unknown | Unknown |

## Limitações, decisões pendentes e atualização

KVM, WHPX e TCG são ambientes de teste, não componentes VeridianOS. Atualizar após build, run de hardware, mudança de exit ou decisão ABI.

## E3 — Auditoria de descritores launch/configure (2026-09-06, PLAN-PHASE8 8.7)

Escopo: uma passagem borned sobre os caminhos de launch/configure dos dois
backends — estado de GPR/CR/segmentos/tabelas de descritores à entrada e à
saída. Cabe em `vmx.rs` (configure_vmcs_host_state 2665, configure_vmcs_
guest_state 2726, configure_vmcs_linux_guest_state 2799, launch_smoke_guest
2407, launch_linux_guest_smoke 2503, handle_vmexit 2952, vmexit_stub 3273,
vmlaunch_entry 3341) e `svm.rs` (set_guest_segments_* 1108/1146/1190,
prepare_vmcb_linux_guest 2658, run_svm_linux_guest 2717, svm_vmrun_stub
3588). Regra do passo: só se corrige violação fail-closed; o resto
regista-se.

### Verificado correto (sem ação)

- Estado de entrada Linux CONSISTENTE entre backends: CR0_PE set (+NE;
  ET por fixed0 no VMX), segmentos flat 32-bit (G|D|P, código 9b, dados
  93), CPL 0, CR3 0 com NPT/EPT, DR7 reset 0x400, PAT default, RFLAGS
  reservados/0x2, LDTR unusable/16-bit conforme o modo. O guest real-mode
  do smoke VMX (PE/PG limpos, unrestricted guest) é INTENCIONAL e distinto
  do caminho Linux — não é defeito.
- Disciplina fail-closed: todos os VMCS writes via `vmwrite_checked`, VMCB
  via acessores `write_u*` com `field_ptr` bounds-checked; capabilities e
  payload validados ANTES de vmentry; falha de setup faz rollback com
  VMXOFF; ciclos de exits limitados (`LINUX_MAX_EXITS`); falha de avanço
  de RIP/NRIP para o guest (Stop) — nunca panic.
- GPRs nos exits: o stub VMX empilha/restaura os 15 GPRs (invariante
  documentado lock-step com `VmExitFrame`); o stub SVM carrega/devolve o
  frame em volta do VMRUN. Estado host SVM via VMSAVE/VMLOAD (inclui
  KERNEL_GS_BASE, GDTR/IDTR, segmentos, EFER); estado host VMX via VMCS
  host-state fields.
- Cobertura de exits simétrica: CPUID, IO, EPT/NPF, HLT, MSR em ambos;
  SVM adiciona SHUTDOWN e INVALID; exits desconhecidos param fail-closed.

### Achados registados (nenhum é violação fail-closed; nenhum corrigido)

- **F-E3-1 (LOW, latente → FIXED 2026-09-06, PLAN-PHASE9 9.3)**:
  `configure_vmcs_host_state` fixava o TR base do host em
  `tss_ptr_core(0)` — num AP o host retomaria com a TSS do CPU0. Corrigido:
  o TR base usa a TSS do core que LANÇA (`tss_ptr_core(current_cpu_index())`,
  com clamp do helper). Runtime em AP continua host-gated (VMX é BSP-only
  hoje; a correção torna o código correto para qualquer core).
- **F-E3-2 (LOW hoje; HIGH para R0.5 → FIXED 2026-09-06, PLAN-PHASE9
  9.3)**: os launches VMX correm agora pinados sob `without_interrupts`
  (o IF do host é re-armado a partir do estado guardado no return —
  VM-exit deixa RFLAGS no valor fixo 0x2 e nada mais o restaura), e o
  IA32_KERNEL_GS_BASE é guardado antes do ciclo e restaurado no
  `vmxoff_bsp` (ponto de teardown comum a todos os caminhos de launch).
  Nota ABI: RFLAGS para além do IF são caller-clobbered pelo ciclo de
  guest (valor fixo do VM-exit) — qualquer chamador R0.5 não pode assumir
  flags preservadas. SVM não é afetado (HSA/VMSAVE/VMLOAD cobre RFLAGS e
  KERNEL_GS_BASE).
- **F-E3-3 (INFO)**: limites GDTR/IDTR de entrada divergem para o guest
  Linux: VMX 0/0, SVM 0/0x3ff (protected_flat32). Ambos funcionais (o
  guest carrega as próprias tabelas); harmonizar no doc R0.5 (E2).
- **F-E3-4 (INFO)**: os dois conjuntos real-mode divergem — VMX marca
  LDTR unusable (bit 16); SVM real_mode marca LDTR present (0x0082) e TR
  16-bit busy (0x0083). Benigno; nota de harmonização R0.5.
- **F-E3-5 (INFO)**: o host state VMX captura CR3/GDTR/IDTR no MOMENTO do
  configure — correto porque configure→launch é imediato hoje; R0.5 deve
  revalidar ao launch num sistema em execução.

### Disposições F-E3-3/4/5 (PLAN-PHASE11 11.5, 2026-09-07 — doc-only)

- **F-E3-3 → DISPOSTO**: os limites GDTR/IDTR de entrada ficam
  **backend-private** na ABI comum — um guest Linux carrega as próprias
  tabelas de descritores à entrada, por isso a ABI não harmoniza estes
  campos. Registado na tabela §4 de `R0_5_COMMON_VIRTUALIZATION_ABI.md`
  (o documento continua UNRATIFIED).
- **F-E3-4 → DISPOSTO**: o conjunto de segmentos real-mode (bits de
  atributo LDTR/TR) é **backend-private**; o contrato de entrada da ABI
  comum cobre apenas os invariantes arquiteturais (PE/PG limpos,
  segmentos flat, CPL, RIP/RSP de entrada). A divergência benigna fica
  registada na tabela §4.
- **F-E3-5 → DISPOSTO**: a ABI comum passa a contratar que `Vcpu::run()`
  **revalida/re-captura o host state no momento do launch** (CR3,
  GDTR/IDTR, estado de interrompibilidade) sempre que configure→run não
  for atómico — a captura no configure só é válida porque o encadeamento
  hoje é imediato. Contrato anotado em §4 do documento R0.5.

Higiene de gate (sem mudança de código): `cargo check` com `hypervisor` e
com `hypervisor-linux-smoke` — 0 erros em ambos (2026-09-06).

## Phase-29 status note (2026-09-20, PLAN-PHASE29 29.6 — status text only)

The Ring-3 VMM track is reopened (R0.8 Track-B, Ring-3 arm — the LDD
pivot, ARCH-DECISION-3 ratified): `vmm_smoke` drives `SYS_VM_CREATE` →
`SYS_VCPU_RUN` on the SVM backend, and the run arm's NRIPS precondition
is fail-closed with the total EXITCODE→`VmExit` table in
`kernel/src/vm.rs`. QEMU TCG advertises `svm`+`npt` but no `nrip-save`
(DQ-29-1, `kernel/logs/r29-dq/`), so all SVM runtime rows stay
**host-gated (K)** verbatim — the real `vmrun` exit matrix, the
host-tick `ExternalInterrupt` preemption pin (DQ-29-8), and live
pause/teardown are K-pending on the AMD nested-KVM box
(`kernel/logs/r29-k/`, user-owned provisioning). VMX rows unchanged
(Phase-41 Intel matrix).

## Phase-30 status note (2026-09-20, PLAN-PHASE30 30.6 — status text only)

Phase 30 is the pre-K contract+mechanism phase. T-evidenced under TCG
(`kernel/logs/r30-1/`, `r30-2/`, `r30-6/`): the A-29-1 register door
(`SYS_VCPU_REGS`, row 71 — ops 0–3 scalars in/out over the closed
`VcpuReg` space on a created-but-refused vcpu; NRIP read-only, door
writes survive create-time defaults per DQ-30-1(b)) and the A-30-2
bulk map (`SYS_GMEM_MAP_RANGE`, row 73 — interval-compact tracker,
prefix-commit returns committed pages in RDX, overlap refusal,
head/tail/interior per-gpa unmaps). The 30.6 sweep added:
`SYS_VM_INJECT_INTERRUPT` callable on the Vm cap (acceptance/ordering
only — the injection's runtime effect is K-parked), `SYS_VCPU_PAUSE`
on the never-entered vcpu, ordered `SYS_GMEM_UNMAP` incl. re-unmap
refusal, and §9 teardown of the never-entered Vm family with the §9.5
masks at `0x0` on serial (`[TEARDOWN] vCPU freed ever_entered=false`,
`Vm freed run_cpu_mask`, `GuestMemory flush_cpu_mask`, then the
expected host-gated SVM gmem-flush quarantine). All SVM runtime rows
stay **host-gated (K)** verbatim — real `vmrun` exits, injection
observation, and live-entry teardown are K-pending on the AMD
nested-KVM box (`kernel/logs/r30-k/`, user-owned provisioning). VMX
rows unchanged (Phase-41 Intel matrix).

## Phase-31 status note (2026-09-20, PLAN-PHASE31 31.9 — status text only)

Phase 31 is the paravirtual-transport phase, reconciled to the K-gated
tree. Landed host-side (evidence class H — host pins plus the P31-R8
hostile-input suite, no guest instruction executed): the virtio-pci
transport + split-virtqueue engine + `GuestMem`, the virtio-console and
virtio-vsock device models (`vmm_smoke/src/virtio/`), and the VB1 codec
harness (`vmm_smoke/src/vb1/`) over the ratified frozen wire — the
phase's paravirtual-transport model crates, dormant-compiled into
`vmm_smoke` pending the K substrate. Correctives landed: the F-30-05-1
provider fix + the ratified A-31-BLK `D3_OP_CLOSE`/pull-cursor-lapse
wire text (BLK-CONF v3 28/28 on TCG), the N6+F-30-06-1
bounded-resource teardown pair, and `MAX_IO_INTERCEPTS` 16→64
(DQ-31-1(a)). All SVM runtime rows stay **host-gated (K)** verbatim —
the guest legs (virtio-pci enumeration at CF8/CFC, `console=hvc0`, the
AF_VSOCK connect + VB1 HELLO/PING-PONG, the notify-page-only `Npf`
histogram gate) are K-pending on the AMD nested-KVM box, recorded
run-ready in `kernel/logs/r31-k/NOTES.md` with the r30-k legs carried
verbatim (user-owned provisioning). VMX rows unchanged (Phase-41 Intel
matrix).

## Phase-32 status note (2026-09-21, PLAN-PHASE32 32.7 — status text only)

Phase 32 is the passthrough-mechanism phase — the `vmm` claims a real
PCI endpoint (the e1000 `0000:00:02.0`, P32-R2/DQ-32-3) like any
driver domain and hands it to a guest. Landed: the A-32-1
`SYS_GMEM_MAP_IOMEM` door (row 74 — claim-minted IoMem pages guest-map
as UC NPT leaves, `NptPerms` memory-type bits) and the A-32-4
`SYS_DEVICE_CFG` door (row 75 — config-space reads + masked
`PCI_COMMAND` writes); the join-time BAR-window authoring leg
(per-page `len=0x1000` slices, read-only probes — DQ-32-6) with the
GSI-11 relocation freeing the e1000's INTx route (DQ-32-7); and the
`vmm_smoke/src/pt/` passthrough device model — config-space shadow +
write whitelist + drop histogram, BAR mirror, the RAM-backed IOAPIC
INTx model, INV-PT-1 bookkeeping, and the teardown orderer (evidence
class H — host pins, no guest instruction executed). T-evidenced under
the `pt` TCG profile (`kernel/logs/r32-4/`, `r32-6/`, both IR
postures): the claim set minted and DDENV-corroborated, a real e1000
`STATUS` read through the vmm's own IoMem mapping, `GMEM_MAP_IOMEM`
accept + typed refusals, the honest `DMA_ATTACH_DEVICE` refusal
(`VirtioDevice entry not found` — the tagged-inert handle resolution,
P32-R9/DQ-32-5), Interrupt bind + INTx inject/EOI/ACK machinery, and
the teardown/re-claim sequence (GCP-6, no `RevokeIndeterminate`). All
SVM runtime rows stay **host-gated (K)** verbatim — the
guest-observation legs 32-K1..32-K5 (the bare payload's `STATUS` read
at the guest-chosen BAR GPA, the INTx chain end-to-end, the attach
status question, the UC-leaf read-back, live-guest teardown/re-claim)
are K-pending on the AMD nested-KVM box, recorded run-ready in
`kernel/logs/r32-k/NOTES.md` with the r31-k legs carried verbatim
(user-owned provisioning). VMX rows unchanged (Phase-41 Intel
matrix).

## Phase-33 status note (2026-09-21, PLAN-PHASE33 33.5 — status text only)

Phase 33 is the driver-grade surface phase — the K-gated
reconciliation of the roadmap's real-driver text over the Phase-32
passthrough mechanism. Landed host-side (evidence class H + the
`tools/run-r33-pt-tcg.sh` TCG legs under both IR postures and both
`pt`/`ptvblk` profiles): the PCIe cap-chain walk authoring typed
`ChainVerdict` broker evidence onto `DeviceResources.sec65` at join
(the §6.5 honest-unknown literals become the unprobed fallback —
33.1); the e1000 driver-coherence surface — per-page IoMem mint over
BAR0's real 128 KiB extent (32 UC mirror leaves), the curated
cfg-shadow excision (MSI/MSI-X `hidden=2`, `DropClass::Excised` as
the 8th class, BAR1/BAR3 unassigned-zeroed, `PCI_EXP` real-RO), the
BAR2 I/O BAR `BarIo` deny-and-document (33.3); the grown claim window
(40..110) with relocated pt spec bands and the `ptvblk` vblk-claim
variant at base_slot 120 (33.4); and the claim→broker-issuance
bridge admitting `Unprovisioned`/`Revoked` when a live claim binds
device → same owner root → recorded generation (33.4b). The honest
attach frontier: `re-point 00:03.0 2→3 refused (not quiesced)` —
PHASE4's boot-transport provision holds `00:03.0` in kernel DMA
domain 2; the boot-attachment quiesce/detach protocol is Phase-34
scope (named carry). All SVM runtime rows stay **host-gated (K)**
verbatim — the promoted 32-K1..K5 set plus 33-K1..K3 (stock `e1000e`
probe under the curated model, the literal blk-provider chain,
driver-grade teardown/re-claim) are K-pending on the AMD nested-KVM
box, recorded run-ready in `kernel/logs/r33-k/NOTES.md` with the
r32-k legs carried verbatim (user-owned provisioning). VMX rows
unchanged (Phase-41 Intel matrix).

## Phase-34 status note (2026-09-21, PLAN-PHASE34 34.5 — status text only)

Phase 34 is the boot-attachment handoff phase — the claim-authorized
release of PHASE4's capless boot-held DMA binding so a claimed device
can leave kernel DMA domain 2 and attach under the claiming domain.
Landed host-side (evidence class H + `tools/run-r34-pt-tcg.sh` TCG
legs): `IommuManager::assignment_domain(bdf)` +
`release_held_binding(bdf, expected_did)` with the typed refusal
lattice — absent assignment, blocked-domain no-op `Ok`,
foreign-domain `PermissionDenied`, live binding (`mappings`
non-empty OR `queue_armed`) refused `UnsafeToEnable` per P34-R2 —
and `detach_and_deprogram` (IRTE drop + blocked CE re-point +
domain-scoped invalidate) strictly before `set_blocked_domain`,
journaled `[P34-RELEASE] bdf old_did new_did=blocked` (34.1); the
release seated inside `SYS_DMA_ATTACH_DEVICE` after
`issue_dma_attachment` (the claim authorization) and
`open_authorized_domain`, immediately before
`attach_and_program_device` (which re-programs the IRTE the release
dropped), post-release attach failure parking the device in the
blocked domain + journal (DQ-34-4(a)), `entry.iommu_domain`
re-stamped on success (P34-R3) (34.2). TCG milestone at 34.3 —
`ptvblk` + `intremap=1`, 3/3 deterministic: `P34-RELEASE
old_did=2 new_did=0` → `context programmed did=3` → `pt vblk
attach=Ok` → `pt vblk detach=Ok`; under `intremap=0` the §5.1 IRTE
gate still refuses first (`rc=0xfffffffffffffff9`,
`p34_release_count=0`, boot binding byte-identical — the
side-effect-free-refusal pin); `pt` profile byte-identical (the
native `virtio_blk_driver` keeps driving domain 2 — non-regression,
not a target). Boot domain 2 stays a kernel-held artifact — capless,
no `DmaDomainObject` can ever name it, so re-attach to its identity
is impossible post-handoff (DQ-34-2(a), the §5.2 documented
exception); a claim-revoke inside the release→attach window is
unreachable — the whole door body runs under the single
`CAP_SPACE.lock()`. All SVM runtime rows stay **host-gated (K)**
verbatim — the carried 32-K1..K5 + 33-K1..K3 sets plus 34-K1 (the
roadmap's N1/net-provider milestone verbatim) are K-pending on the
AMD nested-KVM box, recorded run-ready in
`kernel/logs/r34-k/NOTES.md` (user-owned provisioning). VMX rows
unchanged (Phase-41 Intel matrix).

## Phase-35 status note (2026-09-21, PLAN-PHASE35 35.5 — status text only)

Phase 35 is the live-binding lifecycle phase — the kernel quiesce of
a live `DmaDomain`, the held-binding drain, and the TCG re-provision
arc. `SYS_DMA_DOMAIN_QUIESCE` on an attached domain now runs the real
§3.2 hardware leg — `quiesce_attached_hardware_leg` →
`quiesce_domain_devices` (per-device CE→blocked re-point + the
domain-scoped flush, `[P35-QUIESCE] did cleared`), gated on
`pre_lifecycle ∈ {Created,Active}` + attached, the verdict recorded
once in `DmaDomainClaim.hardware_quiesce` (never re-decided);
`claim_drain_entry` carries the same leg inside the claim's
`CAP_SPACE.lock()` hold at the door-boundary drain points
(`SYS_PROCESS_EXIT`/`SYS_CNODE_REVOKE` — DQ-35-2(a); the dedicated
G-19-1 reclaim thread stays deferred), so a revoked attached domain
drains to `Quarantined`+confirmed → `complete_drain_entry` frees it
— the pre-35 permanent-wedge arm closed (35.1/35.2). A capless *live*
held binding now drains inside `SYS_DMA_ATTACH_DEVICE` —
`drain_held_binding`: liveness pair (`armed_notify_for_bdf` AND
non-empty `mappings`) → idle→`release_held_binding` delegate →
provability gate (`UnsafeToEnable` pre-leg, side-effect-free) →
`disarm_queue_for_bdf` (the second `queue_armed` writer — clears
armed + cuts `iommu_domain` in one table hold) →
`revoke_domain_mappings` → doorbell→bounded FSTS fault-probe +
`drain_faults` → `detach_and_deprogram` ALWAYS (probe-fail is
`HardwareTimeout`, denied-but-intact) → `[P35-DRAIN]` (35.1/35.2).
TCG milestone at 35.3 — `ptvblk` + `intremap=1`, 3/3 deterministic
(the DQ-35-4(a) revoke-and-re-claim choreo): gen-1 drives the
PHASE4-held binding live → anchor-revoke → gen-2 re-claim →
`[P35-PROBE] observed=true` → `[P35-DRAIN] old_did=1 new_did=0
disarmed=true revoked=1 probe=true` → `pt vblk attach=Ok` →
`[P35-QUIESCE] did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk
detach=Ok` → `pt vblk gen2 quiesce=Ok`; under `intremap=0` the §5.1
IRTE gate still refuses first (`rc=0xfffffffffffffff9`,
`p35_drain_count=0`, `p35_quiesce_count=0`, `p34_release_count=0`,
live binding untouched). Drain edge cases
dispositioned (35.5): the disarm window is unreachable to door-side
verbs under the single `CAP_SPACE.lock()`; a device-side fault
racing it is what the bounded probe + `drain_faults` observe
(n-34-2 documented-unfenceable); re-arm after a refused drain cannot
restore DMA (`mark_queue_armed` never re-stamps `iommu_domain` —
only a claim-authorized attach does); a second claimant mid-drain
serializes at the same hold. `containment_confirmed` now reports the
proved verdict on the emulated VT-d leg (DQ-35-5(a)) — real-silicon
containment stays Phase-37. R-LDD-8's "one LDD until Phase 35 proves
re-provision" got its H/T half recorded — the kernel re-provision arc
is H/T-proven; the across-LDD-death guest half stays K. All SVM
runtime rows stay **host-gated (K)** verbatim — the carried
32-K1..K5 + 33-K1..K3 + 34-K1 sets plus 35-K1 (the roadmap's
lifecycle text verbatim) are K-pending on the AMD nested-KVM box,
recorded run-ready in `kernel/logs/r35-k/NOTES.md` (user-owned
provisioning). VMX rows unchanged (Phase-41 Intel matrix).

## Phase-36 status note (2026-09-22, PLAN-PHASE36 36.7 — status text only)

**SVM surface — settled this phase:**

- `SYS_VCPU_KICK` landed (row 76, A-36-1) — the async vCPU interrupt
  door this page's preemption section presumed: a flag latch under
  the `SYS_VCPU_PAUSE`-shaped owner gate (`try_lock`, no spinning),
  a resident-cpu IPI at `VCPU_KICK_IPI_VECTOR` (254) for an
  in-flight `vmrun`, consume at run entry (parked) or at the fold
  (resident — the fold consumes before exit-code translation), the
  run reporting `VCPU_RUN_EXIT_KICK` (16) — never a host-vector
  `ExternalInterrupt` (DQ-36-2(a)); the contract is "the current or
  next run observes the kick", no latency bound (P36-R2); a second
  kick on a latched flag coalesces to `Ok`.
- The kick IPI joins the vector allocation — 254: 250 preemption,
  251 TLB shootdown, 252 pull-task, 253 `IRTE_ATTACH_VECTOR` host
  side, 255 APIC spurious. `isr_254` is EOI-only; the armed INTR
  intercept forces the `#VMEXIT` (DQ-29-8's shape).
- Currency note re-confirmed (the §9.5 pin's domain): refused kicks
  write no records; an entry-consumed kick writes no records
  (`entered_backend` stays false); a fold-consumed kick follows a
  real `vmrun` and the masks carry the cpu that actually ran.
- MSI/MSI-X reach the phase-32 model's passive surface, not SVM
  dispatch: `SYS_INTERRUPT_MSI_BIND` mints the per-vector singleton
  (row 77, A-36-2); the guest-visible cap chain un-excised at 36.4
  (DQ-33-4 lift — authored `0x05`/`0x11` caps) plus the bounded
  `SYS_DEVICE_CFG` MSI-X message-control write arm the delivery
  path the bare payload walks on the box.
- K legs recorded for the phase: **K-36-1** (resident kick
  interrupts a `vmrun`), **K-36-2** (kick-under-load ordering vs
  injected interrupts), **36-K1..36-K4** (the roadmap's guest legs +
  MSI delivery on real silicon + authored IRTEs on real VT-d +
  authored INTx on a real APIC) — run-ready verbatim in
  `kernel/logs/r36-k/NOTES.md` (the AMD nested-KVM box is still
  user-owned). VMX rows unchanged (Phase-41 Intel matrix).

## Phase-37 status note (2026-09-22, PLAN-PHASE37 37.5 — status text only)

Phase 37 is the containment-verdict phase — it **consumed zero ABI
rows** (Phase 36 consumed rows 76/77; rows 67–69, 72 and 78–79 stay
reserved verbatim — DQ-37-2(a) resolved GETFAULT-only, so A-37-1
`SYS_DMA_DOMAIN_SET_NOTIFY` stays named-not-consumed) and landed the
containment verdict on the emulated VT-d backend: the 37.2 TCG
milestone (`ptvblk` + `intremap=1`, `tools/run-r37-2-tcg.sh`,
`kernel/logs/r37-2/ptvblk-ir1/`) armed the live-attached domain's
queue at the unmapped IOVA `0x8400000`, doorbelled, and the
door-boundary drain delivered the FRCD record verbatim —
`[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2
class=Translation reason=0x0106 iova=0x8400000` → `[P37-FAULT]
quarantine domain=2 did=Some(3) containment_confirmed=true` →
`lifecycle Active -> Quarantined` → `SYS_DMA_DOMAIN_GETFAULT`
returning the typed record (`pt fault recorded reason=262
iova=0x8400000 id=25`) → A-16-5 reclaim eligibility exercised
verbatim (`pt fault quiesce refused rc=…f8` — Quarantined is not
quiesceable — `pt fault detach=Ok` → settle refused). The SVM
surface is untouched — no run/exit/kick semantics changed; the
phase's only kernel line was the monotonic `containment_confirmed
|=` write (`dma_domain_process_fault`, re-fault idempotence). All
SVM runtime rows stay **host-gated (K)** verbatim — the carried
inventory is promoted to `kernel/logs/r37-k/NOTES.md` (K-1..K5,
§9.5, F-22-9, 31-K*/32-K*/33-K*/34-K1/35-K1/36-K1..K4,
K-36-1/K-36-2, plus this phase's **37-K1** contended fault-drain
storm and **37-K2** domain-overlap storm — `-smp` unreachable on
TCG, MissingInvariantTsc); the bare-metal AMD campaign records
run-ready verbatim in `kernel/logs/r37-hw/NOTES.md` per the roadmap
row's own parked-not-skipped clause (user-owned provisioning). VMX
rows unchanged (Phase-41 Intel matrix).

## Phase-38 status note (2026-09-22, PLAN-PHASE38 38.7 — status text only)

Phase 38 is the LDD-display phase — it **consumed zero ABI rows**
(A-38-1 appended contract text to row 74, the `IoMem`/`MmioWindow`
row; rows 67–69, 72 and 78–79 stay reserved verbatim; `notification:
Option` still never set) and landed the **PS-bit leaf machinery** —
the NPT's first non-4 KiB leaves:

- `kernel/src/arch/x86_64/svm.rs` — **landed**: `NPT_PS` turns a PD
  or PDPT slot into a leaf — `map_iomem`'s `21 | 30` arm installs a
  PD-PS (2 MiB) or PDPTE-PS (1 GiB) leaf via `map_ps_leaf`; walks
  and linear translates terminate on PS leaves; unmap is
  leaf-atomic at all three levels; a 4 KiB unmap refusing on a PS
  leaf is typed, never a silent split; the 4 KiB floor is
  untouched — mixed-granule neighbors never fuse.
- `kernel/src/arch/x86_64/vmx.rs` — **compile-verified twin**: the
  same leaf-write/translate/unmap arms under the EPT table;
  compile-only (TCG selects the SVM backend) — VMX rows unchanged
  (Phase-41 Intel matrix).
- `kernel/src/vm.rs` — `map_iomem` is the door
  (`SYS_GMEM_MAP_IOMEM`): `size_bits ∈ {12,21,30}` → PT / PD-PS /
  PDPTE-PS; EXEC refused up front, then both-ends leaf-alignment —
  a misaligned `gpa`/`hpa` fails `InvalidGpa` typed;
  `backend_map_range` carries `granule_bits` into the bound
  second-level table; every guest mapping journals its granule.
- The data contract moved — **DDENV v2** (`DDENV_VERSION=2`,
  `chunk_count` occupancy per window) — a data-contract change, not
  an ABI row; the v1 block fails the version handshake typed.

Exercised under TCG on the ptgpu set (38.2): the mirror installed
the gpu's BAR1 as `leaves=1` and BAR4 as `leaves=4` — the device's
recorded windows enumerate 5 × 4 KiB chunks verbatim
(`mmio=5 … 136@0xc10c7000 … 140@0x800007000`); the 256 MiB
`max_hostmem`→128 × 2 MiB figure is host-pin arithmetic under
`MAX_CLAIM_IOMEM_MINTS=192` (never `size_bits=28`, never 256
per-page caps), not a TCG-observed shape — the ptgpu fixtures
exercise small windows only. Host-pinned: `r38_3` ×22 (all three
levels round-trip; 253 non-admitted `size_bits` refuse verbatim on
both the retype and map gates — EXEC-before-granule order; DDENV v2
offset-frozen wire + v1 handshake refusal).

All SVM runtime rows stay **host-gated (K)** verbatim — the carried
inventory is promoted to `kernel/logs/r38-k/NOTES.md` and gains
**38-K-4** (the NPT leaf path under a running guest — the guest
walks its device mappings through the 2 MiB leaves while
`virtio_gpu` runs — requires K, never claimed here). The bare-metal
RX 7600 campaign records run-ready verbatim in
`kernel/logs/r38-hw/NOTES.md` (38-HW-1..4 — user-owned
provisioning; the boot GPU stays untouched per P38-R6). VMX rows
unchanged (Phase-41 Intel matrix).

## Phase-39 status note (2026-09-22, PLAN-PHASE39 39.7 — status text only)

Phase 39 is the R0.11 hardening / Ring-0 device-model removal phase —
it **consumed zero ABI rows** and removed the Phase-7-era in-kernel
device-model set:

- `kernel/src/arch/x86_64/svm.rs` — **4160→1604**: the smoke island (`SvmSmokeGuest`, `SvmExitSnapshot`,
  `SvmSmokeObserved`, `SvmIoioExit`), `SvmInitReport`,
  `SvmHost.vmcb`, `SvmPage.fill`/`copy_from`, the contiguous
  `init_bsp_svm`/`prepare_vmcb_*_smoke`/`launch_*_smoke_guest`/
  `run_svm_smoke_guest`/`handle_svm_{cpuid,ioio,npf}_exit` block,
  `read_tsc`, dead `SvmError` variants, and every
  SMOKE_/LINUX_/UART/PIC/PIT/CMOS/PS2/PC_SPEAKER/PCI_CONFIG/ACPI_PM
  const.
- `kernel/src/arch/x86_64/vmx.rs` — **4096→1610**: `MOCK_BZIMAGE`,
  `GuestPage`, `GuestKind`, `LinuxGuestResult`/`LinuxGuestSmokeReport`,
  `VirtualUart16550`, `PortIoExit`, `GuestMemory`, the
  `LinuxPayload*`/`BzImageHeader`/`LinuxGuestLayout`/
  `PreparedLinuxGuest` stack, `emulate_linux_cpuid`,
  `handle_linux_msr_exit`, `emulate_linux_pio`, `cmos_value`,
  `pci_config_absent_value`, `configure_vmcs_{guest,linux_guest}_state`,
  `handle_port_io_exit`, `vmlaunch_linux_entry`, the dead `VmxError`
  variants. `handle_vmexit` reduced to the `vmexit_stub`→handler
  contract — read `VmExitContext`, serial-print,
  `VmExitAction::Stop`.
- **KEPT mechanism verbatim** (P39-R2 — never silently kept): the
  vmentry contract (`svm_vmrun_stub`, `vmexit_stub`, `vmxoff_bsp`,
  `vmlaunch_entry`, `vmresume_failed`), VMCB/VMCS setup including
  the DQ-30-1(b) vcpu-create boot call, the VMXON lifecycle, the
  NPT/EPT leaf machinery (`map_4k`/`map_ps_leaf`/`unmap_leaf`/
  `translate`, UC-leaf emission `NPT_PWT|NPT_PCD`), the
  exit-dispatch skeleton, and the probe machinery
  (`SVM_FEATURE_NRIP` decode kept). Feature flags removed:
  `guest-control`, `linux-guest-debug`, `linux-guest-embedded-payload`,
  `hypervisor-linux-smoke`, `hypervisor-smoke`; kept:
  `hypervisor{,-common,-svm,-vmx}`.
- **Suite re-baselined** — 2536→2530 at `fc2da91` (−6 =
  `r05_vmexit_decode` retired-named; three re-anchors pass in
  place; the 84 `guest_control` `#[cfg(test)]` tests retired with
  the module and were never part of the floor) → 2565→2559
  post-rebase — every movement named in the
  `kernel/logs/solo-integration/r39-4-removal.cmd.txt` delta table.
  No silent decrease.
- 39.7 carried the Navi33 policy's own tail out of the kernel —
  the candidate-discovery surface left `kernel/src/pci/topology.rs`
  for `tools/navi33_candidates.py` (DQ-39-5(a); kernel keeps BDF
  enumeration + claim surface only).

All SVM runtime rows stay **host-gated (K)** verbatim — the carried
inventory stays promoted at `kernel/logs/r38-k/NOTES.md`; the
bare-metal RX 7600 campaign stays recorded run-ready at
`kernel/logs/r38-hw/NOTES.md` (user-owned provisioning; the boot
GPU untouched per P38-R6). VMX rows unchanged (Phase-41 Intel
matrix). **No gate disposition flips** — the hardware-gate rows
keep their verbatim posture.

## Phase-40 status note (2026-09-22, PLAN-PHASE40 40.6 — status text only)

Phase 40 is the R0.12 ABI/wire freeze phase — it **consumed zero
ABI rows** and touched no hypervisor mechanism:

- The VM/VCPU/GMEM surface — rows 50–59, 71 (`SYS_VCPU_REGS`),
  73–74 (`SYS_GMEM_MAP_RANGE`/`SYS_GMEM_MAP_IOMEM`), 76
  (`SYS_VCPU_KICK`) — is **frozen verbatim as contract** in
  `docs/ring0/ABI-FREEZE-1.0.md` §3; the former Provisional
  class retires (DQ-40-10). A frozen provisional row is a
  stable *contract*, never a validated *mechanism* (DQ-40-7) —
  no row's evidence class moves.
- The freeze's enforcement is mechanical since Phase 40.4:
  `tools/freeze_manifest.py` re-derives the frozen surface into
  the committed `conformance/abi-freeze-1.0.manifest.txt`,
  `tools/check-abi-freeze.sh` fails any wire/ABI drift without
  an amendment marker (a §13 record or a `decisions/` file),
  and `.github/workflows/abi-freeze.yml` runs it in CI; the
  freeze is effective from the Phase-40.5 sign-off (`31dd2a84`
  — R0.12 CLOSED).
- The kept post-removal mechanism (vmentry/vmexit contract,
  VMCB/VMCS setup, VMXON lifecycle, NPT/EPT leaf machinery,
  probe) is untouched — the freeze's subject is the wire
  surface, disjoint from 39.4's kernel-internal set.

All SVM runtime rows stay **host-gated (K)** verbatim — the
carried inventory stays promoted at `kernel/logs/r38-k/NOTES.md`;
the bare-metal RX 7600 campaign stays recorded run-ready at
`kernel/logs/r38-hw/NOTES.md` (user-owned provisioning; the boot
GPU untouched per P38-R6). VMX rows unchanged (Phase-41 Intel
matrix). **No gate disposition flips** — the freeze is
ABI-surface, never silicon.
||||||| parent of 0f1edbf3 (phase39 39.8: the doc+structural half — DQ-39-9(a) re-point records appended verbatim at r37-k/r38-k END (6 moot / 11+12 re-pointed per inventory, every leg named at its surviving carrier); carries sweep — all 28 rows re-dispositioned at 39.8 + 8 phase-new rows (F-40-1-5→41.x, F-40-3-1/3→post-freeze amendment-or-fix lane, m-38-2→post-freeze DDENV-schema corrective, FINDING-39-6-1/2 closed 0fb6ee8, m-38-1 record-only); phase-close tails (RING0_ROADMAP close-out naming 39-rev + IOMMU/HYPERVISOR_STATE tails + TRACK-U discharge note); r39_8 x7 structural pins; r28-svc TCG evidence (attributed ARMED lines on the scripted leg); ledger row at END; sidecar r39-8-dispositions.cmd.txt)

## Phase-39 close-out tail (PLAN-PHASE39 39.8 — status text only)

- **All substantive rows landed; 39-rev is the named exit gate.**
  The removal + corrective + relocation + dispositions rows all
  carry `done` in `PLAN-PHASE39.md`'s ledger; the phase's named
  carry (`IPC_TIMEOUT_ARMED`) discharged at `1b09b7e1` — the armed
  line emits once per door with `door=`/`ep=`/`domain=<vspace-root>`
  verbatim (the named-honest domain tag; the domain's NAME is
  init-side per R-U-6).
- **m-38-1 record** (38-rev minor): the "128 × 2 MiB chunks"
  arithmetic attached to the TCG-exercise sentence above (:445-448)
  stays verbatim as the historical text — the honest reading: it is
  the host-pinned large-page arithmetic, NOT the TCG-observed leaf
  shape (the gpu ddenv line reports `mmio=5` = 5×4 KiB chunks and
  `leaves=4` = 4×4 KiB installs). Prose disposition recorded
  verbatim per the 38-rev note — the historical sentence is not
  rewritten.
- **The K inventory's orphaned legs re-pointed** — the DQ-39-9(a)
  tables landed verbatim at `kernel/logs/r37-k/NOTES.md` +
  `kernel/logs/r38-k/NOTES.md` ends (31-K1..6 closed-as-moot;
  32-K1..5 carrier-changed to the phase-39 launch block;
  33-K1..3/34-K1/35-K1/36-K1/38-K-1 subject-re-formed at the
  Buildroot/`tools/linux-guest` + 38-K-2 carrier; every
  mechanism/silicon leg unchanged). No leg silently points at
  deleted machinery.
- **Suite re-baselined again** — the 39.8 lane's pins + refreshes
  ride on the Phase-40-landed base (2636/0/19 + 19 doctests at the
  40.4 record); the final count is the lane's ledger + sidecar
  record. All SVM/VMX runtime rows stay **host-gated (K)** verbatim.

## Phase-41 status note (2026-09-22, PLAN-PHASE41 41.5 — status text only)

Phase 41 published `docs/ring0/R0_13_PLATFORM_MATRIX.md` — the
post-removal mechanism-fidelity matrix over the surviving
hypervisor surface (the 41.1 code census's row set × the five
evidence-classed columns {TCG-SVM, KVM-AMD, KVM-Intel, HW-AMD,
HW-Intel}; every cell evidenced or named `not run — gated on X`
verbatim). This note re-states the "Matriz de paridade" rows above
honestly against the post-removal mechanism — the matrix itself is
the row-of-record; normative text above is unchanged.

- **Inicialização/state** — SVM: probe + firmware-lock gate
  executed under TCG every grid boot (T — `kernel/logs/r41-3/`).
  VMX: the probe/lock surface exists provisioned-uncalled;
  `not run — gated on Intel silicon`.
- **Per-CPU, VM e vCPU objects** — SVM: the `Svm{vmcb,asid,frame}`
  triple + `SvmInterceptBitmaps` + ASID pool allocated and
  door-armed under TCG (T). VMX: `Vmcs::new` only — no
  guest-state authoring exists (PG-41-1-3); gated.
- **EPT/NPT e memória guest** — SVM: NPT machinery exercised by
  every map door in the grid (T); the NP_ENABLE/N_CR3 VMCB write
  is entry-side → `not run — gated on nrip-save`. VMX: EPT leaf
  parity proven host-side (`r41_2`) — execution gated.
- **Invalidation/ASID/VPID** — SVM: ASID allocated at create (T);
  the TLB_CONTROL write entry-side → gated. VMX: no VPID, no
  INVEPT — named absences (PG-41-1-11/14); gated.
- **CPUID/I-O/MSR/HLT exits** — SVM: decode total + host-pinned
  (r29_4/r41_1); the exit path itself gated on nrip-save. VMX:
  decode-contract parity authored at 41.2 (total
  `vmx_exit_reason_to_vmexit`) — `handle_vmexit` stays the
  unwired skeleton (DQ-41-5(b)); gated.
- **Interrupt injection/APIC/timer/SMP** — SVM: the live
  V_IRQ+vector door write evidenced (T — vmentry-r30-6).
  VMX: `staged_inject` never consumed (PG-41-1-5); no
  external-interrupt exiting armed (PG-41-1-10) — named
  single-vendor; SMP/multi-AP stays the I.3B HOLD (re-attempt
  named on both vendors at 41.4, K-parked).
- **Shutdown/reboot/lifecycle** — SVM: the never-entered
  lifecycle halves exercised under TCG (create→refuse→inject→
  pause-fold→detach→teardown, `ever_entered=false` — T);
  the ran-halves gated. VMX: `vmclear` real-but-unreachable
  (`ever_entered` can never be true — PG-41-1-16); the
  cross-CPU doorbell is KI-4's authored leg; gated.
- **Scheduler/Ring 3 interface** — unchanged: the door surface
  is the frozen wire (Phase-40); mechanism legs parked.
- **Linux boot / Linux init** — the in-kernel consumer was
  deleted at 39.4; the domain-side carrier is
  `tools/linux-guest` (38-K-2 / KI-2) — both columns
  `not run — gated` verbatim. The "Historical evidence only"
  note above stands as history, never a current claim.

The "VMX rows unchanged (Phase-41 Intel matrix)" pointers in the
earlier phase notes resolve here: Phase 41's Intel column IS this
matrix's KVM-Intel column — authored and parked, every cell
`not run — gated on Intel silicon` (nested-VMX KVM or rented
bare-metal; DQ-RM-6 owner: the user). No gate disposition flips;
no silicon claim is made.

## 42.6 doc-status tail (2026-09-23, PLAN-PHASE42 42.6 — status text only)

**A-42-1-2 dispositioned at 42.6 — the gate audit's own suggested
disposition** ("a doc-status tail or the 42.2 statement's caveat"; the
tail lands on this document): **the body's parity matrix above
(:38–52) is stale — pre-removal prose.** Its rows predate the landed
R0.5 object model (`vm.rs`, CapTypes 14–16) and describe the
39.4-removed launch machinery: "Per-CPU, VM e vCPU objects:
Missing/Scaffold" reads against a model that exists, and "Linux boot:
Historical evidence only" describes machinery the tree no longer
carries. **Current posture lives in the appended phase tails** — the
Phase-39/40/41 tails verbatim, most recently the Phase-41 parity tail
directly above (decode-contract parity host-pinned; every execution
leg `not run — gated`). The body stands as history, never a current
claim — recorded **stale-with-named-tails** verbatim; a reader must
read the tails, not the body matrix.
