# Input-edit leg 4 (Enter perdido após rajada de 300 bytes) — 13/12/2026

Estado: **causa raiz NÃO demonstrada**. Nenhuma correção especulativa foi
feita. Este documento regista o que foi excluído, com evidência.

## Caminho analisado (UART RX -> line-edit)

QEMU `-chardev pipe` -> 16550 FIFO (FCR 0xC7) -> `console` `uart_drain_rx`
(chamado pela thread IRQ e, em anel vazio, pelo provider em `CONSOLE_OP_READ`)
-> eco + `rx_push` no anel SPSC `RX_CAP=2048` -> `rx_pop` -> `shell`
`con_read_line` -> `line_edit::LineEditor` (um editor novo por linha).

Pontos onde um byte pode ser descartado:

| Ponto | Descarta? | Contado/registado? |
|---|---|---|
| `rx_has_room()` falso / `rx_push` com anel cheio | sim (>=2047 pendentes) | não |
| `uart_write_byte` do eco após `TX_SPIN_BOUND` | só o eco, não a entrega | não |
| `LineEditor::insert` acima de `LINE_CAP` (128) | recusa o byte, **nunca** CR/LF | `over` -> `Refuse` |
| QEMU serial (can_receive) | não (backpressure do chardev) | n/a |

## O que foi excluído (evidência)

- Editor: teste novo `smoke_leg4_burst_then_enter_is_refused_and_next_line_is_clean`
  (`crates/line-edit/src/tests.rs`) alimenta exactamente `echo ` + 300x`R` + LF:
  resultado `[Refuse]`; a linha seguinte dá `Done(7)`. O terminador nunca é
  engolido (o `over` só afecta bytes imprimíveis). `cargo test` do crate: 20/20.
- Capacidade do anel: 2048 >> 306 bytes por rajada; mesmo com 3 re-injecções
  do harness (`edit_inject_missing`) ficam <1000 bytes pendentes.
- Perda na UART: build de diagnóstico temporário (revertido, não commitado)
  contou bytes lidos do FIFO, re-entrada de `uart_drain_rx` entre as duas
  threads (`clash`) e escritas sobrepostas no anel (`clobber`).
  4 boots: `[CONSOLE] DBG in=547 clash=0 clobber=0` em todos; 547 = total de
  bytes injectados pelas 5 pernas. Ou seja, nenhum byte perdido e nenhuma
  corrida produtor/produtor observada.
- Em 3 boots de base + 4 de diagnóstico a perna 4 passou 7/7; o log de um
  boot anterior (`target/runs/boot-smoke-20261213-185110`) mostra a sequência
  completa: eco, `rx drained n=137` + `n=169` (=306 = 5+300+LF), ~172 pares
  `\b \b\a` e `line too long`.

## Hipóteses por confirmar (não corrigidas)

1. Corrida teórica: `uart_drain_rx` corre em duas threads (IRQ + poll do
   provider) sobre um anel SPSC e um `EchoState` global; um preempt entre
   `inb` e `rx_push` pode reordenar/sobrepor bytes. Não observada (clash=0).
2. O harness aceita `line too long` só contíguo; o `SYS_PRINT` da thread IRQ
   (`[CONSOLE] irq4 fired`/`rx drained`) já foi visto a intercalar-se no meio
   do eco (`RRR[CONSOLE] rx drained n=`). Uma intercalação dentro de
   `line too long` produziria o sintoma "perna 4 sem resposta" sem Enter
   perdido. Não observada.
3. Sensibilidade a carga do hospedeiro (a falha 1/2 ocorreu com outras lanes a
   compilar); não foi reproduzida sem carga e não foi gerada carga artificial
   numa máquina partilhada.

## Gate

`tools/check-boot-smoke.sh` PASS em 3/3 (base) e 4/4 (diagnóstico); host
`line-edit` 20/20 (corrido fora do workspace: o `build-std` do
`.cargo/config.toml` impede `cargo test -p line-edit` no workspace).

## Próximo passo

Reproduzir sob carga controlada e, se falhar, preservar `--keep` e procurar
`line too` partido ou `DBG clash>0` com o build de diagnóstico.

---

## Adenda (PT-PT) — suspeitas 1 e 2 resolvidas, carga controlada

### Suspeita 1 — dois produtores no anel: **corrida real (por raciocínio de código)**
`uart_drain_rx` é chamada pela thread IRQ (`rx_thread`, antes e depois do
`irq_ack`) e pelo provider em `CONSOLE_OP_READ` com o anel vazio. O anel só é
SPSC se houver um único produtor; aqui há dois, e `rx_push` faz
`load head -> escrever RX_BUF[head] -> store head` sem exclusão. Com um
preempt entre `inb(DATA)` e `rx_push` (ou entre o `load` e o `store`) a outra
thread: (a) empurra bytes posteriores primeiro (reordenação), ou (b) lê o mesmo
`head` e um byte sobrescreve o outro (byte perdido). `ECHO` (`EchoState`,
`static mut`) também é partilhado sem protecção. A janela é pequena, daí
`clash=0` nos 4 boots de diagnóstico — ausência de observação não é ausência de
corrida. **Correcção na causa:** `DRAIN_BUSY: AtomicBool` com try-lock
(`compare_exchange` Acquire / `store` Release); só o detentor drena, quem perde
devolve 0 (o detentor já esvazia o FIFO; um byte tardio fica no FIFO para o
próximo IRQ/poll, como já acontecia com o poll do provider). Os pontos de
chamada e marcadores não mudaram. Pin de fonte novo:
`r_uart_rx::rx_drain_single_producer_guard` (não executável aqui: `build-std`
do workspace impede `cargo test` do r01a-host; verificado só por leitura).

### Suspeita 2 — matcher contíguo: **frágil, corrigido**
A perna 4 fazia `grep 'line too long'` sobre o log. O `SYS_PRINT` da thread IRQ
(`[CONSOLE] irq4 fired` / `rx drained n=N`) vai directo ao fio e pode cair a meio
da frase (`line too[CONSOLE] irq4 fired\n long`), dando "sem resposta" sem
Enter perdido (e a re-injecção só agravava). Novo `edit_leg4_answered`: remove
linhas completas `[TAG] ...\n` e só depois procura `line too long`; o texto da
shell não é tocado, logo a prova (a shell recusou a linha) mantém-se. Testado
com o caso partido sintético. Nos logs mantidos (`target/runs/*/serial.log`) não
há nenhuma frase partida (`line too` == `line too long` em todos); logo a
intercalação não foi vista, só é possível pelo código.

### Suspeita 3 — carga
Smoke com 3 loops de CPU a ocupar 3 dos 4 cores: 4/4 PASS (com as correcções).
Falha original não reproduzida; sem prova de causa única, as duas correcções
acima removem os dois mecanismos plausíveis.

### Runs (com as alterações)
- sem carga: 2/2 PASS (`--keep`)
- com carga (3 cores): 4/4 PASS
- total 6 boots.
