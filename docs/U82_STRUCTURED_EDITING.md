# U82 — Edicao estruturada nas Notas

Ctrl+E pesquisa `indentar`, `reorganizar`, `comentarios`, `delimitadores` e `marcadores de leitura`. F1 abre a ajuda contextual; Esc regressa ao catalogo.

1. Indentacao: acrescenta dois ou quatro espacos por linha, ou retira ate dois/quatro espacos existentes. O campo aceita `inicio fim`, em linhas logicas a partir de 1. Vazio usa a selecao de linhas capturada ao abrir ou a linha do cursor. Uma selecao que termina no inicio da linha seguinte nao inclui essa linha.
2. Reorganizacao: move o bloco para cima ou para baixo, junta linhas com espacos ou corta na posicao capturada do cursor. Mover conserva a ordem interna e o estado da ultima quebra de linha. Juntar retira a indentacao das linhas seguintes e conserva a da primeira. Cortar usa o cursor capturado ao abrir, independentemente do intervalo.
3. Comentarios: alterna #, // ou -- depois da indentacao. Se todas as linhas nao vazias ja tiverem o prefixo, retira-o e um espaco opcional; caso contrario acrescenta o prefixo ao bloco inteiro. Linhas vazias conservam os seus espacos.
4. Delimitadores: analisa pares () [] {} e permite ir a abertura, ao fecho ou ao primeiro diagnostico. O modo JSON ignora aspas duplas; o modo codigo tambem ignora aspas simples e comentarios #, //, -- e /* */. Nao e um validador da linguagem. Limites: 1024 bytes, 32 niveis e 64 pares; exceder recusa a analise completa, sem resultados parciais anteriores disponiveis.
5. Marcadores: oito nomes ate 24 caracteres ligados a uma identidade e revisao de nota, sem copiar o texto. Tab alterna nome e `linha coluna`, a partir de 1 em linhas logicas; vazio usa o cursor atual. Abrir verifica a origem, incluindo notas inativas. Alterar ou fechar a origem deixa a referencia indisponivel. Atualizar pos. religa explicitamente a nota e posicao atuais e pede repetir a acao. Retirar tambem pede confirmacao.

Nas tres ferramentas de transformacao, setas escolhem a operacao. Preparar mostra ate oito linhas do documento completo, sem o alterar. Aplicar valida novamente a identidade e revisao da origem, protecao e gravacao pendente, e faz uma unica etapa de desfazer. Reler origem captura de novo a nota atual e descarta o plano anterior. Intervalos, parametros e capacidade sao verificados antes de substituir a previa; uma preparacao falhada desativa o plano antigo. O resultado inteiro tem de caber em 1024 bytes. A selecao resultante e o cursor ficam visiveis nas Notas.

O catalogo admite 128 IDs estaveis. Os IDs 0..61 foram preservados; as cinco ferramentas novas ocupam 62..66. Favoritos usam duas palavras de 64 bits, evitando helpers de deslocamento largo e conservando a palavra original. A segunda palavra tem diagnostico proprio; os relatorios antigos conservam o seu prefixo.

Modelos de transformacao, analise, marcadores, controlador e vista vivem em modulos separados, sem alocacao dinamica. O provider permanece o unico dono da interface. Nao ha novos syscalls, servicos ou permissoes. As notas, previas e marcadores existem apenas na sessao/RAM.

A verificacao esta no [manifesto de evidencias](../kernel/logs/u82/validation.json) e no [verificador de entrega](../kernel/logs/u82/verify-delivery.py). O recibo dos seis controlos finais identifica o HEAD limpo exato fora da arvore. Apenas QEMU TCG; sem alegacoes de hardware ou persistencia entre arranques.
