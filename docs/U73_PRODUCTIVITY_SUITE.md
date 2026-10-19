# U73 — Cinco ferramentas nativas de produtividade

Esta fase acrescenta cinco ferramentas à **Oficina (Ctrl+E)**. Os modelos são limitados, independentes do desenho e sem IPC. O controlador converte eventos em alterações de modelos; a apresentação usa os temas existentes. Kernel, ABI, grants, reserva de páginas e trabalhadores de I/O permanecem preservados.

## 1. Quadro de tarefas Markdown

**Notas: quadro de tarefas** carrega a nota atual num rascunho de até 1024 bytes. Reconhece até 32 linhas que começam por `- [ ] `, `- [x] `, `- [X] ` ou as variantes com `*`. Ignora tarefas dentro de blocos delimitados por três backticks no início da linha. O restante texto é conservado.

O campo superior aceita títulos ASCII de até 128 bytes. Enter ou **+ Tarefa** acrescenta uma tarefa no fim, introduzindo uma quebra quando necessário. **Editar título** carrega a tarefa selecionada; Enter confirma e Esc cancela. Durante a edição, a seleção não muda e aplicar, filtrar ou remover é recusado até confirmar ou cancelar. Títulos existentes maiores continuam visíveis e podem ser concluídos; a edição não os trunca. **Concluir** alterna o estado, **Apagar tarefa** remove a linha e **Filtro** percorre todas/abertas/feitas. A contagem mostra o progresso completo, incluindo tarefas ocultas pelo filtro.

**Aplicar**, ou Ctrl+S dentro da ferramenta, substitui a nota numa etapa de desfazer. Rascunhos não aplicados são descartados ao reabrir a ferramenta ou reler a nota. Esc fora da edição regressa ao catálogo.

## 2. Explorador e formatador JSON

**Notas: explorar e formatar JSON** valida até 1024 bytes, 96 valores e 16 níveis de profundidade abaixo da raiz. O parser iterativo usa índices de pais limitados e não faz chamadas recursivas. A árvore mostra chaves, tipos e valores originais, com navegação por setas e PageUp/PageDown. Os erros indicam a posição em bytes. Objetos, listas, números, textos, booleanos e null seguem a gramática JSON; textos usam ASCII e escapes Unicode, exigindo pares de surrogate válidos. Chaves duplicadas são preservadas. Não há avaliação de código nem conversão de números em ponto flutuante.

**Formatar** prepara indentação de dois espaços; **Compactar** remove espaços fora de textos. Ambas preservam exatamente os números e os escapes de texto. A saída tem pré-visualização percorrível e pode ser copiada. **Ver árvore/Ver saída** muda a apresentação. **Copiar valor** copia o valor completo selecionado; **Ver origem** fecha o painel e seleciona o intervalo original na nota. A aplicação exige uma formatação completa que caiba nos 1024 bytes e mantém uma etapa de desfazer. Uma falha de capacidade desativa a aplicação da saída parcial.

## 3. Integração de diferenças entre notas

**Notas: integrar diferenças entre notas** usa a nota atual como destino e outra nota aberta como referência imutável. **Outra referência** percorre os outros separadores e volta a preparar o rascunho. Compara até 64 linhas de cada lado através de uma subsequência comum mais longa; inserções e remoções não deslocam todas as diferenças seguintes. A presença da quebra final também conta como diferença.

A lista mostra o primeiro trecho do destino à esquerda e da referência à direita. **Ver trecho** apresenta as linhas do bloco selecionado, as contagens de bytes e navegação por páginas; textos longos são recortados à largura das colunas. **Integrar** aceita o bloco inteiro no rascunho e recalcula as diferenças restantes. Não altera a referência nem a nota atual. **Aplicar** grava o rascunho numa única etapa de desfazer. Uma mudança posterior à referência não altera a captura já preparada. Capacidade e número de linhas são validados antes de aceitar um bloco.

## 4. Substituição transacional entre separadores

**Notas: substituir em todos os separadores** admite pesquisa ASCII de até 64 bytes e substituição de até 128 bytes, incluindo a substituição vazia. Tab ou rato muda de campo. O botão **Caixa** escolhe comparação exata ou sem distinguir maiúsculas. As ocorrências não se sobrepõem.

Enter ou **Preparar plano** calcula os resultados completos dos quatro separadores, com contagens e indicação de quais seriam alterados. Nenhuma nota muda nesta etapa. Antes de aplicar, valida novamente o conjunto de separadores, identidades e revisões de todas as notas, além da proteção e gravação pendente das notas que mudariam. Se uma validação falhar, nenhuma nota é alterada. O commit corre no fornecedor gráfico serializado, sem I/O, callbacks ou alocação entre alterações. Mantém o separador ativo e permite desfazer uma etapa em cada nota alterada; o histórico continua com o limite partilhado existente de 32 estados. Editar os campos invalida o plano anterior.

## 5. Configurações portáteis do ambiente

**Ambiente: configurações portáteis** exporta a configuração visual efetivamente aplicada, os quatro perfis guardados e os quatro nomes de espaços. O formato textual versionado começa por `VERIDIAN-DESKTOP 1`. Não inclui documentos, conteúdo da área de transferência, processos ou posições de aplicações. Os nomes admitem 1–24 caracteres ASCII visíveis, não só espaços. Campos, ordem, versão, temas e realces são validados integralmente.

**Copiar pacote** usa a área de transferência e **Nova nota** cria um novo separador, recusando um caderno cheio sem substituir documentos. F7 abre Notas para ver o novo separador. Essa nota pode ser guardada pelo fluxo existente de Notas, exclusivamente em `tmp:` RAM. **Ler nota atual** prepara uma importação e apresenta nomes de espaços e perfis; **Aplicar** altera os campos visuais e nomes em conjunto. A importação preserva vistas, foco e documentos. Uma leitura inválida elimina a importação anterior e bloqueia aplicar. Não há persistência automática nem recuperação depois de reiniciar.

## Segurança de edição e manutenção

`note_guard` centraliza a identidade estável de separador e a revisão. Os rascunhos do quadro, JSON e integração exigem a origem ainda aberta e ativa, sem alterações, sem proteção e sem gravação pendente. Um separador fechado e reutilizado não passa essa validação. Os modelos `task_board`, `json_tree`, `note_merge`, `notebook_replace` e `desktop_preset` mantêm as regras de cada ferramenta. `productivity` encaminha eventos e efeitos; `productivity_view` desenha. `input_field` oferece recorte, deslocação horizontal e cursor para os campos limitados. Os cinco identificadores do catálogo foram acrescentados ao fim, mantendo os 21 anteriores.

## Reprodução e evidência

`python3 -B tools/check-u73-host.py --output-dir <scratch>` executa os modelos reais e as regressões gráficas herdadas. O filtro `--test-filter u73::` serve apenas para desenvolvimento; a entrega usa a suite sem filtro. `tools/run-u73-tcg.py` observa os cinco fluxos através do teclado e rato nativos e conserva os PNG originais. A alegação nativa fica limitada a QEMU TCG, Bochs 800×600 e um vCPU. O pacing por relatório completo não resolve a limitação herdada de teclado físico a velocidade arbitrária.

Os resultados medidos, comandos, hashes, contagens de páginas e capturas ficam em `kernel/logs/u73/validation.json` e no [sidecar](../kernel/logs/solo-integration/u73.cmd.txt), depois da validação da entrega. A suite completa de invariantes de fonte não é alegada quando apenas o subconjunto herdado é executado.

## Correção da stack do fornecedor gráfico

A primeira execução nativa, no commit `f1039bf75916c946c13d2590c3830ae052178a4d`, terminou com uma page fault ring-3 no despacho de ações da ferramenta de tarefas, antes de qualquer captura aceite. O fornecedor usa uma stack automática de uma página; o despacho novo reservava 2056 bytes locais em cima das chamadas existentes. Os testes de host não reproduziam esse limite.

A correção mantém os rascunhos e a exportação em armazenamento residente, usa um parser JSON iterativo com pais limitados e separa o despacho modal das funções antigas com temporários grandes. Não aumenta stacks, reservas, grants ou ABI. `tools/check-u73-stack.py` recusa o ELF original e verifica limites nas reservas locais emitidas no ELF novo; não alega uma prova da stack completa de todos os caminhos. O replay nativo é repetido integralmente após a correção. A evidência conserva o ELF, a falha original, a UART, os metadados e o controlo negativo.

O replay seguinte completou a gravação de `desk.txt`, mas a última máscara de texto ainda procurava o nome na posição anterior aos separadores: y=118, em vez do y=150 usado pelo modelo atual de Notas. Corrigiu-se apenas o observador, acrescentou-se uma regressão da coordenada e repetiu-se o replay. O PNG original, a falha e os metadados desse observador são conservados em `findings/title-mask/`.

Os perfis exploratórios de relógio TCG não fazem parte da alegação de entrega: o arranque sem `icount` foi interrompido antes de observar userland; com `icount=auto`, o kernel terminou com `LAPIC timer not calibrated before setup!` em `kernel/src/arch/x86_64/smp.rs:774`. Os comandos, metadados e UART são conservados para auditoria. Kernel e serviços não foram alterados. A entrega exige o perfil fixo `-icount shift=3,sleep=on`, um vCPU e a topologia QEMU declarada no recibo.

## Resultado registado

GUI: **371/0** (333 regressões herdadas e 38 novas); SDK 178/0, processos 71/0 e lançamento 113/0. Compilação nova do crate de 16217 testes: **696 selecionados/0**, com as mesmas 43 exclusões herdadas; a suite completa não foi executada. Os 46 testes dos observadores, as duas configurações Cargo, o guardião ABI de 105 transições, o manifesto de 27 membros, os 11906 bytes de fontes, o formato de 11 ficheiros e os seis ficheiros preservados passam.

O replay QEMU TCG parte de `dc0806aa09fcf6a6b1d5926b2dd5a1fd77626edc`, com árvore limpa e 215 inputs correspondentes às fontes entregues. Conserva 12 PNG originais, 30 máscaras de texto e 12 máscaras do ponteiro verificadas novamente. O pacote `desk.txt` foi gravado exclusivamente em RAM depois de exportar e reimportar configurações entre os temas escuro e claro.

A consola mede **83 páginas LOAD + 4 de stack principal + 1 DDENV = 88/140**, com 52 páginas de margem; a reserva não mudou. O shell mantém 99/100. Dos 25 ELFs de staging, só `console.elf` mudou em relação à U72. O ELF separado do init é idêntico (26 ELFs no conjunto). O disco mantém apenas a alteração do setor de arranque P27 já existente. Kernel, ABI, grants e trabalhadores de I/O permanecem preservados.

Capturas originais verificadas:

- [notes-task-board.png](../kernel/logs/u73/tcg/notes-task-board.png)
- [notes-tasks-applied.png](../kernel/logs/u73/tcg/notes-tasks-applied.png)
- [notes-json-tree.png](../kernel/logs/u73/tcg/notes-json-tree.png)
- [notes-json-preview.png](../kernel/logs/u73/tcg/notes-json-preview.png)
- [notes-json-applied.png](../kernel/logs/u73/tcg/notes-json-applied.png)
- [notes-merge-insertion.png](../kernel/logs/u73/tcg/notes-merge-insertion.png)
- [notes-merge-applied.png](../kernel/logs/u73/tcg/notes-merge-applied.png)
- [notes-notebook-replace-plan.png](../kernel/logs/u73/tcg/notes-notebook-replace-plan.png)
- [notes-notebook-replaced.png](../kernel/logs/u73/tcg/notes-notebook-replaced.png)
- [desktop-preset-export.png](../kernel/logs/u73/tcg/desktop-preset-export.png)
- [desktop-preset-import-preview.png](../kernel/logs/u73/tcg/desktop-preset-import-preview.png)
- [desktop-preset-saved-ram.png](../kernel/logs/u73/tcg/desktop-preset-saved-ram.png)

[Manifesto de evidência](../kernel/logs/u73/validation.json) e [registo da fase](../kernel/logs/solo-integration/u73.cmd.txt). `python3 kernel/logs/u73/verify-delivery.py` verifica os hashes e volta a executar os seis gates numa árvore limpa; o recibo com o HEAD exato da publicação fica em `/workspace/scratch/u73-prepush-receipt.json`.

A primeira suite completa encontrou uma asserção herdada que exigia exatamente 21 ferramentas. A correção verifica todos os 21 identificadores anteriores na ordem original e os testes U73 verificam as 26 entradas atuais. O resultado original 368/1 está conservado nos findings.
