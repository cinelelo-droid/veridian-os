# U77 — Centro de comandos do ambiente

Cinco melhorias da Oficina (Ctrl+E), com os identificadores das ferramentas anteriores preservados.

1. **Pesquisa e coleções.** A pesquisa aceita várias palavras, exige todas e consulta títulos e descrições sem distinguir maiúsculas. Dá prioridade ao título exato. Ctrl+D ou Fixar adiciona/remove favoritos; Tab alterna Todos, Favoritos e os oito comandos recentes. As coleções conservam identidades estáveis e existem durante a sessão.
2. **Ajuda contextual.** F1 ou o botão ? abre instruções da ferramenta ou do comando selecionado. F1/Esc regressa ao mesmo rascunho, campos e pré-visualização. Setas/PageUp/PageDown percorrem o texto. Fora da Oficina, F1 mantém a aplicação Ajuda.
3. **Gestor de notas.** Pesquisa `gestor`. Filtra nomes e conteúdo das quatro notas, mostra estado e tamanho, abre, duplica, protege e cria notas. Fechar exige duas ativações e conserva o ponto de recuperação existente. Navegar ou editar o filtro cancela a confirmação; uma identidade ou revisão alterada exige atualizar a seleção. Uma gravação pendente impede fechar. A recuperação restaura numa nota nova, sujeita ao limite de quatro.
4. **Histórico de cópia.** Pesquisa `histor`. Filtra o conteúdo completo, mostra uma pré-visualização por linhas e permite fixar, copiar, criar uma nota ou colar no destino capturado. PageUp/PageDown percorrem todos os bytes. Apagar e Limpar livres exigem confirmação; fixados sobrevivem à expulsão automática e à limpeza de livres. São quatro entradas até 1024 bytes, com identidades que não se reutilizam durante a sessão. Um histórico totalmente fixado recusa a nova entrada, mantendo a cópia principal disponível. Um destino alterado, protegido ou com gravação pendente recusa a colagem.
5. **Atualização parcial.** A Oficina invalida a sua região e, no catálogo, apenas as regiões afetadas pela pesquisa, seleção e estado. Alterações às notas por baixo da janela continuam a invalidar as suas próprias regiões. Alterações globais conservam a atualização completa.

Os modelos, controladores e vistas são separados. As vistas usam o tema ativo e o recorte comum; o índice usa IDs do catálogo e um limite explícito de 64 ferramentas. A ajuda e a pré-visualização partilham o mesmo percurso de linhas. A reserva da consola e as pilhas existentes mantêm-se inalteradas. A comparação de notas usa uma linha LCS e decisões compactadas; substituição em lote e transformações reutilizam espaço temporário, mantendo validação antes da aplicação.

Os dados são da sessão. Gravar notas continua a usar tmpfs/RAM, sem persistência entre arranques. A atualização parcial reduz trabalho de desenho; não constitui uma medição de FPS ou latência.

Validação em curso nesta fase. Os resultados finais, âmbito de testes e capturas nativas serão registados no manifesto de evidência e no sidecar.
