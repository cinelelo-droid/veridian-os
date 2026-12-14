# Sessão interativa na shell do VeridianOS (critério Native Alpha 2)

Objetivo: um humano usa a shell a sério durante ~10 minutos. Ensaio automático (14/12) em
`docs/validation/2026-12-14-ensaio-sessao.md`; esta página já incorpora o que o ensaio encontrou.

## Pré-requisitos
Linux com `qemu-system-x86_64` (TCG, sem KVM), OVMF, `python3`, toolchain nightly-2026-09-02, ~5 GB livres e um **terminal real** (não pipe).

## Arrancar
```
export CARGO_TARGET_DIR=/home/user/tgt-l1 CARGO_BUILD_JOBS=2   # opcional
tools/interactive-session.sh --no-slot            # 1.ª vez compila (vários minutos); depois reutiliza
tools/interactive-session.sh --no-slot --rebuild  # forçar recompilação
tools/interactive-session.sh --no-slot --raw      # sem filtro: mostra também as linhas de debug
```
(`--no-slot` fora dos hosts partilhados do orch3.) O arranque em TCG demora minutos: espere pelo prompt `veridian> `.
Logo a seguir a ferramenta escreve `quiet on` por si: a shell deixa de imprimir as linhas `[SHELL] ...` e o terminal esconde o
ruído do kernel (`[registry] Received IPC! ...`). A transcrição em `target/interactive/transcript-<UTC>.log` é sempre **bruta** (completa).

**Sair:** `quit` (a shell avisa que ficou parada) e depois **Ctrl-]** — Ctrl-] funciona sempre, mesmo sem `quit`. O QEMU é morto ao sair; confirme com `pgrep qemu-system`.

## O que esperar (limites conhecidos, não são falhas)
- Não há `cd`: o espaço de nomes é plano. Use os prefixos `tmp:` (RAM) e `disk:` (disco persistente). Ficheiros do `vfs` (`hello.txt`, `about.txt`) são só de leitura.
- `ls` sem argumentos mostra `vfs:` e `tmpfs:`; use `ls disk:` para o disco.
- `write`/`append` **não** acrescentam newline (`echo` sim). Não há Tab nem seta ↑ (histórico): use `history` e `!!`, `!n`.
- Cada arranque cria um disco novo: o `disk:` persiste durante a sessão, não entre sessões (a persistência entre arranques está provada por `tools/check-boot-smoke.sh --disk IMG --disk-probe write|read`).
- Programas lançados com `run` escrevem na mesma consola; as linhas podem aparecer misturadas com o veredicto (`[HELLO] registry blk=spawned hello pid=...`).
- `run hello` não termina sozinho: a espera acaba em `wait pid=N running`. Há 4 vagas (`ps` mostra `bands used=`); liberte com `kill N`.

## Guião sugerido (um comando por linha)
1. `help` (lista longa; as 1.ªs linhas chegam) · `pwd` · `ls` · `cat hello.txt`
2. `echo olá > tmp:a` · `cat tmp:a` · `write tmp:b primeira` · `append tmp:b  segunda` · `cat tmp:b`
3. `edit tmp:a` → `a`, escrever uma linha, `.`, `w`, `q` (o `edit` imprime a lista de comandos; `?` = comando inválido) · `cat tmp:a`
4. `mkdir tmp:d` · `cp tmp:a tmp:c` · `mv tmp:c tmp:e` · `ls tmp:` · `rm tmp:e` · `rmdir tmp:d`
5. `grep ol tmp:a` · `cat tmp:a | grep ol | wc -l` · `echo $((6*7))` · `for i in 1 2 3; do echo $i; done`
6. Disco: `echo y > disk:f` · `cat disk:f` · `ls disk:` (esperado `y`)
7. Erros: `frobnicate` (→ `unknown command: frobnicate - try help`) · `cat nada` (→ `not-found`) · `cd tmp:` (→ explica que é plano) · `rm hello.txt` · `kill` (→ `usage:`) · uma linha com >128 caracteres (→ `line too long`, o prompt volta)
8. Edição de linha: escreva `ps`, ←, `X`, Backspace, Enter → corre `ps` (não `psX`); teste Home/End/Delete.
9. Processos: `run bye 7` → `wait pid=N exited code=7` · `run hello` e logo **Ctrl-C** → `^C` + `killed pid=N` · `run hello` sem Ctrl-C · `ps` · `kill <pid>` (pid do `spawned hello pid=N`) · `status <pid>`
10. Type-ahead: cole 3 comandos de seguida; nenhum byte pode perder-se. Depois `quit` e Ctrl-].

## Sucesso
Os passos 1–10 dão o resultado indicado, a shell nunca bloqueia (um Ctrl-C ou Enter devolve sempre o prompt `veridian> `, excepto depois de `quit`),
e a transcrição fica gravada. Anote o que falhou (passo + texto exato). A classe de evidência só passa a INTERACTIVELY VALIDATED com execução humana.
