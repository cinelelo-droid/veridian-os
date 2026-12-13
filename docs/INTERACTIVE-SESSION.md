# Sessao interativa na shell do VeridianOS (criterio Native Alpha 2)

## Pre-requisitos
Linux com `qemu-system-x86_64` (TCG, sem KVM), OVMF, `python3`, toolchain nightly-2026-09-02, ~5 GB livres, terminal real (nao pipe).
Em hosts partilhados do orch3 a sessao ocupa o slot QEMU 1 (`QEMU_SLOT=3` para outro). Use `--no-slot` fora do orch3.

## O comando
```
export CARGO_TARGET_DIR=/home/user/tgt-l1 CARGO_BUILD_JOBS=2   # opcional
tools/interactive-session.sh            # 1a vez: compila+prepara a imagem (minutos); depois reutiliza
tools/interactive-session.sh --rebuild  # forcar recompilacao
```
O arranque em TCG demora minutos: espere pelo prompt `veridian> `. O teclado vai para COM1 (a shell do guest faz eco, edicao e Ctrl-C).
**Sair: Ctrl-]** (ou fechar o stdin). O QEMU e morto ao sair.
**Transcricao gravada:** `target/interactive/transcript-<UTC>.log` (fluxo TX bruto do guest; o script imprime tamanho e sha256 no fim). Contem tambem linhas `[AI-DAEMON]`/`[CONSOLE]` do kernel.

## Passos a executar a mao (um por linha)
1. `help` - lista de comandos (a linha `commands:` + uma linha de uso por comando, incluindo `run [--bare] <name> [args]`, `kill <pid>`, `status <pid>`, `ps`, `mounts`). Comandos com argumentos em falta/a mais respondem `usage: <cmd> ...`; comando desconhecido responde `unknown command: <nome> - try help`.
2. `ls` e `cat hello.txt` - leitura do vfs.
3. `echo x > tmp:f` e `cat tmp:f` - escrita/leitura em tmpfs (esperado `x`).
4. `echo y > disk:f` e `cat disk:f` - o `disk:` persistente ja esta integrado (L2, 13/12): sai `y`. Nota: esta sessao cria um disco novo em cada arranque (`run-userland-tcg.sh` usa `/tmp/u7-disks/u7_d1.<pid>.img`), por isso o conteudo NAO passa para a sessao seguinte; a persistencia entre arranques esta provada com `tools/check-boot-smoke.sh --disk <img> --disk-probe write|read`.
5. Edicao: escreva `ps`, prima Esquerda, escreva `X`, Backspace, Enter - deve correr `ps` (nao `psX`). Teste tambem Home/End/Delete e uma linha com >128 caracteres (recusada, prompt volta).
6. `run bye 7` - esperado `wait pid=N exited code=7`.
7. `run hello` e logo Ctrl-C - esperado `^C`, `killed pid=N` e prompt.
8. `ps` e, depois de `run hello` sem Ctrl-C (a espera termina em `running`), `kill <pid>`.
9. Escreva varios comandos seguidos sem esperar (type-ahead) e cole uma linha longa: nenhum byte perdido.
10. Ctrl-] para sair; confirme com `pgrep qemu-system` que nada ficou.

Guarde a transcricao e anote o que falhou; classe de evidencia so passa a INTERACTIVELY VALIDATED com execucao humana.
