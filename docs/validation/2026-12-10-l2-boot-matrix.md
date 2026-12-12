# L2 — Matriz de operações por namespace (2.1)

Ramo `orch3/lane2-vfs`. Código idêntico a `5eb7e7b75` nos caminhos
citados (merges desde então só trouxeram docs; `git diff --stat
5eb7e7b75 HEAD -- crates shell tmpfs vfs_server shared` vazio).
Tarefa: plano-v2 §3 L2 item 2.1. **Aceitação cumprida em boot fresco.**

## Evidência fresca (@ `6020ea7d0`, TCG-local, classe BOOTED)

- Gate: `tools/check-boot-smoke.sh --timeout 300 --keep` via slot QEMU 1
  (`RUN_ROOT=/tmp/l2-21-runs`, `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-native`,
  `CARGO_BUILD_JOBS=3`): **PASS** (mode=claimed), run
  `/tmp/l2-21-runs/boot-smoke-20261210-104244` (serial 52173 B,
  sha256 `27cf3093…`, `VERDICT: PASS` no sidecar). O P0 **não disparou
  nesta corrida** (1/1; contra 0/4 no pin pelo dashboard do passo 0 —
  intermitência dependente do host, não prova de correção).
- Sessão guiada sobre o ESP `--keep` dessa corrida (cópia de `d1.img`):
  18 comandos, todos terminados com prompt `veridian>`; transcrição
  `/tmp/l2-21-runs/matrix-1/matrix-transcript.log` (63959 B, sha256
  `039b747e…`). Driver da sessão `/tmp/l2_matrix.py` (sonda local,
  fora da árvore); QEMU com o layout exato do smoke (sidecar da run).
  Slot: `tools/with-qemu-slot.sh` ainda vive só em `orch3/lane9-ci`
  (blob `46cb5c2`); usado extrato em `/tmp/with-qemu-slot-l2.sh` —
  é `flock /tmp/veridian-qemu-1.lock` (plano v1 §3.5), sem tocar em
  ficheiro da L9.

## Namespaces (o que cada prefixo realmente abre)

| Prefixo na shell | Serviço no registry | Suporte | Persistência |
|---|---|---|---|
| (nome nu), `blk:` | `vfs` (`vfs_server`) | D3_VFS sobre `BlockVfsTransport` VRD1FS via blk (`crates/vfs-server-core/src/lib.rs:97-100`; `shell/src/main.rs:1189-1196`) | Sim, leitura; imagem construída por `tools/build_d1_disk.py` |
| `tmp:` | `tmpfs` | D3_VFS sobre arena RAM (`tmpfs/src/main.rs:1-9`) | Não (64 KiB, 8 ficheiros × 8 KiB) |
| (sem porta na shell) | `blk` (driver virtio-blk) | Directo `D3_OP_STORE_RANGE`/`LOAD_RANGE` por setor | Sim, por setor, sem semântica de ficheiro |

A shell exige prefixo explícito nos verbos de escrita: nome nu é
recusado no cliente antes de qualquer porta
(`shell/src/main.rs:1763-1766` write, `:1905-1908` rm, `:2676-2679`
mkdir/echo via `u14_write_gate` — re-inspecionado nesta ronda).
`blk:`/`vfs` e o caminho nu são o mesmo provider; a coluna D3/blk
separa o nível transporte (`crates/veridian-vfs-core/src/block_transport.rs`)
do nível fio D3_VFS servido à shell (`crates/vfs-server-core/src/lib.rs`).

## Matriz — resultado observado em boot (@ `6020ea7d0`, TCG-local)

Legenda: OK = sucede; RO = recusa tipada `read-only` (código 8,
`shared/src/d3_contract.rs:414`); NF = `not-found` (código 5).
Transporte = nível sem porta na shell (código inspecionado).

| Op | `vfs` (nu / `blk:`) | `tmp:` (tmpfs) | Transporte D3/blk (sem shell) |
|---|---|---|---|
| `ls` | OK: 4 entradas D1 (`hello.txt` 49 B, `about.txt` 57 B, `multisector.bin` 768 B, `scratch.bin` 513 B, todos `type=1`); `ls blk:` idêntico | OK: 0 entradas no arranque; após `mkdir tmp:d` lista `d` 0 B `type=1` | `entry_count/entry_at` só enumera (`block_transport.rs:206-219`) |
| `cat` | OK: payload `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk`, `approx-bytes=49` (nu e `blk:hello.txt`) | OK após write (5 B pós-append); inexistente → `cat: err not-found` (código 5) | READ por janelas de setor (`block_transport.rs:360-440`) |
| `write` | RO: `[D3] ERR op=0x47 reason=read-only`, `write: err read-only` código 8 — CREATE recusado no fio (`vfs-server-core/lib.rs:484-487`, re-inspecionado) | OK: `wrote 2 bytes to tmp:t1` (CREATE trunca + WRITE ≤40 B/pedido, `tmpfs/src/main.rs:27-35`) | `send_write` write-in-place ADR-0008 existe p/ entrada com máscara (`block_transport.rs:450-476`), mas OPEN no fio usa sempre `OpenFlags::READ` (`vfs-server-core:231-235`) → inalcançável pela shell |
| `echo >>` | RO: abre/seek OK, WRITE recusado (`echo: err read-only`, op 0x48); em falta, CREATE recusado — `shell/src/main.rs:4735-4793` | OK: `appended 3 bytes to tmp:t1` (open-or-create + SEEK_END) | idem write-in-place |
| `mkdir` | RO em nome novo (STAT NF → CREATE RO: `mkdir err code=8`); existente → `mkdir: exists` (`shell/src/main.rs:2734-2753`) | OK degradado: `mkdir: made` — entrada plana de 0 bytes, **não é diretório** (aparece `type=1` no `ls`); `/` → NF sintetizado no cliente `:2693-2700` | `send_mkdir` = `readonly_header` (`block_transport.rs:688-696`, re-inspecionado); nenhum dos dois suportes reporta `TYPE_DIR` |
| `rm` | RO: `[D3] ERR op=0x49 reason=read-only`, `rm: err read-only` código 8 — DELETE recusado no fio | OK: `deleted tmp:t1`; `cat tmp:t1` seguinte → `not-found` (código 5) | `send_unlink` = `readonly_header` (`block_transport.rs:698-706`, re-inspecionado) |

Notas de fronteira (inspecionadas, não são células novas):

- Nomes > 32 B são recusados pelo cliente em todas as verbos
  (`VFS_NAME_CAP`, ex. `shell/src/main.rs:1714-1716`); interior-NUL no
  fio → `malformed` (`vfs-server-core:226-229`).
- `tmp:` limites: 9.º CREATE → `too-many-files`, overflow por ficheiro
  → `file-too-large` (`tmpfs/src/main.rs:33-35`); cursor > len →
  `malformed`, sem ficheiros esparsos (`:30-32`).
- Escrita direta ao provider `blk` (sem `vfs_server`): o auto-teste do
  driver faz STORE_CHUNK+STORE_RANGE+LOAD e verifica
  (`crates/virtio-blk-driver/src/main.rs:1518-1558`). É a prova de que
  a perna de escrita por setor ao disco funciona; não há nela
  CREATE/DELETE de ficheiro. (Coluna transporte: **CÓDIGO**, não
  observada nesta sessão.)
- Persistência entre boots **não foi exercitada nesta sessão** para
  nenhuma célula: sessão única. `tmp:` é RAM por construção
  (CÓDIGO); `vfs` sobrevive por ser imagem, mas toda a escrita foi
  recusada RO — nada novo para persistir. O cenário de 2 boots é o
  item 2.5 (com L9), após 2.3.

## Como repetir

```bash
df -h /   # exigir >= 8 GB livres (plano-v2 s0.6)
export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-native CARGO_BUILD_JOBS=3
RUN_ROOT=/tmp/l2-21-runs /tmp/with-qemu-slot-l2.sh 1 \
  tools/check-boot-smoke.sh --timeout 300 --keep
# sessão guiada: driver /tmp/l2_matrix.py sobre o ESP --keep da run
# (comandos: ls; ls tmp:; ls blk:; cat hello.txt; cat blk:hello.txt;
#  cat tmp:nosuch; write blk:ro.tmp X; write tmp:t1 AA;
#  echo BB >> tmp:t1; echo CC >> blk:hello.txt; mkdir tmp:d;
#  mkdir blk:d; cat tmp:t1; rm tmp:t1; rm blk:hello.txt; cat tmp:t1;
#  ls tmp:; ls)
```

O smoke só injeta `ls`/`ps`/`run bye 7`/`run nosuchprobe`
(`tools/check-boot-smoke.sh:221-287`), pelo que as células
write/echo/mkdir/rm exigem a sessão guiada acima (a integração no
smoke é o item 2.5/9.4, com a L9).

## Bloqueios

Nenhum para o item 2.1 nesta ronda. Residuais nomeados:

1. P0 (L6): não disparou nesta corrida TCG-local (1/1 PASS), mas foi
   determinístico 0/4 no pin e reproduz em KVM (L15) — tratar como
   intermitente de host, não como corrigido. Se voltar a disparar,
   a assinatura `banner-no-prompt+busy-streak` não bloqueia (plano-v2 §2).
2. Disco: 24 GB livres no início da corrida, 11 GB no fim (lanes
   irmãs a construir). Acima dos limiares; builds parariam abaixo de
   8 GB. Nenhum build depois da sessão guiada.
3. Sem `gh` no host: CI do SHA publicado fica **não verificado**
   localmente (ver `evidence` da entrega); gate aceite é o TCG-local
   acima, rotulado como tal.
4. `tools/with-qemu-slot.sh` por integrar (L9, batch0 pendente no
   dashboard): usado extrato do blob do ramo `orch3/lane9-ci` em
   `/tmp`; quando integrar, o comando passa a ser o da árvore.
