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
