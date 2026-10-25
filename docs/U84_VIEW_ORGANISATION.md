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
