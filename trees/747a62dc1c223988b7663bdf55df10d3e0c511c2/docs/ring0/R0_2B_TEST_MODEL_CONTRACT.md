# R0.2B-T — modelos e testes host do bootstrap SMP MADT-driven

## Estado e âmbito

**Concluído como fase test-first.** Este contrato descreve modelos puros
`no_std` em `kernel/src/arch/x86_64/smp_bootstrap_model.rs`, importados pelo
harness host `kernel/tests/r01a-host`. O módulo não faz MMIO, alocação,
interrupções, IPI, escrita de ICR ou acesso ao scheduler/TLB runtime; também não
é chamado por `boot_aps`.

A fonte normativa é ADR-0003. Este contrato não altera a política: xAPIC,
máximo de quatro CPUs, BSP lógico 0, type-0 enabled e APIC ID <=255 como único
perfil bootable; x2APIC, IDs altos, routing, timer real, hotplug e ABI ficam
fora de âmbito.

## Tipos e topologia

`LogicalCpuId` encapsula somente `0..MAX_CPUS`; não existe conversão implícita
de APIC ou `usize`. `LogicalCpuMask` é criada exclusivamente a partir desse
tipo. `CpuIdentity` conserva APIC em `u32`, UID, tipo MADT, elegibilidade e
epoch. A tabela `BootstrapTopologyPlan` oferece apenas:

- `logical_to_apic`;
- `apic_to_logical`;
- `contains_logical`;
- máscara lógica selecionada.

A entrada pura `NormalizedMadtTopology` representa a MADT já validada por
R0.2A. A seleção valida modo xAPIC, BSP type-0/enabled/8-bit e duplicados;
seleciona BSP primeiro e depois APs por APIC crescente. Entradas disabled,
online-capable-only, type-9, ID >255 e excedentes são mantidas como diagnóstico.
MADT ausente/inválida, capacidade zero ou BSP incompatível produzem
`FallbackBspOnly`, nunca destinos legados.

## Estados, epoch e falha

`BootstrapAttempt` contém `(logical_id, expected_apic_id, epoch, state)`.
`epoch=0`, ACK com ID/APIC/epoch diferente, ACK duplicado, regressão e salto de
estado são rejeitados. A máquina aceita somente:

`Discovered → Selected → ResourcesPrepared → InitSent → SipiSent →
TrampolineEntered → RustEntered → PerCpuInitialized → SchedulerReady → Online`.

Qualquer estado pré-Online pode falhar; só `Failed → Quarantined` é permitido
depois. `LogicalClaimSet` modela o claim único do logical ID. A segunda SIPI
conserva o epoch e não cria segunda transição. Overflow de epoch é erro terminal:
não há wraparound seguro.

Timeout antes de `InitSent` permite `FallbackBspOnly`. Depois de INIT o modelo
devolve `TerminalFailure`, marca o slot não reutilizável e proíbe continuidade
SMP parcial. Esta fronteira é o contrato de segurança de ADR-0003.

## Recursos e endereços

`PerCpuResourcePlan` modela boot/kernel/idle stacks, GDT, TSS, IST,
syscall-local, scheduler queue, mailbox, CR3 e trampoline slot por logical ID.
Recursos exclusivos não podem ser partilhados, preparados duas vezes ou
atribuídos a CPU não selecionada. O plano pode ser cancelado antes de INIT, mas
fica bloqueado depois.

`AddressContract` exige CR3 page-aligned e representável em 64 bits, endereço
físico de trampoline alinhado, entrypoint e stack canónicos, stack alinhada e
ranges sem overflow. CR3 acima de 4 GiB é permitido quando físico válido; o
modelo rejeita CR3 high-half/fora do limite físico e não “prova” o campo de 32
bits actualmente existente.

## Scheduler, TLB e ICR futuros

Helpers puros exigem CPU selecionada, `SchedulerReady` e `Online` para mailbox
e scheduler. Targets TLB são a interseção de selecionadas, online e CR3
ativo/pendente relevantes, sempre em máscara lógica. A boundary ICR recebe
`LogicalCpuId`, consulta `CpuIdentity`, exige Local APIC online e só então
converte APIC <=255 para `u8`; type-9, ID alto, offline e desconhecido são
rejeitados sem truncamento.

## Deadline pré-IF

`PreInterruptDeadlineSource` exige relógio monotónico, deadline absoluto,
operação sem IRQ e overflow tratável. A recomendação para R0.2B-I é **avaliar
TSC invariante somente após evidência CPUID e calibração**. HPET MMIO e PIT
polling continuam alternativas que exigem evidência própria; loops fixos de
spin são explicitamente rejeitados. Nenhum timer hardware é escolhido ou
programado nesta fase.

## Evidência host e limites

O harness host executou 23 testes `r02b_*`, separados em seleção, identidade,
state machine, epoch, recursos, scheduler, TLB, ICR, endereços e deadline.
Cobrem IDs esparsos, BSP não-zero/não-primeiro, capacidade 0/1/4, oito CPUs,
type-9, IDs 256/u32::MAX, duplicados, reorder determinístico, ACK stale,
timeouts pós-INIT, overflow, ownership e validação de endereços.

Isto é prova finita de modelo, não prova de hardware, delivery INIT/SIPI,
trampoline, stacks reais, routing, timers ou suporte x2APIC. A próxima fase
autorizada é R0.2B-I.1 para integrar `LogicalCpuId` e topologia congelada; ela
continua separada e não é executada por esta entrega.

