# Ensaio automático da sessão interativa (critério Native Alpha 2) — 2026-12-14

**Âmbito.** Ensaio, não validação: um driver `pty` correu `tools/interactive-session.sh --no-slot` (QEMU TCG, mesma imagem e mesmo anexo
de série que o Leo vai usar) e escreveu à mão, como um utilizador novo, ~90 comandos ao longo de 3 arranques. O critério 2 continua
**por validar** até um humano fazer a sessão (`docs/INTERACTIVE-SESSION.md`). Nenhum P0 (crash/bloqueio) nem P1 (resultado errado) encontrado.

## Destaques da transcrição (antes da correção)
```
veridian> help edit            -> usage: help
veridian> cd tmp:              -> unknown command: cd - try help
veridian> ls /                 -> ls: err malformed
veridian> cat hello.txt        -> VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
veridian> write tmp:a hello world / append tmp:a second line / cat tmp:a
hello worldsecond line[SHELL] cat bulk_reads=1 chunked_equiv=1      <- sem newline; marcador colado
veridian> head -n 1 tmp:e      -> [SHELL] head name=e n=1one        <- marcador colado aos dados
 lines=1 more=0
veridian> mounts
  blk   [registry] Received IPC! op=OP_LOOKUP                       <- ruído do serviço no meio da linha
registered (virtio-blk, D3 provider)
veridian> echo y > disk:f ; cat disk:f ; ls disk:    -> y ; disk:\n  f   2 bytes
veridian> run bye 7            -> ... wait pid=9 exited code=7      (com "[BYE] exit code=spawned bye pid=9 state=live\n7" misturado)
veridian> run hello            -> wait pid=10 running               (hello fica `live`, ocupa uma vaga)
veridian> run hello + Ctrl-C imediato -> ^C / killed pid=17
veridian> kill 10 / kill 10    -> killed pid=10 / kill 10: already-exited
veridian> edit tmp:e ... zzz   -> ?                                 (sem lista de comandos)
veridian> quit                 -> shell: console epoch released, parking (not a shutdown)   (e fica mudo)
Setas ←/Home/End/Delete/Backspace corretas; Tab ignorado; ↑ ignorado; ^C no prompt -> ^C + novo prompt;
linha de 200 caracteres -> "line too long" e o prompt volta; type-ahead de 3 comandos sem perdas.
```
## Depois das correções (mesma sessão, sem ruído)
```
veridian> head -n 1 tmp:e   -> one
veridian> mounts            -> blk   registered (virtio-blk, D3 provider) / vfs ... / tmpfs ...
veridian> write tmp:w hi    -> wrote 2 bytes to tmp:w            veridian> cd tmp:  -> cd: no directories here - the namespace is flat ...
veridian> run bye 7         -> [BYE] ... exit code=7 / wait pid=9 exited code=7
veridian> quit              -> ... parking (not a shutdown) / shell parked - ... press Ctrl-] to leave QEMU
```

## Tabela de problemas
| # | Classe | Problema | Estado |
|---|---|---|---|
| A1 | P2 | Linhas `[SHELL] ...` (marcadores do harness, escritas em pedaços) misturam-se com a saída (`n=1one`) | **Corrigido**: `quiet on`/`off` na shell (`crates/line-edit/src/quiet.rs`, 4 testes de host); `serial-attach.py` escreve `quiet on` ao 1.º prompt (`--raw` desliga). Por omissão a shell continua verbosa: smoke/harness inalterados |
| A2 | P2 | `[registry] Received IPC! op=...` etc. no meio da saída (`mounts`) | **Corrigido no ecrã** (filtro em `serial-attach.py`, `--selftest`); a transcrição gravada continua bruta. Fonte (serviço `registry`) por mexer |
| A3 | P2 | `cd` → `unknown command` (o utilizador esperava diretórios) | **Corrigido**: `cd` explica que o espaço de nomes é plano e sugere `tmp:`/`disk:` |
| A4 | P2 | `edit`: prompt `ed>` sem lista de comandos; `?` sem explicação | **Corrigido**: linha de ajuda ao entrar |
| A5 | P2 | `quit` deixa a shell muda sem dizer como sair do QEMU | **Corrigido**: mensagem extra `press Ctrl-] to leave QEMU` |
| A6 | P2 | `help` impreciso (`ls` "every namespace" não lista `disk:`; `write` só `tmp:`; sem aviso de newline) | **Corrigido** (texto) + docs |
| A7 | P2 | `run hello` termina em `wait pid=N running`, o processo fica `live` e ocupa uma de 4 vagas; Ctrl-C só atua durante a espera | **Aberto** (comportamento do `pm`; documentado no guião) |
| A8 | P2 | Sem histórico por seta ↑ nem Tab (ignorados em silêncio) | **Aberto** (`line_edit` consome ↑/↓ por desenho); alternativa `history`, `!!`, `!n` |
| A9 | P2 | `help` imprime ~60 linhas de uma vez | **Aberto** |
| B1 | P3 | `ls` simples não inclui `disk:` | **Aberto** (alterar mudaria contagens de marcadores em vários `run-*.sh`) |
| B2 | P3 | Saída do programa lançado (`[BYE]`, `[HELLO]`) intercala-se com o veredicto da shell | **Aberto** (escritores concorrentes na mesma série) |
| B3 | P3 | Linha >128 caracteres: um BEL por byte recusado | **Aberto** |
| B4 | P3 | Erros terse (`cat: err not-found`, `ls: err malformed` para `ls /`) | **Aberto** |
| B5 | P3 | `grep -n` malformed; `wc -l` imprime as três contagens; `df disk:` → usage; `help <cmd>` → usage; `run bye -1` dá código 0 | **Aberto** |

Contagem: P0 0 · P1 0 · P2 9 (6 corrigidos, 3 abertos) · P3 5 (0 corrigidos, 5 abertos).

## Notas de método
- Primeira tentativa do driver caiu (EOF no FIFO) e matou o QEMU; corrigido no driver, não no produto.
- Gate depois das alterações: `tools/check-boot-smoke.sh` PASS; `--skip-build --lifecycle-probe` PASS; `--skip-build --svc-kill-probe` PASS; `--disk-probe write` e depois `read` na mesma imagem PASS.
