# U72 — Cinco implementações do ambiente de trabalho

A fase acrescenta cinco fluxos nativos ao domínio gráfico ring-3 existente. Abrem-se em **Oficina (Ctrl+E)**, pesquisando o título da ferramenta. Os modelos não fazem IPC. As alterações conservam o kernel, a ABI congelada, os grants, os trabalhadores de I/O e a reserva explícita da consola `1200..1340`.

## 1. Quatro espaços de trabalho

**Ambiente: espaços de trabalho** organiza as sete aplicações existentes em quatro espaços: Principal, Trabalho, Estudo e Livre. Cada vista aberta ou minimizada pertence a um único espaço. O modelo da aplicação é partilhado e preservado; não se cria outro Terminal ou processo ao mudar de espaço. Abrir pelo dock ou por um atalho uma aplicação que já existe noutro espaço leva ao seu espaço. Uma vista fechada volta a abrir no espaço atual.

As setas ou os quatro cartões escolhem um espaço. **Mudar espaço** recupera a vista anteriormente focada, ou a vista aberta mais recente desse espaço; um espaço vazio apresenta a área de trabalho vazia. **Mover vista** transfere a vista ativa, incluindo o seu estado de maximização e os seus dados, para o espaço escolhido. A mudança não fecha documentos. O campo de nome e **Renomear** aceitam 1–24 caracteres ASCII visíveis. O número no menu superior identifica o espaço atual. A visão geral continua a mostrar as vistas do espaço atual.

## 2. Perfis visuais editáveis

**Ambiente: perfis visuais** oferece quatro perfis com nome: Principal, Noite, Leitura e Personalizado. Cada perfil reúne tema, cor de realce, alto contraste e cursor forte. Selecionar e editar altera um rascunho, sem mudar a aparência global. **Guardar perfil** conserva o rascunho no perfil escolhido; **Aplicar** aplica-o a todas as aplicações através do pedido de tema existente. Guardar e aplicar são ações independentes.

As setas escolhem o perfil. T muda o tema, C a cor, K o contraste e B o cursor; os mesmos controlos aceitam rato. **Usar configuração atual** copia a configuração efetivamente aplicada. Tab ou o campo do nome entra na edição do nome; Enter termina essa edição. O nome admite até 24 caracteres. **Repor perfis** recupera os quatro perfis de origem sem alterar a aparência global. Alto contraste mantém precedência sobre o realce personalizado. Os perfis duram a sessão; não são gravados no disco.

## 3. Recuperação independente de desfazer

**Notas: pontos de recuperação** mantém as quatro cópias mais recentes, com até 1024 bytes cada, número monotónico, nome e identidade do separador de origem. **Guardar ponto**, ou Ctrl+S dentro desta ferramenta, copia a nota atual sem a alterar. Fechar um separador não vazio ou confirmar a limpeza de uma nota guarda automaticamente uma cópia. Um fecho recusado por gravação pendente não cria um ponto.

**Restaurar** abre o conteúdo numa nova nota sem nome, deixando o documento original, o ponto, a área de transferência e as gravações pendentes intactos. O texto restaurado é uma etapa de desfazer e fica por guardar quando não está vazio. Um caderno com quatro notas recusa a recuperação, preservando os dados. A proteção contra edição da origem não impede criar esta cópia independente. **Apagar ponto** remove a cópia escolhida e limpa o armazenamento que fica livre. Os pontos são voláteis e não recuperam dados depois de reiniciar.

## 4. Editor transacional de tabelas CSV/TSV

**Notas: editor de tabelas CSV** carrega a nota atual numa grelha de até 16 linhas e 8 colunas. Admite vírgula, ponto e vírgula ou Tab; campos entre aspas, aspas duplicadas e quebras dentro de campos são descodificados. CRLF e CR separam linhas como LF. Linhas com menos campos ficam preenchidas com células vazias. Cada célula admite até 128 bytes, o conjunto até 1024 bytes descodificados, e o CSV de origem/final até 1024 bytes. Aspas malformadas, caracteres inválidos e falta de capacidade dão erros explícitos.

As setas escolhem a célula, PageUp/PageDown percorrem seis linhas e o movimento horizontal percorre quatro colunas de cada vez. Enter edita; Enter confirma o campo no rascunho e Tab confirma e avança. Esc cancela o campo em edição; fora dele, volta ao catálogo e descarta alterações que ainda não foram aplicadas à nota. Campos longos deslocam horizontalmente o texto e o cursor, dentro do recorte do campo.

**+ Linha**, **+ Coluna** e **Apagar linha** alteram o rascunho. **Ordenar** ordena de forma estável pela coluna escolhida, por bytes ASCII; o cabeçalho é preservado quando essa opção está ativa. O separador também define o formato de saída, permitindo converter CSV em TSV. **Reler nota** descarta o rascunho e carrega novamente com esse separador. Ctrl+N acrescenta uma linha, Ctrl+K uma coluna, Ctrl+O ordena.

**Aplicar nota**, ou Ctrl+S, serializa e substitui a nota numa única etapa de desfazer. As células são citadas quando necessário e a saída usa LF com quebra final. A formatação lexical original não é preservada; os valores das células são. Identidade ou revisão diferentes, edição protegida e serialização acima do limite recusam a aplicação sem alterar a nota. Uma leitura inválida bloqueia as mutações até se carregar uma tabela válida.

## 5. Comparação binária de capturas de ficheiros

**Ficheiros: comparar capturas binárias** exige uma leitura válida em Ficheiros. A primeira abertura fixa a captura como referência A. Depois de abrir outro ficheiro, regressar à ferramenta captura B e preserva A. **Fixar A** substitui explicitamente a referência; **Atualizar B** copia novamente a pré-visualização atual. Cada lado conserva raiz, nome, tamanho completo e os até 1024 bytes já capturados, com armazenamento independente das futuras leituras.

O resultado distingue conteúdo completo igual, diferenças conhecidas e prefixos iguais com o resto desconhecido. Prefixos iguais de ficheiros truncados nunca são apresentados como ficheiros completos iguais. Tamanhos completos diferentes provam diferença; um byte ausente apenas porque não foi capturado não é inventado como diferença. A lista mostra offsets decimais e bytes hexadecimais, incluindo bytes existentes num único ficheiro completo.

As setas percorrem as diferenças. **Ver byte** abre a página hexadecimal de B apenas se a captura atual ainda corresponde à identidade e aos bytes comparados, e se esse byte existe em B. **Copiar relatório** coloca um resumo com nomes e âmbito no histórico da área de transferência, sem editar documentos. **Limpar** apaga ambas as capturas e o relatório. A comparação não faz uma nova leitura integral nem executa conteúdo de ficheiros.

## Manutenção e reprodução

`session` gere atribuição e foco dos espaços. `visual_profiles`, `recovery`, `csv_table` e `file_compare` contêm os modelos. `desktop_suite` encaminha eventos e efeitos; `desktop_suite_view` recebe os modelos, `Pixels` e `Theme` e desenha sem os alterar. O catálogo tipado mantém os 16 identificadores anteriores e acrescenta cinco no fim. O recorte partilhado aceita superfícies dinâmicas; campos longos e composição por bandas usam o mesmo limite.

`python3 tools/check-u72-host.py --output-dir <scratch>` executa os modelos de produção, as regressões anteriores e os novos casos. `--test-filter u72::` é uma opção de desenvolvimento; a validação de entrega omite o filtro. O replay nativo, os gates, os hashes, a procura real de páginas e as capturas originais são registados na evidência e no sidecar U72. As alegações nativas ficam limitadas a QEMU TCG, Bochs 800×600 e um vCPU; a limitação herdada de entrada física sem pacing continua aberta.

## Resultado registado

GUI: **333/0**, com 287 regressões herdadas e 46 novas; SDK 178/0, processos 71/0 e lançamento 113/0. A compilação nova do crate completo contém 16217 testes; os **696 casos selecionados** passam com as mesmas 43 exclusões herdadas. A suite completa não foi executada. Os 40 testes do observador, as duas configurações Cargo, o guardião ABI de 105 transições, o manifesto de 27 membros, os 11906 bytes de fontes e os seis ficheiros preservados passam. O formato de 14 modelos/componentes/fixture foi verificado.

O replay nativo parte do commit `2f745c1eb4cd5ad11798959fa97132946f9dc2bb`, com a árvore limpa. Os 204 inputs correspondem a esse commit e às fontes entregues. Nove capturas originais verificam independentemente 27 máscaras de texto e nove máscaras do ponteiro. O observador aguarda o fim do relatório gráfico depois da confirmação de cada estado; os lotes físicos mantêm o limite de 12 bytes Set-2. Isto não resolve a limitação herdada de teclado físico sem pacing.

A consola mede **72 páginas LOAD + 4 de stack principal + 1 DDENV = 77/140**, com **63 páginas de margem**. A reserva não mudou. O shell mantém 99/100. Dos 25 ELFs na área de staging, só `console.elf` difere da U71; o ELF separado do init também é idêntico (26 ELFs no conjunto). Kernel, ABI, grants e trabalhadores de I/O permanecem preservados. O disco só difere no setor de 512 bytes da escrita de arranque P27 já existente.

Capturas originais da entrega:

- [notes-table-grid.png](../kernel/logs/u72/tcg/notes-table-grid.png)
- [notes-table-applied.png](../kernel/logs/u72/tcg/notes-table-applied.png)
- [notes-recovery-checkpoint.png](../kernel/logs/u72/tcg/notes-recovery-checkpoint.png)
- [notes-recovered-copy.png](../kernel/logs/u72/tcg/notes-recovered-copy.png)
- [desktop-empty-space.png](../kernel/logs/u72/tcg/desktop-empty-space.png)
- [desktop-moved-file-view.png](../kernel/logs/u72/tcg/desktop-moved-file-view.png)
- [desktop-dark-visual-profile.png](../kernel/logs/u72/tcg/desktop-dark-visual-profile.png)
- [files-binary-comparison.png](../kernel/logs/u72/tcg/files-binary-comparison.png)
- [files-comparison-byte-jump.png](../kernel/logs/u72/tcg/files-comparison-byte-jump.png)

[Manifesto de evidência](../kernel/logs/u72/validation.json) e [registo da fase](../kernel/logs/solo-integration/u72.cmd.txt). `python3 kernel/logs/u72/verify-delivery.py` verifica os hashes e volta a executar os seis gates numa árvore limpa. O recibo com o HEAD exato da publicação fica em `/workspace/scratch/u72-prepush-receipt.json`.

## Correções verificadas

A primeira execução dos novos testes passou 43 casos e falhou uma asserção que escolhia um pixel sem tinta do título como prova de apresentação. A asserção passou a comparar a cena real com o painel aberto e fechado; a integração já desenhava o painel. O resultado e o hash da fixture original são conservados em `findings/first-new-tests`.

A preparação das máscaras revelou texto de controlos dos perfis composto sobre a cor do painel, apesar de os botões terem outra cor. Os rótulos e valores passaram a usar o fundo real dos controlos. Uma regressão verifica a mistura dos pixels com cobertura parcial nos dois temas; a fonte anterior e o registo da correção ficam preservados.
