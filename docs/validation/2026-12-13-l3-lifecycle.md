# L3 — ciclo de vida de processos em boot (3.1, 3.2, 3.3, 3.6)

Ramo `orch3/lane3-proc`. Aceleração TCG local (sem KVM), slot 3, QEMU 256 MiB.
Classe de evidência: **BOOTED** (3.1, 3.2 parcial, 3.3). Não é INTERACTIVELY VALIDATED
(sessão por script via pipe série).

## 3.1 Ciclo base (SHA e7fc55b4d4, run lifecycle-20261213-003816)
`run hello` -> `spawned hello pid=8 state=live` / `wait pid=8 running`;
`run bye 7` -> `spawned bye pid=9` / `wait pid=9 exited code=7`;
`ps` -> `pid 8 live hello`, `spawn bands used=1/4`;
`kill 8` -> `killed pid=8`; `ps` -> `pid 8 kill hello`, `bands used=0/4`;
relançamento `run bye 7` -> pid=10 `exited code=7`. Veredicto PASS.

## Defeito encontrado (confirmado em boot antes da correção)
A tabela de processos do pm (`pm/src/proc_table.rs`, `PROC_TABLE_MAX=20`) era append-only:
7 linhas de base + 13 spawns esgotavam-na, mesmo com todas as bands livres. No 14.º spawn:
`[SPAWN] run rolled back: proc-table full` e `run bye: err` (run lifecycle-20261213-004019,
falha no ciclo 11 depois de hello, bye e relançamento).

## Correção (634a10919d)
`ProcTable::record()` recicla a linha mais antiga que seja de spawn do pool (`spawned`) e
não esteja live (exited/killed/faulted) quando a tabela enche. Linhas seed e live nunca são
recicladas; as linhas mortas mais recentes (cujo código um `wait` pode ainda ler) sobrevivem
às mais antigas; ordem e pids monótonos preservados. Teste unitário host
`recycle_tests::full_table_recycles_oldest_dead_pool_row_only` passa. O shell nomeia agora a
recusa (`proc-table-full`, uma linha em `shell/src/main.rs`).

## 3.2/3.3 Ciclos e esgotamento (run lifecycle-20261213-010544, SHA bcaf66012b)
Sidecar completo: ver bloco abaixo.

| Fase | Resultado | `ps` linhas | `spawn bands used` |
|---|---|---|---|
| base (após hello/bye/relançamento) | - | 10 | 0/4 |
| 20 x `run bye 0` (`wait ... exited code=0`) | 20/20 OK | 20 | 0/4 |
| 20 x `run hello` + `kill <pid>` (`killed pid=N`) | 20/20 OK | 20 | 0/4 |
| esgotamento: `run hello` até recusa | 4 live (pids 51-54), 5.º: `run hello: pool-exhausted` + `[SHELL] leg run-pool-exhausted: PASS`; `bands used=4/4` | 20 | 4/4 |
| kill do pid 51 + `run hello` | spawn OK (pid 55) | - | - |
| kill dos restantes | OK | 20 | 0/4 |

Os pids chegaram a 55 numa tabela de 20 linhas: a reciclagem funciona. Contadores medidos:
só o rodapé de bands do `ps` (volta ao basal 0/4 após cada fase) e o número de linhas.
**Não medidos**: frames, CDT, registos de cap, threads vivas — sem superfície userland
(ver 2026-12-10-l3-counters.md); fuga de frames/caps NÃO fica excluída por esta evidência.

Nota de harness: no primeiro run completo (lifecycle-20261213-004400) o ciclo de kill 16
falhou porque a linha `spawned hello pid=46` foi partida por saída intercalada do registry
(`spawned h[registry]...ello pid=46`); não foi defeito do OS. O script passou a obter o pid da
linha atómica `wait pid=N` (commit seguinte a a6196f2e73).

## 3.6 Smoke
`tools/check-boot-smoke.sh --lifecycle-probe` (opcional, desligado por omissão):
hello live -> ps -> kill -> ps (kill) -> relançamento bye 7. As provas de input-edit (L1) não
são injectadas nem exigidas neste modo (como em `--disk-probe`).

Resultados (SHA c9756a15e7 = merge de integration-next com a janela de staging da shell, TCG-local):
- smoke por defeito: PASS (`markers-complete`, mode=claimed).
- smoke com `--lifecycle-probe`: PASS (`lifecycle-probe PASS: hello pid=10 live, killed, relaunch bye pid=11 exited 7`; `markers-complete`).

## Sidecar do run 3.2/3.3
```
TIMESTAMP: 2026-12-13T01:05:44Z
BRANCH: orch3/lane3-proc
SHA: bcaf66012b927839fe6186261ad4921152023480
TREE: clean
FLAGS: accel=tcg timeout=900s step_timeout=120s memory=256M build=1 esp=/home/user/l3-runs/lifecycle-20261213-010544/esp disk=/home/user/l3-runs/lifecycle-20261213-010544/d1.img cargo_target=/home/user/tgt-arch
QEMU_PID: 20512
hello_pid=8
bye_pid=9
spawn bands used=1/4 stage=29-slots region=3760..3888
spawn bands used=0/4 stage=29-slots region=3760..3888
relaunch_pid=10
ps_base rows=10 spawn bands used=0/4 stage=29-slots region=3760..3888
exit_cycles_ok=20
ps_after-exit-cycles rows=20 spawn bands used=0/4 stage=29-slots region=3760..3888
kill_cycles_ok=20
ps_after-kill-cycles rows=20 spawn bands used=0/4 stage=29-slots region=3760..3888
exhaust_spawned=4 exhaust_refusal=pool-exhausted pids=51 52 53 54
ps_exhausted rows=20 spawn bands used=4/4 stage=29-slots region=3760..3888
exhaust_recovered_pid=55
ps_after-exhaust rows=20 spawn bands used=0/4 stage=29-slots region=3760..3888
verdict=PASS accel=tcg hello=8 bye=9 relaunch=10
```
