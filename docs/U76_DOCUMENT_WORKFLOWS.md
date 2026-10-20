# U76 — Gráficos e fluxos de documentos

Cinco ferramentas nativas na **Oficina (Ctrl+E)**. Pesquisa `grafic`, `padro`, `variav`, `relatorio` ou `estat` e carrega em Enter. Os identificadores antigos foram preservados; os cinco novos foram acrescentados no fim do catálogo.

Todas capturam a nota inteira, até 1024 bytes. **Enter/Preparar** calcula uma pré-visualização sem alterar a origem. **Reler nota** atualiza a captura e preserva as opções. **Copiar** e **Nova nota** exigem um resultado válido; a nova nota usa o fluxo existente de gravação em RAM. Setas e PageUp/PageDown percorrem resultados. Escape regressa ao catálogo.

## Gráficos de barras

CSV de duas colunas: nome e inteiro de 64 bits. A primeira linha é cabeçalho por omissão; o botão permite incluir essa linha como dados. O separador alterna entre vírgula e ponto e vírgula. O analisador CSV existente descodifica aspas e campos multilinha antes do cálculo. Cada valor exige um nome não vazio. Valores decimais, vazios, fora de intervalo ou tabelas com outra largura são recusados.

Até 16 barras, oito de cada vez. O eixo central separa valores negativos e positivos; as larguras usam a maior magnitude absoluta, incluindo `i64::MIN`, com intermédios de 128 bits. Zero não produz barra. Os nomes e valores são recortados à coluna; a exportação conserva o texto completo dos nomes, convertendo quebras e tabs dos nomes em espaços para manter uma linha por barra. O resumo inclui mínimo, máximo e soma. Overflow na soma incremental aparece como `#LIMITE`, sem invalidar as barras.

## Pesquisa por padrões

O campo aceita até 128 bytes: `?` corresponde a um byte; `*`, a zero ou mais; `\` torna literal o próximo carácter. Um escape final incompleto é recusado. Não há expressões regulares, grupos ou recursão. Por omissão procura dentro de cada linha e ignora maiúsculas. Os botões alternam entre conter/linha inteira e caixa ignorada/exata. Uma linha vazia, incluindo a linha final após uma quebra, pode corresponder a `*`.

O resultado contém uma entrada por linha correspondente, numerada a partir de 1, até 32 linhas e 1024 bytes de relatório. Exceder um destes limites recusa o resultado inteiro. Setas ou clique escolhem uma linha; **Ir a linha/Ctrl+S** abre o separador de origem no início dessa linha, sem editar texto. A identidade e revisão são verificadas antes do salto, inclusive quando o separador foi fechado ou reutilizado.

## Modelos com variáveis

Na nota escreve, por exemplo, `Ola {{nome}}!`. No campo escreve `nome=Ada;cidade=Porto`. Até oito campos, 128 caracteres no total, nomes únicos com até 24 letras, algarismos ou `_`, começando por letra ou `_`. Nomes distinguem maiúsculas. Um valor pode estar vazio ou conter `=`; `;` separa campos e não tem mecanismo de escape. Espaços fazem parte dos valores e não dos nomes. O botão Exemplo só preenche um campo vazio.

Todas as variáveis `{{nome}}` precisam de valor; variáveis repetidas usam o mesmo valor. Chavetas simples são texto literal. Um par `{{` sem fecho é recusado. Não há execução, condições ou expansão recursiva: `{{` dentro de um valor permanece literal. **Aplicar/Ctrl+S** substitui a nota inteira numa etapa de desfazer, depois de verificar identidade, revisão, proteção e gravação pendente. Alterar campos invalida o resultado anterior. Após aplicar, outra preparação pode reutilizar a captura do modelo; **Reler nota** é necessário para capturar o texto agora presente na nota.

## Relatórios de tabelas

CSV com vírgulas, até 16 linhas, oito colunas e os limites do analisador existente. **Mudar formato** percorre Markdown, JSON e CSV normalizado. **Transpor** troca linhas e colunas, inclusive uma tabela com 16 linhas, sem impor o limite de oito colunas ao relatório transposto.

Markdown usa a primeira linha como cabeçalho e escapa barras e contrabarras; quebras dentro de células aparecem como `<br>`. É uma apresentação legível. JSON produz uma matriz de textos, sem interpretar tipos, com escapes de aspas, contrabarras e controlos. CSV normalizado usa vírgulas, aspas quando necessárias e aspas duplicadas. JSON e CSV conservam os valores descodificados das células; linhas de comprimentos diferentes são completadas com campos vazios, como no editor CSV existente.

**Aplicar/Ctrl+S** usa as mesmas verificações do modelo com variáveis e uma etapa de desfazer. Qualquer erro de análise, formato ou capacidade elimina a pré-visualização e preserva a nota. O analisador partilhado usa a tabela de trabalho auxiliar do editor CSV, preservando a tabela publicada e qualquer célula ainda em edição.

## Estatísticas do documento

Conta bytes ASCII, palavras, linhas, maior linha, palavras distintas e as oito frequências mais altas. Uma palavra é uma sequência de letras ou algarismos ASCII; pontuação e `_` separam palavras. As frequências ignoram maiúsculas e conservam a grafia da primeira ocorrência. Empates seguem a primeira ocorrência. Não há limite de dicionário que omita palavras distintas: percorre novamente a captura limitada a 1024 bytes. Palavras com mais de 48 caracteres são abreviadas apenas no relatório de frequências.

A nota vazia tem zero linhas; uma quebra final cria uma linha vazia. A leitura estimada arredonda para cima a 200 palavras por minuto e vale zero numa nota sem palavras. Não é uma medição da velocidade do utilizador. O relatório pode ser copiado ou aberto numa nota independente.

## Arquitetura e limites

`graph_data`, `pattern_query`, `template_fill`, `table_report` e `document_metrics` são modelos sem dispositivos ou IPC. `workflow_suite` faz a tradução de eventos e efeitos; `workflow_view` usa os temas e o recorte partilhados. As cinco ferramentas partilham uma captura residente, um campo e o buffer de saída da Oficina. Abrir outra ferramenta recaptura a nota e inicia opções próprias; não conserva cinco rascunhos simultâneos. As ferramentas anteriores mantêm os seus modelos.

Não foram alterados kernel, ABI, grants, trabalhadores, fontes, manifesto de processos ou reservas. A gravação existente usa tmpfs em RAM. **Não há persistência entre arranques.** A margem do domínio deve ser medida antes de qualquer expansão adicional. Os controlos de stack medem reservas locais emitidas, não provam todas as cadeias de chamadas.

## Verificação

`python3 -B tools/check-u76-host.py --output-dir <scratch>` executa modelos e toda a suite gráfica herdada. O filtro opcional é apenas para desenvolvimento. Trinta testes novos incluem uma referência independente para o matcher, extremos de inteiros, transposição e escapes, limites de saída, fontes alteradas/fechadas/reutilizadas, proteção, gravação pendente, desfazer/refazer e equivalência entre desenho completo e por faixas nos dois temas.

`tools/run-u76-tcg.py` constrói a imagem e exercita as cinco ferramentas com teclado/rato físicos, pacing por relatório completo e PNG originais. `tools/check-u76-stack.py` verifica as reservas locais selecionadas. Resultados finais e evidência nativa: em recolha; não se alega PASS de um ensaio ainda não executado.
