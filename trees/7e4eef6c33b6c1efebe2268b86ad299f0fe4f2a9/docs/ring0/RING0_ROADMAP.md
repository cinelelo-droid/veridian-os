# Ring 0 roadmap
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Organizar a evolução para Kernel 1.0 por tracks paralelos e gates de convergência.

## Estado e âmbito

**Scaffold de roadmap.** Não autoriza implementação. Cada fase exige evidência e preservação de boundaries em RING0_CHARTER.md.

| Fase | Objetivo e artefactos | Blockers / saída | Proibido antes da saída |
| --- | --- | --- | --- |
| R0.0 | Baseline e 12 documentos | Inventário/invariantes auditados | Implementação R0.x |
| R0.1 | Contrato e threat model | IDs, owners e revisão | Congelar ABI |
| R0.2 | Plataforma x86-64 genérica | MADT/topologia/timers | Prometer hardware global |
| R0.3 | Estabilizar AMD SVM/NPT | run atual, init ou limite explícito | Declarar maturidade sem evidência |
| R0.4 | Paridade Intel VMX/EPT | hardware Intel evidence | Claims de paridade |
| R0.5 | Interface virtualização comum | VM/vCPU/memory ABI | VMM Ring 3 amplo |
| R0.6 | AMD-Vi | maps, faults, recovery | Passthrough |
| R0.7 | Intel VT-d | mesmos gates + hardware | Passthrough |
| R0.8 | Driver domains/VMM Ring 3 | ownership e ABI | Device models kernel |
| R0.9 | Caps/IPC/MM audit | invariantes/testes | ABI freeze |
| R0.10 | SMP/concurrency hardening | stress/ack/lifecycle | Escalar CPU support |
| R0.11 | Security hardening | threat tests/fuzz plan | Tier 1 claims |
| R0.12 | ABI freeze | compat policy/review | Mudanças wire ad hoc |
| R0.13 | Matriz multiplataforma | Intel/AMD regressions | Kernel 1.0 |
| R0.14 | Kernel 1.0 | todos os gates | crescimento do TCB |

## Tracks paralelos

- Track A: Platform.
- Track B: Virtualization.
- Track C: Capabilities/IPC/SMP invariants.
- Track D: IOMMU/device ownership.
- Track E: Ring 3 ABI/services.
- Track F: Validation.

Convergências: C+E antes de ABI freeze; A+D antes de passthrough; B+E antes de VMM Ring 3; todos antes de R0.14.

## Próxima fase recomendada

R0.1A — Formalização e testes dos invariantes de capabilities, IPC, scheduler e TLB.

## Limitações, decisões pendentes e atualização

SVM, VMX, plataforma e IOMMU avançam em paralelo; não impor sequência linear falsa. Atualizar gates por evidência real e não iniciar passthrough, active IOMMU ou freeze ABI sem critérios de saída.

## R0.1A completion evidence and next task

The R0.1A host harness passed fourteen deterministic tests on 2026-07-11.
Kernel debug/release plus `bringup-self-tests`, VMX, SVM, and IOMMU feature
builds compiled for `x86_64-unknown-none`. This establishes finite policy
coverage, not runtime proof of SMP or APIC behavior; those remain explicit
R0.1B/R0.10 gates.

## R0.1B evidence and successor gate

R0.1B added finite real-module CSpace/CDT transaction coverage and compiled
kernel self-tests for registry-backed endpoint/notification index reuse. A
temporary-artifact QEMU run reached both its IPC marker and the CNode dispatcher
marker. It does not establish usercopy-backed cap transfer or SMP/TLB behaviour.
The next focused gate is a runtime syscall transfer test with explicit serial
markers; SMP migration and TLB acknowledgements remain separate R0.10 work.

## R0.1B.3 successor gate

The focused runtime syscall-transfer gate passed in a disposable QEMU checkout:
Ring 3 words, capability transfer, usercopy rejection, seven transactional
fault points, and no partial receiver wakeup emitted their dedicated markers.
The next IPC work is adversarial copyout-after-commit policy and SMP wakeup
stress, not expansion of VM/device ABI scope.

`SYS_CALL`/`SYS_REPLY_RECV` word-transfer parity is a separate ABI-design gate:
their current argument allocation does not provide the `SYS_SEND` extra-word
pointer. It must not be inferred from the R0.1B.3 SEND/RECV evidence.
