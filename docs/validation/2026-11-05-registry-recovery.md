# RUN-01 / VAL-01 — registry sobrevive a reply inválida, receive ainda aberto

Data: 05/11/2026. Destino: `solo-integration`, em stack sobre o PR #905.
Base: `d338d23eee8e050fbe3b45d6f8723a734a1ebde2`.
Correção: `90bd51e16e79b3aa190aaf8dd21447d99546ee42`.
Ramo: `hoplite/lepreon-d295756e--boot-ownership--boot-files--grant-scan--registry-recovery`.
Estado: **hardening parcial em draft; disponibilidade prolongada não fechada**.

## Problema e integração de implementação existente

No arranque predefinido, Vision procura `llm_agent` antes de a disponibilidade
no naming server estar estabelecida. A resposta `1` é `NOT_FOUND`, mas o
registry antigo imprimia `UNKNOWN`. O kernel rejeita uma reply cujo cliente
já não espera pelo servidor; no log anterior, target 8 corresponde ao TCB
Vision. O registry encerrava o seu loop logo nessa primeira falha.

Native Alpha `be9d07cb693ccc5a4baa11d00f6313b115d3d305` já contém a disciplina
C1/D3b: rearmar `ipc_receive` após um `ipc_reply_recv` falhado. Foi adaptada
essa implementação, sem mudar o wire format, os status, direitos ou kernel.
O helper real faz no máximo **um** receive de recuperação por reply falhada;
falha do próprio receive continua explícita e fatal para o loop. O primeiro
receive também passa a ser verificado. Não se engolem erros indefinidamente.

## Verificação

- Três regressões do helper de produção: reply bem-sucedida não recebe duas
  vezes; reply inválida recebe o próximo pedido; falha de receive propaga.
- Harness host: **951 testes e 19 doctests passaram**; 19 testes e 1 doctest
  ignorados preexistentes mantidos.
- Registry Release com linker de agente: build passou.
- Runner completo Release/TCG, multiprocess predefinido, RAM 512 MiB,
  limite 120 s: **marcador KV passou** no SHA de correção limpo.
- Observação independente de 45 s, deixando a mesma imagem continuar após
  KV: **301 pedidos**, **300 rearmes** e depois **um erro de receive fatal**.
  Isso demonstra recuperação de replies falhadas, não estabilidade final.

A observação prolongada manteve todos os módulos e o cliente Vision reais.
Não se alterou a carga para fabricar uma sequência de sucesso. O timeout
45 s terminou com 124; o marcador KV foi observado antes, mas o erro de
receive posterior continua uma falha aberta. Afinidade/SMP e os outros
avisos do perfil também não ficam resolvidos.

Logs, metadados e resumo que inclui o último erro:
[`evidence/2026-11-05-registry/`](evidence/2026-11-05-registry/).
O serial completo de 45 s foi guardado em `post-kv-full.txt.gz`, com hash e
excerto inicial/final em `post-kv-summary.txt`, para não transformar centenas
de mensagens repetidas num diff de código ilegível.

```sh
repo="$(pwd)"
(cd /tmp && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" -- --test-threads=1)
bash tools/run-qemu-linux-kvm.sh --userland-kv-smoke --accel tcg \
  --release --memory 512 --run-timeout 120
```

Para a observação pós-KV, copiar a ESP produzida pelo runner, usar OVMF VARS
limpo e lançar QEMU manualmente com as mesmas RAM/CPU/backend, serial num
ficheiro, `-monitor none -no-reboot -no-shutdown`, sob `timeout --foreground
45s`. O runner KV normal encerra logo após o seu marcador, pelo que sozinho
não poderia demonstrar essa falha posterior.

## Próximo bloqueio, não confundido com um ID Wave 1

A causa de `reply target 8 not waiting for server` e da falha posterior de
`ipc_receive` não foi identificada. Não se assume que seja falta de memória,
client timeout, corruptela de capability ou o mesmo defeito dos IDs Wave 1.
O próximo passo é reproduzir o estado de CALL/REPLY_RECV/RECV e as transições
do TCB, preservando a evidência desta carga. O item de disponibilidade do
registry permanece aberto; não houve fecho do RUN-01 global.
