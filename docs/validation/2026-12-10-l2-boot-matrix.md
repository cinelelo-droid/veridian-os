# L2 — Matriz de operações por namespace (2.1)

Ramo `orch3/lane2-vfs`, base `5eb7e7b75` (= `origin/integration-next` à
data; fast-forward já satisfeito, sem merge).
Tarefas: plano-v2 §3 L2, item 2.1. Evidência por célula abaixo.

**Estado honesto desta entrega:** nenhuma célula foi observada em boot
nesta sessão. O disco caiu de 27 GB para menos de 5 GB durante o setup
(6 worktrees irmãos × 4,9 GB; `kernel/logs` versionado = 4,8 GB cada),
pelo que builds e boots pararam conforme plano-v2 §0.6/§3.5 do plano v1.
Cada célula indica a fonte: **BOOTED(hist)** = log de boot anterior
guardado na árvore, com SHA próprio; **CÓDIGO** = derivado dos corpos
inspecionados em `5eb7e7b75` (ficheiro:linha). A repetição em boot no
SHA atual fica como bloqueio nomeado em "Bloqueios".

## Namespaces (o que cada prefixo realmente abre)

| Prefixo na shell | Serviço no registry | Suporte | Persistência |
|---|---|---|---|
| (nome nu), `blk:` | `vfs` (`vfs_server`) | D3_VFS sobre `BlockVfsTransport` VRD1FS via blk (`crates/vfs-server-core/src/lib.rs:97-100`; `shell/src/main.rs:1189-1196`) | Sim, leitura; imagem construída por `tools/build_d1_disk.py` |
| `tmp:` | `tmpfs` | D3_VFS sobre arena RAM (`tmpfs/src/main.rs:1-9`) | Não (64 KiB, 8 ficheiros × 8 KiB) |
| (sem porta na shell) | `blk` (driver virtio-blk) | Directo `D3_OP_STORE_RANGE`/`LOAD_RANGE` por setor | Sim, por setor, sem semântica de ficheiro |

A shell exige prefixo explícito nas verbos de escrita: nome nu é
recusado no cliente antes de qualquer porta
(`shell/src/main.rs:1763-1766` write, `:1905-1908` rm, `:2676-2679`
mkdir/echo via `u14_write_gate`). `blk:`/`vfs` e o caminho nu são o
mesmo doutor; a coluna D3/blk abaixo separa o nível transporte
(`crates/veridian-vfs-core/src/block_transport.rs`) do nível fio
D3_VFS servido à shell (`crates/vfs-server-core/src/lib.rs`).

## Matriz

Legenda: OK = sucede; RO = recusa tipada `read-only` (código 8,
`shared/src/d3_contract.rs:414`); NF = `not-found` (código 5).

| Op | `vfs` (nu / `blk:`) | `tmp:` (tmpfs) | Transporte D3/blk (sem shell) |
|---|---|---|---|
| `ls` | OK lista 4 entradas D1 — BOOTED(hist) `docs/l2-vfs-runtime-evidence.md:34-45` (@`3ccab05b9`) | OK lista entradas RAM (0 inicial) — BOOTED(hist) idem `:42-45`; CÓDIGO `fs_ls` `shell/src/main.rs:1295-1300` | `entry_count/entry_at` só enumera (`block_transport.rs:206-219`) |
| `cat` | OK transmite payload — BOOTED(hist) idem `:51-57`; CÓDIGO OPEN→READ `:222-294` (vfs-server-core) | OK após write — BOOTED(hist) idem `:59-70`, `:92-94`; inexistente → NF — BOOTED(hist) `:72-79` | READ por janelas de setor (`block_transport.rs:360-440`) |
| `write` | RO: CREATE recusado no fio antes do transporte — CÓDIGO `vfs-server-core/lib.rs:482-487`; BOOTED(hist) `kernel/logs/e2e-vfs-storage/track-u7-userland-tcg.log:3864-3867` (`write: err read-only`) | OK: CREATE trunca no lugar + WRITE ≤40 B/pedido — BOOTED(hist) `l2-vfs-runtime-evidence.md:89`; CÓDIGO `tmpfs/src/main.rs:27-35` | `send_write` write-in-place ADR-0008 existe p/ entrada com máscara (`block_transport.rs:450-476`), mas OPEN no fio usa sempre `OpenFlags::READ` (`vfs-server-core:231-235`) → inalcançável pela shell |
| `echo >>` | RO: abre/seek OK, WRITE recusado; em falta, CREATE recusado — CÓDIGO `shell/src/main.rs:4735-4793` + `vfs-server-core:484-487` | OK: open-or-create + SEEK_END + texto+\n — BOOTED(hist) `track-u7-...log:8528` (`echo … op=append appended 3 bytes to tmp:prog`); CÓDIGO `:4728-4734` | idem write-in-place |
| `mkdir` | RO em nome novo (STAT NF → CREATE RO); existente → `mkdir: exists` — CÓDIGO `shell/src/main.rs:2734-2753` | OK degradado: cria entrada plana de 0 bytes, **não é diretório** — CÓDIGO `:2633-2642`, `:2702-2705`; `/` → NF sintetizado no cliente `:2693-2700` | `send_mkdir` = `readonly_header` (`block_transport.rs:688-696`); nenhum dos dois suportes reporta `TYPE_DIR` |
| `rm` | RO: DELETE recusado — CÓDIGO `vfs-server-core:484-487` | OK liberta o slot; cat seguinte → NF — BOOTED(hist) `l2-vfs-runtime-evidence.md:93-95`; inexistente → NF `track-u7-...log:8889-8892` | `send_unlink` = `readonly_header` (`block_transport.rs:698-706`) |

Notas de fronteira (inspecionadas, não são células novas):

- Nomes > 32 B são recusados pelo cliente em todas as verbos
  (`VFS_NAME_CAP`, ex. `shell/src/main.rs:1714-1716`); interior-NUL no
  fio → `malformed` (`vfs-server-core:226-229`).
- `tmp:` limites: 9.º CREATE → `too-many-files`, overflow por ficheiro
  → `file-too-large` (`tmpfs/src/main.rs:33-35`); cursor > len →
  `malformed`, sem ficheiros esparsos (`:30-32`).
- Escrita direta ao doutor `blk` (sem `vfs_server`): o auto-teste do
  driver faz STORE_CHUNK+STORE_RANGE+LOAD e verifica
  (`crates/virtio-blk-driver/src/main.rs:1518-1558`). É a prova de que
  a perna de escrita por setor ao disco funciona; não há nela
  CREATE/DELETE de ficheiro.

## Comandos para repetir em boot (quando houver disco)

```bash
df -h /   # exigir >= 8 GB livres (plano-v2 s0.6)
export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-native CARGO_BUILD_JOBS=3
# Matriz guiada pela shell (sessão scriptada, slot QEMU 1 da lane 2):
RUN_ROOT=<dir-da-corrida> tools/with-qemu-slot.sh 1 \
  tools/check-boot-smoke.sh --disk <imagem>   # ls/ps/run bye 7: baseline
# Sequência manual a registar por célula: ls; ls tmp:; ls blk:;
# cat hello.txt; cat blk:hello.txt; write blk:ro.tmp X; write tmp:t1 AA;
# echo BB >> tmp:t1; echo CC >> blk:hello.txt; mkdir tmp:d; mkdir blk:d;
# cat tmp:t1; rm tmp:t1; rm blk:hello.txt; ls tmp:
```

`tools/with-qemu-slot.sh` ainda vive só em `orch3/lane9-ci` (não
integrado em `5eb7e7b75`); até lá usar `flock /tmp/veridian-qemu-1.lock`
(plano v1 §3.5). O smoke atual só injeta `ls`/`ps`/`run …`
(`tools/check-boot-smoke.sh:221-299`), pelo que as células
write/echo/mkdir/rm exigem sessão scriptada própria (item 2.5 com L9).

## Bloqueios

1. Disco: 2,3 GB → 0,7 GB durante o setup; regra <5 GB = parar tudo.
   Causa medida: cada worktree irmão carrega `kernel/logs` (4,8 GB de
   ficheiros versionados). O worktree desta lane usa sparse-checkout
   sem `kernel/logs` (132 MB) — só leitura de código afetada: logs.
2. P0 do plano-v2 §1: TCG local determinístico 0/4 no pin (banner sem
   prompt). Mesmo com disco, o gate de runtime aceite é TCG-CI no SHA
   publicado ou KVM-local quando a L9/L15 entregar — a matriz completa
   só se observa via sessão scriptada sob um desses dois regime.
3. Sem `gh` no host: resultado do CI fica "não verificado" salvo URL
   obtida por outro meio (ver commit desta lane).
