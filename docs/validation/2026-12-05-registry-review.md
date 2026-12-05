# PR #906 — realinhamento e revalidação do registry

## Feedback e baseline

O comentário de 18/11/2026 pediu conciliação com `solo-integration` depois
do squash do PR #905 e preservação das atualizações canónicas de `AGENTS.md`.
O merge `630e6508f` incorpora a base `beada4ab9` no ramo do PR, sem reescrever
o histórico publicado. As versões canónicas do censo de branches e da nota
de integração de boot-files voltam a estar presentes.

O texto canónico de `AGENTS.md` foi mantido integralmente, acrescentando os
dois blocos únicos anteriores deste PR e uma nota explícita de precedência:
o registo de 05/11 é histórico, a sessão de integração de 18/11 prevalece.
O scan de grants e os contratos de boot permanecem idênticos à base; não se
reimplementa nem duplica o PR #905. O delta runtime é limitado ao registry.

## Correção de integração do tratamento de erros

A revisão da recuperação encontrou uma lacuna adicional: apenas `u64::MAX`
era classificado como erro. A ABI Solo já define `SYS_ERR_IPC_TIMEOUT` e
`SYS_ERR_IPC_COPYOUT`; tratá-los como pedido recebido poderia despachar o
conteúdo antigo do out-buffer depois de uma receção recusada.

O helper de produção classifica os três erros usando as constantes shared
reexportadas pela biblioteca. É usado no primeiro receive, no reply/receive
e no único receive de recuperação. Preserva uma tentativa de rearm por erro;
um erro do próprio rearm continua fatal e não há loop ilimitado de retries.
Não se alteram códigos, wire format, direitos, kernel ou política copyout:
uma transferência já committed não é repetida nem revertida por este patch.

O canal de retorno partilha word0 com erros, pelo que os três sentinels são
explicitamente reservados no protocolo de naming: não podem ser enviados
como operações desconhecidas à espera de BAD_REQUEST. As operações válidas
REGISTER/LOOKUP e os seus status não mudam. A mudança deixa de despachar os
dois erros tipados como operações; não promete distinguir um sentinel
forjado de um erro real. Copyout após commit pode deixar capacidades no
CSpace por contrato do kernel; esta recuperação não certifica o seu reclaim.

Os testes incluem todos os erros tipados, dados fora do intervalo reservado,
rearm exatamente uma vez e propagação de erro do receive. O harness continua
a compilar o helper real do registry, não uma cópia do algoritmo.

## Revalidação após incorporar a base

No checkpoint limpo `630e6508f`, a suite host completa passou: 951 testes e
19 doctests, com os mesmos 19 testes e um doctest ignorados da baseline.
O build Release e o runner KV nativo passaram, sem desativar multiprocess,
com QEMU/TCG, 512 MiB e o limite original de 120 s.

Uma segunda observação, com cópia da mesma ESP e OVMF VARS limpo, manteve o
guest durante 45 s em vez de encerrar ao marcador KV. Confirmou o marcador,
268 pedidos e 267 rearmes, mas terminou o loop do registry com erro de
receive. O timeout externo devolveu 124 conforme o limite da observação;
isso **não converte a falha do serviço em PASS**. O log anterior de 05/11
continua preservado e a disponibilidade prolongada permanece aberta.

Depois da classificação tipada, a suite host passou com 953 testes e 19
doctests, mantendo os mesmos ignores; o registry compilou em Release com o
linker de agente. O runner KV passou no checkpoint limpo `c63dac1af`. A sua
observação prolongada de 45 s voltou a registar erro fatal de receive, após
260 pedidos e 259 rearmes. A classificação não resolveu essa falha.

Logs integrais comprimidos, hashes e comandos constam da
[evidência desta revisão](evidence/2026-12-05-registry-review/). Não se
atribui a falha prolongada à classificação sem diagnóstico causal. O próximo
check confirmatório para essa falha é capturar o valor de retorno do receive
e correlacionar a mesma identidade de TCB/endpoint com o estado CALL/reply;
este patch não altera o kernel para disfarçar a recusa.

Não é fecho do RUN-01 global, nem prova de SMP, KVM, hardware ou de que Vision
obtém respostas corretas. Os quatro vCPUs expostos pelo runner não mudam o
perfil BSP-only. O PR permanece aberto/draft e não foi fundido ou enfileirado;
as definições de auto-merge não foram alteradas.
