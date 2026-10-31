# ADR-0008: D2 write-in-place sobre o fixed-layout FS

- **Data:** 2026-09-06
- **Estado:** aceite para Phase 9.4 (C1) — a implementação segue ESTE
  documento; qualquer contradição descoberta em implementação é
  STOP-and-report (regra do plano), nunca desvio silencioso
- **Âmbito:** `tools/build_d1_disk.py`, `crates/veridian-vfs-core/src/block_transport.rs`,
  `crates/virtio-blk-driver/src/main.rs`, `kernel/src/virtio/*` (só se
  necessário), boot de evidência D2

## Contexto

O D1 (ADR-0006, Phase 7.5) provou a leitura end-to-end: imagem VRD1FS
determinística de 8 MiB, 512 B/setor, directório em LBA0 (magic `VRD1FS\0\0`
+ contagem), entradas de 80 B (nome[64], LBA u64, len u64) a partir do
offset 16, conteúdos desde LBA1. O VFS é read-only por construção
(`readonly_header`, rejeição de flags de escrita). O T6 já validou a janela
DMA **R|W** no D1 — a autoridade existe; falta o caminho de escrita.

O objetivo D2: um processo ring-3 **escreve** num ficheiro do disco
virtio-blk e lê de volta os MESMOS bytes, com evidência de boot.

## Decisão

1. **Máscara writable no u32 reservado (offset 12 do superblock).** O
   superblock D1 pack é `magic[8] + count u32 + reserved u32` (offset 8 =
   count, offset 12 = 0). O campo reservado passa a ser a **máscara de
   entradas writable** (bit i = entrada i é escrevível). Retrocompatível:
   um leitor D1 desconhece a máscara e continua read-only; um escritor D2
   recusa escrever em entradas sem o bit (fail-closed, tipo
   `ReadOnly`/`Unsupported` existentes). O magic NÃO muda (não é um novo
   formato — é um campo reservado que ganha semântica).

2. **Write-in-place, comprimento fixo, zero alocação de metadados.** Só o
   conteúdo das entradas marcadas writable muda. Nunca se escreve: LBA0
   (directório/magic), o campo len (o comprimento é imutável — escritas
   além de `len` rejeitam), nomes, nem LBAs de outras entradas. Sem
   alocação, sem frees, sem directories dinâmicos: o D2 mantém o
   fixed-layout contract do D1.

3. **A imagem ganha uma 4ª entrada: `scratch.bin`** (mask bit 3), LBA
   atribuído sequencialmente pelo gerador, comprimento fixo
   determinístico (1 setor, 512 B), conteúdo inicial padrão
   (`VERIDIAN-D2-SCRATCH-INIT ` + padding 0x00). O `build_d1_disk.py`
   passa a emitir a máscara (bit 3) e a 4ª entrada; o sha da imagem muda
   e é re-registado na evidência (a imagem NÃO é pinned no kernel — é
   artefacto de teste, gerado por script).

4. **Caminho de escrita (read-modify-write a granularidade de setor).**
   O `VfsTransport` ganha `write_sector(lba, &[u8; 512])`. O VFS
   `write_file(handle, offset, data)`: valida handle+offset+len ≤
   comprimento da entrada, valida o bit writable, faz
   read-modify-write dos setores tocados (lê o setor, substitui os bytes
   no intervalo, escreve o setor inteiro). A escrita além do fim da
   imagem rejeita fail-closed.

5. **Driver: pedido virtio-blk WRITE (type 1).** O pedido é construído na
   janela DMA T6 (R|W já validada): header `type=1, reserved, sector,
   data` com direção IN (o dispositivo LÊ da memória do driver) — o
   payload é copiado para a janela antes de submeter, e o
   `virtio_blk_driver` passa a submeter tipo 0 (leitura) e tipo 1
   (escrita) pelo mesmo split-ring volatile-only. O status do dispositivo
   é verificado por pedido (ok = 0) — falha é fail-closed tipada.

6. **Evidência de boot (o gate D2).** O driver monta o VFS, abre
   `scratch.bin`, escreve um padrão determinístico
   (`VERIDIAN-D2-WRITE-PATTERN-N ` com N = 0..), fecha, reabre, lê de
   volta e compara byte-a-byte. Marcadores:
   `[D2] write submitted bytes=N`, `[D2] write+readback: PASS bytes equal`
   (qualquer desigualdade: `[D2] write+readback: FAIL` + posição do
   primeiro byte distinto). Proibido na evidência: qualquer `#PF/#UD`,
   panic, ou escrita fora da janela DMA validada.

7. **Host gates.** A suite `veridian-vfs-core` ganha testes de escrita
   com um mock transport writable em memória: máscara respeitada
   (entrada read-only rejeita), read-modify-write correto nos limites de
   setor, rejeição de escrita além de `len`, e readback igual. A suite
   r01a e as gates de identidade seguem o precedente D1 (o driver é
   payload pinned; o kernel default não ganha símbolos).

## Consequências

- O TCB cresce minimamente: um novo tipo de pedido no driver e um método
  no trait do transporte; zero código novo no kernel default.
- A imagem deixa de ser "read-only" por construção — a máscara é a única
  fonte de verdade; o build determinístico mantém a reprodutibilidade
  (novo sha registado na evidência).
- Continua NÃO-POSIX: um ficheiro writable, comprimento fixo, sem
  concorrência (o driver é o único escritor), sem sync/barrier além do
  status por pedido. Flush/write-back multi-setor e um servidor VFS
  separado permanecem D3+.
- Risco aceite: QEMU virtio-blk em TCG não emula latência/flush reais de
  hardware; a evidência é de corretude do caminho, não de durabilidade —
  runtime em hardware real continua host-gated, como no D1.

## Adenda 2026-10-20 (lane-02 r6): `byte_len` deixa de ser imutável — rewrite/truncate + rename-over

A regra 2 deste ADR ("o comprimento é imutável — escritas além de `len`
rejeitam") fica SUPERSEDED para os verbos de tabela, mantendo-se para os
writes por handle: `D3_VFS_WRITE` continua bounded pela `byte_len`
declarada (fail-closed `NoSpace`), mas a tabela ganhou dois caminhos de
resize, ambos através da MESMA disciplina candidate-persist-first do
ADR-0009 (o superblock candidato persiste via provider ANTES da tabela
em memória cometer — uma falha de device deixa os dois lados
intocados/consistentes):

1. **`D3_VFS_TRUNCATE` (0x50) — rewrite in-place.** O cliente estagia o
   conteúdo NOVO inteiro via `D3_VFS_WCHUNK` (bounded pelo stage de
   2048 B) e o commit carrega `name + len`; o transporte
   (`BlockVfsTransport::rewrite_entry`) redimensiona a `byte_len` para
   `len` e aterra o payload no offset 0 pelo span-writer da escrita.
   Ordem "shrink first": a `byte_len` nova persiste ANTES do payload —
   a janela de crash documentada é persist→último setor do payload, em
   que um ficheiro encolhido lê como a truncação do seu próprio conteúdo
   antigo e um ficheiro crescido lê como prefixo antigo + zeros (leituras
   stale bounded dos bytes do PRÓPRIO ficheiro, nunca de outra entrada,
   nunca comprimento rasgado). Um grow passa os gates do append
   (intersecção de extents + `total_sectors`) e zero-fills os setores
   novamente reclamados ANTES da tabela mover. `len` 0 é truncate-real.
   O shell (`write`, `echo >`, `cp -f`) usa este commit — o gap de
   "tail stale" do overwrite offset-0 fecha. Handles vivos re-resolvem
   `byte_len` por op (regra POSIX de visibilidade do truncate).

2. **`D3_VFS_RENAME` flag REPLACE (word6 bit0) — rename-over.** Com a
   flag, um destino que resolve é removido e a origem renomeada dentro
   do MESMO superblock candidato — UMA persistência, atómica à
   granularidade do setor do diretório, sem a janela delete+create. Um
   handle vivo SOBRE a vítima recusa `Busy` (o gate do delete); handles
   após a vítima re-indexam com a compactação.

**Limite honesto (inalterado):** o layout NÃO tem free-space map —
setores libertados por shrink/delete/rename-over ficam abandonados
dentro do high-water de alocação (a contabilidade do `df` reporta-os
honestamente); reclamá-los exigiria um allocator redesign fora do
escopo r6. A imagem continua flat (sem diretórios; `mkdir`/`rmdir`
recusam).
