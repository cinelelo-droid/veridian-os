# U74 — Cinco utilitários nativos do ambiente

As cinco ferramentas abrem na **Oficina (Ctrl+E)**. Modelos limitados, controlador e apresentação ficam separados em `calendar`, `snippets`, `data_codec`, `finance`, `layout_library`, `essentials` e `essentials_view`. São funcionalidades ring-3 do domínio gráfico existente; não acrescentam ABI, IPC, grants, processos ou reservas.

## Calendário e agenda

**Agenda: calendario e compromissos** oferece calendário gregoriano entre 1600 e 9999, com semanas a começar à segunda-feira e navegação mensal que ajusta o dia quando necessário. A data inicial é explicitamente 2026-01-01; não lê o relógio real nem agenda alarmes. Clicar num dia atualiza o campo de data. Tab muda entre data e título. Enter no campo de data valida-a; no título, acrescenta o compromisso.

A agenda admite 16 compromissos de 48 caracteres ASCII, ordenados por data. As setas percorrem todos os compromissos, incluindo os de outros meses. Os pontos no calendário assinalam dias com compromissos. **Editar** prepara a data e o título do compromisso selecionado; **Guardar** confirma e Esc cancela. A edição conserva o estado de conclusão e reposiciona o compromisso na ordem cronológica. Concluir e apagar ficam bloqueados durante essa edição. Apagar requer confirmação através de uma segunda ativação, cancelada por navegação ou edição de campos.

**Copiar agenda** produz texto `AAAA-MM-DD [ ] titulo`, uma linha por compromisso. Os 16 títulos máximos cabem exatamente em 1024 bytes, incluindo quebras finais. Cola numa nota e usa o fluxo existente de gravação em RAM. **Importar nota** valida datas, marcadores, ordem e capacidade de todas as linhas antes de substituir entradas. Substituir uma agenda não vazia requer confirmar os mesmos bytes numa segunda importação. Não há importação parcial. Os dados são voláteis.

## Biblioteca de trechos

**Notas: biblioteca de trechos** conserva oito cópias nomeadas, independentes do histórico temporário da área de transferência. Cada nome admite 24 caracteres ASCII; os nomes são únicos sem distinguir maiúsculas. **Capturar nota** usa a seleção atual, ou toda a nota se não houver seleção, até 256 bytes. **Atualizar** substitui explicitamente o trecho selecionado; **Renomear** altera o nome. A lista pode ser percorrida com setas; os textos são apresentados recortados à coluna disponível.

**Inserir** substitui a seleção de destino ou insere no cursor, numa etapa de desfazer, verificando proteção, gravação pendente e capacidade antes de alterar a nota. **Copiar trecho** usa a área de transferência partilhada. Apagar exige uma segunda ativação; alterar o campo ou a seleção cancela a confirmação. A biblioteca permanece apenas nesta sessão.

## Conversão de dados

**Dados: Base64, hexadecimal e URL** captura a nota ativa e prepara uma saída de até 1024 bytes. Formato e direção são independentes. Enter ou **Converter** prepara; **Aplicar** é uma ação separada e exige a mesma identidade e revisão de origem, ainda ativa e editável. Reabrir ou **Reler nota** recaptura a origem. Mudar formato ou direção elimina o resultado anterior.

Base64 segue RFC 4648, exige grupos completos e padding explícito e rejeita bits de padding não canónicos e espaços. Hexadecimal aceita espaços ASCII entre dígitos; recusa pares incompletos e prefixos `0x`. URL usa escapes percentuais, deixa os caracteres não reservados sem alteração e conserva `+` literalmente; não é a codificação de formulários. Erros indicam o byte e eliminam saídas parciais. Os dados podem conter qualquer byte no modelo; saídas binárias são inspecionadas em hexadecimal e não podem ser aplicadas ou copiadas como texto para Notas. Não há execução ou acesso à rede.

## Cálculo financeiro

**Calculo: financas e reparticoes** calcula acrescentar/retirar IVA, desconto, margem sobre venda e divisão em partes. O primeiro campo é o montante; o segundo é uma percentagem ou o número inteiro de partes. Usa ponto e até duas casas decimais, sem sinais ou separadores de milhares. Não faz conversão de moedas, previsões ou cálculo de empréstimos.

Os valores são inteiros de 64 bits em cêntimos. Os produtos intermédios usam 128 bits e taxas limitadas; overflow recusa o resultado. As percentagens têm duas casas. IVA admite 0–10000%, desconto 0–100% e margem 0–menos de 100%. Arredonda meio cêntimo para cima. A divisão admite 1–999 partes, mostra a base e quantas partes recebem mais um cêntimo, conservando exatamente o total. O resumo pode ser copiado ou aberto numa nova nota; um caderno cheio recusa a criação sem substituir notas existentes. Alterar campos ou operação invalida o resultado.

## Layouts de trabalho

**Ambiente: layouts de trabalho** guarda quatro disposições nomeadas: espaço atual, pertença das sete vistas aos quatro espaços, estados aberta/minimizada/fechada, maximização, foco e ordem recente. **Guardar layout** captura a disposição atual; substituir uma posição exige segunda ativação. Há renomeação e eliminação confirmada. Ctrl+S guarda e Enter aplica.

Aplicar recupera a disposição e o foco, fecha a Oficina e preserva os modelos das aplicações, documentos, revisões, operações de I/O, nomes de espaços e preferências visuais atuais. Uma vista é uma apresentação do modelo existente; fechar ou reabrir a vista não cria outro processo. Os layouts não contêm os documentos e não sobrevivem ao reinício. Não substituem os perfis visuais nem a exportação de configurações da U73.

## Manutenção e extensão

Cada modelo gere os seus próprios limites e rascunhos. `essentials` traduz eventos em chamadas de modelos e efeitos explícitos; `essentials_view` só desenha através dos papéis de cor e controlos existentes. A agenda, a biblioteca e os layouts não têm acesso aos trabalhadores de I/O. `Session::capture_arrangement` e `restore_arrangement` delimitam a disposição das vistas, mantendo os campos privados do modelo de sessão.

Uma ferramenta nova acrescenta o seu identificador ao fim do catálogo e integra modelo, eventos, apresentação e testes, sem alterar os ordinais anteriores. As mutações de notas reutilizam a validação de documentos, identidades e revisões. Saídas grandes ficam em armazenamento residente. O fornecedor tem uma stack automática de uma página: alterações ao despacho devem ser verificadas no ELF emitido e novamente no replay nativo, sem aumentar silenciosamente reservas ou grants.

## Verificação

`python3 -B tools/check-u74-host.py --output-dir <scratch>` executa os modelos reais e todas as regressões gráficas anteriores. O filtro opcional `--test-filter u74::` serve para desenvolvimento; a entrega executa a suite sem filtro. `tools/check-u74-stack.py` verifica reservas locais emitidas no ELF, sem alegar prova de todas as cadeias de chamadas. `tools/run-u74-tcg.py` percorre os cinco fluxos por teclado e rato físicos e retém os PNG originais.

A evidência nativa fica limitada a QEMU 10.0.13 TCG, CPU max, um vCPU, Bochs 800×600 e `-icount shift=3,sleep=on`. Os problemas dos perfis de relógio alternativos e do teclado físico sem pacing, registados nas fases anteriores, continuam fora da alegação. Não há alegação de hardware, KVM, alarmes RTC ou persistência entre arranques. Os resultados medidos estão registados em `kernel/logs/u74/validation.json` e no sidecar da fase.

## Resultado registado

A suite gráfica completa passou **412/0**: 371 regressões anteriores e 41 testes novos dos modelos, controladores e apresentação. SDK178/0, processos71/0 e lançamento113/0 também passaram. A compilação nova da biblioteca de 16217 testes executou **696 selecionados/0**, com as mesmas 43 exclusões herdadas; a suite completa não foi executada. Os 50 testes dos observadores, as duas configurações Cargo, o guardião ABI de 105 transições, o manifesto de 27 membros, os 11906 bytes de fontes, o formato de 10 ficheiros e os seis ficheiros preservados passaram.

O replay nativo aprovado parte de `e6c3e6f06a52de54ff9a4e99de03c5558b52ae61`, com árvore limpa e **224 inputs** correspondentes às fontes entregues. Conserva **11 PNG originais**, **26 máscaras de texto** e **11 máscaras do ponteiro**, verificadas novamente e acompanhadas pelo recibo da inspeção visual. O ensaio cria e insere um trecho, converte e aplica Base64, calcula IVA e cria o relatório, acrescenta e conclui um compromisso, guarda a agenda em `tmp:agenda.txt` e recupera a vista Notas depois de mudar para Terminal através de um layout guardado. As capturas nativas são do tema claro; os dois temas são exercitados nos testes de apresentação.

A consola mede **123 LOAD +4 páginas de stack principal +1 DDENV = 128/140**, com **12 páginas de margem**. A reserva e a stack automática de uma página do fornecedor não foram aumentadas. O shell mantém 99/100. Dos 25 ELFs de staging, só `console.elf` mudou face à U73; o init separado é idêntico, para 26 ELFs no conjunto. O disco mantém apenas a escrita do setor de arranque P27 já estabelecida. Kernel, ABI, grants e trabalhadores de I/O permanecem preservados.

O primeiro replay encontrou um erro no contrato de Enter do novo controlador: o teclado físico envia LF (10), enquanto as branches novas aceitavam apenas CR (13). Corrigiram-se as três branches para aceitar ambos. Uma regressão usa o descodificador real, incluindo Enter numérico, e verifica as cinco ferramentas; o controlo negativo falha com o controlador anterior. O replay interrompido, UART, ELF e capturas permanecem nos findings.

A revisão da apresentação encontrou fundos de texto inconsistentes nas linhas não selecionadas. A correção usa a mesma superfície temática dos controlos e o replay verifica também uma posição vazia não selecionada do catálogo de layouts. A primeira suite gráfica de 411/0, anterior à correção visual, conserva-se separadamente; a suite completa e o replay da entrega usam a correção. A revisão geométrica separou também o cabeçalho e o botão Editar do campo de título da agenda; uma regressão verifica que as áreas interativas não se sobrepõem. A compilação nativa de desenvolvimento interrompida antes de iniciar QEMU conserva-se como ensaio incompleto, sem alegação de arranque. A falta de espaço do executor interrompeu uma compilação de host e um gate Cargo; os erros originais ficam nos findings. Cópias antigas de fontes foram arquivadas, com cada ficheiro verificado por SHA-256 antes de retirar as cópias duplicadas, e as verificações foram repetidas.

Capturas originais:

- [notes-snippet-library.png](../kernel/logs/u74/tcg/notes-snippet-library.png)
- [notes-snippet-inserted.png](../kernel/logs/u74/tcg/notes-snippet-inserted.png)
- [data-base64-preview.png](../kernel/logs/u74/tcg/data-base64-preview.png)
- [data-base64-applied.png](../kernel/logs/u74/tcg/data-base64-applied.png)
- [finance-tax-calculation.png](../kernel/logs/u74/tcg/finance-tax-calculation.png)
- [finance-report-note.png](../kernel/logs/u74/tcg/finance-report-note.png)
- [calendar-appointment.png](../kernel/logs/u74/tcg/calendar-appointment.png)
- [calendar-completed.png](../kernel/logs/u74/tcg/calendar-completed.png)
- [agenda-saved-ram.png](../kernel/logs/u74/tcg/agenda-saved-ram.png)
- [desktop-layout-library.png](../kernel/logs/u74/tcg/desktop-layout-library.png)
- [desktop-layout-restored.png](../kernel/logs/u74/tcg/desktop-layout-restored.png)

[Manifesto de evidência](../kernel/logs/u74/validation.json) e [sidecar](../kernel/logs/solo-integration/u74.cmd.txt). `python3 -B kernel/logs/u74/verify-delivery.py` verifica hashes e volta a executar os seis gates numa árvore limpa; o recibo do HEAD final fica em `/workspace/scratch/u74-prepush-receipt.json`.
