# L2 — Proposta: namespace gravável e persistente visível na shell (2.2)

Para decisão do arquitecto no checkpoint 1 (plano-v2 §6, +2:00).
**Não implementar antes dessa decisão** (item 2.3).

**Decisão (checkpoint 1, Batch 1): opção A APROVADA** — dashboard
`docs/orchestration/2026-12-10-dashboard.md` @ `47aae8ee6`: "`disk:`
persistente novo, ordem dados→superblock, perna D3/blk sem ops novas,
VRD1FS read-only intocado; 2.3 = núcleo+testes → domínio → costura
shell com L1 → 2 boots com L9". O item 2.3 **não** arrancou nesta
ronda (instrução da ronda: só 2.1–2.2; 2.3 é a fila seguinte).
Factos abaixo re-inspecionados em `6020ea7d0` (código idêntico a
`5eb7e7b75` nos caminhos citados) e matriz 2.1 agora observada em
boot fresco (`docs/validation/2026-12-10-l2-boot-matrix.md`).

## Factos (inspecionados em `5eb7e7b75`)

1. Hoje não existe namespace ao mesmo tempo gravável, persistente e
   visível na shell (matriz em `docs/validation/2026-12-10-l2-boot-matrix.md`):
   - `tmp:` grava, mas vive em RAM: 8 ficheiros × 8 KiB, criados de
     novo a cada arranque (`crates/tmpfs-core/src/lib.rs:62-67`).
   - Nu/`blk:` persiste, mas o fio D3_VFS recusa CREATE/WRITE/DELETE
     com `read-only` antes de chegar ao transporte
     (`crates/vfs-server-core/src/lib.rs:482-487`). O formato VRD1FS é
     fixo: ≤6 entradas construídas na imagem, tamanhos fixos,
     create/mkdir/unlink/rmdir/rename = `readonly_header` no
     transporte (`block_transport.rs:677-726`).
   - A perna de escrita por setor ao disco existe e é exercitada em
     boot pelo auto-teste do driver blk (STORE_RANGE + LOAD +
     verificação, `crates/virtio-blk-driver/src/main.rs:1518-1558`),
     mas sem semântica de ficheiro nem porta para a shell.
   - Há um precursor parcial: a máscara de escritores ADR-0008 no
     superblock (bit por entrada; `scratch.bin` é a entrada 3,
     `tools/build_d1_disk.py:20,27`) e `send_write` write-in-place de
     tamanho fixo (`block_transport.rs:450-484`). Está inalcançável
     pela shell: o OPEN no fio usa sempre `OpenFlags::READ`
     (`vfs-server-core:231-235`) e a op WRITE nunca chega ao
     `client.write`.
2. Restrições que a proposta tem de respeitar: nomes de fio ≤32 B;
   CREATE/WRITE/DELETE e LS/STAT/SEEK já existem no fio D3_VFS
   (`shared/src/d3_contract.rs:116,250,263-272`) — nenhuma op nova é
   necessária; escrita ≤40 B por pedido D3_VFS_WRITE; namespaces
   planos nos dois suportes atuais (sem diretórios reais: `mkdir` é
   entrada plana de 0 bytes, `shell/src/main.rs:2633-2642`).

## Opções

| | A: novo suporte `disk:` persistente | B: tornar o `vfs` gravável | C: só expor o write-in-place ADR-0008 |
|---|---|---|---|
| Desenho | Novo domínio-serviço (irmão do tmpfs) com a mesma semântica de ops do `tmpfs_core`, mas arena = setores do disco via porta `blk`; formato novo D2 em região própria da imagem | Levantar a recusa RO em `vfs-server-core` e dar escrita real ao `BlockVfsTransport` sobre o VRD1FS | OPEN com escrita só para entradas com bit de máscara; WRITE → `client.write` |
| Criar/apagar | Sim | Exige formato novo na mesma lente (equivale a A, mas trocando o suporte em produção) | Não (só `scratch.bin`, tamanho fixo) |
| Risco | Baixo: `vfs` RO fica intocado; imagem atual byte-idêntica | Alto: mexe no caminho de boot/modelo; quebra o pressuposto "imagem determinística" de várias lanes | Baixo, mas não cumpre o critério 2.3 (criar/apagar) |
| Esforço | 1 domínio novo + formato + testes host no crate do núcleo | Similar a A + migração da imagem + regressão em todos os consumidores do `vfs` | Horas; útil como degrau, insuficiente como destino |

## Recomendação: A, com C como degrau intermédio opcional

### Forma

- Novo crate/domínio `blkfs` (`blkfs/`, `crates/blkfs-core/` — âmbito
  L2), clonando a disciplina do `tmpfs_core`: núcleo sem porta,
  testável no host, op arms CREATE/WRITE/DELETE/OPEN/READ/LS/STAT/SEEK
  idênticas às do tmpfs (mesmas recusas tipadas, mesmo cursor, sem
  esparsos: cursor > len → `malformed`).
- Registo no registry com nome próprio; prefixo na shell **`disk:`**
  (a shell é da L1: esta peça entra como pedido coordenado à L1 em
  2.3 — `resolve_ns`, `u14_write_gate` e a etiqueta de `ls` ganham um
  terceiro ramo; nenhuma semântica nova de verbo).
- Formato D2 em LBA reservados da mesma imagem de 8 MiB (hoje o D1 usa
  o setor 0 e os primeiros setores de dados; o resto é zeros): setor
  de superblock D2 com tabela de entradas alocável (nome ≤32 B no fio,
  64 B em disco como no D1), `lba_start`, `byte_len`, geração por slot
  (o padrão anti-alias do tmpfs, `tmpfs-core:82-88`). Limites
  estruturais declarados no superblock: n.º máx. de entradas e bytes
  por ficheiro derivados do tamanho da região — nunca alocação em
  tempo de execução.

### Ordem de escrita segura (o coração do 2.3)

O suporte é *write-through*: cada op só responde ACK depois de a perna
`blk` confirmar (STORE_RANGE → DONE, `vfs_server/src/main.rs:639-650`
mostra a forma). Sem cache, a ordem segura é:

1. **WRITE que estende** (cursor == len, append): escrever primeiro os
   setores de dados novos; só depois escrever o setor de superblock
   com o novo `byte_len`. Crash a meio → ficheiro com o comprimento
   antigo e dados órfãos além do fim, nunca metadata corrompida.
2. **WRITE por cima** (cursor < len, mesmo comprimento): só setores
   de dados; sem tocar no superblock.
3. **CREATE**: reservar slot em RAM, escrever superblock com a
   entrada (len 0) — CREATE de 0 bytes persistido antes do ACK.
4. **DELETE**: escrever o superblock com o slot livre antes do ACK;
   os dados ficam órfãos (sem wipe), reutilizáveis por CREATE futuro.
5. **Mount**: validar como o D1 valida
   (`block_transport.rs:101-194`): magic, contagens, nomes,
   sobreposição de LBAs, resto do setor aos zeros — imagem D2 inválida
   falha fechada (`FAIL reason=…` + park, o padrão dos suportes
   atuais), nunca "repara" em silêncio.

Leitura concorrente não existe por construção: o loop de serviço é
single-threaded e os pedidos são um por sessão de cada vez (a mesma
disciplina dos dois suportes atuais).

### O que fica de fora (deliberado)

- Diretórios reais (o plano não tem nem terá neste ciclo; `mkdir`
  continua a entrada plana degradada nos três namespaces).
- Renomear, truncar para tamanho arbitrário, ficheiros esparsos.
- Tornar o VRD1FS gravável ou mudar `tools/build_d1_disk.py` (a
  imagem de boot continua determinística e só-leitura).
- Tocar em `shell/` sem a L1: o prefixo `disk:` é proposto, quem o
  cose é a dona da shell.

### Critério de aceitação proposto para 2.3 (3 h)

- Testes host em `crates/blkfs-core`: create/write/read/delete,
  ordem de escrita (superblock só depois dos dados, verificado com
  transporte mock que regista a sequência), limites (disco cheio,
  demasiados ficheiros, nome longo) com erros tipados.
- Boot: `write disk:t1 …`, `echo … >> disk:t1`, `cat disk:t1`,
  desligar, arrancar com a mesma imagem (`check-boot-smoke.sh --disk`),
  `cat disk:t1` devolve o conteúdo; `rm disk:t1`; `ls disk:` vazio.
  Evidência rotulada TCG-CI ou KVM-local conforme o regime do gate.

## Decisão pedida — DECIDIDA

Aprovada a opção A no checkpoint 1 (Batch 1, ver topo). O item 2.3
(3 h) arranca pela ordem: núcleo `blkfs-core` + testes host →
domínio `blkfs` → costura do prefixo `disk:` na shell com a L1
(dona de `shell/`) → cenário de 2 boots com a L9 (item 2.5). Nada
disto foi implementado nesta ronda (2.1–2.2 apenas, por instrução).
