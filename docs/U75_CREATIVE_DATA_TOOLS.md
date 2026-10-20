# U75 — Ferramentas criativas e de dados

Cinco ferramentas novas na **Oficina (Ctrl+E)**, acrescentadas ao fim do catálogo sem mudar os identificadores anteriores. Pesquisa por `pix`, `pess`, `folha`, `transform` ou `sha` e carrega em Enter.

## Desenho de píxeis

Tela monocromática de 24×12. Clica num pixel ou move o cursor com setas e pinta com Espaço/Enter. **Ferramenta** percorre tinta, borracha, linha, retângulo e preenchimento. Linha e retângulo usam dois pontos; Esc cancela o primeiro ponto. O preenchimento troca a cor da região contígua e não usa recursão. **Desfazer/refazer** ou Ctrl+Z troca o desenho com o estado anterior; há uma etapa reversível. Limpar pede uma segunda ativação, cancelada ao desenhar, navegar ou mudar ferramenta.

**Copiar PBM** exporta PBM P1, com dimensões explícitas e 585 bytes. **Nova nota** cria uma nota separada; usa o fluxo existente de guardar para conservar o texto em RAM. **Importar nota** aceita PBM P1 24×12, espaços e comentários; valida cabeçalho, todos os pixels e ausência de dados adicionais antes de substituir o desenho. A importação também pode ser desfeita. Não há ficheiro de imagem persistente nem outra vista/processo.

## Contactos pesquisáveis

Oito contactos com nome de 24, email de 48 e telefone de 24 caracteres ASCII. O filtro de cima pesquisa os três campos sem distinguir maiúsculas. Nome obrigatório e único sem distinguir caixa. Email é opcional; valida uma parte antes/depois de @ e ausência de espaços, sem alegar validação completa RFC ou entrega de mensagens. Telefone é texto livre. O separador `|` está reservado.

**Novo** prepara um rascunho vazio. Tab percorre filtro, nome, email e telefone; clicar num campo dá-lhe foco. **Guardar** ou Enter num campo do rascunho valida e cria/atualiza. Escolhe uma linha e **Editar**, ou Enter com foco no filtro, para carregar o contacto no rascunho. Selecionar outro contacto não redireciona uma edição já preparada. Apagar exige segunda ativação; navegação e alterações dos campos cancelam-na.

**Exportar todos** copia o formato versionado `VERIDIAN-CONTACTS 1`, seguido de linhas `nome|email|telefone`. A exportação máxima cabe numa nota. **Importar nota** valida todas as linhas, limites e nomes únicos antes de alterar a agenda; substituir entradas exige confirmar exatamente os mesmos bytes. A lista e a biblioteca de trechos são independentes. Não envia emails nem faz chamadas.

## Folha com fórmulas

Dezasseis células A1:D4 com até 32 caracteres por fórmula. O separador `|` e controlos são recusados antes de guardar, conservando o rascunho e o valor anterior. Campos vazios valem zero. Aritmética de inteiros de 64 bits com `+ - * /`, sinais, parênteses até quatro níveis, referências e `SUM(A1:D4)`, `MIN` e `MAX`. Aceita `=` inicial opcional e nomes sem distinguir caixa. Divisão inteira trunca para zero. Não é uma folha decimal financeira.

Edita a célula escolhida no campo de cima e confirma com Enter/Guardar célula. Clicar noutra célula ou usar setas verticais recusa descartar um campo por guardar. Esquerda/direita editam o campo. Dependências recalculam após cada confirmação através de no máximo dezasseis passagens, sem recursão do grafo. Ciclos e células deles dependentes mostram `#CICLO`; sintaxe, overflow e divisão por zero têm estados próprios.

**Fórmula/valor** muda a apresentação. Exporta fórmulas ou valores para a área de transferência; **Nova nota** usa a apresentação escolhida. O texto tem quatro linhas e quatro campos por linha separados por `|`. Importar valida toda a estrutura antes de substituir; uma folha não vazia exige segunda importação dos mesmos bytes. Fórmulas inválidas podem ser importadas para corrigir os diagnósticos. Limpar tem confirmação distinta da importação.

## Transformar texto

Captura a seleção da nota ativa, ou toda a nota na ausência de seleção. Combina caixa original/maiúsculas/minúsculas/iniciais, prefixo de até 24 caracteres, numeração de linhas e quebra em largura de 20–100 colunas (0/vazio desliga a quebra). O prefixo repete-se nas linhas quebradas e a numeração identifica a linha original. Palavras maiores do que a largura útil são partidas. As quebras vazias e finais são conservadas.

Enter/**Pré-visualizar** prepara o resultado sem alterar a nota; as setas percorrem a saída. **Aplicar** é separado e verifica identidade, revisão, proteção, gravação pendente e capacidade de 1024 bytes antes de uma única etapa de desfazer. O texto fora da seleção é conservado. Qualquer alteração das opções invalida a saída. **Reler nota** recaptura a origem. ASCII apenas, sem normalização Unicode.

## Verificar SHA-256

Captura os bytes da nota ativa ou da pré-visualização de Ficheiros já carregada. Mostra o digest SHA-256 em duas linhas; o campo de cima admite os 64 dígitos hexadecimais esperados, sem distinguir caixa, e Enter compara. Alterar o esperado limpa a comparação anterior. A captura é estável até voltar a carregar uma origem. O resumo pode ser copiado ou aberto numa nota.

O hash de ficheiros cobre **apenas os bytes capturados** (até 1024), incluindo dados binários. Se o tamanho total for maior, o ecrã e o resumo dizem `APENAS PREFIXO` e recusam alegar verificação do ficheiro completo. Não faz leitura adicional nem substitui o cksum completo das Propriedades. SHA-256 compara bytes; não é assinatura, autenticação ou garantia sobre a origem dos dados.

## Arquitetura e limites

`pixel_studio`, `contact_book`, `worksheet`, `text_pipeline` e `data_digest` são modelos sem dispositivos ou serviços. `creative_suite` traduz eventos para efeitos explícitos; `creative_view` desenha usando temas, recorte e controlos partilhados. Saídas grandes são residentes. `input_field` usa um renderizador não genérico comum a todas as capacidades para evitar repetir o corpo de desenho.

Todos os dados são da sessão. Só os textos guardados pelo fluxo já existente de Notas ficam no tmpfs em RAM; não há persistência entre arranques. O caderno cheio recusa uma nova nota sem substituir documentos. A reserva de staging e a stack automática de uma página não foram aumentadas. Não foram acrescentados ABI, grants, I/O workers ou processos.

## Verificação

`python3 -B tools/check-u75-host.py --output-dir <scratch>` executa a suite gráfica completa e os modelos reais. O filtro opcional serve apenas para desenvolvimento. `tools/check-u75-stack.py` verifica reservas locais emitidas, sem alegar uma prova de todas as cadeias de chamadas. O replay em `tools/run-u75-tcg.py` usa teclado e rato físicos e captura os PNG originais de Bochs.

A suite gráfica completa passou **454/0**, com 412 regressões anteriores e 42 casos novos. SDK178/0, processos71/0, lançamento113/0, 57 testes dos observadores, os 11906 bytes das fontes e o formato dos nove ficheiros pequenos alterados também passaram. A compilação nova da biblioteca de 16217 testes executou **696 selecionados/0**, mantendo as mesmas 43 exclusões herdadas. A suite completa não foi executada.

Os seis gates da primeira ronda passaram: testemunhos selecionados, duas configurações Cargo, guardião ABI de 105 transições, manifesto de 27 membros e hashes dos seis ficheiros preservados. O verificador de entrega exige uma nova execução desses gates numa árvore limpa no commit final.

A consola mede **131 LOAD +4 páginas de stack principal +1 DDENV =136/140**, com quatro páginas de margem. O shell mantém 99/100. Dos 25 ELFs de staging, só a consola mudou; o init separado é idêntico à U74. As reservas locais emitidas de 27 funções passaram nos seus limites. Estes números não são uma prova de todas as cadeias de chamadas. Kernel, ABI, grants, ativos gráficos e trabalhadores de I/O permanecem preservados. A margem existente deve voltar a ser medida antes de outra expansão.

O primeiro replay completo confirmou os quatro percursos iniciais e conservou oito capturas originais, mas terminou **BOUND** ao tentar abrir o desenho. O observador enviava Ctrl+E dentro da ferramenta de contactos; esse evento é consumido pelo modal, pelo que o catálogo não abriu. A correção reabre Notas antes de usar o atalho global. Uma regressão executa o helper real do observador e verifica que a chamada anterior falha como controlo negativo. O ELF da consola é byte a byte idêntico antes e depois desta correção do observador. A revisão da captura PBM confirmou também que os 585 bytes produzem 15 linhas numa área de 14: o cursor no fim revela corretamente a linha 1. O ensaio usa Ctrl+Home seguido de End antes de verificar o cabeçalho, deixando o cursor fora dos glifos. Uma regressão usa o modelo real, o descodificador físico, os píxeis do cabeçalho e o redesenho incremental para comprovar essa navegação sem alterar bytes; o candidato anterior foi interrompido para a correção do observador. O candidato que deixou o cursor sobre P1 produziu uma imagem mas terminou BOUND na verificação dos glifos; preservam-se a falha e a correção da atualização visual anterior. O replay de entrega começa pelo desenho, conserva a nota PBM e regressa à nota original para percorrer as outras quatro ferramentas. Conservam-se o ensaio BOUND, UART, capturas, revisões visuais e metadados originais. O ensaio anterior à recusa do separador da folha foi interrompido deliberadamente e também permanece registado como incompleto.

**Cobertura nativa das cinco ferramentas verificada em duas execuções com o mesmo ELF.** O ensaio principal começou com árvore limpa em `7fa5bc11954f85dddfe9ba35e970c0c9b505e025`, confirmou nove capturas e guardou `tmp:digest.txt`; terminou BOUND na última espera porque o observador ainda exigia `pixels=0` depois de desenhar 20 píxeis. A correção altera apenas esse predicado para depender do contacto e do foco. Uma regressão executa o predicado real com diferentes estados das outras ferramentas e mostra que a condição anterior falha para os 20 píxeis efetivamente observados.

O ensaio nativo focado começou com árvore limpa em `9899860f4a6e9c112998db0867785fbaac38b2a6`, criou quatro notas, desenhou 20 píxeis, guardou o contacto, pesquisou `ada` e terminou PASS, incluindo `echo Contact-closure-ok`. Os 25 ELFs de staging e o init separado são byte a byte idênticos entre as duas execuções. Os inputs do ensaio principal estão ligados ao commit original; todos permanecem atuais exceto o único ficheiro do observador corrigido. Os 234 inputs da regressão estão ligados às fontes atuais. O manifesto conserva os dois estados reais, os scripts antes/depois e a diferença de uma única condição.

A seleção de entrega contém nove PNG do ensaio principal e a captura da pesquisa na regressão: **dez originais, 24 máscaras de texto, dez máscaras do ponteiro e 288 centros da tela** verificados independentemente. A captura adicional do contacto guardado na regressão também se conserva, com mais três máscaras de texto. Cada revisão visual identifica inspeção direta ou herança por identidade SHA-256 de um original já visto. O ensaio integral não foi reexecutado após esta última correção; não se alega PASS desse comando. A cobertura declarada é a composição explícita das duas execuções, não a reclassificação do resultado BOUND. Âmbito nativo: QEMU10 TCG CPUmax smp1 Bochs800×600 icount shift3,sleep=on; os limites herdados de teclado sem pacing e perfis de relógio alternativos mantêm-se. Não há alegação de hardware, KVM ou persistência entre arranques.

Capturas originais selecionadas:

- [pixel-drawing.png](../kernel/logs/u75/tcg/pixel-drawing.png)
- [pixel-pbm-note.png](../kernel/logs/u75/tcg/pixel-pbm-note.png)
- [text-transform-preview.png](../kernel/logs/u75/tcg/text-transform-preview.png)
- [text-transform-applied.png](../kernel/logs/u75/tcg/text-transform-applied.png)
- [data-sha256-verified.png](../kernel/logs/u75/tcg/data-sha256-verified.png)
- [data-digest-saved-ram.png](../kernel/logs/u75/tcg/data-digest-saved-ram.png)
- [worksheet-calculated.png](../kernel/logs/u75/tcg/worksheet-calculated.png)
- [worksheet-results-note.png](../kernel/logs/u75/tcg/worksheet-results-note.png)
- [contacts-saved.png](../kernel/logs/u75/tcg/contacts-saved.png)
- [contacts-search.png](../kernel/logs/u75/tcg/contacts-search.png)

[Manifesto de evidência](../kernel/logs/u75/validation.json) e [sidecar](../kernel/logs/solo-integration/u75.cmd.txt). `python3 -B kernel/logs/u75/verify-delivery.py` verifica hashes, as duas proveniências e os seis gates numa árvore limpa; o recibo do commit final fica fora da árvore em `/workspace/scratch/u75-prepush-receipt.json`.
