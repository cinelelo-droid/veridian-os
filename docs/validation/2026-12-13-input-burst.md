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
