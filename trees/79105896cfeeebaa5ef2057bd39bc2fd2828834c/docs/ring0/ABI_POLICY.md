# ABI policy
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir princípios para ABI Ring 0/Ring 3 sem fechar números finais de syscall ou wire formats.

## Estado e âmbito

**Scaffold.** A ABI atual contém IPC, CNode, TCB, frame e IRQ em kernel/src/syscall/abi.rs:4-43; não contém objetos VM/vCPU/DMA. Wrappers Ring 3 estão em libveridian/src/syscalls.rs:60-350.

## Objetos futuros

VM capability, vCPU capability, guest-memory capability, device capability, DMA-domain capability, IRQ capability, MMIO capability e I/O-port capability.

## Versionamento e compatibilidade

Cada estrutura pública deve conter ABI major, ABI minor, feature bitmap, arquitetura, backend capabilities e security profile.

- Major quebra compatibilidade.
- Minor adiciona extensão compatível.
- Patch não altera contrato.
- Experimental é explícito e não integra o perfil estável.

## Princípios

Nenhuma VMCS/VMCB pública; nenhum pointer kernel cru; guest memory por slots explícitos; rights e lifecycle explícitos; handles generation-safe; deny-by-default; cleanup idempotente; estruturas com tamanho e versão.

## Decisões pendentes, limitações e atualização

Não fechar formato de exits, queue/event model, snapshots, dirty tracking, huge pages, nested virtualization ou APICv/AVIC. A trait Vcpu em kernel/src/arch/x86_64/hypervisor/backend.rs:79-83 não tem implementação e não é ABI. Atualizar antes de adicionar syscall ou objeto público.
