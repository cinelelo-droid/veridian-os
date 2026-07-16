# R0.2B: plano de bootstrap SMP orientado por MADT

## Estado, objetivo e limites

Este documento é plano/contrato de segurança, não implementação. Não altera código,
trampoline, destinos INIT/SIPI, scheduler, TLB, routing, timers, ABI nem `Cargo.lock`.
R0.2A/A.1 são a fonte para descoberta MADT e reconciliação temporal. O alvo futuro
é x86-64 UEFI/ACPI, xAPIC, arranque estático e no máximo quatro CPUs online.

Ficam fora do perfil: x2APIC, destinos APIC acima de 255, hotplug/offline,
NUMA/SRAT, redimensionamento, MSI/MSI-X, interrupt-remapping, alteração de
afinidade/routing IOAPIC, PCID/INVPCID e interfaces públicas novas.

## 1. Baseline e pré-condições

| Evidência actual | Condição para começar código R0.2B |
| --- | --- |
| R0.2A | parser MADT validado, limitado e fail-closed |
| R0.2A.1 | barreira pós-SMP verde em `-smp 1/2/4` (`0x1/0x3/0xf`) |
| R0.1C.2 | migração usa quatro filas, mailboxes e IPIs existentes |
| R0.1D | ACK/reclaim TLB depende de CPUs online limitadas |
| hardware | perfil xAPIC UEFI/ACPI explícito; QEMU não promove Tier |

Registar branch, HEAD e hash de `Cargo.lock` antes/depois. `UnsafeMismatch` é
bloqueador. `CompatibleDifference` só é aceitável quando explicado pela nova
seleção (BSP-only ou capacidade), nunca para encobrir AP não confirmada.

## 2. Inventário de pressupostos que a implementação deve eliminar

| Local actual | Pressuposto perigoso | Migração obrigatória |
| --- | --- | --- |
| `arch/x86_64/smp.rs::boot_aps` | loop/destino `1..4`, bool global de ack | plano MADT + slot/epoch serial |
| trampoline `0x8000` | parâmetros globais, CR3 de 32 bits | validar CR3 integral e slot por tentativa |
| `mm::tlb::cpu_id` | LAPIC bruto é índice | separar APIC observado de `LogicalCpuId` |
| filas/mailboxes/`LAST_SWITCHED_OUT` | arrays de quatro indexados por APIC | indexar somente lógico validado |
| TSS/IST/GDT/syscall-local | arrays CPU-local indexados por APIC | provisionar por slot lógico |
| idle stack/`init_ap_idle` | APIC simultaneamente slot de stack | atribuir stack/idle por lógico |
| IPI scheduler e TLB | `cpu as u8` é destino | resolver lógico→APIC só no ICR |
| TLB/CR3 masks | bit/array significa APIC | máscaras e arrays por lógico |

Nenhuma conversão parcial é suficiente: uma API que aceita `usize` vindo do
LAPIC e indexa um array mantém o defeito. `LogicalCpuId` deve ser opaco e só
construído pela topologia congelada.

## 3. Política de CPUs bootable

| Entrada MADT normalizada | Seleccionável? | Acção |
| --- | --- | --- |
| BSP type-0 enabled, ID <=255, xAPIC activo | sim, lógico 0 | obrigatório para SMP |
| AP type-0 enabled, ID <=255 | sim | ordenar por APIC ID e limitar |
| disabled ou online-capable-only | não | diagnosticar, não iniciar |
| type-9 Local x2APIC | não | `UnsupportedX2Apic` |
| APIC ID >255 | não | `UnsupportedApicIdWidth`, sem truncar |
| duplicado/conflitante/malformado | não | topologia inválida, BSP-only |

Antes da seleção, ler `IA32_APIC_BASE`. BSP x2APIC, type-9 ou ID alto não é
reconfigurado: continua BSP-only. Seleção: BSP no lógico 0; filtrar APs
bootable; ordenar por `apic_id`; escolher `MAX_ONLINE_CPUS - 1`; marcar o resto
`UnselectedCapacity`; congelar o mapa. Com oito candidatos válidos, quatro são
online e quatro ficam diagnosticados, não “falhados”.

## 4. Identidade, ownership e recursos

```
CpuIdentity { logical_id, apic_id: u32, firmware_uid, madt_kind,
              eligibility, topology_epoch }
```

Lógico é a única chave de array/bit. APIC→lógico é procura limitada a quatro
slots e devolve `UnknownApicId`; não há `1 << apic_id`, cast para índice ou
truncamento. A tabela é Release-publicada antes da INIT, Acquire-lida pela AP e
imutável até reset.

| Recurso | Dono | Chave | Regra de vida |
| --- | --- | --- | --- |
| identidade + epoch | BSP | lógico | congelado antes de IPI |
| trampoline `0x8000` | BSP | global/serial | não reutilizar tentativa após timeout |
| slot de tentativa/ack | BSP prepara; AP confirma | lógico + epoch | CAS monotónico; ack inclui ambos |
| CR3/entrada longa | BSP | tentativa | validar valor integral antes de IPI |
| boot/idle stack | BSP | lógico | reservado até Online seguro/reset |
| TSS/IST/GDT/syscall-local | BSP/AP | lógico | quatro slots, sem partilha |
| filas/mailboxes | scheduler | lógico | só após SchedulerReady |
| TLB/CR3 activo-pendente | MM/TLB | lógico | só CPU confirmada pode publicar |
| LAPIC/timer local | AP | CPU validada | sem mudar routing |

O BSP é único escritor do plano e emissor de INIT/SIPI. A AP apenas publica
progresso local depois de validar APIC, lógico e epoch. Não há alocação dinâmica
nem acesso MADT no trampoline.

## 5. Protocolo serial, estados e memória

Estados por CPU:

`Discovered -> Selected -> ResourcesPrepared -> InitSent -> SipiSent ->
TrampolineEntered -> RustEntered -> PerCpuInitialized -> SchedulerReady ->
Online`.

`Failed -> Quarantined` é diagnóstico; na política 1.0 conduz a terminal.
BSP escreve até `SipiSent`; AP escreve os estados seguintes. Cada tentativa tem
`attempt_epoch` monotónico não-zero. O BSP escreve slot completo, Release,
emite INIT/SIPI; AP lê Acquire, verifica APIC/epoch e responde com o mesmo
epoch. CAS impede regressão, confirmação dupla e ack antigo. `Online` só é
publicado depois de `SchedulerReady`, e a barreira exige
`online_mask == selected_mask`.

Sequência futura:

1. normalizar, selecionar e fazer pré-flight completo no BSP;
2. provisionar todos os recursos, validar CR3/trampoline, publicar epoch;
3. por AP lógica, preparar slot, INIT, janelas documentadas, SIPI(s) e espera
   bounded pelo estado exacto;
4. AP valida identidade, inicializa local, publica TLB e scheduler pela ordem
   contratada e só então entra idle;
5. BSP só activa trabalho multi-CPU depois de todas `Online`.

As janelas INIT/SIPI, segunda SIPI e timeout devem usar fonte de tempo
monótona disponível pré-IF e referência arquitectural documentada. Um contador
arbitrário de spin não é critério. A cópia/dados do trampoline não podem mudar
enquanto AP anterior ainda os possa observar.

## 6. Falha, fallback e observabilidade

| Situação | Resultado 1.0 | Motivo |
| --- | --- | --- |
| MADT ausente/inválida ou BSP inelegível | BSP-only | nenhuma AP foi armada |
| nenhum AP bootable | BSP-only | não voltar aos destinos legados |
| candidatos além de quatro | capacidade limitada | não selecionados não falham |
| pré-flight falha antes de INIT | BSP-only | nenhuma AP potencialmente viva |
| timeout após INIT/SIPI | terminal | AP tardia pode tocar recursos |
| APIC/epoch/bit inválido | terminal | identidade não confiável |
| falha após Rust/parcial | terminal | TLB/scheduler ambíguos |

Não há continuação degradada depois de INIT nesta versão. `Quarantined` fica no
log, mas não implica parar AP, limpar máscara ou reciclar stack. Degradação
futura exige stop/quiesce, exclusão de IPI pendente e novo ADR.

Marcadores planeados, sem serial no trampoline: `[R02B] TOPOLOGY_SELECTED`,
`RESOURCES_PREPARED`, `INIT_SENT`, `SIPI_SENT`, `AP_RUST_VALIDATED`,
`SCHEDULER_READY`, `ONLINE`, `BARRIER_MATCH` e
`FAIL stage=... logical=... apic=... epoch=... action=...`. Máscaras são
sempre lógicas; APIC é diagnóstico.

## 7. Contrato scheduler, migration, mailboxes e TLB

1. CPU actual traduz APIC observado para `LogicalCpuId`; erro não indexa array
   e é terminal durante bootstrap.
2. Filas, mailboxes, pull requests, idle, `LAST_SWITCHED_OUT`, TSS/IST/GDT e
   syscall-local usam lógico; a capacidade continua quatro.
3. Migração/work-stealing aceita origem/destino no mapa congelado e destino
   `SchedulerReady`/`Online`; afinidade é máscara lógica.
4. `ONLINE_TLB_CPUS`, CR3 activo e pendente usam lógico. R0.1D mantém união
   activo/pendente e aguarda ACK só de lógicos online relevantes.
5. Adaptador IPI resolve APIC imediatamente antes do ICR para preempção,
   pull-task e TLB. Nenhum ICR recebe índice como se fosse APIC ID.
6. IOAPIC/routing e afinidade externa não mudam; pertencem a R0.2C.

## 8. Validação antes de trocar `boot_aps`

| Grupo | Casos obrigatórios |
| --- | --- |
| seleção host | MADT ausente/malformada, BSP ausente/disabled, type-0, disabled, online-capable, APIC esparso, >255, type-9, duplicado, ordenação e >4 |
| identidade/estado | APIC desconhecido, sem truncamento, bit/ack duplicado, epoch velho, transições ilegais, timeout em cada etapa e não-reutilização pós-INIT |
| recursos | stack/TSS/GDT/syscall por lógico, CR3 integral, preflight antes de IPI e slot serial não sobreposto |
| scheduler/TLB | mailboxes rejeitam offline, destino esparso resolve no IPI, máscaras/ACK por lógico, CR3 activo+pendente |
| QEMU | `-smp 1/2/4`, marcadores e máscaras `0x1/0x3/0xf`, sem panic/#PF/#UD; fault injection gated para timeout/ack errado |
| hardware | máquina UEFI/ACPI xAPIC real com IDs não contíguos, se disponível; sem ela permanece Tier 3 |

Criar primeiro testes puros de seleção/estado/recursos. Runtime usa artefactos
descartáveis e deve manter R0.1C.2 e R0.1D verdes; não prova x2APIC nem routing
multi-CPU.

## 9. Saída e bloqueadores restantes

### R0.2B-I.1 integration note

The feature-gated R0.2B-I.1 implementation now freezes `LogicalCpuId` identity
before `boot_aps`, gates the unchanged legacy bootstrap to dense-compatible
maps, and resolves scheduler/TLB IPI targets at the xAPIC boundary. This does
not authorize x2APIC, routing, hotplug, ABI changes or a change to the fixed
four-CPU resource policy.

### R0.2B-I.2 slot note

I.2 uses one serial, epoch-tagged payload slot. The BSP publishes before INIT;
the AP validates before `Online`; timeout after INIT quarantines the slot.
The legacy physical destination sequence remains unchanged.

### R0.2B-I.3A deadline note

I.3A selects an invariant TSC clock before any INIT, validates CPUID frequency
leaves, and applies checked microsecond deadlines to the retained INIT/SIPI
windows and I.2 progress states. Missing clock remains BSP-only; post-INIT
expiry remains terminal and quarantined.

R0.2B só fica completo quando não houver destino `[1,2,3]`; todos os índices
locais vierem de `LogicalCpuId`; IPI resolver APIC explicitamente; protocolo
serial/epoch e caminho terminal tiverem testes; `-smp 1/2/4` passarem; logs
provarem seleção/epoch/barreira; R0.1C.2/R0.1D continuarem verdes; e não houver
alteração de routing, x2APIC, ABI ou `Cargo.lock`.

Bloqueadores: semântica BSP type-9/`IA32_APIC_BASE`; fonte de tempo e deadlines
pré-IF; CR3 de 64 bits ou prova abaixo de 4 GiB; e quiesce necessário para uma
eventual degradação pós-SIPI.
