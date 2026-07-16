# R0.2B-I.1 — integração de `LogicalCpuId` e topologia congelada

## Estado e perfil

Esta fase ativa `r02b-i1-logical-topology` sobre a reconciliação R0.2A.1. O
perfil continua limitado a xAPIC, UEFI/ACPI e quatro CPUs. x2APIC, APIC ID
maior que 255, hotplug, routing/IOAPIC, PCID/INVPCID e alterações de ABI ficam
fora do escopo.

## Contrato de identidade e publicação

`LogicalCpuId` é a chave canónica para máscara, fila, mailbox, TLB e slots
CPU-locais. `FrozenCpuTopology` é construída a partir da seleção MADT antes de
`boot_aps`; contém identidade densa, epoch não-zero e conversões limitadas
`logical_to_apic`/`apic_to_logical`. A publicação é única: publicar o mesmo
valor é idempotente, publicar valor diferente falha. O `spin::Mutex` protege
publicação e leitura para o objeto imutável.

APIC bruto nunca é índice: a AP lê o ID corrente, resolve-o no mapa congelado
e falha antes de inicializar recursos se a identidade for desconhecida.
`current_cpu_index()` é somente um adaptador de slot: nesta feature ele deriva
do `LogicalCpuId` validado; não existe API `cpu_id()` que possa alternar entre
semântica APIC e lógica.

## Gate legado e IPI

O trampoline e as escritas INIT/SIPI fixas não foram modificados. Antes de
usá-los, `boot_aps` aceita somente o subconjunto compatível: BSP APIC 0 e APs
selecionadas com APIC IDs densos 1..N-1. Assim, `-smp 1` fica BSP-only,
`-smp 2` tenta só AP1 e `-smp 4` mantém AP1..AP3. Topologia MADT válida mas
esparsa é congelada e diagnosticada, porém não inicia AP pelo caminho legado.

Preempção, pull-task e shootdown TLB recebem `LogicalCpuId`. Apenas
`send_ipi_to_logical` converte para destino xAPIC imediatamente antes de
escrever o ICR. Máscaras, CR3 ativo/pendente, ACKs e registro online do TLB
continuam lógicos; a política R0.1D de ACK completo e sem reclaim em timeout
não mudou.

## Evidência e limites

O harness host possui 105 testes, incluindo congelamento 1/2/4, round-trip
APIC esparso, fallback não congelável e gate legado. O build do kernel com
`r02b-i1-logical-topology` e o build combinado com R0.1C.2/R0.1D/R0.1E
passaram. QEMU com captura serial passou em `-smp 1/2/4`; o verificador R0.2A.1
confirmou `0x1`, `0x3` e `0xf`. Os fixtures R0.1C.2, R0.1D normal e R0.1E
passaram em execuções isoladas com a feature de topologia; o fixture R0.1D de
timeout é capturado separadamente porque o seu halt por contrato termina a VM
após provar que reclaim permanece proibido.
