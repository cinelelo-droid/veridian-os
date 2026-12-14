# Soak do ciclo de vida de processos (plano v2, L3 3.2; ALPHA-ACCEPTANCE linha 8)

Data: 2026-12-14. Ramo `lane/soak`. TCG, 4 vCPU, um único boot por execução.

## Contadores usados

Todos só de leitura, impressos no log série pela feature opt-in `soak-counters` do kernel
(sem novas syscalls, ABI congelada intacta; o hook vive no wrapper `dispatch`, não nos
corpos `SYS_*`). A linha `[SOAK]` é emitida após um `SYS_CNODE_REVOKE` quando algum valor
mudou desde a última linha:

- `pmm_free`: frames livres do PMM (`PMM.free_frames()`).
- `cnodes/untypeds/endpoints/notifs/tcbs/frames/vms/vcpus/gmems`: ocupação dos registos
  tipados (`cap::space::registry_counts()`); `tcbs` = TCBs vivos, `cnodes`/`frames` =
  objetos de capabilities vivos.
- `[SOAKUT]`: watermark de carving de cada Untyped (`idx:watermark/tamanho`).
- Tabela de processos do pm: contagem de linhas `live` e total da saída de `ps`, mais o
  rodapé de budget (`spawn bands used`, bandas livres).

## Sonda

`tools/check-boot-smoke.sh --soak-probe [N]` (omissão N=50; opt-in, o smoke por omissão
não muda; acrescenta `soak-counters,uart-claim-mirror` às features do kernel). Fluxo:
1 ciclo de aquecimento de cada tipo, snapshot, N x `run bye 7` (espera `exited code=7`),
N x `run hello` + `kill <pid>` (espera `killed pid=`), snapshot, comparação.
Tolerâncias: PMM `SOAK_PMM_TOL` (0), registos 0, linhas `live` do pm 0 (total <= 20 =
`PROC_TABLE_MAX`, a tabela recicla a linha morta mais antiga), bandas 0, watermark do
Untyped `SOAK_UT_BYTES_PER_SPAWN` (0 = estrito). `run X: spawn-failed` é tratado como
veredicto tipado de esgotamento, não como wedge.

## Resultados

| Execução | Veredicto |
|---|---|
| `--soak-probe 50` (estrito) | FALHA tipada no ciclo kill 6 (spawn n.º 57): `[CAP] retype_into_slot: untyped failure ... free=0`, `run hello: spawn-failed`; shell continua usável |
| `--soak-probe 20` com `SOAK_UT_BYTES_PER_SPAWN=49152`, 2x | PASS ambas, ~64 s de soak cada |

Antes/depois (N=20, 40 spawns, 2 execuções idênticas, exceto `pmm_free` absoluto 2320 vs
2321 entre boots, igual antes/depois dentro de cada boot):

| Contador | Antes | Depois | Delta |
|---|---|---|---|
| pmm_free | 2321 | 2321 | 0 |
| cnodes / untypeds / endpoints / notifs | 14 / 20 / 23 / 24 | iguais | 0 |
| tcbs / frames (objetos) | 32 / 421 | iguais | 0 |
| vms / vcpus / gmems | 0 / 0 / 0 | iguais | 0 |
| pm linhas `live` | 8 | 8 | 0 (total 11 -> 20, saturado em 20) |
| pm bandas usadas | 0/4 | 0/4 | 0 |
| Untyped 0 watermark | 1708032 | 3428352 | +1720320 B (43008 B/spawn) |

## Fuga encontrada (não corrigida)

O Untyped 0 (4 MiB, fonte do spawn: pilha scratch + frames da imagem) é um alocador bump
sem rebobinagem em produção (`kernel/src/cap/untyped.rs`: "no production path rewinds a
watermark"). Cada spawn, quer termine por exit quer por kill, consome 43008 B (10-11 frames
de 4 KiB) que não voltam. Com ~1,7 MiB já usados no boot, a capacidade restante é ~55
spawns; o 57.º `run` falha com `spawn-failed` (tipado, sem wedge). Os frames do PMM, os
registos tipados, as linhas do pm e as bandas não fogem. Corrigir exige reciclagem de
Untyped (free-list ou rewind quando não há filhos vivos) em `cap/`, mudança de desenho e
não pequena; fica como lacuna aberta da linha 8: "estável em N<=~25 ciclos por tipo; ~55
spawns por boot".

Repetir: `SOAK_UT_BYTES_PER_SPAWN=49152 tools/check-boot-smoke.sh --soak-probe 20 --keep`.
Sem a variável, a sonda é estrita e falha enquanto a fuga existir.
