# U64 — Documentos em separadores

Notas admite quatro documentos abertos. Cada separador preserva texto, cursor,
selecao, pesquisa, nome, revisao guardada e conclusao de gravacao. A area de
transferencia e partilhada entre os documentos da aplicacao.

| Acao | Controlo |
| --- | --- |
| Novo separador | Ctrl+T ou botao + |
| Alternar separador | Ctrl+Tab, Ctrl+Shift+Tab ou clique no nome |
| Fechar documento | Ctrl+W ou x do separador; alteracoes pedem confirmacao |
| Guardar copia na RAM | Ctrl+S / Guardar como |
| Limpar o documento atual | Ctrl+N / Limpar; alteracoes pedem confirmacao |
| Abrir texto de Ficheiros | A copia abre num novo separador |

O fecho de um separador em gravacao e recusado. A troca para outro separador
continua disponivel: a conclusao atualiza o documento que submeteu a copia.
A capacidade cheia recusa o novo documento sem substituir notas existentes.
Ao fechar o ultimo documento, fica uma nova nota vazia.

O historico usa33 estados residentes partilhados, incluindo o estado atual de
cada documento. Um documento isolado conserva ate32 passos. Com varias notas,
os limites de cadeias de desfazer/refazer mais antigos sao libertados conforme
necessario; os estados atuais nunca sao removidos por pressao no historico.
Cada documento desfaz apenas as suas proprias edicoes.

`notebook.rs` guarda os rascunhos inativos; `edit_history.rs` gere o orcamento
partilhado; `Notes` troca os campos residentes sem criar uma copia automatica
de1KiB. O encaminhamento e as confirmacoes permanecem em `Workspace`.
A vista de edicao tem14 linhas; estado e pesquisa mantem a area inferior.
Os modelos continuam separados dos temas e da sessao grafica.

Os documentos, preferencias e ficheiros de Notas continuam na RAM desta sessao.
Guardar cria um nome novo; nomes existentes sao recusados pelo SDK. Uma copia
aberta de Ficheiros nao altera o ficheiro original.

Validacao: `tools/check-u64-host.py`, `tools/run-u64-tcg.py` e `r_u64`.
Os resultados finais e capturas originais serao retidos em
`kernel/logs/u64/validation.json`.
