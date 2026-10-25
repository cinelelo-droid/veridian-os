# U84 — Organizacao de vistas

Ctrl+E abre o catalogo. Pesquisa `gestor de vistas`, `mover vistas`, `planos de foco`, `historico de disposicoes` ou `layouts portateis`. As cinco ferramentas trabalham sobre as sete vistas existentes e quatro espacos; nao sao janelas flutuantes independentes. Abrir as ferramentas conserva a disposicao corrente.

1. Gestor de vistas: pesquisa o nome sem distinguir caixa; Tab percorre todos os estados, abertas, minimizadas e fechadas. Abrir vista usa o fluxo normal da aplicacao, incluindo a primeira consulta de Ficheiros ou Processos. Minimizar, Expandir e Restaurar preparam uma alteracao para a identidade escolhida; Aplicar plano confirma-a.
2. Mover vistas em lote: Espaco ou Marcar alterna a vista selecionada. As marcas identificam apps, independentemente do filtro. Destino seguinte percorre os quatro espacos. Preparar conserva estados e expansao; Aplicar move todas as marcadas atomicamente. A vista corrente permanece quando possivel; uma vista movida para outro espaco nao conserva foco no espaco anterior. Nao e possivel marcar uma vista fechada.
3. Planos de foco: marca pelo menos uma vista do espaco corrente. Preparar foco restaura as marcadas e minimiza as outras vistas abertas desse espaco. As vistas de outros espacos e os conteudos das aplicacoes sao preservados. Todas locais marca apenas as vistas nao fechadas do espaco corrente. Desmarcar limpa a selecao.
4. Historico de disposicoes: guarda quatro alteracoes concluidas nestas ferramentas, com IDs crescentes. Prever desfazer e Prever refazer mostram a disposicao de destino; Aplicar confirma. Uma nova alteracao apos desfazer corta o ramo seguinte. Ao encher, sai a alteracao mais antiga. Uma disposicao alterada por outra via recusa o salto; o historico nao e um registo global de todas as acoes do ambiente. Limpar exige repetir, conserva o ambiente e nao reutiliza IDs.
5. Layouts portateis: Exportar nota cria um novo separador com a disposicao corrente, preservando notas anteriores. Validar nota le o texto da nota ativa e prepara a importacao inteira. Aplicar verifica a identidade/revisao da nota e a disposicao de origem. O formato nao guarda documentos, nomes de espacos, temas, historico ou permissoes. A importacao nao dispara consultas de ficheiros/processos; Abrir vista e Atualizar mantem os fluxos existentes.

O plano mostra estado anterior e seguinte, espacos anterior/seguinte (`E 1 > 2`), expansao de destino e numero de vistas alteradas. Selecionar outra linha permite rever a mesma proposta. Editar o filtro, mudar destino/marcas, cancelar ou preparar outro plano descarta a proposta anterior. Aplicar exige que a disposicao completa ainda seja a capturada, incluindo ordem e foco retidos; nao redireciona uma acao antiga para outra vista. Revisoes e IDs esgotados recusam antes de alterar o ambiente.

O formato e ASCII, ate 512 bytes, com sete linhas `view` distintas, sem campos adicionais. Espacos numeram-se de 1 a 4; IDs portateis 1..7 correspondem a Terminal, Ficheiros, Processos, Ajuda, Preferencias, Notas e Calculadora. Estado: 0 fechada, 1 aberta, 2 minimizada; expansao: 0 normal, 1 expandida. `visible=0` escolhe a secretaria vazia; outra vista visivel tem de estar aberta no espaco indicado. Exemplo minimo, com apenas Terminal aberto:

```text
VERIDIAN-LAYOUT 1
space=1
visible=1
view=1,1,1,0
view=2,1,0,0
view=3,1,0,0
view=4,1,0,0
view=5,1,0,0
view=6,1,0,0
view=7,1,0,0
```

Modelos, transacoes, serializacao, controlador e vista estao separados. Nao ha alocacao dinamica nem novos workers. O compositor agora inclui todas as disposicoes na sua chave exata de apresentacao: mover ou minimizar uma app de fundo atualiza tambem o Dock. Campos, planos e dados continuam apenas na sessao/RAM; guardar uma nota na RAM nao fornece persistencia entre arranques.

A janela de preparacao da consola passa de `1200..1340` para `1140..1340` (200 paginas). A reserva inteira de 59 slots do tmpfs move-se de `1140..1199` para `1440..1499`, abaixo do primeiro agente em 1500. A shell conserva `1340..1440`; o inventario de autoridade dos agentes conserva `1065..1112`. O [verificador de recursos](../tools/check-u84-resources.py) deriva as sobreposicoes das declaracoes e comprova que o restante codigo do loader nao mudou, para alem destes tres limites numericos e comentarios. Nao altera grants de filhos, ABI ou kernel.

Resultados medidos e imagens ficam no [manifesto de evidencias](../kernel/logs/u84/validation.json). O [verificador de entrega](../kernel/logs/u84/verify-delivery.py) volta a executar os seis controlos no HEAD final limpo, registando esse HEAD fora da arvore. Evidencia nativa apenas QEMU TCG; sem alegacoes de hardware.

A regressao completa passou com **706 testes**: 679 herdados e 27 novos, com overflow e debug assertions ativos. Inclui 1024 disposicoes geradas para roundtrip, formatos invalidos, identidade/revisao esgotadas, recusas atomicas, planos alterados, cadeia externa divergente, expulsao do historico, caderno cheio, secretaria vazia e equivalencia de pintura completa/incremental nos dois temas. A biblioteca principal foi recompilada: **16 217 casos compilados; 696 selecionados passaram**, com as mesmas 43 exclusoes herdadas. A biblioteca completa nao foi executada. Nove ficheiros selecionados passaram a verificacao de formatacao.

A imagem final utiliza **138 paginas LOAD +4 de pilha principal +1 DDENV =143/200**, deixando 57 paginas de margem de preparacao; em U83 restava uma. A shell permanece em 99/100 e tmpfs em 38/59. Nao houve aumento de pilhas nem alteracao de grants. Passaram 111 controlos de reservas locais de pilha e cinco trechos selecionados de chamadas, com limite de 1024 bytes e maximo medido de 880. Estes trechos excluem outros chamadores, registos guardados e enderecos de retorno; nao sao uma prova da pilha completa.

Dois defeitos encontrados durante a validacao estao corrigidos e retidos. `F-U84-REPAINT-1` (m): a primeira regressao terminou com 705 sucessos e um erro, por um indicador do Dock ficar antigo ao mover uma vista de fundo. A reproducao filtrada tem os seus 200 ficheiros de origem capturados; a chave exata de apresentacao corrige a invalidacao. `F-U84-STACK-1` (M): o primeiro ensaio nativo atingiu o limite de pilha em Preparar, apesar dos controlos locais terem passado. Importar, Exportar e Historico ficavam expandidos no controlador comum. Separar estes ramos reduziu a reserva local do controlador de 584 para 56 bytes. O novo limite de 128 recusa o ELF que falhou; a imagem, comando, logs, 315 origens e correcao estao conservados. O ensaio nativo final passou com a pilha existente.

O cenario final passou em **QEMU TCG, CPU max, smp1, Bochs 800x600, icount3**, no tema claro. Criou `keep` nas Notas e deixou Ajuda ativa. Preparou e aplicou minimizar Notas, desfez, moveu Notas abertas para o espaco 2 e desfez novamente. O foco conservou Ajuda e minimizou Terminal/Notas; desfez e refez essa disposicao. Exportou o layout para uma nova nota de 127 bytes, abriu-a e validou a importacao. Aplicar voltou a minimizar Notas e repor Ajuda. A nota original conservou os quatro bytes e o cursor; o Terminal aceitou depois o comando de verificacao. As oito alteracoes/reversoes concluidas incrementaram a revisao do historico ate 8.

Foram inspecionados diretamente **8 PNGs canonicos originais**. O coletor voltou a verificar 27 mascaras de texto, oito de ponteiro, 315 hashes de origem nativa e 200 da regressao grafica. A entrada fisica usa lotes de ate quatro caracteres e 12 bytes Set2, esperando pelo relatorio completo. Houve 30 pinturas parciais nas cinco vistas. Tres tentativas apanharam o ponteiro entre apagar e redesenhar; os originais e as repeticoes bem-sucedidas estao retidos sem editar pixels.

Entre os 25 ELFs preparados, apenas a consola mudou. O init tambem mudou, exclusivamente para a deslocacao comprovada das reservas; o seu ELF e conservado. O arquivo da consola foi reconstruido. Kernel, bootloader e os restantes ELFs sao byte a byte identicos a U83. O disco apresenta apenas a escrita de arranque P27 ja existente. Foram arquivados 228 discos, tar e copias kernel.bin de ensaios inativos, com SHA-256 e descompressao verificada, e o executavel anterior da biblioteca principal foi igualmente conservado. Fontes, ELFs preparados e PNGs originais foram preservados. O manifesto vincula 72 artefactos; os seis controlos finais deixam o recibo do HEAD limpo fora da arvore.

[Gestor](../kernel/logs/u84/tcg/manager-preview.png) · [Mover em lote](../kernel/logs/u84/tcg/batch-applied.png) · [Foco](../kernel/logs/u84/tcg/focus-applied.png) · [Historico](../kernel/logs/u84/tcg/history-redo.png) · [Layout exportado](../kernel/logs/u84/tcg/portable-note.png) · [Importar](../kernel/logs/u84/tcg/layout-import-preview.png).
