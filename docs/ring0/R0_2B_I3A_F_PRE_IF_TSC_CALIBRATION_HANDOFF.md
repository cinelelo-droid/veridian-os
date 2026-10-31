# R0.2B-I.3A-F — handoff de calibração pré-IF da frequência do TSC

Estado: **handoff de desenho; nenhuma implementação autorizada neste worktree**.

## Decisão

**B — calibration requires a separate prerequisite phase.** Criar primeiro R0.2B-I.3A-F.0: HPET discovery, ownership, MMIO and calibration-bound contract; só uma worktree separada poderá implementar I.3A-F.

A decisão vem do código. acpi::AcpiTables e acpi::probe só retêm MCFG/MADT/DMAR/IVRS; Signature não inclui HPET. mm::init instala mappings MMIO explícitos só para LAPIC (0xfee00000) e IOAPIC (0xfec00000), e o direct map é calculado a partir de RAM, não de MMIO arbitrário. HPET não é hoje uma fonte legível segura.

PIT também não permite atalho: timer::init reprograma Channel 0 para IRQ0; smp::calibrate_lapic_timer reprograma Channel 2 e port 0x61, faz polling while sem limite e não restaura estado. Não é bounded nem não destrutivo. Faltam contrato de ownership, liveness e erro da calibração HPET.

Não escolher C: a evidência em C:\Users\leo1l\veridian-evidence\r02bi3a-kvm prova invtsc com -cpu host,migratable=off, mas WSL/Hyper-V omite CPUID 0x15/0x16. Uma referência arquitetónica validada pode resolver essa lacuna sem aceitar TSC não invariante. Até F.0 e I.3A-F fecharem, I.3A permanece **BLOCKED-EXTERNAL** e I.3B não começa.

## Baseline e contrato imutável

kernel/src/arch/x86_64/bootstrap_deadline.rs define BootstrapClock apenas como InvariantTsc(TscClock). TscClock lê lfence; rdtsc, calcula duração/deadline checked e rejeita overflow ou duração positiva convertida em zero ticks. TSC (CPUID.01H:EDX[4]) e invariant TSC (CPUID.80000007H:EDX[8]) são obrigatórios. I.3A-F nunca cria HpetClock: HPET apenas mede a frequência do InvariantTsc.

A seleção atual é:

1. Limitar folhas por CPUID 0 e 0x80000000; validar TSC e invariant TSC.
2. CPUID 0x15: ECX * EBX / EAX Hz, checked.
3. CPUID 0x16: EAX MHz * 1_000_000, checked.
4. Se ambas válidas divergem, devolver InconsistentFrequency; se uma é válida, aceitá-la; sem frequência, MissingFrequency e BSP-only.

select_bootstrap_clock é chamado em smp::boot_aps antes de slot, tentativa AP e INIT. Falha gera [R02BI3A] bootstrap clock unavailable ...; BSP-only before INIT. Depois de INIT, os deadlines atuais continuam obrigatórios e timeout continua panic terminal. Slots, epochs, logical/APIC identity, ordering Release/Acquire e state machine I.2 não mudam.

Ordem atual: mm::init, observação ACPI, scheduler/capabilities, IntCtrl::init; em arch::x86_64::init_interrupts: disable PIC, timer::init (PIT Ch0), smp::calibrate_lapic_timer (PIT Ch2), timer LAPIC, IOAPIC, smp::boot_aps, e só depois sti. A seleção é pré-IF, mas ocorre após efeitos PIT/LAPIC existentes.

### Mapa de símbolos atual

Os pontos de extensão exatos são BootstrapClock::detect_hardware, BootstrapClock::detect, frequency_from_leaf15, frequency_from_leaf16, ClockError e read_ordered_tsc em bootstrap_deadline.rs; select_bootstrap_clock, wait_bootstrap_duration, wait_for_ap_stage e boot_aps em smp.rs; AcpiTables, acpi::probe e Signature; mm::init e PageTableManager::map_page_no_flush. Os pontos que apenas descrevem o estado PIT atual são timer::init e smp::calibrate_lapic_timer: não os reutilizar.

Os símbolos vedados são ApBootstrapPayload, ApBootstrapControl, AP_BOOTSTRAP_CONTROL, make_payload e validate_payload em bootstrap_slot.rs; ApBootState, BootstrapAttempt, LogicalCpuId, CpuIdentity, FrozenCpuTopology e select_bootstrap_topology em smp_bootstrap_model.rs; e BOOTSTRAP_DEADLINE_CLOCK_SELECTED, os oito limites I.3A (INIT_ASSERT_DURATION até AP_ONLINE_TIMEOUT), r02bi1_publish_topology e a sequência IPI de boot_aps. Uma alteração F só pode passar um clock já final; não pode editar estes contratos.

## Superfície permitida e vedada

### Pode alterar, apenas em worktree F

- kernel/Cargo.toml: feature/fault gates F não-default.
- kernel/src/arch/x86_64/bootstrap_deadline.rs: origem, trait de medição injetável, erros e testes; preservar BootstrapClock::InvariantTsc.
- Criar kernel/src/acpi/hpet.rs; alterar somente o necessário em acpi/mod.rs e acpi/sdt.rs para encontrar/validar HPET.
- Criar kernel/src/arch/x86_64/pre_if_hpet.rs e exportá-lo em mod.rs.
- kernel/src/mm/mod.rs e, se inevitável, mm/vmm.rs: helper estreito para map HPET pré-SMP; nunca alargar direct map.
- kernel/src/main.rs: apenas reter candidato ACPI imutável depois de mm::init, sem re-probe ou estado global mutável.
- kernel/src/arch/x86_64/smp.rs: receber clock final imutável e marcadores, sem alterar IPIs.
- kernel/tests/r01a-host/src/lib.rs, verificadores/runner I.3A e documentos F, só para cobertura desta fase.

### Não pode alterar

- bootstrap_slot.rs, smp_bootstrap_model.rs, trampoline/payload AP, layout de slot, logical-id/APIC-id/epoch.
- Valores de INIT/SIPI, state machine I.2, reclaim, nem timeout terminal pós-INIT.
- acpi/madt.rs, freeze/reconciliação I.1, TLB protocol, scheduler, PIC/IOAPIC, VMX/SVM/IOMMU ou ABI.
- arch/x86_64/timer.rs: PIT atual não é fonte F.
- Cargo.lock, runners/verificadores KVM e documentação existentes, salvo erro concreto provado. Preservar tools/run-r02bi3a-kvm.sh, tools/verify-r02bi3a-log.sh e R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md.

## Pré-requisito F.0

F.0 deve fechar antes de calibração:

1. Descobrir tabela HPET, validar checksum/tamanho/campos, endereço não zero, GAS SystemMemory, overflow e alinhamento. Nunca assumir 0xfed00000.
2. Mapear só páginas necessárias pré-SMP com PRESENT|WRITABLE|NO_CACHE|WRITE_THROUGH|NO_EXECUTE; flush explícito antes da leitura. Writable é limitação do mapeador atual; driver faz apenas reads.
3. Definir ownership: não escrever config, não mudar legacy replacement, não programar IRQ e exigir main counter já ativo. Counter desativado é rejeição, nunca enable implícito.
4. Definir erro máximo, resolução mínima, janela, wrap 32/64-bit e prova de liveness por tempo de hardware, sem loops de número fixo. Counter stalled/lento/instável rejeita antes de INIT.

PIT só pode ser reavaliado em revisão posterior se provar polling bounded por tempo de hardware, preservação/restauro de Channel 2 e 0x61, ausência de conflito com Channel 0/IRQ0 e operação com IF=0. O código atual falha esses critérios; PIT não é fallback autorizado em F.

## Contrato I.3A-F após F.0

Pode existir TscFrequencyOrigin::{Cpuid15,Cpuid16,HpetCalibrated}, mas o resultado final continua BootstrapClock::InvariantTsc. Ordem estrita:

    invariant-TSC -> CPUID 0x15 -> CPUID 0x16 -> HPET calibrated -> reject

HPET só é tentado quando ambas as folhas estão ausentes. Folha malformada, zero, overflow ou divergência 0x15/0x16 mantém erro CPUID: HPET não corrige dados arquitetónicos contraditórios. Falha HPET deixa BSP-only antes de INIT, sem slot/attempt.

O BSP calibra antes de boot_aps, depois de F.0 e antes de congelar clock. Cada amostra lê lfence; rdtsc, counter HPET volátil, lfence; rdtsc; usar no mínimo três amostras independentes e política de estabilidade definida em F.0. Sem floats:

    hpet_elapsed_fs = delta_hpet_ticks * counter_period_fs
    tsc_hz = round_defined(delta_tsc_ticks * 1_000_000_000_000_000 / hpet_elapsed_fs)
    target_hpet_ticks = ceil(window_us * 1_000_000_000 / counter_period_fs)

Usar u128 checked em todos os produtos/divisões; denominador/resultado não zero e downcast checked para u64. A regra única de rounding (floor ou nearest, incluindo empate) deve ser documentada/testada. Não há N polls, spin-loop ou sleep fixo: a janela é ticks HPET e a liveness é a aprovada em F.0.

State machine obrigatória:

    Uninitialized -> CpuidValidated
      -> Cpuid15Final | Cpuid16Final
      -> HpetDiscovered -> HpetValidated -> HpetMapped -> HpetCounterUsable
      -> Sampling -> FrequencyStable -> HpetCalibratedFinal
      -> PreInitRejected

Os três estados finais de clock são imutáveis e os únicos que permitem INIT. Tabela/map/counter/wrap/overflow/amostra instável falham definitivamente em PreInitRejected; nenhum retry toca slot ou origem.

## Marcadores, faults e testes

Marcadores mínimos:

    [R02BI3AF] hpet candidate validated counter_period_fs=... counter_bits=...
    [R02BI3AF] frequency source selected source=cpuid-0x15|cpuid-0x16|hpet-calibrated frequency_hz=...
    [R02BI3AF] tsc calibration complete samples=... frequency_hz=...
    [R02BI3AF] calibration rejected reason=...; BSP-only before INIT
    [R02BI3AF] calibration protocol passed

Fault gates: hpet-absent, hpet-table-invalid, hpet-mmio-map-failed, hpet-disabled, hpet-counter-stalled, hpet-period-zero, calibration-overflow, calibration-unstable. Todos provam zero INIT/SIPI, zero tentativa publicada e BSP-only. Os faults I.3A pós-INIT existentes só rodam depois de seleção real; nenhuma feature pode fabricar sucesso.

Host obrigatório: parser HPET (missing/checksum/tamanho/GAS/endereço), flags/mapping/imutabilidade; prioridade CPUID e ausência de fallback para CPUID inválido; fake counter estável/stalled/wrap/overflow/instável; u128, unidades/rounding; todos os estados finais; quatro testes I.3A atuais; e inspeção que rejeite contador de polls fixo.

KVM obrigatório: CPUID 0x15 e 0x16 continuam sem marcador HPET; no WSL sem folhas, HPET tem sucesso real ou pre-init reject limpo, nunca CPUID sintético; em host HPET válido, smp=1,2,4, três execuções cada, APs online e contagens I.2 exatas. Rodar todos faults F e depois faults I.3A pós-INIT, que continuam terminais sem Online tardio/reuse.

Regredir R0.1C.2 (smp=4), R0.1D normal/timeout, R0.1E boot base, R0.2B-I.1/I.2 (smp=1/2/4), debug/release e gates VMX/SVM/IOMMU. Usar ESP/OVMF/disk/target/log temporários. Manifest: comando exato, SHA do runner/verifier, SHA-256 do log, e hashes antes/depois de Cargo.lock/artefactos permanentes.

## Relatório de fecho

Entregar: base commit e git status; aprovação F.0; descriptor/GAS HPET, capability, período, width, mapping e prova de não escrita; amostras/fórmula/rounding/erro; fonte final/CPUID bruto; matriz host/KVM; faults/regressões; logs/manifest/hashes; limitações do host.

Só concluir com frequência real, TSC invariante, sem loops fixos, fallback pré-INIT provado, I.2 inalterado e matriz pós-INIT comprovada. Caso contrário I.3A continua BLOCKED-EXTERNAL e I.3B bloqueada.
