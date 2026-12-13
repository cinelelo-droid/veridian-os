# L3 3.4 — Matar serviços de sistema a partir da shell (2026-12-13)

Pergunta do plano: ao matar `tmpfs` e depois `vfs_server` com `kill`, o
registry e o pm recuperam ou falham de forma limpa, e a shell continua
utilizável?

## Resultado

O pm **recusa por desenho** matar serviços de sistema. `op_kill`
(`pm/src/spawn_door.rs`) só actua em linhas da tabela de processos com
`spawned == true` (programas lançados pela porta de spawn); os serviços
arrancados pelo init/roottask não são "spawned" e recebem
`SPAWN_ERR_NOT_SPAWNED`, que a shell mostra como `kill <pid>: not-spawned`.
Nenhuma verificação de capacidades foi tocada e **não foi encontrado
defeito**: não há correcção de código. Como o serviço nunca morre, o
cenário "registry/pm recuperam após a morte do tmpfs/vfs_server" não é
alcançável a partir da shell; fica por validar por outra via (p.ex. falha
injectada no kernel), fora do âmbito desta tarefa.

## Tabela de comportamento (boot TCG, `--svc-kill-probe`)

| Serviço (pid) | `kill` | Shell depois | Evidência (log `svckill-1.log`) |
|---|---|---|---|
| `tmpfs` (5) | recusa tipada `kill 5: not-spawned` | prompt volta; `ls`, `ls tmp:`, `ps` (tmpfs e vfs_server ainda `live`), `run bye 7` → `wait pid=10 exited code=7` | linhas 1091–1096 (kill), 1209–1211 (ps), 1263 (run bye) |
| `vfs_server` (3) | recusa tipada `kill 3: not-spawned` | idem; `run bye 7` → `wait pid=11 exited code=7` | linhas 1332–1341 (kill), 1454–1456 (ps), 1509 (run bye) |

## Sonda

`tools/check-boot-smoke.sh --svc-kill-probe` (opt-in, modelada na
`--lifecycle-probe`): lê o pid de cada serviço no `ps`, faz `kill <pid>`,
exige um veredicto tipado (`killed pid=N` ou `kill N: <tag>`; ambos
aceites) e exige que `ls`, `ls tmp:`, `ps` e `run bye 7` devolvam o prompt
(e `exited code=7`). Um bloqueio falha com
`svc_kill_probe_fail=<perna>-wedged`. O veredicto fica no sidecar como
`svc_kill_<serviço>=...`. Se um dia o pm passar a permitir a morte, a
sonda passa a exercitar exactamente o caso de bloqueio da shell.

## Gates

Smoke por omissão 2x PASS, `--lifecycle-probe` PASS, `--svc-kill-probe` 2x PASS (logs em `/home/user/runs/svckill-*.log`). Sem alterações a `kernel/`: r01a-host 1497 falhas (base 1480; as 23 novas são `abi_freeze_gate_*`/`corr_window_scope`/`table_grant_declarations`, de proveniência da história do ramo, não desta alteração); `check-abi-freeze.sh` FAIL já presente na base (5 commits antigos com drift não coberto).
