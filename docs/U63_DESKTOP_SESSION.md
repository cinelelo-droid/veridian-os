# U63 — Sessão gráfica nativa

A sessão passa a controlar as vistas das seis aplicações integradas. Os modelos
continuam residentes na consola: fechar uma vista preserva rascunhos, histórico
de edição e a linha incompleta do terminal.

| Controlo | Resultado |
| --- | --- |
| Botão vermelho da moldura | Fecha a vista; mostra outra vista aberta ou a secretária |
| Botão amarelo | Minimiza; restaura pelo dock ou pela vista geral |
| Botão verde | Alterna a moldura entre tamanho inicial e área de trabalho |
| F10 / nome da aplicação na barra / pesquisa “windows” | Vista geral, com estado e rascunhos alterados |
| F11 / contador na barra / pesquisa “notifications” | Histórico dos resultados de operações |
| Setas / Tab / Enter / Esc | Seleciona, abre ou regressa nos painéis |
| Espaço nas notificações | Marca apenas a notificação selecionada como lida |

O dock distingue vistas abertas, minimizadas e fechadas. Sem vistas visíveis,
a secretária oferece F8 para procurar aplicações. As teclas físicas ficam
capturadas nessa secretária e nos painéis. A entrada série mantém o caminho
existente para abrir o terminal.

As notificações surgem após aceitar uma conclusão identificada de gravação ou
remoção. Incluem o nome, resultado e estado de leitura. Uma recusa ou resultado
incerto mantém a explicação original do SDK; não é convertido em sucesso.
O aviso pode ser fechado ou aberto para consultar o histórico. Os botões
“Marcar lidas” e “Limpar lidas” nunca alteram ficheiros.

O histórico retém 12 entradas, com sequência estável, e conta entradas que saíram
por falta de espaço. A seleção acompanha a identidade da entrada quando chega
um novo resultado. Estado da sessão, histórico e temas perdem-se ao reiniciar;
os ficheiros de Notas continuam exclusivamente na RAM.

## Estrutura e limites

`session.rs` contém o ciclo de vida e a ordem das vistas; `activity.rs` guarda
apenas metadados; `session_view.rs` apresenta os painéis. `Workspace` conserva
a propriedade dos modelos e encaminha intenções. O catálogo partilhado fornece
atalhos, pesquisa e ícones. Os pintores usam as cores semânticas dos temas.

Continua a existir uma vista de aplicação visível de cada vez, com sobreposições
globais. A moldura expandida ocupa a área de trabalho de 800×600, mantendo o
conteúdo existente de 736×400; não há reposicionamento ou redimensionamento livre.
Fechar uma vista não termina um processo nem descarta um rascunho. As notificações
cobrem operações de documentos da interface, não todos os eventos do sistema.

## Validação

O gate de produção é `tools/check-u63-host.py`; o percurso QEMU é
`tools/run-u63-tcg.py`. Resultados, fontes identificadas e capturas VGA originais
estao registados em [validation.json](../kernel/logs/u63/validation.json).


A producao passou 130 testes de modelos, encaminhamento e rasterizacao; os gates
SDK, processos e lancamento passaram 178, 71 e 113 casos. A regressao selecionada
passou 670 casos, com 43 exclusoes herdadas reproduzidas no mesmo executavel
sobre as fontes atuais e anteriores a U63. As duas compilacoes obrigatorias e
as 105 transicoes da verificacao ABI passaram.

O percurso QEMU TCG passou no commit limpo `76cbbabe3`: minimizar/restaurar,
expandir/repor a moldura, fechar/reabrir o rascunho, secretária vazia, notificacoes
reais de gravacao e recusa, leitura/limpeza do historico e tema escuro. O comando
incompleto `echo Session-` foi preservado; as teclas `bad` na secretária nao
entraram nele. A leitura final confirmou o ficheiro original de 13 bytes,
conservando um rascunho posterior de 14 bytes.

Foram retidas seis capturas VGA originais, 12 verificacoes de texto por mascara
real das fontes e as mascaras do ponteiro. A primeira tentativa conserva o
veredicto BOUND devido a uma tecla QMP nao convertida pelo guiao. A repeticao
completa passou com o mesmo ELF da consola. As tentativas intermédias de captura
tambem foram conservadas. Os cenarios nativos completos das fases anteriores
nao foram repetidos; os seus modelos de producao integram o gate host desta fase.

A consola ocupa 49 dos 60 slots reservados (44 paginas LOAD, quatro de stack e
uma DDENV). Os prologos observados nao constituem uma prova completa de stack.
A unica diferenca no disco de arranque e o padrao de scratch D2/D3 existente,
verificado no intervalo de bytes 2560–3072. Nao ha um novo escritor de disco.

Nos registos, `[SESSION] visible` identifica a vista apresentada, com zero para
a secretária. O marcador legado `[DESKTOP] visible app` conserva o identificador
do ultimo modelo ativo.

Capturas originais: [vista geral](../kernel/logs/u63/tcg/session-overview-light.png),
[notificacoes](../kernel/logs/u63/tcg/session-notifications-light.png),
[secretária](../kernel/logs/u63/tcg/session-desktop-light.png) e
[tema escuro](../kernel/logs/u63/tcg/session-notifications-empty-dark.png).
