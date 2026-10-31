# ADR-0009: D3 multi-sector streaming + servidor VFS separado

- **Data:** 2026-09-07
- **Estado:** aceite para Phase 10 (C1 design commit) — a implementação segue
  ESTE documento; qualquer contradição descoberta em implementação é
  STOP-and-report (regra do plano), nunca desvio silencioso
- **Âmbito:** `shared/src/g3_contract.rs`, `crates/veridian-vfs-core/src/block_transport.rs`,
  `crates/virtio-blk-driver/src/main.rs`, novo payload `vfs_server`,
  evidência de boot D3

## Contexto

O D1 (ADR-0006) provou a leitura end-to-end sobre o VRD1FS de layout fixo
(8 MiB, 512 B/setor, directório em LBA0, máscara writable do D2 no u32
reservado). O D2 (ADR-0008) acrescentou a escrita write-in-place com RMW a
granularidade de setor. Hoje cada operação VFS de leitura/escrita emite UM
pedido virtio-blk de 512 B por setor (o transporte invoca o closure
`read_sector`/`write_sector` por setor); o VFS corre IN-PROCESS no driver.
O ADR-0008 deixou explicitamente "flush/write-back multi-setor e um
servidor VFS separado" como D3+.

O objetivo D3: (a) streaming multi-setor — uma operação de leitura/escrita
que cobre N setores num único pedido de dispositivo; (b) a separação do VFS
— o driver passa a PROVIDER de blocos (autoridade DMA própria), um
processo `vfs_server` distinto monta o FS através do provider e serve
clientes por IPC. USERLAND-ONLY: nenhum syscall/primitiva IPC novo no
kernel (o mapeamento usa SEND/RECV/CALL/REPLY_RECV + copyout out-struct já
endurecidos em 10.1/10.2; uma conclusão contrária é STOP-and-report).

## Decisão

### 1. Streaming multi-setor com bornes fixos (g3_contract)

- `DATA_LEN_MAX: u64 = 2048` (4 setores) e `OFF_STATUS` desloca-se para
  `OFF_DATA + DATA_LEN_MAX` (0xB00). O pedido continua a usar o header
  `type/reserved/sector` de 16 B — o número de setores deriva do
  comprimento do descritor de dados (`512·N`), conforme o spec virtio-blk
  (§2.4: o pedido cobre o range de setores implícito no byte count). A
  janela 4 KiB comporta 0xB00+1 com folga; `N_MAX = 4` é o borne
  fail-closed (count > 4 → erro tipado `Unsupported`).
- Retrocompatibilidade: pedidos de 1 setor continuam válidos (o device
  escreve 512 B no buffer; o status continua em 0xB00). A geometria do
  used-ring aceita exatamente `512·N + 1` em leitura; em escrita aceita
  `1` ou `512·N + 1` (a peculiaridade de device-model herdada do D2 — o
  spec conta os bytes device-written: status apenas).
- Nota de política no `shared` (disciplina pré-R0.12): o comentário do
  `g3_contract` regista que `DATA_LEN` (512) passa a `DATA_LEN_MAX` (2048)
  com `OFF_STATUS` deslocado — mudança de wire D3, autorizada por ESTE
  ADR; o kernel consome apenas `G3_DMA_VADDR_BASE`/`G3_DMA_WINDOW_LEN`
  (boot_selftest) — o layout interno é wire driver↔device.

### 2. Transporte: closures de range de setores

- `BlockVfsTransport<F, G>` passa a closures de RANGE:
  `F: FnMut(u64, u64, &mut [u8])` (lba, count, buf) com
  `buf.len() == count·512` imposto fail-closed; `read_file` emite lotes de
  até `N_MAX` setores; `write_file` faz RMW apenas nos setores de
  fronteira (cabeça/cauda) e escreve os setores interiores cheios
  diretamente — o caminho de streaming. As suites host (mock transports)
  são atualizadas sob ESTE ADR (o precedente 9.4: mudanças de contrato
  testadas sob ADR ratificado são registadas, nunca testes enfraquecidos).

### 3. Driver: um pedido por range

- `read_sectors(lba, count, out)` / `write_sectors(lba, input)`: UM pedido
  com data-desc de comprimento `512·count`, header `sector = lba`,
  per-request status, used-len conforme §1. O polling bornado e o
  toggle F_WRITE do D2 mantêm-se.

### 4. Provider de blocos + `vfs_server` separado

- O driver mantém a sua evidência D1/D2 in-process (nenhum marcador
  existente regride) e acrescenta o papel de PROVIDER: retype de um
  Endpoint extra, registo no naming server como `blk`, e um fio
  servidor (TCB filho, herda VSpace/CSpace — o padrão `ipc_copyout`)
  que serve pedidos de setores: `OP_READ_SECTORS(lba, count)` /
  `OP_WRITE_SECTORS(lba, count)` com os dados no out-struct do
  REPLY_RECV (≤ 2048 B — o contrato C3 de 10.1/10.2).
- O novo payload `vfs_server` (padrão provider_svc/ipc_copyout: root
  minimal ADR-0005, pin sha + manifest): lookup de `blk`, monta o
  VRD1FS através do provider (o transporte block com closures que CALLam
  o endpoint `blk`), regista-se como `vfs`, e serve as operações
  `open/read/write/stat/close` por CALL/REPLY_RECV com payloads bornados
  (chunk de 2048 B; dados no out-struct; fail-closed além).
- Cliente de evidência: o fio principal do próprio driver, depois de
  lançar o fio provider — lookup de `vfs`, `open` de `multisector.bin`,
  leitura completa através do SERVIDOR, e (no slot writable) a
  escrita+readback. Marcadores: `[D3] vfs server: mount ok`,
  `[D3] client read via server: PASS` (+ `[D3] client write via server:
  PASS` se a escrita for exercitada). A latência/correção do encadeamento
  cliente→vfs_server→driver-provider→disco é a evidência da separação.

### 5. Modelo de autoridade (ADR-0005)

- O driver é o ÚNICO detentor da autoridade DMA/broker (janela + grant).
- O `vfs_server` detém apenas o cap do endpoint `blk` (obtido por lookup
  no naming server — o mecanismo de transferência de caps por IPC já
  estabelecido); nenhum cliente detém autoridade de blocos; clientes
  detêm apenas o cap do endpoint `vfs`.
- Revogação: os caps entregues pelo naming server seguem o ciclo de
  revogação padrão do CSpace (R0.1B).

### 6. Falha/timeout (C1)

- Todos os CALLs do encadeamento usam deadlines explícitos (R15) com
  fail-visible: `SYS_ERR_IPC_TIMEOUT` num elo interrompe esse elo com
  marcador de FAIL distinto; nunca bloqueio silencioso. O copyout
  falhado_acorda tipado (SYS_ERR_IPC_COPYOUT) — o contrato 9.1/10.1.

### 7. Evidência e gates

- Host: suite `veridian-vfs-core` ganha testes de streaming (mock
  transport de range: lotes de N, RMW de fronteira, rejeição count > N_MAX,
  beyond-image fail-closed); suites r01a/platform/component inalteradas
  verdes; checks default + perfis de feature 0 erros.
- Boot: o perfil storage (D1/D2) estende a sequência com os marcadores
  §4; a verificação de RUNTIME é HOST-GATED pré-declarada — o perfil
  storage precisa de VT-d level-4 que este QEMU 8.2.2 não emula
  (control-proven pré-existente em 9.4; precedente WS4-CANON-1; comando
  owner-side registado no sidecar; nenhum substituto de sandbox).
- Identidade: o kernel default não ganha símbolos (o D3 é userland +
  `shared` consts; as mudanças g3 são dados de wire, não superfície ABI
  do kernel).

## Consequências

- O TCB do VFS separa-se do TCB do DMA: o `vfs_server` não mapeia a
  janela nem pede grants — o escalation de um cliente compromete no
  máximo o `vfs_server`, não o driver.
- O encadeamento acrescenta dois hops IPC por operação de blocos — o
  custo aceite pela separação de autoridade; o streaming N-setor
  compensa em ops de dispositivo.
- O formato VRD1FS não muda; a máscara writable (D2) mantém-se a única
  fonte de verdade de escrita.
- Risco aceite (como no D2): QEMU virtio-blk TCG não emula
  latência/flush de hardware real — a evidência é de corretude do
  caminho, não de durabilidade.

## Questões abertas

- Multi-setor > 4 setores por operação (fine-tuning do N_MAX quando
  surgir um ficheiro maior) — futura ADR se o layout da janela mudar
  outra vez.
- Concorrência no provider (hoje um fio, um pedido de cada vez — o
  single-writer do D2 mantém-se).
- Zero-copy de dados volumosos por frames concedidas (o padrão
  vision/llm) como alternativa aos chunks de registos — fora do âmbito
  da evidência D3 (ver a Adenda).

## Adenda (PLAN-PHASE10 10.6, in-step — contradições descobertas na implementação, registadas antes de qualquer código)

A regra do próprio ADR ("qualquer contradição descoberta em implementação
é STOP-and-report, nunca desvio silencioso") aplica-se aqui ao próprio
documento: a implementação do D3b revelou DUAS imprecisões do §4 original.
Ambas são corrigidas por ESTA adenda antes do código; o §4 original fica
como escrito, com estas correções a prevalecerem.

1. **Veículo de arranque do `vfs_server`: agente initramfs, não componente
   CM.** O boot do perfil storage arranca AGENTES pelo loader do init
   (registry/llm/vision/virtio_blk_driver — `init/src/main.rs` find_file +
   `loader::spawn_agent`/`spawn_virtio_driver`, idx 4 livre para o
   vfs_server: cnode 240, tcb 241); a via CM (provider_svc/ipc_copyout) NÃO
   está ativa nesse perfil. A menção "padrão provider_svc/ipc_copyout" no
   §4 referia a disciplina freestanding do payload, não o mecanismo CM —
   o vfs_server arranca como agente com o conjunto standard de caps do
   loader (endpoint do registry incluído), retype do seu próprio endpoint
   de serviço do untyped bootstrap, e o runner ganha o membro
   `vfs_server.elf` no initramfs.

2. **Canal de dados: chunks de registos, NÃO out-structs de 2048 B.** O
   out-struct de receção do IPC é a forma FIXA `RecvOutput` (128 B:
   sender_tid, label, length, badge, words[8], cap_slots[3]) — não um
   buffer arbitrário; o payload por mensagem é ≤ 8 palavras de registo
   (64 B) + 3 caps. A cláusula "≤ 2048 B out-struct chunks" do §4 é
   SUBSTITUÍDA por: **os dados cruzam o IPC em chunks bornados de 8
   palavras** (CALL/REPLY_RECV, palavras nos registos; fail-closed além);
   o streaming a nível de DISPOSITIVO (um pedido por range, D3a) é
   preservado pelo protocolo de staging-buffer no provider:
   - `OP_LOAD_RANGE(lba, count)`: o provider faz UM `read_sectors` para o
     seu buffer estático de staging (a vitória D3a fica no elo
     device);
   - `OP_GET_CHUNK(word_off)`: devolve as palavras [off..off+8) do buffer
     (8 palavras nos registos — o cliente de VFS reconstrói o range);
   - `OP_STORE_CHUNK(word_off, 8 palavras)` + `OP_STORE_RANGE(lba, count)`:
     o caminho de escrita espelha (chunks para o buffer, UM
     `write_sectors` por range).
   - O caminho vfs→cliente usa a mesma disciplina de chunks (o read do
     cliente serve 8 palavras por round-trip; bornado, fail-closed).
   Nenhum dado volumoso cruza o IPC como buffer cru nesta fase; o padrão
   zero-copy por frames concedidas (vision/llm) fica registado como
   questão aberta para bulk futuro.

Nada mais muda: autoridade (§5), timeouts C1 (§6), marcadores e gates (§7)
— com a disposição runtime host-gated já pré-declarada.

## Adenda C2 (PLAN-PHASE12 12.6) — disposição multi-cliente / zero-copy

**Estado: DISPOSTO — deferral explícito com critérios de entrada nomeados.**
A questão aberta ("concorrência no provider" + "zero-copy de dados
volumosos por frames concedidas — padrão vision/llm") deixa de estar
"registada sem decisão". Este artefacto é a disposição; não muda código,
não muda wire.

**Decisão: DIFERIR.** O contrato single-cliente é honesto e suficiente
para o horizonte actual: o provider serve um requester de cada vez
(single-writer herdado do D2, `D3_OP_HELLO` deposita o endpoint do
requester uma vez), o `vfs_server` é o único requester, e o runtime de
storage inteiro continua **host-gated** — a evidência TCG prova
correcção do caminho, não concorrência. Nenhum protocolo do sistema
precisa hoje de (a) vários clientes VFS simultâneos nem (b) bulk data
acima do throughput do stream de chunks de 8 palavras.

**Critérios de entrada nomeados** (qualquer um reabre a questão; a
reabertura é um novo ADR, nunca desvio silencioso):

1. **Segundo cliente VFS real** — um componente que não o vfs_server
   precise de servir leituras/escritas concorrentes no provider
   `blk` (o HELLO-single-requester torna-se bloqueante, não bornado).
2. **Requisito de throughput medido** — uma workload real (p.ex. leitura
   de modelo > 1 MiB no arranque) onde o stream de chunks é o gargalo
   medido numa evidência datada — não uma projecção.
3. **Runtime de storage fora de host-gate** — quando existir evidência de
   host (ou KVM) do caminho D3, a disciplina de concorrência deixa de
   poder ser auditada só em TCG.

**Sketch delimitado da forma futura** (para o ADR de reabertura partir
desta base, não do zero):

- *Multi-requester:* fila bornada de requesters no provider (HELLO entra
  numa tabela `MAX_REQUESTERS`, pedidos multiplexados por `sender_tid`,
  um range por requester de cada vez — o single-writer do D2 vira
  "um writer por requester, ranges disjuntos" ou single-writer com
  fila de espera tipada; a escolha é do ADR de reabertura).
- *Zero-copy bulk:* o padrão vision/llm já existe no sistema — uma frame
  cap concedida ao componente filho (`CHILD_CSPACE_SCRATCH_FRAME_SLOT`,
  slot_layout.rs) é mapeada com `vspace_map_frame` (`SHARED_VADDR`,
  vision_agent/src/main.rs:12,64-78) e o payload cruza por memória
  mapeada, não por registos. A forma D3-equivalente: o requester concede
  uma frame de dados ao provider (cap transfer no HELLO ou por range),
  o provider mapeia-a na sua VSpace para o staging do `read_sectors`/
  `write_sectors`, e as mensagens IPC passam a carregar apenas
  `[op, range, status]` — zero cópia de payload. Os bornes ficam: a
  frame é uma concessão CDT-revocável (morre com o requester), tamanho
  fixo bornado, nunca partilhada entre requesters simultâneos.
- *Não-objetivos da reabertura:* nenhum syscall novo é pré-autorizado
  por esta disposição (a concessão de frames usa os primitivos de
  mint/map existentes).

Nada mais muda: o protocolo de chunks, a autoridade §5 e a disposição
runtime host-gated permanecem como escritos.
