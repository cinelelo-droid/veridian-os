# BOOT-02 — Carregamento limitado dos ficheiros de arranque

F-BH2-6 corrigido e validado em fix/boot02-bounded-file-loading, a partir de
`21ea0e44b6306085831bc21d340013d0a05ef902`, com destino a solo-integration.
Gates e imagem positiva: `5a7ceafb4238e47321c67ca6b4717e7f1afc848d` (SHA completo
no recibo). Observador de recusas: `0b73c18a94eafa9b94d7420133003a6bcd7cdcb2` (SHA e fonte no seu recibo).
A integracao permanece pendente. Este recorte prepara a verificacao de extensao
para F-BH2-1, mas nao corrige a reserva fisica do kernel.

## Comportamento

O produtor anterior alocava Vec diretamente a partir dos metadados do firmware
e ignorava a contagem devolvida por Read. A regressao estrutural falhou nessa
fonte sem tentar alocar um ficheiro enorme. A pesquisa de variantes consultada
conserva os corpos de load_file e os objectos Git onde o padrao foi encontrado.

O modulo [file_load](../../bootloader/src/file_load.rs) verifica o tamanho antes
da alocacao: kernel 32 MiB, initrd 32 MiB, initramfs 64 MiB. Zero, valores acima
do limite e tamanhos nao representaveis sao recusados. try_reserve_exact torna
as falhas de capacidade/alocacao resultados; resize so preenche a capacidade
ja reservada. Leituras curtas com progresso continuam ate ao tamanho anunciado.
EOF prematuro, erro ou contagem impossivel recusam o resultado inteiro, sem
expor uma cauda de zeros que nao foi lida.

So NOT_FOUND permite omitir imagens opcionais. Um ficheiro presente mas vazio,
excessivo, nao regular, com metadados ilegíveis ou leitura incompleta interrompe
o arranque. O helper nao valida formato, assinatura/autenticidade ou estabilidade
de um ficheiro alterado durante a leitura. Nao se alteram BootInfo, syscalls,
grants nem o formato dos ficheiros. A correcao tipada F-BH2-7 continua presente.

Os limites por ficheiro pertencem ao perfil atual de bringup com 256 MiB e tem
margem sobre os inputs medidos. Nao sao um orcamento agregado nem garantia de
memoria disponivel para todas as copias e alocacoes posteriores. Perfis maiores
devem rever explicitamente os limites e validar os seus recursos. As alocacoes
de paginas fora de load_file mantem o comportamento anterior.

## Evidencia executada

| Controlo | Resultado |
|---|---|
| Antes | um witness estrutural falhou; nao se provocou OOM |
| Testes novos | dez passaram, usando o modulo de producao |
| Casos host | limite exato, limite+1, zero, u64::MAX, fragmentacao, EOF, erro apos progresso, contagem impossivel, capacity overflow e conteudo zero |
| Host r01a | 960 passaram; 19 ignorados anteriores mantidos |
| Documentacao host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 de biblioteca e 453 de integracao passaram |
| Verificadores sinteticos | BASE-01 oito; I.LC 15/15; I.3A-F 14/14; R2 16/16 |
| Builds release | seis perfis de kernel, bootloader e init passaram |
| Arranque normal | tres ciclos TCG smp1 A3 passaram com conservacao de frames/registos |
| Recusa UEFI, kernel | 33554433 bytes, TooLarge antes da entrada no kernel |
| Recusa UEFI, initramfs | 67108865 bytes, TooLarge antes da entrada no kernel |

Os casos nativos usam OVMF e FileInfo reais, com copias isoladas da imagem e
ficheiros esparsos deterministas. Os tamanhos e SHA-256 dos inputs ficam no
recibo; o script conservado permite recria-los com truncate. Nao foi necessario
materializar os ficheiros enormes no repositorio nem provocar OOM. O observador
exige o diagnostico especifico do papel, TooLarge, ausencia de marcadores [KERN]
e dois segundos de observacao; falhas de lancamento nao contam como recusas.

As exclusoes continuam iguais: 18 auditorias C-12 substituidas por C-13 e uma
baseline de panic intencional; o exemplo de documentacao ignorado tambem fica
fora da cobertura. Testes com opt-level=1, debug assertions e overflow checks
ativos. O teste de capacidade usa um tamanho impossivel para Vec, sem forcar
esgotamento real de RAM. A formatacao foi verificada no novo helper e testes,
sem reformatar os ficheiros grandes herdados.

## Reproduzir

Num checkout limpo, com os requisitos e perfis da BASE-01, usar outputs novos:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/boot02-file-loading/reproduce \
  --target-dir /workspace/scratch/boot02-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd

LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/run-boot-file-refusals.py \
  --campaign /workspace/scratch/boot02-file-loading/reproduce \
  --output /workspace/scratch/boot02-file-loading/reproduce-refusals
```

A execucao positiva efetiva foi em campaign e a negativa em refusals, no mesmo
prefixo scratch. QEMU 6.2, TCG qemu64,+nx, q35, 256 MiB, smp1, OVMF 4M e ESP
VirtIO somente de leitura. Tres ciclos curtos nao sao uma campanha de soak,
SMP real ou hardware. Os outros perfis de kernel foram compilados.

O [manifesto](../../kernel/logs/solo-integration/boot02-files/manifest.json)
conserva os inputs, recibos, logs, binarios e a regressao anterior. Depois do
commit, executar `python3 -B kernel/logs/solo-integration/boot02-files/verify.py`
num checkout limpo; recibo em /workspace/scratch/boot02-file-loading/delivery-receipt.json.

F-BH2-1, os restantes bloqueios, as colisoes de ABI e a integracao nas linhas de
destino continuam abertos. A disposicao original Wave 1 nao foi alterada.
