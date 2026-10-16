# U66 — Interação com o rato

Notas passa a permitir selecionar texto por arrasto, copiar com o botão da barra
de ferramentas, abrir outro separador e colar. O rodapé mostra quantos bytes
estão selecionados. As barras de deslocamento permitem percorrer notas longas,
listas de ficheiros, pré-visualizações e processos. Um clique na pista avança
uma página; arrastar o indicador escolhe a posição. O texto, o cursor, o histórico
e a identidade selecionada nas listas são preservados ao deslocar a vista.

`scrollbar.rs` partilha a geometria e a conversão inteira entre posição e conteúdo.
Os modelos existentes continuam a definir a capacidade e a unidade: linhas em
Notas, páginas nas restantes vistas. Barras sem conteúdo excedente não aparecem.
`pointer_capture.rs` mantém o alvo no provider, identifica cada gesto e cancela
capturas quando outra entrada, mudança de contexto ou nova conclusão invalida
o alvo. Um gesto antigo não pode alterar uma captura mais recente.

`pointer_events.rs` agrupa apenas movimentos consecutivos. Antes de uma tecla,
no fim da leitura limitada do controlador e ao largar o botão, a posição é
publicada na ordem da fila existente. O fim do gesto leva a posição final,
mesmo quando nenhum movimento intermédio foi desenhado. Hover continua a usar
apenas a posição atómica do ponteiro. A saturação recusa explicitamente o gesto
e publica um cancelamento monotónico que também invalida o início já em fila.
Pacotes incompletos ou com overflow não produzem cliques e cancelam capturas.

O provider continua a responder antes da composição, com no máximo uma faixa
de 24 linhas por atendimento. As regiões novas das barras e do contador de
seleção fazem parte da invalidação seletiva U65. Não há framebuffer adicional,
novos TCBs ou nova autoridade de dispositivos.

Limites: PS/2 de três bytes; sem negociação de roda. Arrastar fora do corpo de
Notas avança no máximo uma linha por amostra entregue; não existe autoscroll por
temporizador. A capacidade dos documentos mantém-se em 1024 bytes e quatro
separadores. As pré-visualizações continuam a usar a amostra de 1024 bytes.

Validação final em curso com `tools/check-u66-host.py` e `tools/run-u66-tcg.py`.
Os resultados e capturas VGA originais serão guardados em
`kernel/logs/u66/validation.json` e no
[registo da fase](../kernel/logs/solo-integration/u66.cmd.txt).
