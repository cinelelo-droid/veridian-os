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
capturas com outra ação, mudança de contexto ou nova conclusão. Um gesto antigo não pode alterar uma captura mais recente.

`pointer_events.rs` agrupa apenas movimentos consecutivos. Antes de uma tecla,
no fim da leitura limitada do controlador e ao largar o botão, a posição é
publicada na ordem da fila existente. O fim do gesto leva a posição final,
mesmo quando nenhum movimento intermédio foi desenhado. Hover continua a usar
apenas a posição atómica do ponteiro. A saturação recusa explicitamente o gesto
e publica um cancelamento monotónico que também invalida o início já em fila.
O descarte de um pacote parcial e os pacotes com overflow cancelam capturas
sem produzir cliques.

O provider continua a responder antes da composição, com no máximo uma faixa
de 24 linhas por atendimento. As regiões novas das barras e do contador de
seleção fazem parte da invalidação seletiva U65. Não há framebuffer adicional,
novos TCBs ou nova autoridade de dispositivos.

Limites: PS/2 de três bytes; sem negociação de roda. Arrastar fora do corpo de
Notas avança no máximo uma linha por amostra entregue; não existe autoscroll por
temporizador. A capacidade dos documentos mantém-se em 1024 bytes e quatro
separadores. As pré-visualizações continuam a usar a amostra de 1024 bytes.

A produção passou 167 testes, incluindo seleção entre linhas, arrasto em ambos
os sentidos, fronteiras com teclas, libertação do botão, cancelamentos, 1000
movimentos agrupados, deslocamento sem mudar texto/cursor/histórico e comparação
exata dos píxeis nos dois temas. A geometria foi verificada até 1025 linhas.
SDK 178/0, processos 71/0 e execução 113/0 passaram. Os testemunhos selecionados
passaram 682/0; as 43 exclusões herdadas foram reproduzidas no mesmo binário
com fontes atuais e anteriores à fase, sem alegar compilações independentes.
A imagem nativa usa 52/60 slots (47 LOAD, quatro de stack e um DDENV).

Na primeira sessão nativa, o primeiro lote misto de oito caracteres destinado à
nota longa ficou com sete bytes visíveis e atingiu o limite de espera de
120 segundos. Não apareceu recusa na fila da interface. A camada responsável
pela perda — envio QMP, dispositivo emulado ou entrega de entrada — continua
por localizar. O registo original conserva o veredito BOUND. A repetição usa
lotes de até quatro caracteres, com o mesmo ELF da consola e os mesmos limites
de espera e verificações de píxeis. Um resultado com entrada espaçada não
estabelece entrega sem perdas para rajadas mistas.

A sessão nativa completa passou em QEMU 10.0.13 TCG, com entrada PS/2 real e
escrita espaçada. Selecionou e copiou `Alpha` com o rato, colou noutro separador,
percorreu uma nota de 21 linhas sem mudar os seus 40 bytes ou cursor, percorreu
a pré-visualização binária até à página 5 e a lista real de processos até à
última página. Os três documentos e o comando parcial do terminal foram
preservados. A gravação foi relida como exatamente cinco bytes `Alpha`, com
saída 0 do mesmo processo observado. A barra da lista de ficheiros foi exercitada
em testes de produção com 16 entradas.

Seis capturas VGA originais tiveram 12 máscaras de texto e os ponteiros
verificados independentemente, incluindo os bytes reais no offset 900 do
ficheiro binário e o processo da última página. Os dois checks de compilação
obrigatórios, a ABI congelada (105 transições), os tipos de letra, o manifesto
e os 29 testes dos observadores passaram. Os cenários nativos completos de fases
anteriores não foram repetidos; os modelos de produção foram mantidos nos testes.

Reproduzir a sessão com `tools/run-u66-tcg.py --help`;
reproduzir os modelos com `tools/check-u66-host.py --output-dir <pasta>`.
Os resultados e capturas VGA originais estão guardados em
`kernel/logs/u66/validation.json` e no
[registo da fase](../kernel/logs/solo-integration/u66.cmd.txt).

A primeira repetição com entrada espaçada chegou às barras da pré-visualização,
mas o observador aceitou um `status=ready` anterior à linha de apresentação do
monitor e tentou lê-la ainda incompleta. Essa tentativa conserva o veredito
BOUND. O observador passou a esperar o sufixo exclusivo
`filter=all status=ready`, mantendo os limites e as máscaras de píxeis.

As 164 fontes da imagem e do observador correspondem exatamente ao commit nativo
registado. O relatório conserva `dirty=true`: no arranque faltava concluir
apenas este guia e o coletor de evidência. O recibo de proveniência demonstra
que todas as fontes nativas já estavam no commit. As três tentativas usam
exatamente o mesmo ELF da consola.

Capturas: [seleção por arrasto](../kernel/logs/u66/tcg/pointer-text-selection-light.png),
[texto colado](../kernel/logs/u66/tcg/pointer-pasted-document-light.png),
[início da nota](../kernel/logs/u66/tcg/pointer-note-scroll-top-light.png),
[fim da nota](../kernel/logs/u66/tcg/pointer-note-scroll-bottom-dark.png),
[última página binária](../kernel/logs/u66/tcg/pointer-file-preview-last-page-dark.png) e
[última página de processos](../kernel/logs/u66/tcg/pointer-process-last-page-dark.png).
