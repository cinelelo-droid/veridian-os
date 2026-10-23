# U80 — Personalizar o ambiente

Cinco superficies nativas ampliam a personalizacao da sessao. O menu Ajustes abre o centro de controlos; Ctrl+E pesquisa `fundos da secretaria`, `organizar o Dock`, `editor de tema pessoal`, `centro de controlos` e `configuracao de estilo`.

1. Fundos: cinco ambientes predefinidos, o fundo do tema e quatro cores RGB personalizadas, com amostra antes de aplicar. Tab muda a componente RGB; Cor RGB guarda o campo no rascunho. Usar fundo escolhe a entrada selecionada. Aplicar confirma o rascunho completo.
2. Dock: muda a ordem e visibilidade das sete aplicacoes. A visibilidade pertence a identidade da app, mesmo quando muda de posicao. Terminal fica sempre visivel. Esconder uma app conserva os seus dados e atalhos de teclado. Pintura, indicadores de estado e cliques usam a mesma ordem filtrada.
3. Tema pessoal: fundo, texto, realce e texto secundario, com pre-visualizacao. Cor RGB guarda o campo; Ativar tema permite a composicao com as restantes cores do sistema. Aplicar valida RGB24 e uma separacao minima de luminosidade inteira (100, 70 e 60 em 255 relativamente ao fundo). Esta guarda tonal nao e uma certificacao WCAG. Alto contraste e cursor destacado continuam a ter prioridade.
4. Centro de controlos: alterna as preferencias existentes de tema, realce, contraste, cursor e avisos; percorre fundos e ativa o tema pessoal. Silenciar conserva o historico e retira o aviso transitorio. Os botoes abrem os quatro restantes paineis.
5. Configuracao de estilo: exporta o estilo aplicado para uma nova nota no formato VERIDIAN-STYLE 1. Valida a nota ativa sem alterar o ambiente; a captura mostra o fundo, tema e ordem do Dock antes de aplicar. A aplicacao exige a identidade e revisao da nota original. Versoes, campos, cores ou Dock invalidos recusam a importacao inteira. Um erro de validacao retira a captura anterior. Tema base, realce, acessibilidade, perfis e nomes dos espacos usam a configuracao portatil existente; o silencio e uma preferencia da sessao.

Os tres editores partilham um rascunho. Cancelar rasc. repoe o estilo aplicado. Repor anterior troca a ultima personalizacao aplicada e permite regressar a ela. A importacao tambem participa nesta reposicao. O centro de controlos altera preferencias imediatamente; essas preferencias usam os mecanismos existentes e nao pertencem ao undo de estilo. Exportar recusa um caderno cheio antes de criar uma nota, preservando os documentos existentes.

Modelos, codec, controlador e vista vivem em modulos separados. A publicacao do Dock para o leitor de eventos usa um unico valor atomico; o provider continua a ser o unico proprietario do modelo e da pintura. Nao ha novos syscalls, servicos ou permissoes. Definicoes e notas exportadas existem apenas durante a sessao/RAM.

Validacao em curso; os resultados finais serao anexados antes da entrega.
