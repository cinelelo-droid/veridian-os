# U65 — Composição por regiões alteradas

A interface passa a reparar as áreas alteradas em vez de reiniciar sempre o
desenho de 800×600. Escrever, mover o cursor e trocar de documento conservam os
modelos existentes. Aplicações, temas e painéis usam os mesmos pintores e cores.

`damage.rs` mantém uma fila fixa de 25 faixas de 24 linhas. Cada faixa guarda
um intervalo horizontal. Regiões sobrepostas são unidas; uma alteração numa faixa
já desenhada volta a agendá-la. O próximo atendimento percorre a fila de forma
circular, para que novas edições no topo não atrasem indefinidamente o fundo.
Cada pedido da consola continua a admitir, após responder, uma faixa de no
máximo 19 200 píxeis. Não existe uma segunda cópia do framebuffer.

`repaint.rs` compara o estado de apresentação antes e depois da ação. Em Notas,
texto, seleção e deslocamento invalidam o corpo; o cursor isolado repara a posição
anterior e a nova. Separadores, cabeçalho, ferramentas e rodapé têm regiões
próprias. A comparação usa campos exatos e revisões, sem hashes do texto nem
cópias de documentos no stack do provider. Outras aplicações recebem atualização
conservadora do conteúdo. Mudanças de contexto, painéis, diálogos, notificações,
temas e conclusões assíncronas conservam a reconstrução completa quando necessária.

Para uma nova aplicação, o fallback do conteúdo já funciona. Uma otimização
adicional deve declarar as dependências visuais e provar equivalência com o
desenho completo. Se um tema ou funcionalidade alterar a geometria, os limites
de invalidação também devem acompanhar a alteração. `Clip` centraliza o recorte
horizontal e vertical para os pintores e para as provas de equivalência.

O ponteiro continua a ser removido antes de modificar a cena e restaurado depois.
A entrega de bytes ao terminal, o FIFO de intenções, os carimbos de operações e
a resposta antes da composição mantêm os contratos existentes. Uma fila de desenho
vazia não impede a notificação de trabalho assíncrono.

O recibo `[RENDER]` publica faixas atendidas, área de cena recortada e indicação
de invalidação completa por ciclo. A área não representa contagem de stores:
várias camadas podem pintar o mesmo píxel. Também não mede latência ou desempenho
em hardware. `desktop composed strips=N` passa a indicar o valor realmente
atendido, incluindo zero quando a ação não altera a apresentação.

A produção passou 155 testes, incluindo equivalência exata dos píxeis nos dois
temas, seleção, pesquisa, histórico, separadores, deslocamento e reposição do
ponteiro. A fila foi verificada com invalidações sobrepostas, limites, promoção
completa e alterações intercaladas. Foram mantidos os testes SDK 178/0,
processos 71/0 e execução 113/0. Os testemunhos selecionados passaram 678/0; as 43
exclusões herdadas foram reproduzidas no mesmo binário, com as fontes atuais e
anteriores à fase. Não se trata de duas compilações independentes.

Na sessão nativa, a edição de uma nota já alterada compôs 214 656 píxeis de área,
contra 480 000 de uma cena completa. Mover o cursor uma posição compôs 50 016
(menos 89,58% de área); uma seta sem efeito compôs zero. O primeiro lote de escrita,
incluindo os indicadores de alteração, compôs 285 312. Estes exemplos são
recibos de trabalho, sem medição de latência. A imagem continua com 51/60 slots
da consola (46 LOAD, quatro de stack e um DDENV), sem novos TCBs ou autoridade.

A sessão QEMU 10.0.13 TCG passou com entrada PS/2 real, gravação e leitura exata
de onze bytes na RAM, transferência entre separadores, desfazer/refazer,
troca de tema, abertura/fecho do painel de vistas e preservação do comando
parcial do terminal. Três capturas VGA originais tiveram sete máscaras de texto
e o ponteiro verificados independentemente. As duas compilações obrigatórias
passaram, bem como a ABI congelada (105 transições), os tipos de letra, o
manifesto e os 29 testes dos observadores. As fontes protegidas não mudaram.
Cenários nativos completos de fases anteriores não foram repetidos; os seus
modelos de produção foram mantidos nos testes.
Reproduzir: `tools/check-u65-host.py --output-dir <pasta>` e
`tools/run-u65-tcg.py --help`. Resultados, limites e capturas originais em
`kernel/logs/u65/validation.json` e no
[registo da fase](../kernel/logs/solo-integration/u65.cmd.txt).

Capturas originais: [editor claro](../kernel/logs/u65/tcg/damage-editor-light.png),
[separadores escuros](../kernel/logs/u65/tcg/damage-tabs-dark.png) e
[documento guardado](../kernel/logs/u65/tcg/damage-retained-save-dark.png).
