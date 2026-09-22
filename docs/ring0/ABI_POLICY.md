# ABI policy
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir princípios para ABI Ring 0/Ring 3 sem fechar números finais de syscall ou wire formats.

## Estado e âmbito

**Superado pelo contrato normativo.** Desde Phase 14 (R0.5, família Vm/Vcpu/GuestMemory), Phase 18 (R0.6, DmaDomain) e Phase 23.3 (R0.8, `SYS_DEVICE_CLAIM` + `Authority`) a ABI **contém** objetos VM/vCPU/DMA e a porta de claim de dispositivos: syscalls 0–39 (core), 40–48 (VirtIO), 49 (process exit), 50–59 (VM), 60–66 (DMA), 67–69 (reservados tipados), 70–77 (device/broker — implementados desde Phase 24 + A-29-1/A-30-2/A-32-1/A-32-4/A-36-1/A-36-2), 78–79 (reservados); o error space tipado ocupa `u64::MAX-1..=MAX-18`. O contrato normativo Ring-3 é `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (Phase 22.1, ruling R-22-1 — normativo para conformance review; o freeze é do R0.12 — executado em Phase 40.2, ver §Estado do freeze abaixo). Wrappers Ring 3 estão em libveridian/src/syscalls.rs.

## Objetos presentes

Presentes e contratados: `Vm`, `Vcpu`, `GuestMemory`, `DmaDomain`, `VirtioDevice`, `Interrupt` (IRQ), `IoMem` (MMIO), `IoPort`, `Policy`, `VSpace`, `Authority` (Phase 23.3 — grant-class, não-delegável, emitido só por `SYS_DEVICE_CLAIM`) — além dos objetos base (`Untyped`, `Tcb`, `CNode`, `Endpoint`, `Notification`, `Frame`). `SharedFrame` permanece **deferred** (R0.1B.4, reafirmado para modelos de dispositivo R0.8): existe no enum de tipos mas nenhuma superfície de syscall o cria ou mapeia.

## Versionamento e compatibilidade

Cada estrutura pública deve conter ABI major, ABI minor, feature bitmap, arquitetura, backend capabilities e security profile.

- Major quebra compatibilidade.
- Minor adiciona extensão compatível.
- Patch não altera contrato.
- Experimental é explícito e não integra o perfil estável.

Classificação de estabilidade vigente (R-22-1): **stable** — números 0–39/49, convenção de registos, taxonomia de erros, tipos de cap 0–11/13, layout de boot; **provisional→frozen** — blocos VirtIO 40–48, VM 50–59, DMA 60–66, device/broker 70–77 + `Authority` (18) + `SYS_ERR_DEVICE_*` + `SYS_ERR_MSI_*` (MAX-11..=MAX-18): alocados e congelados pelo freeze R0.12 (Phase 40.2 — a classe Provisional aposenta, DQ-40-10); **deferred** — `SharedFrame`; **reserved** — syscalls 67–69 (refusal tipado `SYS_ERR_DMA_UNSUPPORTED`), 72/78–79 (`u64::MAX`), erros `MAX-19+`. Detalhe por syscall no contrato §9 e em `ABI-FREEZE-1.0.md`.

## Princípios

Nenhuma VMCS/VMCB pública; nenhum pointer kernel cru; guest memory por slots explícitos; rights e lifecycle explícitos; handles generation-safe; deny-by-default; cleanup idempotente; estruturas com tamanho e versão.

## Decisões pendentes, limitações e atualização

Não fechar formato de exits, queue/event model, snapshots, dirty tracking, huge pages, nested virtualization ou APICv/AVIC. A trait Vcpu em kernel/src/arch/x86_64/hypervisor/backend.rs:79-83 não tem implementação e não é ABI. Atualizar antes de adicionar syscall ou objeto público. Novos números de syscall, novos códigos de erro e novos tipos de cap são emendas de ABI que exigem revisão de arquiteto (disciplina A-20-1 / R-22-2).

## Estado do freeze (Phase 40.2 — executado; **vinculativo** desde Phase 40.4/40.5)

O freeze R0.12 está **executado**: `docs/ring0/ABI-FREEZE-1.0.md` é o artefacto normativo único (DQ-40-9). O conjunto servido está congelado verbatim — 74 linhas implementadas (0–66, 70, 71, 73–77), disposições reservadas congeladas (67–69 refusal tipado MAX-6; 72/78/79 `u64::MAX`; A-30-1 @72 e A-37-1 @67 nomeados-não-consumidos nos seus slots). Regra pós-freeze: alterações são **apenas aditivas até ABI 2.0**; linha substituída fica **deprecated** (mantida na forma congelada durante a janela de deprecação), nunca reciclada em silêncio; toda mudança pós-freeze carrega o ficheiro de emenda companheiro (`docs/ring0/decisions/`, série A-NN-N). F-22-1 fechado *ratified-as-is* no artefacto §9.

**Pós-freeze (Phase 40.4/40.5 — status):** o gate de emenda é agora **vinculativo** — `tools/freeze_manifest.py` re-deriva a superfície congelada para o manifesto committed `conformance/abi-freeze-1.0.manifest.txt` e `tools/check-abi-freeze.sh` falha qualquer deriva de assinatura, discriminante ou wire-const sem marcador de emenda; o mecanismo de registo é o **§13 do artefacto** — uma linha nova no Amendment record (ou um ficheiro novo em `docs/ring0/decisions/`) acompanha cada deriva legítima *com* a mudança, e a regeneração do manifesto é a bookkeeping da emenda. O freeze é efetivo desde o sign-off do arquiteto na Phase 40.5 (`31dd2a84` — **R0.12 CLOSED**): aditivo-até-2.0 deixa de ser disciplina auto-imposta e passa a ser a regra executada mecanicamente (CI `.github/workflows/abi-freeze.yml`).
