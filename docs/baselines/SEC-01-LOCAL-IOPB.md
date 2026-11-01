# SEC-01 — Commit local de permissões I/O após revogação

Recorte local de F-GC-2 em `fix/sec01-local-ioport-revocation`, baseado em
`a88f6200cb8706f51e341ceac18011fd5c1ce463`, com destino a `solo-integration`.
A integração está pendente. A disposição global de F-GC-2 continua aberta:
o protocolo de desarme de uma vítima ativa noutra CPU exige trabalho adicional.
SHAs completos da fonte, campanha e observador constam dos recibos conservados.

## Comportamento

O percurso anterior de SYS_CNODE_REVOKE removia as capacidades e reescrevia
`allowed_io_ranges` dos TCBs, mas só o context switch reconstruía a IOPB.
Uma thread podia regressar à execução na mesma CPU com o grant antigo ainda
presente no bitmap de hardware.

A recomputação chama agora `scheduler::refresh_current_io_ports` antes de
retornar. O helper exclui o agendamento local, lê o TCB atual sob o seu lock e
substitui o bitmap da CPU atual. A ausência de TCB nega todas as portas. O lock
CAP_SPACE já foi libertado; preservam-se as fases THREADS, CAP_SPACE e THREADS.

O context switch e o commit local usam o mesmo
[renderer de bitmap](../../kernel/src/arch/x86_64/io_bitmap.rs). Cada substituição
nega primeiro todas as portas, aplica a união dos intervalos válidos e repõe o
sentinel 0xff da TSS. Os masks de bytes respeitam limites inclusivos e evitam
percorrer cada porta individualmente. A convenção existente `(0, 0)` como slot
vazio mantém-se: não representa um grant isolado da porta zero; um intervalo
começado em zero com fim não nulo continua a incluí-la.

A ABI de syscalls, direitos de capacidades e layout da TSS permanecem iguais.
O renderer materializa a cache produzida pelo percurso existente; a validação
completa de liveness/autoridade dessa cache não é demonstrada por este recorte.
A pesquisa conservada consultou 178 variantes do módulo de syscalls nas
referências remotas e no arquivo; nenhum dos corpos de recompute consultados
continha um commit explícito da IOPB local. Isto não certifica outras linhas.

## Evidência

| Controlo | Resultado |
|---|---|
| Witness estrutural anterior | falhou por ausência do commit local |
| Witness nativo anterior | corpo anterior de recompute, bitmap ativo semeado como grant; revogação real deixou os bits autorizados e o kernel parou na nova verificação |
| Testes novos | nove passaram usando o renderer de produção |
| Casos host | remoção de grants, vizinhos de uma porta, fronteiras de byte, 65535, sobreposições, sobrevivência de intervalos, slots inválidos/vazios e todos os 64 pares de offsets de bits |
| Host | 981 passaram; 19 ignorados anteriores mantidos |
| Documentação host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 testes de biblioteca e 453 de integração passaram |
| Verificadores | BASE-01 8; I.LC 15; I.3A-F 14; R2 16 passaram |
| Builds | seis perfis release de kernel, bootloader e init passaram |
| TCG corrigido | três arranques completos A3; bitmap local negado após revoke sem context switch; conservação de frames/registos |

O teste nativo executa antes do userland, com agendamento local excluído. Associa
temporariamente a CSpace de teste ao TCB atual de boot, semeia a IOPB através da
rotina de enable existente e confirma os 8192 bytes autorizados. Verifica TR,
GDTR, endereço da TSS, offset e limite do bitmap e sentinel. Remove a capacidade
pelo percurso CDT real, executa o sweep e exige todos os bytes a 0xff. Restaura
o TCB e as permissões anteriores e elimina a thread auxiliar.

O witness instrumentado conserva **exatamente** o corpo de recompute da base
anterior; os restantes inputs de fonte coincidem com a campanha corrigida.
Na reprodução anterior, a comparação encontrou byte 0 autorizado onde esperava
255 negado. No percurso corrigido, os três logs mostram `denied=65536` com
`switches_before=0 switches_after=0`, antes do marcador T8b e do componente A3.
São inspeções da TSS emulada selecionada pelo hardware, não instruções IN/OUT
em Ring 3. Nenhuma operação de I/O de dispositivo foi executada pelo teste.

TCG qemu64,+nx, q35, 256 MiB, smp1, OVMF 4M e ESP VirtIO só de leitura.
As verificações da janela física do kernel de 64 MiB continuam a passar.
kernel.bin mudou face à imagem anterior. O EFI reconstruído tem 12 bytes
diferentes, limitados aos timestamps COFF/debug e ao GUID CodeView; os restantes
bytes são idênticos. A comparação binária fica conservada e reverificada,
sem normalizar os binários executados. Init e tar mantêm os bytes.
Os 18 testes C-12 substituídos por C-13, a baseline de panic intencional e o
exemplo de documentação ignorado continuam excluídos. Os testes host usaram
opt-level=1, debug assertions e overflow checks ativos.

## Falhas de tooling conservadas

A primeira compilação do novo teste host falhou por um caminho relativo
incorreto; o erro foi corrigido antes dos nove testes e das campanhas completas.
O log original fica em checks/targeted-path-error.log.gz.

A primeira campanha completa reutilizou o target do witness executado noutro
worktree. O Cargo marcou o componente como atualizado em 0,09 s e devolveu
exatamente o ELF anterior, embora os ficheiros de fonte no checkout contivessem
o hook corrigido. O boot voltou a observar a retenção e falhou. O SHA do ELF e
os quatro membros da imagem coincidem com o witness; o recibo e todos os logs
da campanha falhada estão conservados em cache-failure.

A campanha foi repetida integralmente num target novo e exclusivo. O ELF
resultante difere do witness e os três arranques passaram. O observador exige
essa diferença e os marcadores funcionais, além dos pins de fonte. A propriedade
de um cache de build deve ficar limitada a um checkout; a proteção genérica do
runner contra reutilização entre worktrees continua pendente em VAL-01.

## Pendências

O commit atual só atualiza a CPU que executa a recomputação. Uma vítima ativa
noutra CPU ainda pode conservar o bitmap anterior até ao seu próximo switch.
O fecho SMP exige serialização de grant/revoke/dispatch, publicação e confirmação
do desarme remoto e proteção das identidades durante as três fases do sweep.
Uma atualização remota sem conhecer o dono do bitmap durante uma troca de
contexto pode alterar as permissões da thread errada.

A prova de uma instrução IN/OUT em Ring 3 antes e depois da revogação também
fica por executar. Os testes desta entrega não constituem campanha SMP, soak,
KVM ou hardware real. RUN-01 e os outros itens SEC-01 permanecem abertos.

## Reproduzir

Num checkout limpo, com os requisitos BASE-01, escolher outputs novos e um
target dedicado a este checkout:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/sec01-local-ioport/reproduce \
  --target-dir /workspace/scratch/sec01-ioport-reproduce-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd
```

A execução efetiva passou em campaign-exclusive com o target
`/workspace/scratch/sec01-ioport-target`. O witness tem um patch completo a
partir da base a88f6200c, snapshot do módulo, pins dos restantes inputs, ELF,
kernel raw, argv de build/QEMU e o runner original conservados em native-before.
O SHA do commit detached é contexto; a verificação dos artefactos não depende
de obter esse objeto Git. Para repetir a reprodução, aplicar o patch num
worktree da base e usar outro target exclusivo, seguindo os argv conservados.

Com uma pasta de witness produzida novamente e a campanha positiva concluída:

```bash
python3 -B tools/verify-local-ioport.py \
  --campaign /workspace/scratch/sec01-local-ioport/reproduce \
  --before /workspace/scratch/sec01-local-ioport/reproduce-before \
  --output /workspace/scratch/sec01-local-ioport/reproduce-observed
```

O [manifesto](../../kernel/logs/solo-integration/sec01-local-ioport/manifest.json)
fixa fontes, imagens e logs. No commit de entrega limpo, executar
`python3 -B kernel/logs/solo-integration/sec01-local-ioport/verify.py` para
reverificar as evidências conservadas sem repetir os gates; recibo de entrega
em `/workspace/scratch/sec01-local-ioport/delivery-receipt.json`.
