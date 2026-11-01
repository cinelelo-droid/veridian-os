# SEC-01 — Propriedade da memória física do kernel

F-BH2-1/F-BH2-2 corrigidos e validados no recorte de solo do branch
`fix/sec01-kernel-memory-ownership`, com destino a `solo-integration`.
A base é `99f2ad5e00619c54ecad93eb378043c809483c72`; a fonte e os gates foram
validados em `a7e16af587bafdbf9b1af3c8f51b715d21100e59`. O observador das reclamações
foi executado no SHA fixado no seu recibo. A integração continua pendente.

O bootloader anterior copiava o kernel para 2 MiB sem reclamar páginas ao
firmware. Mapeava ainda `ficheiro + stack + 64 MiB`, embora o ficheiro raw não
contenha BSS. A reserva implícita do PMM usava sempre a base física 2 MiB.
A Wave 1 já relocava o depósito em `6526f98d7040613b51390315ef869eaaf7f7f12f`,
mas reclamava apenas as páginas do ficheiro, com fugas em candidatos parcialmente
reclamados e a mesma base fixa no PMM. A comparação conservada cobre 11 variantes
do bootloader e 23 do PMM nas referências consultadas; não certifica outras linhas.

## Contrato implementado

[kernel_memory.rs](../../shared/src/kernel_memory.rs) concentra a política do
perfil atual: uma janela de 64 MiB, alinhada a 2 MiB, abaixo de 4 GiB. O
[linker](../../kernel/linker.ld) recusa uma extensão em memória maior, incluindo
BSS. O teste estrutural fixa a igualdade entre a política Rust e o limite do
linker. A primeira tentativa reclama a janela inteira em 2 MiB numa chamada
UEFI AllocatePages/Address; em caso de recusa, uma chamada MaxAddress reclama
64 MiB + 2 MiB - 4 KiB, contendo uma janela alinhada completa. As duas chamadas
são atómicas segundo o contrato UEFI: nenhuma reclama páginas parcialmente.
Não se importa o scanner e o rollback incompleto da implementação Wave 1.

Só depois do sucesso e do registo da alocação é feita a cópia. A reserva explícita
inclui toda a alocação, com a margem de alinhamento. O bootloader mapeia exatamente
os 64 MiB da janela dedicada e passa a base física real em BootInfo. O tamanho
do ficheiro nesse contrato mantém o significado anterior.

Antes de inicializar o PMM, o kernel exige base/limites válidos, extensão ligada
dentro do orçamento e uma reserva explícita que cubra toda a janela. O PMM deixa
de inventar uma reserva fixa a partir de 2 MiB. Um erro na verificação das listas
livres interrompe o arranque. Depois de instalar o mapa físico direto, o kernel
verifica no CR3 ativo o primeiro e último byte de cada uma das 32 folhas e que
o primeiro byte seguinte não está mapeado nessa janela.

## Evidência executada

| Controlo | Resultado |
|---|---|
| Antes | witness estrutural falhou: cópia sem reclamação da janela; nenhuma escrita física insegura foi provocada |
| Testes novos | 12 passaram com o módulo de produção e o PMM real |
| Cobertura | preferência, fallback, 512 deslocamentos de alinhamento, falha total, overflow, limite de 4 GiB, reserva insuficiente, base relocada, canários e conservação do PMM |
| Host | 972 passaram; 19 ignorados anteriores mantidos |
| Documentação host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 testes de biblioteca e 453 de integração passaram |
| Verificadores | BASE-01 8; I.LC 15; I.3A-F 14; R2 16 passaram |
| Builds | seis perfis release de kernel, bootloader e init passaram |
| TCG normal | três arranques A3 com relocação real, verificação de mapeamento e conservação de frames/registos |
| Linker | imagem de teste acima de 64 MiB recusada com diagnóstico específico |
| Firmware, 96 MiB RAM | ambas as reclamações recusadas; Unavailable antes da cópia e da entrada no kernel |
| Regressão F-BH2-6 | kernel e initramfs excessivos recusados antes da entrada no kernel |

Os seis ELFs e a imagem são conservados; o coletor verifica os segmentos PT_LOAD
de cada perfil contra o orçamento. Só kernel.bin e BOOTX64.EFI mudaram na imagem
face à entrega anterior; init e o tar A3 mantêm os bytes. Os 18 testes C-12
substituídos por C-13 e a baseline de panic intencional continuam ignorados, com
os mesmos nomes. Os testes host usaram opt-level=1, debug assertions e overflow
checks ativos. Não se reformataram os ficheiros grandes herdados.

## Recursos e limites

A reserva é deliberadamente conservadora: todos os 64 MiB e a margem de
alinhamento ficam indisponíveis ao PMM até ao fim da execução, mesmo quando o
kernel é menor. Não há recuperação dessa margem nem orçamento agregado para
kernel, cópias e restantes imagens. A contiguidade é obrigatória: memória total
suficiente não garante uma reclamação possível. Um novo perfil deve rever a
política, o limite do linker e os recursos em conjunto.

A entrega exige o par kernel/bootloader da campanha. Não se alterou o layout de
BootInfo, a ABI de syscalls ou o formato raw. A validação do consumidor ocorre
depois do zero de BSS; não constitui proteção pré-BSS contra handoffs arbitrários
ou garantia para misturas com bootloaders antigos. Formato/autenticidade da
imagem e validação completa de BootInfo continuam fora deste recorte.

Os aliases genéricos e permissões W+X das tabelas de boot continuam a pertencer
a A-BOOT-1-3. A classe BOOT_SERVICES continua retida, pendente de F-BH2-5.
O percurso antigo de reclamações parciais F-BH2-4 da Wave 1 não foi integrado
nem declarado corrigido nessa linha. O teste com pouca RAM demonstra recusa
segura, não recuperação e continuação da sessão após esgotamento.

TCG qemu64,+nx, q35, 256 MiB, smp1, OVMF 4M e ESP VirtIO só de leitura.
O caso de recusa muda apenas a RAM para 96 MiB. Três ciclos curtos com a fixture
A3 não demonstram shell nativa, soak, SMP real, KVM ou hardware.

Na imagem A3 medida, o ficheiro tem 6 383 684 bytes e a extensão ligada tem
40 208 048 bytes. A janela ficou em `0x7a00000..0xba00000`; a alocação com
alinhamento ocupa 69 201 920 bytes. O PMM conservou 20 018 frames nos testes
A1/A2/A3. Estes números pertencem à imagem executada, não são garantias para
outros perfis.

## Reproduzir

Usar checkout limpo, requisitos BASE-01 e diretórios de saída novos:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/sec01-kernel-ownership/reproduce \
  --target-dir /workspace/scratch/boot02-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd

LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/run-kernel-memory-probes.py \
  --campaign /workspace/scratch/sec01-kernel-ownership/reproduce \
  --output /workspace/scratch/sec01-kernel-ownership/reproduce-memory

LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/run-boot-file-refusals.py \
  --campaign /workspace/scratch/sec01-kernel-ownership/reproduce \
  --output /workspace/scratch/sec01-kernel-ownership/reproduce-files
```

As execuções conservadas usam campaign, memory-probes e file-refusals nesse
prefixo scratch. Comandos e ambiente exatos, fontes, logs, fixtures negativas,
ELFs, imagem e checksums constam do
[manifesto](../../kernel/logs/solo-integration/sec01-kernel-memory/manifest.json).
Num commit de entrega limpo, executar
`python3 -B kernel/logs/solo-integration/sec01-kernel-memory/verify.py` para
reverificar os artefactos sem repetir os gates. O recibo de entrega é escrito
em `/workspace/scratch/sec01-kernel-ownership/delivery-receipt.json`.
