# Shell: `help` e mensagens de erro coerentes (L1 1.5, orch4-help)

Sem comandos novos. Alteracoes em `shell/src/main.rs` (`cmd_help`, `cmd_run`, `cmd_kill`, `cmd_status`, dispatch).

| Caso | Antes | Depois |
|---|---|---|
| `run` sem args | `run <name> [args...] - spawn user-<name>.elf through the pm door` | `usage: run [--bare] <name> [args...]` |
| `run --bare` sem nome | `run --bare <name> - spawn with no argv/envp ...` | `usage: run --bare <name>` |
| `kill` / `status` sem pid | `kill <pid> - pm door: ...` | `usage: kill <pid>` / `usage: status <pid>` |
| `ps x`, `mounts x`, `pwd x`, `hello x`, `help x`, `quit x` | argumento ignorado (`quit x` saia) | `usage: <cmd>` |
| desconhecido | `unknown command: <nome> - try help` | inalterado (ja uniforme; pinado por r_u18 e run-u27) |
| `help` | faltavam `hello`, `mounts`, `tool*`, aliases `?`, `ed`, `exit`, `run --bare` | linhas de uso adicionadas; linha `commands:` (HELP_TEXT) intacta (pinada por r_u13..r_u40) |

Forma unica: `usage: <cmd> ...` para argumentos errados; `<cmd>: <razao>` para recusas tipadas (ja existente). Marcadores do smoke (`run nosuchprobe: no-such-program`, `wait pid=... exited code=7`, `line too long`, cabecalhos `ls`) nao foram tocados.

Evidencia: `tools/check-boot-smoke.sh` PASS x2 (+1 corrida `--keep` com injecao de `help`, `run`, `kill`, `status`, `ps x`, `hello x`, `frobnicate`): saidas `usage: run [--bare] <name> [args...]`, `usage: kill <pid>`, `usage: status <pid>`, `usage: ps`, `usage: hello`, `unknown command: frobnicate - try help`.
Nota: nao foram tocadas as linhas de mapeamento de erros de `disk:` (outra lane).
