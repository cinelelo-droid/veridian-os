# L1 1.4 - ensaio de tools/interactive-session.sh (sem humano)

Classe: BOOTED (TCG-local, input por script via pty). NAO INTERACTIVELY VALIDATED.

- Script: `tools/interactive-session.sh` (envolve run-userland-tcg.sh --interactive + serial-attach.py; Ctrl-] sai; QEMU morto; transcricao em target/interactive/).
- Ensaio: `QEMU_SLOT=3 CARGO_TARGET_DIR=/home/user/tgt-l1 tools/interactive-session-rehearsal.py --rebuild` (pty, teclas reais incl. ESC[D, DEL, Ctrl-C, Ctrl-]).
- Resultado: 10/10 PASS: prompt, help, ls, ps via Esquerda+X+DEL, run bye 7 (code=7), run hello, Ctrl-C mata hello (killed pid), prompt serve apos ^C, script sai com Ctrl-], nenhum QEMU restante. Ecra: target/interactive/rehearsal-screen.log (sha256 cc8ea74adc3e249f...); transcricao target/interactive/transcript-20261213T010620Z.log (sha256 05af919e483b203d...).
- Achado: depois do merge de integration-next a shell excedia o span de staging (demand 96 > 95; "shell.elf spawn refused"), sem prompt. Corrigido: line-edit com opt-level z, kill partilhado (pm_kill_report) e spawn_wait_with em userland_rt (aditivo; spawn_wait delega). .text 0x3af8f, 113 bytes abaixo do limite de pagina - qualquer crescimento da shell volta a rebentar o span.
- Nao exercitado: disk: (L2), humano real.
