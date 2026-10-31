# ADR-0003: Bootstrap SMP orientado por MADT

## Estado

Aceite como contrato de desenho para R0.2B; não implementado. Este ADR não
autoriza alterações a `boot_aps`, ao trampoline, aos destinos `[1, 2, 3]`, nem
às rotas de interrupção existentes.

## Contexto

R0.2A/R0.2A.1 validam a MADT e demonstram a reconciliação lógica limitada a
quatro CPUs. O bootstrap real ainda inicia IDs contíguos e usa o ID xAPIC bruto
como índice em scheduler, TSS, syscall e TLB. Firmware pode atribuir IDs
esparsos: um ID MADT não é um índice nem uma autorização de arranque.

O perfil VeridianOS 1.0 é deliberadamente limitado: x86-64, UEFI/ACPI, xAPIC,
arranque estático, no máximo quatro CPUs online; sem x2APIC, hotplug, NUMA,
routing novo, timers novos ou ABI público novo.

## Decisão

### Topologia executável

1. A MADT inteira é descoberta para diagnóstico. A execução é uma seleção
   separada: BSP como lógico 0, depois APs type-0 Local APIC, enabled, com
   `apic_id <= 255`, por APIC ID crescente, até quatro CPUs totais.
2. Entradas disabled, online-capable-only, type-9 Local x2APIC, IDs acima de
   255 e duplicados/conflitantes nunca recebem INIT/SIPI. Ficam no diagnóstico,
   sem truncamento.
3. Para iniciar APs, o BSP deve estar presente/enabled na MADT, ter ID de oito
   bits e a leitura de `IA32_APIC_BASE` deve confirmar modo xAPIC. BSP type-9,
   ID alto ou x2APIC activo permanece BSP-only; esta versão não o reconfigura.
4. Candidatos bootable além da capacidade são `UnselectedCapacity`, não
   falhas. MADT malformada, BSP ausente ou conflito é `InvalidTopology` e faz
   fallback fechado para BSP-only.

### Identidade e publicação

O BSP preenche antes de qualquer IPI uma tabela estática de quatro
`CpuIdentity { logical_id, apic_id: u32, firmware_uid, madt_kind, eligibility,
topology_epoch }`. `logical_id` é a única chave de array e bit; `apic_id` é
somente identidade de firmware/transporte. Lógico→APIC é directo; APIC→lógico
é procura limitada que devolve erro para desconhecido. Não existe máscara
`1 << apic_id`, índice derivado de LAPIC, nem cast `cpu as u8` fora do
adaptador de IPI.

A tabela e os recursos por CPU são publicados com Release antes da INIT. A AP
faz Acquire, compara o APIC observado com o esperado e reclama uma vez o bit
lógico com CAS. AP desconhecida, duplicada ou de epoch errado é terminal.

### Bootstrap serial e estados

O BSP prepara os recursos mas inicia uma AP de cada vez. O trampoline único em
`0x8000` só pode persistir se o actual `AP_BOOT_READY` booleano for substituído
por slot de tentativa com `(logical_id, apic_id, epoch, state)` e confirmação
de identidade/epoch. O slot não é reutilizado até `Online`; após timeout nunca
é reutilizado, porque a AP pode surgir tarde.

Estados permitidos:

`Discovered -> Selected -> ResourcesPrepared -> InitSent -> SipiSent ->
TrampolineEntered -> RustEntered -> PerCpuInitialized -> SchedulerReady ->
Online`.

`Failed -> Quarantined` é só diagnóstico e termina o boot nesta versão. O BSP
possui transições até `SipiSent`; a AP possui as seguintes. Todas são CAS
monotónicos, Release no escritor e Acquire no observador. O ack contém o epoch
da tentativa; confirmação tardia/repetida é rejeitada. TLB-online só publica
depois da identidade válida; `SchedulerReady` precede `Online`.

INIT/SIPI é xAPIC dirigido ao `apic_id` de oito bits. A implementação deve
documentar janelas arquitecturais, dupla SIPI quando aplicável e uma fonte de
tempo monótona pré-IF; contador de spins sem unidade não é contrato. Deve
também provar que o CR3 do trampoline não é truncado pelo campo actual de 32
bits.

### Falha e fallback

* MADT ausente/inválida, BSP inelegível ou nenhum AP bootable: BSP-only, sem
  regressar aos IDs fixos.
* Pré-flight falha antes de INIT/SIPI: BSP-only, porque nenhuma AP foi armada.
* Após INIT para AP selecionada, timeout no trampoline/Rust/parcial, ou erro
  de identidade/epoch: falha **terminal**. Não há reutilização de recursos,
  activação SMP parcial nem scheduler multi-CPU.
* AP não selecionada não “falha”, pois nunca recebe IPI.

Esta é a decisão recomendada para 1.0. Degradação pós-SIPI requer futuro
protocolo provado de stop/quiesce e ADR novo.

### Integração futura obrigatória

Converter para `LogicalCpuId` todos os donos de estado local:
`CORE_QUEUES`, `PUSH_MAILBOXES`, `PULL_REQUESTS`, `LAST_SWITCHED_OUT`,
TSS/IST/GDT, syscall-local, idle stacks, `ONLINE_TLB_CPUS`,
`ACTIVE_VSPACES` e `PENDING_VSPACES`. IPI de preempção, pull-task e TLB recebe
ID lógico e resolve APIC no limite de ICR; nunca envia o índice como APIC.

Migração aceita somente destino `SchedulerReady`/`Online`. TLB forma máscaras
por lógico e só mira CPUs online relevantes ao CR3 activo/pendente. Routing
IOAPIC e afinidade externa são explicitamente adiados para R0.2C.

## Consequências

O primeiro bootstrap MADT é serial e pode usar menos CPUs que a firmware
anuncia. Em troca, não confunde identidade e índice, não inicia x2APIC sem
suporte e não continua depois de uma AP possivelmente viva mas não verificável.

## Questões abertas antes de código

* Semântica exacta do BSP type-9 e de `IA32_APIC_BASE`.
* Fonte de tempo e deadlines INIT/SIPI/ack antes de interrupções.
* CR3 de 64 bits no trampoline ou prova de colocação abaixo de 4 GiB.
* Stop/quiesce necessário para admitir degradação pós-SIPI no futuro.
