# U64 — Documentos em separadores

Notas admite quatro documentos abertos. Cada separador preserva texto, cursor,
seleção, pesquisa, nome, revisão guardada e conclusão de gravação. A área de
transferência é partilhada entre os documentos da aplicação.

| Ação | Controlo |
| --- | --- |
| Novo separador | Ctrl+T ou botão + |
| Alternar separador | Ctrl+Tab, Ctrl+Shift+Tab ou clique no nome |
| Fechar documento | Ctrl+W ou x do separador; alterações pedem confirmação |
| Guardar cópia na RAM | Ctrl+S / Guardar como |
| Limpar o documento atual | Ctrl+N / Limpar; alterações pedem confirmação |
| Abrir texto de Ficheiros | A cópia abre num novo separador |

O fecho de um separador em gravação é recusado. A troca para outro separador
continua disponível: a conclusão atualiza o documento que submeteu a cópia.
A capacidade cheia recusa o novo documento sem substituir notas existentes.
Ao fechar o último documento, fica uma nova nota vazia. Fechar a vista da
aplicação preserva os seus separadores, como os restantes modelos da sessão.

O histórico usa 33 estados residentes partilhados, incluindo o estado atual de
cada documento. Um documento isolado conserva até 32 passos. Com várias notas,
os limites das cadeias de desfazer/refazer mais antigos são libertados conforme
necessário; os estados atuais nunca são removidos por pressão no histórico.
Cada documento desfaz apenas as suas próprias edições.

`notebook.rs` guarda os rascunhos inativos; `edit_history.rs` gere o orçamento
partilhado; `Notes` troca os campos residentes sem criar uma cópia automática
de 1 KiB. O encaminhamento e as confirmações permanecem em `Workspace`.
A vista de edição tem 14 linhas; estado e pesquisa mantêm a área inferior.
Os modelos continuam separados dos temas e da sessão gráfica.

Os documentos, preferências e ficheiros de Notas continuam na RAM desta sessão.
Guardar cria um nome novo; nomes existentes são recusados pelo SDK. Uma cópia
aberta de Ficheiros mantém o ficheiro original. O histórico de notificações
abre a aplicação Notas e mantém a seleção atual dos separadores.

## Validação

[validation.json](../kernel/logs/u64/validation.json) conserva os resultados e
as referências às fontes e artefactos. Os comandos são
`tools/check-u64-host.py`, `tools/run-u64-tcg.py` e os testemunhos `r_u64`.

- Produção: 143 testes, incluindo 13 casos novos de documentos, histórico,
  gravações em segundo plano, fecho, capacidade e rasterização nos dois temas.
- SDK: 178 casos; processos: 71; lançamento: 113. Regressão selecionada: 674 casos.
  As 43 exclusões herdadas foram reproduzidas no mesmo executável sobre as fontes
  atuais e anteriores à U64; não é uma compilação independente da versão anterior.
- As duas compilações obrigatórias e a verificação ABI de 105 transições passaram.
- O percurso QEMU TCG passou no commit limpo `b51c79a4f`, com teclado e rato reais:
  guardar A e mudar para B no mesmo lote, cópia entre notas, desfazer/refazer
  independente, cancelar e confirmar fecho, adicionar com o rato, importar os
  49 bytes reais de `hello.txt`, recusar a quinta nota e mudar de tema.
- A linha incompleta `echo Tabs-` foi preservada e completou `Tabs-ok`. A leitura
  final do ficheiro devolveu exatamente `Alpha`, cinco bytes; a extração conserva
  os offsets na resposta original e o PID da saída confirmada.
- Quatro capturas VGA originais, 11 verificações de texto por máscaras reais
  das fontes e verificação das máscaras do ponteiro.

Uma verificação adicional reproduziu a pesquisa que transitava de um separador
fechado para uma nota nova (142 casos passaram e um falhou). A correção passou
os 143 casos e também protege a criação de uma linha de histórico sem estado
anterior. A primeira execução nativa foi interrompida para incluir esta correção;
o seu veredicto BOUND foi conservado.

Outra execução conserva BOUND porque as oito amostras do ponteiro foram obtidas
antes do redesenho final do tema escuro. Quatro textos dessa imagem foram
verificados separadamente, sem atribuir crédito ao ponteiro. A repetição completa
passou depois de o guião esperar por novas posições efetivamente desenhadas,
com o mesmo ELF da consola e o mesmo limite de oito amostras.

A consola usa 51 dos 60 slots reservados: 46 páginas LOAD, quatro de stack e uma
DDENV. Não há novo TCB, protocolo ou alteração do kernel. Os prólogos observados
não constituem uma prova completa de stack. A única diferença no disco de
arranque é o padrão de scratch D2/D3 existente nos bytes 2560–3072.
Os cenários nativos completos anteriores não foram repetidos; os seus modelos
integram o gate de produção desta fase. A evidência nativa é QEMU TCG, CPU max,
SMP 1; não há uma afirmação de desempenho ou de execução em hardware.

Capturas originais: [gravação em segundo plano](../kernel/logs/u64/tcg/notebook-background-save-light.png),
[proteção de fecho](../kernel/logs/u64/tcg/notebook-close-protection.png),
[importação](../kernel/logs/u64/tcg/notebook-import-light.png) e
[quatro separadores no tema escuro](../kernel/logs/u64/tcg/notebook-four-tabs-dark.png).
