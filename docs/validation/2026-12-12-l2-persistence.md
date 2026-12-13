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

## Estágio 2/3 (parcial) — domínio `blkfs`, `disk:` na shell

Baseline: smoke default em `integration-next` fundido (`1101b2af54`+) = **PASS** (TCG-local, claimed, build completo ~25 min).

Nota de limite (arquitecto): o overwrite in-place (WRITE por cima sem crescer) NÃO é atómico — um crash a meio pode deixar setores parcialmente novos; só o append/commit da tabela é protegido pela ordem dados → superblock.

Implementado (BUILT, host TESTED; **não** BOOTED):
- `crates/blkfs-core`: + `truncate()` (semântica CREATE-sobre-existente do tmpfs). 17 testes host.
- `crates/blkfs-svc`: arms D3_VFS (HELLO/CLOSE, OPEN, CREATE, READ, READ_BULK, WRITE ≤40 B, CLOSE, LS, STAT, SEEK, DELETE; sem ATTR) sobre `BlkFs` via ganchos de setor; `mount_or_format()` (sem magic nos 2 cabeçalhos → formata; superblock corrompido → falha fechado). 5 testes host (formato→escrever→ler→“2.º boot”/remount→apagar, fd obsoleto, recusas tipadas, tecto por ficheiro, região corrompida).
- `blkfs/` (domínio): região LBA 8192..16383 da imagem de 8 MiB (imagem byte-idêntica), perna D3/blk com lease HELLO…CLOSE por setor, regista `blkfs`. ELF: 14 páginas PT_LOAD (spec stage_span 1460..1495).
- `init/src/loader.rs`: spec `blkfs.elf` (slots 990..998, stage 1460..1495), `manifest/userland.toml`, `tools/manifest.py`.
- `shell/src/main.rs` (só namespace): `resolve_ns` `disk:` → `blkfs`; `ls disk:`. Bare `ls` inalterado (smoke default intacto).

BLOQUEADO: o `blk` é single-requester (`busy` a HELLO de outro tid) e o `vfs_server` mantém o epoch para sempre desde o mount. Para o `blkfs` partilhar a perna blk, o `vfs_server` tem de passar a lease por acesso (HELLO…CLOSE à volta de `domain_read_range`/`domain_write_range` + CLOSE após o HELLO de arranque; ~40 linhas). A edição foi recusada pelo classificador de permissões desta sessão (toca no caminho de leitura do VRD1FS); precisa de autorização explícita do utilizador/arquitecto. Sem ela, `blkfs` não consegue aceder ao disco e o boot de 2 passagens não pode ser executado. Alternativa sem tocar no vfs: nenhuma sem alterar o contrato do `blk` (mais invasivo).

## Estágio 3 — validação em boot (pendente da fila do slot 3)

- Lease no vfs aplicado pelo arquitecto (`f252fef5ae`). ELF do `vfs_server` medido: 14 páginas PT_LOAD (+4 stack +1 DDENV = 19 de 43 slots): cabe com folga.
- `tools/check-boot-smoke.sh`: flags opcionais `--build-only` (constrói e prepara ESP/disco sem arrancar) e `--disk-probe write|read` (`echo DISKPERSIST-OK-7 > disk:f` + `cat disk:f`, ou só o `cat`). Caminho default inalterado.
- Build completo com `blkfs` OK (20 membros do initramfs) em `target/l2esp`. Execução em fila no slot 3 (atrás de L12/L1): `/tmp/claude-0/s/852490785863/scratchpad/run3.sh` (default → boot1 write → boot2 read, mesmo disco `target/l2disk.img`); estado em `.../scratchpad/r.status`. **Resultados ainda não obtidos nesta data.**

### Achado do 1.º boot (blkfs) e correção

Boot com o `blkfs` (smoke, TCG-local): `[#PF-EMERG] cr2=rsp=0x7ffffffebfc8` — **estouro de stack** (4 páginas) do domínio `blkfs` antes de qualquer `[BLKFS]`; thread parqueada (`USERFAULT ... parking thread`), shell e restantes domínios arrancaram (o smoke default chegou a injetar probes). Causa: buffers de ~3,5 KiB e tabelas de 64 entradas copiados por valor no mount/format. Correção (`blkfs-core`): `MAX_FILES_LIMIT` 64 → 16 (slot ≤ 2 setores, buffers ≤ 1 KiB); testes realinhados (17 + 5 passam). Boots de validação re-enfileirados no slot 3 com o ESP reconstruído (`run3.sh`).

### 2.º achado: contenção do lease (vfs x blkfs)

Com a stack corrigida o `blkfs` arrancou (`[BLKFS] alive`, `blk door resolved`) mas falhou `FAIL reason=mount` (linha proibida do smoke) enquanto o vfs fazia mount: o blk lapsa o cursor de pull em QUALQUER op != NEXT, logo o HELLO `busy` de um requester em polling destrói o pull em curso do outro (aprox. 35 `[D3] ERR op=0x30 reason=busy`). Correção no lado do blkfs: recuo de 256 yields entre sondagens de HELLO, 200 ciclos lease+op completos por setor. Se o vfs continuar a sondar sem recuo e isto não bastar, a alteração pedida ao `vfs_server` é: em `blk_lease_open`, após cada resposta != ACK, fazer `for _ in 0..256 { yield_now(); }` em vez de um único `yield_now()` (e subir o limite de tentativas para ~20000).

### 3.º achado e estado dos boots (slot 1)

- Com a correção do blk (`9c363fcfd4`) a contenção de lease desapareceu, mas o `blkfs` entrou em `[BLKFS] PANIC` no format: `raw_write` fatiava `data[base..base+0]` com `base=520 > 512` (último chunk, off=480 i=5). Corrigido (`if take > 0`). (O mesmo padrão existe em `vfs_server::domain_write_range`, não exercido hoje porque o vfs nunca escreve; aviso ao arquitecto.)
- Boot TCG-local com o ESP corrigido: `[BLKFS] alive` → `blk door resolved` → `formatted region` → `region lba=8192 sectors=8192 files=8 cap=523776` → `blkfs registered` → `serving door=97`; `[SHELL] prompt up`; probes: `ls` (vfs=4, tmpfs=0), `ps` com `pid 6 live blkfs`, `run bye 7` → `exited code=7`, `run nosuchprobe` → PASS. O smoke exigia o census exacto de `ps`: `blkfs` acrescentado a `PROBE_PS_ROWS` (nova linha viva por omissão).
- Classe: BOOTED (arranque, formato, registo e serviço do blkfs; smoke default ainda sem veredito `PASS` final no momento deste relatório). 2 boots de persistência: pendentes.

### 4.º achado: corrida de arranque vfs x blkfs

Smoke default com `blkfs`: **PASS** (rc=0, TCG-local, `ps` com `pid 6 live blkfs`). O boot 1 (disco novo, `--disk-probe write`) falhou com `[VFS] FAIL reason=blk-hello` (linha proibida): o `blkfs` a formatar segurava o lease enquanto o vfs, no HELLO de arranque, só tenta 16 vezes. Correção só no `blkfs`: antes de tocar no blk espera (sondagem lenta, limitada) que o `vfs` esteja registado (o vfs regista-se depois do seu mount). Sem alteração ao vfs_server.

## Evidência final (SHA 59cd1b45db, TCG-local, slot 1, `tools/check-boot-smoke.sh --skip-build`)

| Corrida | Resultado |
|---|---|
| smoke default (disco novo) | PASS (rc=0) — `ps` inclui `blkfs`; probes ls/ps/run OK |
| boot 1 `--disk-probe write` (disco novo) | PASS — `[BLKFS] formatted region`; `echo DISKPERSIST-OK-7 > disk:f`; `cat disk:f` devolve `DISKPERSIST-OK-7` (`approx-bytes=17`) |
| boot 2 `--disk-probe read` (MESMO disco, só `cat`) | PASS — `[BLKFS] mounted region` (não formatou); `cat disk:f` devolve `DISKPERSIST-OK-7` |

Logs em `docs/validation/l2-persistence-logs/`. Classe: **BOOTED** (persistência entre 2 boots por sessão scriptada). INTERACTIVELY VALIDATED: não (input por script). Limites: sem `rm disk:f`/`ls disk:` vazio testado em boot; overwrite in-place não atómico; vfs tem o mesmo padrão de fatia vazia em `domain_write_range` (não exercido).
