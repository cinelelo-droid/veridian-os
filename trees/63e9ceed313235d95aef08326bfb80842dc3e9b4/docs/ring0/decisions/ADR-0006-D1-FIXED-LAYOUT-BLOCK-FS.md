# ADR-0006: D1 fixed-layout block filesystem

- **Data:** 2026-09-05
- **Estado:** aceite para Phase 7.5 D1; não é um ABI on-disk geral
- **Âmbito:** `tools/build_d1_disk.py`, `crates/veridian-vfs-core/src/block_transport.rs`, `crates/virtio-blk-driver/src/main.rs`, `kernel/docs/phase7/D1-FIXED-LAYOUT-FS.md`

## Contexto

O objectivo da fase D1 era provar, de ponta a ponta, que um processo Ring 3 lê
bytes de um ficheiro armazenado num disco raw QEMU `virtio-blk`. Para minimizar
o TCB e evitar implementar um filesystem POSIX completo, escolheu-se um
formato read-only de layout fixo, gerado deterministicamente, que o
`veridian-vfs-core` monta através de um `VfsTransport` genérico.

## Decisão

1. **Formato minimal read-only.** A imagem tem 8 MiB, sector lógico de 512
   bytes, LBA 0 com superblock+directório, LBAs seguintes com conteúdos.
2. **Magic e metadados.** Offset 0: `VRD1FS\0\0` (8 bytes). Offset 8:
   contagem de entradas (máximo 6). Cada entrada ocupa 80 bytes: nome ASCII
   NUL-terminado (64 bytes), LBA inicial (8 bytes), comprimento exacto em bytes
   (8 bytes), tudo little-endian.
3. **Geração determinística.** `tools/build_d1_disk.py` produz a imagem com
   `hello.txt`, `about.txt` e `multisector.bin`. O SHA-256 da imagem é
   `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`.
4. **Transporte VFS no_std.** `BlockVfsTransport` aceita um sector reader
   fornecido pelo driver (`F: FnMut(u64, &mut [u8; 512]) -> VfsResult<()>`),
   valida a imagem, impõe handles limitados (16) e devolve erros tipados
   (`ReadOnly`, `Unsupported`) para operações de mutação.
5. **Não-POSIX.** O formato não suporta subdirectórios, links, permissões,
   escrita ou truncamento. Serve apenas como prova de leitura real do bloco.
6. **Não é ABI congelado.** O magic e layout são internos ao D1. Futuras fases
   podem substituir o formato sem manter compatibilidade; o `VfsTransport`
   abstrai a fonte de blocos.

## Consequências

- A prova D1 não depende de um segundo processo servidor VFS; o transporte é
  in-process no driver.
- O driver `virtio-blk` continua a usar a janela DMA fixa `G3_DMA_VADDR_BASE`
  (`.g3_dma` NOLOAD em `agent.ld`) e permissões reais R|W.
- `hello.txt` tem conteúdo exacto
  `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk`, verificado byte a byte
  no boot TCG.
- O formato é documentado em `kernel/docs/phase7/D1-FIXED-LAYOUT-FS.md`.

## Questões abertas

- O D2/D+ pode introduzir um servidor VFS separado por IPC; este formato
  permanece como opção in-process.
- Um filesystem real (por exemplo ext2 read-only) é fora do âmbito do D1 e
  exigiria ADR próprio.
