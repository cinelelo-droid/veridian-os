# Ring 0 component inventory
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Manter inventário permanente do Ring 0 com classes A–F e gates de evidência.

## Estado e âmbito

Baseline inicial: nenhum componente recebeu A. Classes: A consolidado e usado; B funcional mas incompleto; C experimental; D scaffolding; E obsoleto/aparentemente não usado; F indeterminado.

| Componente | Classe | Ficheiros | Boot normal | Feature gate | Testes | Unsafe | Próximo gate |
| --- | ---: | --- | --- | --- | ---: | --- |
| Boot/loader | B | main.rs, loader/* | Sim | nenhum | build | 20 | run reproduzível |
| CPU/GDT/TSS/IDT | B | arch/x86_64/* | Sim | nenhum | build | alto | fault tests |
| APIC/timer | B | smp.rs, timer.rs, smp_bootstrap_model (I.LC selected targets) | Sim | A.1 snapshot targets | host I.LC + KVM A.1 | 33 | topologia ACPI |
| PMM/VMM | B | mm/pmm.rs, vmm.rs | Sim | nenhum | build | 23 | stress MM |
| TLB | C | mm/tlb.rs, mm/tlb_protocol.rs | Sim | `r01d-tlb-ack` | host + normal/timeout QEMU | 5 | concurrent repeats |
| Scheduler/TCB | B | sched/* | Sim | nenhum | gated | 20 | stress SMP |

R0.1C.2 validation (2026-07-13): Scheduler/TCB keeps class B. Three temporary
QEMU `-smp 4` passes cover legitimate wakeup, duplicate containment, both
migration directions, bidirectional contention, and timeout rollback. This is
a bounded four-queue/Q8 contract, not a claim of generic topology, TLB
shootdown acknowledgments, or priority-inheritance coverage.
| Capabilities | B | cap/* | Sim | nenhum | gated | 2 | lifecycle tests |
| IPC/notifications | B | ipc/*, syscall | Sim | nenhum | gated | 0 | timeout/PI |
| ELF/initramfs | B | loader/* | Sim | nenhum | build | 9 | Ring 3 loader |
| FPU/context | B | context.rs | Sim | nenhum | nenhum | 19 | SIMD switching |
| ACPI/PCI | B | acpi/*, pci/* | Não | acpi,pci | build + host HPET parser | 10 | MADT/caps |
| HPET F.0 prereq | C | acpi/hpet.rs, arch/x86_64/pre_if_hpet.rs | Não | `r02b-i3af0-hpet` | host pure + KVM F.0 | 2 | I.3A-F calibration |
| HPET F.0E temp enable | C | pre_if_hpet.rs, hpet_temp_enable
- `tsc_hpet_calibration` — R0.2B-I.3A-F pure models + HPET/TSC sample math.rs | Não | `r02b-i3af0e-hpet-temp-enable` | host + KVM F.0E | 1 store pair | I.3A-F |
| PM Timer F.0W | C | acpi/fadt.rs, arch/x86_64/pre_if_pm_timer.rs | Não | `r02b-i3af0w-pm-timer` | host pure + KVM F.0W | 3 | F.0E enable tx |
| IOMMU | C | iommu/* | Não | iommu* | build | 8 | DMA maps |
| VMX/EPT | C | vmx.rs | Não | hypervisor-vmx | build | 82 | Intel run |
| SVM/NPT | C | svm.rs | Não | hypervisor-svm | histórico | 40 | current run/init |
| Common VMM API | D | hypervisor/backend.rs | Não | hypervisor-common | nenhum | 0 | vCPU objects |
| Device ownership | D | ausente | Não | n/a | nenhum | 0 | design/ABI |
| Serial/framebuffer | B | serial.rs, framebuffer.rs | Sim | nenhum | histórico | 20 | Ring 3 services |
| Panic/hardening | C | panic.rs, handlers | Sim | nenhum | nenhum | 2+ | threat tests |

## Especificidade e limitações

Intel: VMX/EPT. AMD: SVM/NPT e AMD-Vi. Genérico: ACPI, PCI, cap, IPC, MM e scheduler. Há conflito de limites: quatro scheduler queues contra oito ACTIVE_VSPACES em mm/tlb.rs:27-37; AP IDs e policy Navi33 são específicos da máquina.

## Decisões pendentes e atualização

Marcar E/F só após reachability audit. Atualizar por módulo, feature, teste, unsafe ou migração Ring 3; não promover para A sem runtime e cobertura fortes.

## R0.1B validation update

The isolated harness now has 28 tests, including production CSpace/CNode/CDT
copy, mint, move, revoke, CPtr, and transactional cap-deposit paths. IPC and
notification cleanup with the real kernel registry has run under a temporary-
artifact QEMU `bringup-self-tests` image. The same image ran the CNode
dispatcher self-test. Capabilities and IPC/notifications remain class B:
usercopy-backed cap transfer and concurrency coverage are still incomplete.

## R0.1B.3 validation update

IPC/notifications remain class B, but the runtime claim is now stronger:
feature-gated temporary QEMU executed the Ring 3 SEND/RECV rendezvous, words,
zero/one/three cap transfer, usercopy rejection, deterministic rollback, and
no-precommit-wakeup recovery. The bounded trace demonstrated the deferred
`pending_ipc` completion order. SMP concurrency, timeout, PI, and destruction
lifecycle coverage remain outside this result.

## R0.1C validation update (in progress)

The isolated harness now has 29 tests. Its new production-linked scheduler
placement policy test proves that a remote mailbox acceptance selects the
target and a rejection retains the source rather than dropping or duplicating
the runnable thread. Scheduler debug/release builds pass, and a temporary
QEMU `-smp 4` image booted AP cores 1--3 and reached the loader. Scheduler/TCB
remains class B: mailbox saturation, contended-TCB delivery, and adversarial
wakeup/migration stress have not yet run at runtime.

A subsequent temporary raw-mailbox saturation attempt reached a debug `#UD`
before its R0.1C marker and was removed. This leaves Scheduler/TCB at class B
and makes the mailbox runtime contract a safety blocker rather than a completed
stress gate.

## R0.1D TLB update (bounded contract complete)

The TLB component remains class C. It has a serialized acknowledged coordinator
and host state model; three temporary four-vCPU fixtures observed remote
frame-A then frame-B translation after remap, two contended unmaps, and
post-ACK reclaim. The paired timeout fixture and log verifier establish only
the bounded four-CPU leaf lifecycle, not hotplug or page-table destruction.

## R0.1E validation update (2026-07-15)

`Scheduler/TCB` remains class B and `TLB` class C. R0.1E adds production
active/pending-CR3 targeting with two host regressions (44 isolated host tests)
and a feature-gated TCB/page-table trace. Three temporary base boots reached
LLM and Vision Ring 3 output without `#PF`, `#UD`, panic, or TLB timeout; one
isolated R0.1D run retained every ACK and reclaim marker. This is bounded boot
and revocation evidence, not proof of generic SMP, hotplug, or PCID/INVPCID.

## R0.1A validation update

Fourteen host-deterministic tests now exercise production-linked capability
derivation/revocation, IPC and notification queue transitions, scheduler
placement state transitions, and TLB remote-target selection. This does not
change component classes: CSpace syscall authorization, live SMP migration,
APIC IPI acknowledgement, and hardware runtime behavior remain outside the
finite model evidence.

## R0.2A MADT shadow update

`ACPI/PCI` remains class B. `acpi/madt.rs` adds read-only MADT discovery and a
bounded normalized topology behind `r02a-madt-shadow`; it explicitly does not
provide AP startup, routing, timers, x2APIC, hotplug or generic SMP support.
The fixed four-queue scheduler and fixed TLB online limit remain unchanged.

R0.2A.1 adds feature-gated temporal reconciliation only. It confirms the
previous `0x1` observation was pre-SMP and preserves the four-CPU policy,
fixed AP targets, and TLB protocol.

R0.2B-I.1 adds feature-gated frozen logical-topology integration. It does not
change the fixed trampoline or INIT/SIPI writes; a compatibility gate limits
them to dense QEMU-style APIC IDs. Scheduler and TLB IPI boundaries resolve
`LogicalCpuId` through the frozen map immediately before ICR access.

R0.2B-I.2 adds the feature-gated serial bootstrap slot. It preserves the
legacy INIT/SIPI destination policy while carrying and validating integral
trampoline parameters plus topology/attempt epochs.

R0.2B-I.3A adds a feature-gated BSP-only invariant-TSC deadline observer for
the retained serial bootstrap. It does not change the trampoline, payload,
epochs, state transitions, targets, scheduler, or TLB policy. Missing timing
capability remains a pre-INIT BSP-only outcome; a post-INIT deadline expiry is
terminal through the existing I.2 quarantine path.

## 39.4 removal status tail (2026-09-22)

The Phase-7-era in-kernel device-model set is removed (features
guest-control, linux-guest-debug, linux-guest-embedded-payload,
hypervisor-linux-smoke, hypervisor-smoke; kernel/src/guest_control/ whole;
kernel/build.rs; svm.rs/ 1604 lines, vmx.rs 1611). VMX/EPT and SVM/NPT
remain class C — the kept-mechanism surface per P39-R2 (vmentry contract,
VMCB/VMCS setup, exit dispatch, the R0_5 inventory): vmx.rs unsafe 108→82,
asm 19→17; svm.rs unsafe 53→40, asm 7→6 (the 47 baseline was stale;
recontagem no checkout era 53). Common VMM API keeps class D; backend.rs
lost only the launch_*_smoke_guest cfg arms. guest_control leaves no
component row — removed with the era, its 84 #[cfg(test)] unit tests
retired-named.
