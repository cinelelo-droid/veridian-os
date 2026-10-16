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

Validação em curso: produção e comparação visual com `tools/check-u65-host.py`;
execução nativa TCG com `tools/run-u65-tcg.py`. Os resultados finais, limites e
capturas originais serão guardados em `kernel/logs/u65/validation.json` e no
[registo da fase](../kernel/logs/solo-integration/u65.cmd.txt).
