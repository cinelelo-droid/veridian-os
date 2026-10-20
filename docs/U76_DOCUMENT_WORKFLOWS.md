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

`tools/run-u76-tcg.py` constrói a imagem e exercita as cinco ferramentas com teclado/rato físicos, pacing por relatório completo e PNG originais. `tools/check-u76-stack.py` verifica as reservas locais selecionadas. A suite gráfica completa passou **484/0**: 454 regressões herdadas e 30 testes novos. Os 154 inputs da suite estão ligados por SHA-256 às fontes atuais. A verificação de formato dos dez ficheiros pequenos alterados passou. A compilação nova da biblioteca de 16217 testes executou **696 selecionados/0**, mantendo exatamente as mesmas 43 exclusões herdadas; a suite completa não foi executada.

O ensaio nativo integral terminou **PASS**, iniciado com árvore limpa em `da13d75f38fc8e5ae5e8861f3ffeb5e60df97eeb`. Os 245 inputs de produção e observação estão ligados ao commit e às fontes atuais. Percorreu as cinco ferramentas, confirmou a transposição para JSON e a criação de uma segunda nota, contou as frequências após navegar, pesquisou `b?ta` e saltou para a segunda linha da origem. Preparou `Ola Ada!` e `Destino: Porto.`, aplicou, desfez e refez o resultado e guardou `tmp:carta.txt`, terminando com `echo Workflows-ok`.

Conservam-se **nove PNG originais**, 25 máscaras de texto, nove máscaras do ponteiro e cinco amostras das barras revalidadas independentemente. Os nove originais foram inspecionados diretamente. Duas amostras adicionais, obtidas entre apagar e redesenhar o ponteiro, foram recusadas pelo helper herdado e conservadas com os seus motivos; não contam como capturas aceites. Nenhuma imagem foi editada ou gerada.

A consola mede **134 LOAD +4 páginas de stack principal +1 DDENV =139/140**, com uma página de margem. O shell continua em 99/100. Só o ELF da consola e o arquivo que o contém mudaram; os outros 24 ELFs de staging, kernel, bootloader e init separado são idênticos à U75. Os 34 controlos de reservas locais emitidas passaram; não são prova de todas as cadeias de chamadas. O disco de demonstração só recebeu a escrita de arranque P27 já existente; os novos textos são guardados em RAM.

O primeiro link da biblioteca de testes falhou quando o volume ficou cheio. Preservaram-se os diagnósticos, removeram-se apenas temporários gerados dessa compilação e arquivaram-se caches de metadados regeneráveis para permitir a repetição. A nova compilação passou; os três caches foram restaurados com os hashes originais e as suas cópias temporárias removidas. Fontes e evidência nativa foram preservadas.

Âmbito nativo: QEMU10.0.13 TCG CPUmax, smp1, Bochs800×600, icount shift3,sleep=on; teclado/rato físicos, até quatro caracteres e 12 bytes Set2 por lote, com pacing por relatório completo. Mantêm-se os limites herdados de entrada sem pacing e de perfis de relógio alternativos. Não há alegação de hardware, KVM ou persistência entre arranques.

Os seis gates são exigidos no commit limpo de entrega por `python3 -B kernel/logs/u76/verify-delivery.py`: suite selecionada, duas configurações Cargo, ABI, manifesto e os seis hashes dos ficheiros preservados. O recibo com HEAD e códigos de saída fica fora da árvore em `/workspace/scratch/u76-prepush-receipt.json`.

Capturas originais:

- [signed-chart.png](../kernel/logs/u76/tcg/signed-chart.png)
- [table-json-transposed.png](../kernel/logs/u76/tcg/table-json-transposed.png)
- [table-report-note.png](../kernel/logs/u76/tcg/table-report-note.png)
- [document-metrics.png](../kernel/logs/u76/tcg/document-metrics.png)
- [document-frequencies.png](../kernel/logs/u76/tcg/document-frequencies.png)
- [pattern-results.png](../kernel/logs/u76/tcg/pattern-results.png)
- [pattern-source-jump.png](../kernel/logs/u76/tcg/pattern-source-jump.png)
- [template-preview.png](../kernel/logs/u76/tcg/template-preview.png)
- [template-saved-ram.png](../kernel/logs/u76/tcg/template-saved-ram.png)

[Manifesto de evidência](../kernel/logs/u76/validation.json) e [sidecar](../kernel/logs/solo-integration/u76.cmd.txt).
