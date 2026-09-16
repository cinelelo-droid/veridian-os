# ABI policy
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir princípios para ABI Ring 0/Ring 3 sem fechar números finais de syscall ou wire formats.

## Estado e âmbito

**Superado pelo contrato normativo.** Desde Phase 14 (R0.5, família Vm/Vcpu/GuestMemory) e Phase 18 (R0.6, DmaDomain) a ABI **contém** objetos VM/vCPU/DMA: syscalls 0–39 (core), 40–48 (VirtIO), 49 (process exit), 50–59 (VM), 60–66 (DMA), 67–69 (reservados); o error space tipado ocupa `u64::MAX-1..=MAX-10`. O contrato normativo Ring-3 é `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (Phase 22.1, ruling R-22-1 — normativo para conformance review; o freeze é do R0.12). Wrappers Ring 3 estão em libveridian/src/syscalls.rs.

## Objetos presentes

Presentes e contratados: `Vm`, `Vcpu`, `GuestMemory`, `DmaDomain`, `VirtioDevice`, `Interrupt` (IRQ), `IoMem` (MMIO), `IoPort`, `Policy`, `VSpace` — além dos objetos base (`Untyped`, `Tcb`, `CNode`, `Endpoint`, `Notification`, `Frame`). `SharedFrame` permanece **deferred** (R0.1B.4): existe no enum de tipos mas nenhuma superfície de syscall o cria ou mapeia.

## Versionamento e compatibilidade

Cada estrutura pública deve conter ABI major, ABI minor, feature bitmap, arquitetura, backend capabilities e security profile.

- Major quebra compatibilidade.
- Minor adiciona extensão compatível.
- Patch não altera contrato.
- Experimental é explícito e não integra o perfil estável.

Classificação de estabilidade vigente (R-22-1): **stable** — números 0–39/49, convenção de registos, taxonomia de erros, tipos de cap 0–11/13, layout de boot; **provisional** — blocos VirtIO 40–48, VM 50–59, DMA 60–66, `SYS_VSPACE_MAP_ANON`, receive-window IPC (input aceite, semântica não consumida), `SYS_VIRTIO_ROUNDTRIP_RESULT`; **deferred** — `SharedFrame`, syscalls 67–69, erros `MAX-11+`. Detalhe por syscall no contrato §9.

## Princípios

Nenhuma VMCS/VMCB pública; nenhum pointer kernel cru; guest memory por slots explícitos; rights e lifecycle explícitos; handles generation-safe; deny-by-default; cleanup idempotente; estruturas com tamanho e versão.

## Decisões pendentes, limitações e atualização

Não fechar formato de exits, queue/event model, snapshots, dirty tracking, huge pages, nested virtualization ou APICv/AVIC. A trait Vcpu em kernel/src/arch/x86_64/hypervisor/backend.rs:79-83 não tem implementação e não é ABI. Atualizar antes de adicionar syscall ou objeto público. Novos números de syscall, novos códigos de erro e novos tipos de cap são emendas de ABI que exigem revisão de arquiteto (disciplina A-20-1 / R-22-2).
