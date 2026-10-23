# ADR-0014: D2 persistent storage — additive ABI amendment

- **Data:** 2026-10-23
- **Estado:** IMPLEMENTADO nesta fase como emenda aditiva §8; **ratificação
  externa PENDENTE** — este documento não declara aprovação do arquiteto.
  A guard `tools/check-abi-freeze.sh` é satisfeita pela linha §13 que nomeia
  este ficheiro; a pendência fica registada no THREAT_MODEL known-gaps.
- **Âmbito:** `shared/src/syscall_abi.rs`, `shared/src/d3_contract.rs`,
  `shared/src/d3_session.rs`, `kernel/src/syscall/mod.rs`,
  `crates/virtio-blk-driver/src/main.rs`, `vfs_server/src/main.rs`,
  `shared/src/d2_contract.rs` (novo), `crates/veridian-d2fs/` (novo).

## Contexto

A fase D2 (filesystem persistente servido por um processo Ring 3 sobre IPC
real — `kernel/docs/phase7/D2-PERSISTENT-FS.md`) precisa de três superfícies
que o freeze R0.12 pina:

1. O driver precisa de **conhecer** as features negociadas e a capacidade do
   dispositivo. Hoje o kernel espelha em `SYS_VIRTIO_SET_STATUS` apenas
   `VERSION_1|ACCESS_PLATFORM` (bits 32/33) e não existe leitura de devcfg —
   o próprio código nomeia "a §8 wire change" como o próximo ciclo de emenda
   (A-VIRT-1-8).
2. `VIRTIO_BLK_F_FLUSH` (bit 9) nunca é negociado, logo um request FLUSH
   violaria o contrato do dispositivo; `VIRTIO_BLK_F_RO` (bit 5) nunca é
   observado, logo um disco read-only não está protegido no driver.
3. O protocolo D3 existente tem palavras de dados ambíguas com sentinelas
   (F-D3-A-2: payload == `D3_OP_DONE`/`D3_OP_ERR`/banda lapse termina o
   stream cedo e força retry infinito). Dados binários arbitrários de disco
   (bitmaps, conteúdo de ficheiros) não são representáveis no pull por
   palavra — o transportador D2 precisa de um pull etiquetado.

## Decisão

**Tudo aditivo; nenhuma row renumerada; nenhuma forma de mensagem existente
alterada.**

1. **Nova row 95 `SYS_VIRTIO_DEVICE_INFO`** (`shared/src/syscall_abi.rs`,
   arm no kernel): `RDI` = cap VirtioDevice (WRITE), `RSI` = selector,
   `RDX` = sub. Respostas em `u64`; recusa tipada `u64::MAX`.
   - selector 0 (`negotiated_features`): a palavra de features que o kernel
     espelhou na negociação FEATURES_OK (0 antes da negociação).
   - selector 1 (`devcfg_u32`, sub = offset 4-alinhado dentro da região
     devcfg do dispositivo, limitado pelo cap PCI): valor u32 zero-extendido.
   - selector 2 (`devcfg_u64`, sub = offset 8-alinhado): valor u64.
2. **Alargamento da máscara de espelhamento em `SYS_VIRTIO_SET_STATUS`
   (row 44, corpo do arm)**: a perna de negociação passa a espelhar
   `(1<<32)|(1<<33)|(1<<9)|(1<<5)` ∩ device_features — ou seja,
   adicionalmente `VIRTIO_BLK_F_FLUSH` e `VIRTIO_BLK_F_RO` **quando o
   dispositivo as oferece**. Sem alteração de forma de argumentos/resposta;
   dispositivos que não oferecem os bits observam comportamento idêntico.
   A palavra espelhada fica registada na entrada do dispositivo para o
   selector 0. Bits voláteis (RING_PACKED, etc.) continuam recusados por
   omissão — a máscara é lista-branca.
3. **Ops aditivas no band do provider D3** (`shared/src/d3_contract.rs`,
   contíguas a 0x39): `D3_OP_FLUSH_DEV 0x3A` (flush do dispositivo, reply
   `D3_OP_DONE`/`D3_OP_ERR`), `D3_OP_MODE 0x3B` (reply
   `D3_OP_ACK | mode<<32`, bit0 writable, bit1 flush suportado),
   `D3_OP_LOAD_TAGGED 0x3C` + `D3_OP_NEXT_TAGGED 0x3D` — o pull
   etiquetado: cada reply de dados é `(1<<63) | grupo_7_bytes_LE`;
   `D3_OP_DONE`/`D3_OP_ERR` chegam sem etiqueta; um reply etiquetado nunca
   colide com sentinelas nem com a banda lapse (valor máximo
   `0x80FF…FF` < piso da banda). É o "tagged words" que o F-D3-A-2 nomeou
   como mudança deliberada de contrato; o pull por palavra existente fica
   intocado para os clientes v1/v2.
4. **Ops aditivas no band D3_VFS** (contíguas a 0x4B): `D3_VFS_MKDIR 0x4C`,
   `D3_VFS_RENAME_A 0x4D` / `D3_VFS_RENAME_B 0x4E` (rename em duas
   mensagens com `req_id` — validação de request-id e recuperação de
   transferência incompleta: um A sem B é "lapsed" pela próxima op não-NEXT
   da sessão), `D3_VFS_TRUNCATE 0x4F`, `D3_VFS_FLUSH 0x50` (ponto de
   persistência explícito do handle), `D3_VFS_READ_T 0x51` (READ com pull
   etiquetado). Erro aditivo `D3_VFS_ERR_IS_DIR 14`. `d3_session.rs`
   (internos contract-internal) ganha um bit `pull_tagged` e
   `arm_pull_tagged`; a forma wire da sessão não muda.
5. **Constantes novas** (`shared/src/d2_contract.rs`, ficheiro novo,
   auto-versionado D2 v1): feature bits virtio-blk (RO 5, FLUSH 9),
   `VIRTIO_BLK_T_FLUSH 4`, tamanhos/limites do formato VRD2FS espelhados
   entre o crate `veridian-d2fs`, a ferramenta de imagem e o servidor.
   `g3_contract.rs` NÃO é tocado (a janela DMA e os offsets ficam verbatim).

## Política de compatibilidade

- Additive-only (a política §8 até ABI 2.0): nenhuma row/op/código
  existente muda de número ou forma; clientes e servidores v1/v2 do D3
  compilam e interoperam sem alteração (as lanes D1/D3 existentes provam-no
  por regressão).
- O servidor vfs deteta o formato pelo magic do superblock (VRD1FS →
  transport D1 existente; VRD2FS → backend D2), portanto as duas imagens
  coexistem no mesmo binário sem forks de protocolo.
- O mount D2 **exige** flush negociado: sem `VIRTIO_BLK_F_FLUSH` o mount
  recusa fail-closed (o ponto de commit do journal não existe sem barreira
  do dispositivo).

## Consequências

- O kernel cresce um arm (row 95) e uma máscara; o default binary ganha
  símbolos novos no surface virtio (não é "identity zero-delta" neste
  namespace — declarado, não escondido).
- O driver fica com erros tipados para ReadOnly/FlushUnsupported/OutOfRange
  e valida `sector + count ≤ capacity`.
- A pendência de ratificação é o preço de não parar o trabalho à espera de
  veredito; o THREAT_MODEL known-gaps transporta a linha até esse veredito.

## Questões abertas

- Ratificação do arquiteto sobre rows 44/95 e os bandos D3 alargados.
- Um futuro channel multi-palavra no reply (ADR-0010) pode absorver o pull
  etiquetado; até lá, o custo é +16% de chamadas por byte (7 B por reply).
