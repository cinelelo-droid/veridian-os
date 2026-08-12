# R0.2B-I.3A-F.0E — HPET temporary enable ownership

Estado: **contrato de handoff; não implementar nesta worktree; não iniciar I.3A-F nem I.3B**.

## Resultado

F.0E é arquiteturalmente possível como transação BSP-only, pré-IF e pré-INIT, mas **não pode ser implementada antes de um novo prerequisite de watchdog**. Decisão explícita para o item 15: **D — novo prerequisite separado**.

O candidato a watchdog de F.0W pode ser o ACPI PM Timer (A), mas o repositório-base atual não descobre FADT/PM Timer nem possui driver/mapping para ele. PIT (B) está ocupado: timer::init reprograma Channel 0 para IRQ0 e smp::calibrate_lapic_timer altera Channel 2/port 0x61 com polling sem bound/restauro. O TSC não pode vigiar uma calibração cuja frequência se procura. Não há outra fonte arquitetónica já contratada (C). F.0W tem de provar uma fonte temporal independente e com liveness estabelecida; se essa prova não existir, F.0E fica pre-init BSP-only sem escrever HPET.

Este documento aceita como evidência declarada, não ainda auditada localmente, que F.0 encontrou HPET real, mapeou-o para leitura e observou config=0 / ENABLE_CNF=0. Esse resultado é uma condição de firmware a tratar por ownership temporário, não o antigo BLOCKED-EXTERNAL CPUID.

## Auditoria obrigatória de 61e3fbf antes de integração

Neste clone, 61e3fbf é uma revisão desconhecida, a branch r02bi3af0-hpet-prereq não existe e git worktree list só mostra master em 3ae589a. Logo **não é possível afirmar que o commit contém exclusivamente F.0**; não fazer cherry-pick.

A integração só pode começar depois de obter o objeto Git ou um bundle/format-patch e executar, num worktree limpo baseado em 3ae589a:

    git show --stat 61e3fbf
    git diff --name-status 3ae589a..61e3fbf
    git diff --check 3ae589a..61e3fbf
    git diff -- Cargo.lock 3ae589a..61e3fbf
    git apply --check f0.patch

A whitelist é: kernel/src/acpi/hpet.rs, acpi/mod.rs, acpi/sdt.rs, arch/x86_64/pre_if_hpet.rs, arch/x86_64/mod.rs, mm/mod.rs, main.rs, kernel/Cargo.toml, kernel/tests/r01a-host/src/lib.rs e documentação/inventário/unsafe policy F.0. Qualquer outro ficheiro, alteração fora de hunk F.0 nesses ficheiros, Cargo.lock, artefacto ou mudança de slot/SMP é arrasto de worktree sujo.

Se o diff não for exclusivo, não cherry-pick o commit. Extrair somente patches de hunk F.0 para os ficheiros da whitelist, aplicar com git apply --check a 3ae589a numa worktree limpa, rever cada hunk, e produzir novo commit F.0 limpo. F.0E parte apenas desse commit limpo. Não confiar no hash ou na descrição do handoff como substituto dessa auditoria.

## Invariantes F.0E

- Só o BSP pode entrar na transação; IF permanece 0, AP attempt count é zero e nenhum slot está armado.
- Não há escrita antes de descriptor, mapping MMIO, capabilities e watchdog F.0W estarem validados.
- O General Configuration Register, offset 0x10, é lido integralmente e guardado como config_before.
- ENABLE_CNF é bit 0; LEG_RT_CNF é bit 1. LEG_RT_CNF=1 rejeita a transação antes de qualquer escrita.
- O número de timers vem das capabilities HPET validadas por F.0. Ler cada Timer N Configuration Register em 0x100 + 0x20*N e exigir TN_INT_ENB_CNF (bit 2) igual a zero. Este loop é bounded pelo número de timers do hardware e pelo máximo F.0, não é polling temporal.
- Não escrever main counter (0xf0), Timer N Configuration/Comparator, routing, IRQ, legacy replacement ou qualquer outro registo.
- A única escrita HPET permitida é uma escrita RMW do General Configuration Register; há uma para enable e uma para restore na execução de sucesso.
- A transação não escolhe BootstrapClock, não calcula frequência final e não chama boot_aps. A calibração I.3A-F é fase posterior.

## Sequência e state machine

As APIs/símbolos F.0 concretos só podem ser nomeados após a auditoria. O implementador deve manter map_hpet_mmio_pages e pre_if_hpet::map_hpet_mmio como a fronteira de mapping existente e introduzir, em pre_if_hpet.rs, uma transação explícita como HpetTemporaryEnableTransaction. Não usar Drop como prova de restauro: a transição restore/readback tem de ser chamada e observada explicitamente.

    CandidateReadyDisabled
      -> BspExclusiveChecked
      -> ConfigSnapshotted
      -> LegacyReplacementChecked
      -> TimersQuiescent
      -> WatchdogReady
      -> EnableWritten
      -> EnableReadbackPassed
      -> CounterTemporarilyUsable
      -> CalibrationConsumerReturned
      -> RestoreWritten
      -> RestoreReadbackPassed
      -> Restored
      -> PreInitRejected

Não existem skips, retry loops ou regressão de estado. Todos os erros antes de EnableWritten são BSP-only sem store. Erro depois do enable, incluindo restore failure, é BSP-only antes de INIT, terminal para a transação e tem de registar que o estado de firmware não foi provadamente restaurado.

Passos exatos:

1. Confirmar BSP, IF=0, zero slot/attempt/INIT/SIPI e candidato F.0 imutável.
2. Ler config_before completo; exigir ENABLE_CNF=0 para esta variante. Se já for 1, não escrever: usar o caminho read-only de F.0 e reportar out-of-scope.
3. Exigir config_before & LEG_RT_CNF == 0.
4. Ler todos os timer configs e rejeitar se algum TN_INT_ENB_CNF estiver ativo.
5. Obter F.0W::WatchdogReady antes da primeira store.
6. Definir config_enabled = config_before | ENABLE_CNF. Escrever exatamente esse valor em 0x10.
7. Ler 0x10; exigir igualdade integral com config_enabled. Isto prova que todos os bits além de ENABLE_CNF foram preservados e que legacy replacement não mudou.
8. Usar apenas leitura volátil do main counter durante a janela de calibração futura; F.0E, isoladamente, pode provar progress mas não publica frequência.
9. Escrever exatamente config_before em 0x10.
10. Ler 0x10; exigir igualdade integral com config_before. Só então emitir Restored.

Não fazer uma segunda tentativa de enable/restore em caso de falha. Isto evita transformar a política em polling de stores e torna os faults determinísticos.

## Watchdog F.0W

F.0W é requisito separado, anterior a F.0E. A sua decisão de fonte deve ser documentada e testada. O primeiro candidato é PM Timer: descobrir FADT, validar o bloco/GAS, address space/width/wrap, mapear ou aceder sem writes, e fornecer um deadline em ticks PM Timer. A espera pode ler HPET até o counter avançar ou o deadline PM expirar; o limite é delta de hardware, nunca número de polls.

F.0W deve demonstrar que o watchdog é utilizável antes de autorizar enable. PM Timer ausente, inválido ou sem progresso é WatchdogUnavailable e impede qualquer store HPET. Não usar PIT enquanto não existir uma fase própria de ownership/restauro; não usar TSC, LAPIC, scheduler ticks ou IF como watchdog. Esta dependência impede um loop infinito se HPET permanecer stopped, sem introduzir fixed poll count.

## Superfície permitida

Depois de F.0 limpo e F.0W aprovado, F.0E pode alterar:

- kernel/src/arch/x86_64/pre_if_hpet.rs: leitura/escrita 0x10, transação, readbacks e marcadores.
- kernel/Cargo.toml e kernel/tests/r01a-host/src/lib.rs: feature/fault gates e modelos.
- documentação F.0E, unsafe inventory e verifier específico.
- os novos ficheiros F.0W para FADT/PM Timer, numa alteração/prerequisite separado.

Não pode alterar bootstrap_deadline.rs, smp.rs, bootstrap_slot.rs, smp_bootstrap_model.rs, timer.rs, mm/vmm.rs, scheduler, TLB, slot/epochs, INIT/SIPI ou Cargo.lock. main.rs só pode receber wiring de candidate imutável se F.0 não o tiver já; não pode avançar a ordem temporal nem tocar estado SMP.

## Fault injection e marcadores

Fault gates: write-ignored, enable-readback-mismatch, comparator-enabled, legacy-replacement-active, restore-write-ignored, restore-readback-mismatch e watchdog-unavailable. Os primeiros quatro não podem deixar INIT/SIPI/slot; restore faults também continuam antes de INIT e indicam RestoreUnproven. Nenhum fault simula progress ou frequência bem-sucedida.

Marcadores exigidos:

    [R02BI3AF0E] hpet config snapshot value=... legacy_replacement=false
    [R02BI3AF0E] hpet timers quiescent timer_count=...
    [R02BI3AF0E] hpet temporary enable readback passed
    [R02BI3AF0E] hpet temporary enable restored readback passed
    [R02BI3AF0E] hpet enable rejected reason=...; BSP-only before INIT
    [R02BI3AF0E] hpet restore unproven reason=...; BSP-only before INIT

## Testes e critério de fecho

Host obrigatório: state machine completa; snapshot/RMW preserva todos os bits; LEG_RT_CNF; cada timer e timer count boundary; traço MMIO prova apenas reads, enable write e restore write em 0x10; main-counter/comparator/routing nunca recebem store; todos faults; ausência de fixed poll count; watchdog F.0W timeout por ticks e wrap; e regressões F.0/I.3A/I.2.

KVM obrigatório, após F.0W: no perfil atual, demonstrar config=0, LEG_RT_CNF=0, timers quiescentes, enable readback, progresso observado sob watchdog, restore ao valor original e readback final, tudo em smp=1 e antes de INIT. Repetir três vezes. Também provar watchdog-unavailable sem store HPET quando PM Timer não satisfizer F.0W. Faults de write ignored/readback/restore podem ser host-model emulation; não os declarar como KVM reais sem mecanismo que os produza. Preservar manifests, comando QEMU exato, hashes de logs/runner e Cargo.lock.

F.0E só fecha quando F.0 foi integrado de forma limpa, F.0W foi aceite, e a transação real deixa General Configuration bit-for-bit igual ao snapshot original depois de um counter progress comprovado. Só então I.3A-F pode ser novamente avaliada; I.3B continua bloqueada.

