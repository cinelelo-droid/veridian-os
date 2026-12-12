# L2 2.3 — persistência `disk:` (estágio 1: núcleo + testes host)

Ramo `orch3/lane2-vfs`, base `integration-next` @ `1101b2af54`. Desenho: `docs/2026-12-10-l2-persistent-namespace.md` (opção A aprovada).

## Entregue (estágio 1)

Crate `crates/blkfs-core` (`no_std`, sem alocação, sem dependências), registado no workspace, em `tools/check-all.sh` e na matriz de `host.yml`.

- Formato D2: dois slots de tabela (cabeçalho 40 B + 48 B/entrada, CRC32, geração) + extensões de dados fixas por ficheiro (`file_sectors`), 1–64 ficheiros, nomes ≤32 B.
- Commit sempre no slot inativo com geração+1: um commit interrompido deixa CRC inválido e o mount usa o slot anterior (também cobre tabelas de vários setores).
- Ordem: WRITE que cresce = dados → tabela; WRITE por cima = só dados; CREATE/DELETE = só tabela; DELETE não apaga dados; geração por slot incrementa no reuso (anti-alias).
- Mount valida magic, versão, CRC, geometria recomputada, entradas (limites, nomes, duplicados, livres a zeros) e falha fechado (`NotFormatted` / `Corrupt(motivo)`).
- Erros tipados: `NoSpace`, `TooManyFiles`, `NameTooLong`, `NameInvalid`, `NotFound`, `Exists`, `BadOffset` (sem esparsos), `Io`, `NotFormatted`, `Corrupt`, `BadGeometry`.
- Trait `BlockDev` (setores de 512 B, LBA relativo à região) = ponto de ligação ao domínio / perna D3-blk.

## Testes (host)

`cd /tmp && CARGO_TARGET_DIR=/home/user/tgt-l2 cargo test --manifest-path <wt>/crates/blkfs-core/Cargo.toml` → **16 passed, 0 failed**
(correr fora do cwd do repositório: o `.cargo/config.toml` injeta args de link do kernel, como faz `check-all.sh`).

Cobertura: round-trip (pequeno, multi-setor, offset não alinhado), append/overwrite, remount, delete + reuso de slot, erros tipados, disco cheio (estado persistido intacto), ordem de escrita observada por mock (dados antes da tabela; overwrite sem tabela; create/delete só tabela), crash entre dados e commit (estado anterior), crash em cada posição de escrita k=0..11 (nunca estado intermédio), commit rasgado → slot anterior, superblock corrompido recusado (ambos os slots), um slot corrompido → o outro, corrupção semântica com CRC válido recusada, não formatado/geometria inválida, geração monotónica, erro de I/O tipado.

## Build

`cargo build --manifest-path crates/blkfs-core/Cargo.toml --target x86_64-unknown-none --release` → OK.

## Classe de evidência

TESTED (host) + BUILT (x86_64-unknown-none). **Não** BOOTED / INTERACTIVELY VALIDATED: nada corre em boot.

## Por fazer

1. Domínio `blkfs` (L2): loop D3_VFS com os mesmos arms do tmpfs sobre `BlockDev` = perna blk (STORE_RANGE/LOAD) numa região reservada da imagem; registo no registry. Altera runtime → só com tcg-smoke verde (R-gate) e boot da imagem com a região.
2. Costura `disk:` na shell (`resolve_ns`, `u14_write_gate`, etiqueta de `ls`) — pedido à L1.
3. Cenário de 2 boots (write → desligar → arrancar → cat; rm; ls vazio) — com L9 (item 2.5).
4. Limites a decidir: escrita D3 ≤40 B por pedido (o domínio faz write por pedido; cada WRITE que cresce custa 1 commit = `slot_sectors` escritas; aceitável, otimizável com cache de commit só se a ordem for preservada).
