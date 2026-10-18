# U71 — Oficina nativa e capacidade de expansão

Esta fase entrega quinze grupos de implementação na consola gráfica nativa. A Oficina abre com **Ctrl+E** ou no menu **Oficina**. Pesquisa um comando, seleciona com as setas/PageUp/PageDown e executa com Enter ou rato. Escape regressa ao catálogo e, depois, à aplicação. F1 pesquisa a ajuda atualizada.

1. **Reserva de expansão medida.** A consola passa de `1440..1500` para `1200..1340` no CNode do `init`, com 140 posições. As sondas antigas que usam números 1200/1300 executam no CNode separado de `bootcheck`, após a extração Wave A c3; `provision_bootcheck_authority` minta para `spec.cnode_slot`. O levantamento verifica as reservas de todos os outros domínios, as 72 posições de autoridade de memória dos agentes e o primeiro piso dos agentes. Quatro propostas com colisões são recusadas. A reserva completa do shell 1340..1440 permanece. Esta alteração de orçamento é explícita; os grants do processo, o kernel e a ABI não mudam.
2. **Oficina extensível.** Um catálogo tipado reúne títulos, pesquisa, instruções e comandos. O controlador altera modelos e devolve efeitos de apresentação; não faz IPC ou acesso a dispositivos. Modais existentes conservam prioridade; a Oficina captura teclado e rato e invalida a apresentação ao abrir/fechar.
3. **Modelos de documentos.** Reunião, projeto e tarefas inserem texto na seleção/cursor atual. A capacidade é verificada antes da alteração. A inserção corresponde a uma etapa de desfazer.
4. **Limpeza de texto.** Remove espaços no fim das linhas e reduz linhas vazias consecutivas. Preserva uma linha vazia inicial e é idempotente. Aplica-se ao documento inteiro, numa etapa de desfazer.
5. **Ordenação e deduplicação.** Ordena linhas por bytes ASCII, mantendo duplicados, ou conserva uma ocorrência de cada linha. Usa a seleção exata, quando existe, ou o documento inteiro. A quebra final é preservada. O índice não duplica o documento na stack; usa o buffer de trabalho residente.
6. **Pré-visualização Markdown.** Vista derivada do texto atual, só de leitura: títulos de um a seis níveis, tarefas, citações e blocos delimitados por três acentos graves. Setas/PageUp/PageDown percorrem o conteúdo. É um subconjunto de Markdown, sem HTML, ligações executáveis ou imagens.
7. **Pesquisa em todos os separadores.** Pesquisa ASCII sem distinguir maiúsculas nos quatro documentos abertos. Os resultados identificam o separador; Enter muda para ele e seleciona a ocorrência sem alterar a revisão. Identidades fechadas e offsets inválidos são recusados.
8. **Histórico da área de transferência.** Conserva quatro textos completos, até 1024 bytes cada. Uma cópia repetida passa para o início. A escolha cola na seleção/cursor numa etapa de desfazer; a falta de espaço mantém o documento. Limpar apaga o histórico e o clipboard atual, incluindo os bytes residentes. Dados apenas da sessão.
9. **Comparação entre separadores.** Mostra lado a lado as linhas diferentes na mesma posição. Tab escolhe outro documento e Enter navega para a diferença. Não calcula um alinhamento mínimo de inserções/remoções; os dois documentos são preservados.
10. **Proteção contra edição.** Um bloqueio por identidade de separador impede escrita, corte, colagem, desfazer/refazer, substituição e transformações. Navegação, seleção, cópia e gravação continuam disponíveis. A indicação Protegido permanece visível. Fechar/limpar com a confirmação existente continua a ser uma ação explícita; novos separadores ficam editáveis. É proteção contra edição acidental, não uma permissão de segurança.
11. **Filtros de ficheiros.** Termos separados por espaços combinam-se com AND: fragmentos de nomes, `*`/`?`, exclusão `!fragmento`, `ext:txt`, `min:10`, `max:900`, `type:file`, `type:dir` ou `type:exec`. O campo existente mantém o limite de 32 caracteres. Termos estruturados desconhecidos ou malformados não alargam a pesquisa.
12. **Pesquisa de conteúdo e sequências de bytes.** Procura texto ASCII sem distinguir maiúsculas ou hexadecimal como `48 65 6C 6C 6F`. Próximo continua e regressa ao início. Só pesquisa o prefixo já capturado, até 1024 bytes, mesmo que o ficheiro completo seja maior. Não realiza uma nova leitura nem apresenta o prefixo como o ficheiro completo.
13. **Inspeção de bytes e vista hexadecimal.** Um offset decimal ou `0xHEX` mostra o byte em decimal, hexadecimal e binário e posiciona a página. Ver ficheiro fecha o painel nessa página. A vista hexadecimal também pode ser forçada em ficheiros de texto; as duas vistas partilham os mesmos dados, sem uma segunda cópia. O último offset válido é `captured_length-1`.
14. **Calculadora de programador.** Avalia expressões `u64` com decimal, `0xHEX`, `0bBIN`, operações aritméticas e `& | ^ ~ << >>`, com precedência e parênteses. Mostra decimal, hexadecimal e binário. Recusa overflow, subtração negativa, divisão por zero, shifts fora de 0..63 ou com perda de bits, mais de 64 caracteres e profundidade superior a 8. É independente da calculadora assinada existente e não altera a sua memória/histórico.
15. **Conversão exata de unidades.** Usa `valor origem destino`, por exemplo `1.5 h min` ou `2 MiB KiB`. Suporta comprimento (`m km cm mm in ft`), tempo (`ms s min h`) e dados (`B KiB MiB GiB`). Aritmética inteira com seis casas decimais, cancelamento de fatores e overflow verificado. Unidades distinguem maiúsculas. Grandezas incompatíveis e resultados que exigem mais casas são recusados, sem arredondamento silencioso.

## Manutenção e limites

Os modelos ficam separados em `text_batch`, `notebook_query`, `clipboard`, `markup`, `preview_tools`, `integer_expr` e `units`. `workbench` contém o catálogo, o estado modal, a apresentação e o encaminhamento. A integração reutiliza os eventos, temas, acesso ao framebuffer e trabalhador de I/O existentes. Os quatro documentos de 1024 bytes, as 32 etapas de histórico partilhado, os limites de leitura e a ABI de 74 linhas são preservados.

Uma tentativa inicial de partilhar mais métodos de desenho não libertou páginas, apesar de passar os 257 testes herdados. Foi retirada. A expansão resulta da reserva de staging auditada, não dessa tentativa. A área de staging não é uma alocação antecipada: o carregador só materializa a procura real da imagem e mantém a recusa se exceder a reserva.

## Acrescentar ferramentas e temas

Uma ferramenta nova deve ter um identificador em `Tool`, uma entrada no `CATALOG`, o seu estado/limites, o encaminhamento de ativação e execução e uma vista que aceite `Pixels` e `Theme`. O modelo deve ficar num módulo independente da apresentação e do IPC. Acrescenta-se um caso funcional com recusas e uma verificação de composição por bandas; o observador nativo deve verificar o fluxo e os pixels que fundamentam a nova alegação. Efeitos de I/O continuam a passar por `Workspace::Command` e pelos trabalhadores existentes.

As vistas usam os papéis de `Theme::palette` e as fontes partilhadas. Um tema novo não precisa de duplicar os modelos nem as vistas da Oficina; as opções de contraste e cursor seguem a aplicação comum do tema. Os testes atuais verificam a mesma composição nos temas claro e escuro.

## Verificação reproduzível

`python3 tools/check-u71-host.py --output-dir <scratch>` compila os modelos de produção com os H hooks existentes e executa os testes gráficos herdados e novos. `tools/run-u71-tcg.py --help` descreve a execução nativa e os caminhos de QEMU/OVMF necessários. O observador usa até 12 bytes Set-2 por lote: até quatro caracteres sem modificador ou dois com Shift, com confirmação do modelo entre lotes; isto não resolve a limitação herdada de entrada física sem pacing.

Os resultados finais, os comandos e as capturas originais são registados na evidência U71 e no sidecar. As alegações nativas ficam limitadas a QEMU TCG, Bochs 800×600 e um vCPU. Não há alegação de hardware, KVM, persistência do clipboard ou execução da suite completa de mais de 16000 pins.

## Correções encontradas na validação

A captura original da primeira execução revelou que o novo menu se sobrepunha ao seletor de tema. Essa execução foi interrompida com o resultado BOUND, preservando a imagem, os pins e a saída UART; não é apresentada como um replay aprovado. O menu Pesquisa tem agora uma área de 96 pixels, seguida de um intervalo, do menu Oficina de 56 pixels e de outro intervalo antes do controlo do tema. O novo teste mede os textos efetivamente desenhados e verifica as áreas clicáveis. O replay final volta a percorrer os fluxos completos com a geometria corrigida.

A primeira compilação dos pins executou 695 casos com sucesso e encontrou uma falha num teste que exigia literalmente apenas o padrão antigo de Ctrl+F. O pin passa a exigir explicitamente `Event::Key(5 | 6)` para a captura antecipada de ambos os atalhos. A segunda compilação executou os 696 casos com sucesso, mantendo as 43 exclusões herdadas. A falha original e os dois comandos são conservados.

O replay de cálculo encontrou uma falha no adaptador do observador: o mapa herdado não incluía `&`, e o QMP recusou esse nome como tecla. A tabela US ASCII foi completada e isolada em `u71_physical_input.py`, com testes para todos os caracteres imprimíveis, operadores e limites dos lotes. A imagem concorrente foi interrompida; os dois resultados BOUND ficam preservados. O replay de entrega usa o adaptador corrigido. A implementação do sistema operativo não precisou de mudar.

Uma execução posterior chegou à última captura, mas antecipou o atalho F2 aos cliques de alternância de vista: o estado do ficheiro era hexadecimal enquanto o catálogo permanecia sobreposto. O observador passa a exigir cada transição efetiva texto/hexadecimal antes do atalho seguinte. A captura e o resultado BOUND são conservados em `findings/observer-synchronization`; uma indicação genérica do modelo não substitui a validação dos pixels.

Uma tentativa de execução em segundo plano perdeu o lançador e o QEMU antes de produzir um recibo final. O registo incompleto é conservado em `findings/detached-interruption`, com código de saída desconhecido, sem lhe atribuir um resultado PASS ou BOUND. A execução de entrega arrancou numa sessão de processo independente.

## Resultado registado

GUI: **287/0**, incluindo 30 novos testes; SDK 178/0, processos 71/0 e lançamento 113/0. A compilação nova dos 16217 pins executa 696 casos selecionados com sucesso, com as mesmas 43 exclusões herdadas; não foi executada a suite completa. Os 37 testes do observador, as duas configurações Cargo obrigatórias, a ABI congelada, o manifesto de 27 membros, os 11906 bytes de fontes e os seis ficheiros preservados passam.

A execução nativa aprovada parte do commit `0eb15b4d8fe5e1d20a22769d834e10828093b170`, com a árvore limpa. Os 197 inputs correspondem a esse commit e às fontes entregues. Dez capturas originais verificam independentemente 25 máscaras de texto e dez máscaras do ponteiro. As tentativas de captura e as execuções anteriores ficam preservadas. O disco difere apenas no setor de 512 bytes da escrita de arranque P27 já existente.

A consola mede 64 páginas LOAD + 4 de stack principal + 1 DDENV = **69/140**, com **71 páginas de margem**. O shell continua com 99/100. Entre os 26 ELFs de serviços/programas preparados, só `console.elf` difere da U70; o ELF separado do `init` contém a relocação explícita da reserva.

Capturas originais da entrega:

- [notes-document-template.png](../kernel/logs/u71/tcg/notes-document-template.png)
- [notes-atomic-line-tools.png](../kernel/logs/u71/tcg/notes-atomic-line-tools.png)
- [notes-clipboard-history.png](../kernel/logs/u71/tcg/notes-clipboard-history.png)
- [notes-markdown-preview.png](../kernel/logs/u71/tcg/notes-markdown-preview.png)
- [notes-side-by-side-comparison.png](../kernel/logs/u71/tcg/notes-side-by-side-comparison.png)
- [notes-protected-document.png](../kernel/logs/u71/tcg/notes-protected-document.png)
- [calculator-programmer.png](../kernel/logs/u71/tcg/calculator-programmer.png)
- [calculator-exact-units.png](../kernel/logs/u71/tcg/calculator-exact-units.png)
- [files-byte-inspector.png](../kernel/logs/u71/tcg/files-byte-inspector.png)
- [files-forced-hex-view.png](../kernel/logs/u71/tcg/files-forced-hex-view.png)

[Manifesto de evidência](../kernel/logs/u71/validation.json) e [registo da fase](../kernel/logs/solo-integration/u71.cmd.txt). `python3 kernel/logs/u71/verify-delivery.py` volta a verificar os hashes e os seis gates numa árvore limpa; o recibo com o HEAD exato da publicação fica em `/workspace/scratch/u71-prepush-receipt.json`.
