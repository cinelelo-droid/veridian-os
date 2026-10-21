# U77 — Centro de comandos do ambiente

Cinco melhorias da Oficina (Ctrl+E), com os identificadores das ferramentas anteriores preservados.

1. **Pesquisa e coleções.** A pesquisa aceita várias palavras, exige todas e consulta títulos e descrições sem distinguir maiúsculas. Dá prioridade ao título exato. Ctrl+D ou Fixar adiciona/remove favoritos; Tab alterna Todos, Favoritos e os oito comandos recentes. As coleções conservam identidades estáveis e existem durante a sessão.
2. **Ajuda contextual.** F1 ou o botão ? abre instruções da ferramenta ou do comando selecionado. F1/Esc regressa ao mesmo rascunho, campos e pré-visualização. Setas/PageUp/PageDown percorrem o texto. Fora da Oficina, F1 mantém a aplicação Ajuda.
3. **Gestor de notas.** Pesquisa `gestor`. Filtra nomes e conteúdo das quatro notas, mostra estado e tamanho, abre, duplica, protege e cria notas. Fechar exige duas ativações e conserva o ponto de recuperação existente. Navegar ou editar o filtro cancela a confirmação; uma identidade ou revisão alterada exige atualizar a seleção. Uma gravação pendente impede fechar. A recuperação restaura numa nota nova, sujeita ao limite de quatro.
4. **Histórico de cópia.** Pesquisa `histor`. Filtra o conteúdo completo, mostra uma pré-visualização por linhas e permite fixar, copiar, criar uma nota ou colar no destino capturado. PageUp/PageDown percorrem todos os bytes. Apagar e Limpar livres exigem confirmação; fixados sobrevivem à expulsão automática e à limpeza de livres. São quatro entradas até 1024 bytes, com identidades que não se reutilizam durante a sessão. Um histórico totalmente fixado recusa a nova entrada, mantendo a cópia principal disponível. Um destino alterado, protegido ou com gravação pendente recusa a colagem.
5. **Atualização parcial.** A Oficina invalida a sua região e, no catálogo, apenas as regiões afetadas pela pesquisa, seleção e estado. Alterações às notas por baixo da janela continuam a invalidar as suas próprias regiões. Alterações globais conservam a atualização completa.

Os modelos, controladores e vistas são separados. As vistas usam o tema ativo e o recorte comum; o índice usa IDs do catálogo e um limite explícito de 64 ferramentas. A ajuda e a pré-visualização partilham o mesmo percurso de linhas. A reserva da consola e as pilhas existentes mantêm-se inalteradas. A comparação de notas usa uma linha LCS e decisões compactadas; substituição em lote e transformações reutilizam espaço temporário, mantendo validação antes da aplicação.

Os dados são da sessão. Gravar notas continua a usar tmpfs/RAM, sem persistência entre arranques. A atualização parcial reduz trabalho de desenho; não constitui uma medição de FPS ou latência.

Validação: **515 testes gráficos/modelos passaram**, incluindo 31 novos e os 484 herdados. A biblioteca principal foi recompilada: 16 217 testes compilados, 696 selecionados passaram e mantiveram-se as 43 exclusões herdadas; não se executou a biblioteca inteira. Nove ficheiros passaram no controlo de formatação.

O cenário nativo passou em QEMU 10.0.13 TCG CPUmax, smp1, Bochs 800×600, icount shift3,sleep=on, com teclado/rato físicos e lotes até quatro caracteres/12 bytes Set2, aguardando relatório completo. Oito PNG originais foram inspecionados diretamente; 17 máscaras de texto e oito máscaras do ponteiro foram verificadas de novo. Foram observados 26 relatórios de desenho parcial. Mantêm-se as limitações herdadas de entrada sem pacing e relógios alternativos.

A imagem usa **135 LOAD + quatro páginas de pilha principal + uma DDENV = 140/140**, sem margem nesta reserva. Passaram 46 controlos de reservas locais emitidas; estes não provam todas as cadeias de chamadas. Dos 25 ELFs staged, apenas a consola mudou face à U76; o arquivo que a contém também mudou. Kernel, bootloader, init separado e os outros serviços são idênticos. O disco conserva apenas a escrita P27 de arranque já estabelecida.

Os seis gates exigidos são reavaliados no commit limpo de entrega por `python3 -B kernel/logs/u77/verify-delivery.py`: testes selecionados, duas configurações Cargo, ABI, manifesto e hashes dos ficheiros preservados. O recibo com HEAD e códigos de saída fica fora da árvore em `/workspace/scratch/u77-prepush-receipt.json`.

[Manifesto de evidência](../kernel/logs/u77/validation.json), [capturas nativas](../kernel/logs/u77/tcg/) e [sidecar](../kernel/logs/solo-integration/u77.cmd.txt).
