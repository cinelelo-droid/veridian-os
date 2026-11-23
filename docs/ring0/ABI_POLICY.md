# ABI policy
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir princípios para ABI Ring 0/Ring 3 sem fechar números finais de syscall ou wire formats.

## Estado e âmbito

**Scaffold.** A ABI atual contém IPC, CNode, TCB, frame, IRQ e snapshot de
threads em `shared/src/syscall_abi.rs` / `kernel/src/syscall/abi.rs`; não contém
objetos VM/vCPU/DMA. Wrappers Ring 3 estão em `libveridian/src/syscalls.rs`.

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

## Thread snapshot (23/11/2026)

`SYS_THREAD_SNAPSHOT` (50) accepts a user pointer in RDI to a fixed
`ThreadSnapshotAbi`; all other arguments must be zero. The payload is versioned
with magic `0x5645_5249_4453_4e41`, version 1, explicit entry size and a bounded
capacity of 32 entries. Each entry exposes only TID, priority, numeric scheduler
state and a 23-byte sanitized name; no pointers, capabilities or register state
are returned. The kernel validates the complete user range before copyout.
`total` may exceed `count`, allowing callers to detect truncation.

## Decisões pendentes, limitações e atualização

Não fechar formato de exits, queue/event model, snapshots, dirty tracking, huge pages, nested virtualization ou APICv/AVIC. A trait Vcpu em kernel/src/arch/x86_64/hypervisor/backend.rs:79-83 não tem implementação e não é ABI. Atualizar antes de adicionar syscall ou objeto público.
