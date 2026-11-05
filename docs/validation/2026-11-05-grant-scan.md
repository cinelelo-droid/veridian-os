# RUN-01 / VAL-01 — grants de bootstrap e smoke KV nativo

Data: 05/11/2026. Destino: `solo-integration`, em stack sobre o PR #903,
**independente do draft de IOPB/SMP #904**.
Base: `9d5f56b1188be7de904ebeff54dd899ccd5cf72b`.
Correção: `2bd7f9ae4cd6745a8a723696ed4b58c4f602ba91`.
Ramo: `hoplite/lepreon-d295756e--boot-ownership--boot-files--grant-scan`.
Estado: scan de fontes corrigido e perfil Release validado; por integrar.
Não fecha o RUN-01 da Wave 1 nem certifica o userland completo.

## Investigação e alteração mínima

O loader anterior voltava à primeira fonte Untyped em cada página do grant.
Depois de esgotar um pool, isso gerava novas tentativas e diagnósticos para
essa mesma fonte em cada página subsequente. O loop era finito (até cinco
fontes por página), não um loop infinito nem prova de falta de RAM total.
Os IDs `source=3/4` dos diagnósticos são objetos internos, não CPtrs 3/4.

O helper de produção começa agora na **última fonte bem-sucedida**, mas
continua a percorrer circularmente todas as fontes antes de falhar. Não
exclui permanentemente um pool por um erro de retype. O loader faz também
preflight do budget restante, contando páginas realmente reclamadas; isso
recusa pedidos obviamente maiores antes de consumir um grant parcial.
Outros erros de map/grant continuam sem rollback completo e não ficam
certificados como recuperáveis por esta alteração.

A memória **não foi aumentada**, nem se desativou multiprocess. O orçamento
real dos grants de bootstrap é:

| Uso | Páginas de 4 KiB |
|---|---:|
| Cinco pools de 4 MiB | 5 120 |
| Heap LLM de 16 MiB + três stacks de 16 KiB | 4 108 |
| Heap Vision de 2 MiB | 512 |
| Total de grants / restante | 4 620 / 500 |

Registry não pede heap desse pool. Em debug, os segmentos PT_LOAD medidos
por `readelf` foram 272/339/302 páginas para registry/LLM/vision; com as
stacks principais são 925 páginas adicionais. Em Release são 33/40/34,
ou 119 páginas com as stacks. Saem do Untyped de bootstrap separado, não
destes cinco pools. Native Alpha tem um sexto pool, mas isso
exigiria conciliar o slot 32 ocupado pelo echo nesta linha; a contagem acima
não justificou esse aumento nem a alteração de CPtrs.

A revisão independente não encontrou false denial no ciclo atual: os
watermarks reais também são monotónicos e init só cria estes agentes uma
vez. O contador deve ser conciliado com qualquer futuro reset/reuse dos
pools; não se apresenta como allocator geral com recuperação. O tamanho de
4 MiB por pool ainda corresponde ao contrato kernel atual; futuras mudanças
nesse contrato têm de atualizar o loader e o teste de orçamento juntos.

## Gates executados e classificação

Rust `nightly-2026-09-02`; QEMU `1:8.2.2+ds-0ubuntu1.18`, OVMF
`2024.02-2ubuntu0.10`, backend TCG, CPU `max`, RAM 512 MiB, 4 vCPUs expostos.
O kernel deste perfil continua **BSP-only**: 4 vCPUs não são prova de SMP.

| Gate | Resultado |
|---|---|
| Host `r01a-host` | 948 testes e 19 doctests passaram; 19 testes e 1 doctest ignorados preexistentes |
| Regressões novas | Duas exercitam o helper real de fallback/limite de tentativas; uma calcula o budget com os tipos/constantes de produção |
| Build completo do runner Release | Bootloader, kernel, init, registry, llm_agent e vision_agent passaram |
| Smoke KV, Release, multiprocess predefinido, limite 120 s | **2/2 passaram**, source SHA acima, `source_dirty=false` |
| Smoke debug, baseline sem patch, limite 90 s | Falhou: chegou ao spawn LLM, sem marcador KV |
| Mesmo smoke debug com patch, limite 90 s | Falhou: chegou ao spawn LLM, sem marcador KV |

Não se declara a falha debug corrigida. As duas tentativas debug coincidiram
com outros trabalhos na sandbox; não são uma comparação de performance.
O perfil Release é um gate distinto declarado, não uma reclassificação dos
timeouts debug como passes. A segunda repetição Release demorou 17 s,
incluindo build em cache; isso não é um benchmark isolado nem um SLA.

```sh
# Host: fora da árvore para não herdar o build-std freestanding.
repo="$(pwd)"
(cd /tmp && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" -- --test-threads=1)
bash tools/run-qemu-linux-kvm.sh --userland-kv-smoke --accel tcg \
  --release --memory 512 --run-timeout 120
# Repetido uma vez, com as mesmas opções.
```

Logs completos e metadados relevantes estão em
[`evidence/2026-11-05-grant-scan/`](evidence/2026-11-05-grant-scan/).
O harness host monta agora a ABI shared real, em vez de duplicar a lista de
pools num stub, e inclui o mesmo helper usado pelo loader.

## Limites que o marcador KV não pode esconder

Os logs Release mostram `Heap initialized`, `Vision Matrix Ready`, workers
LLM e `static kv cache smoke passed`. **Não** demonstram inferência de um
modelo de produção, OCR, shell persistente ou estabilidade do OS.
Também mostram:

- pedidos de afinidade sem CPU online correspondente: workers não provam
  execução SMP, apesar da mensagem antiga `SMP workers online: 3`;
- `SYS_REPLY_RECV: reply target 8 not waiting for server` e
  `[registry] ipc_reply_recv failed; server loop ending` após um lookup
  desconhecido; a disponibilidade do registry não fica validada;
- recusas de autoridade misturadas com testes negativos de bootstrap.

O runner exige o marcador KV e encerra a VM depois dele; não certifica todos
os serviços apenas por esse marcador. O erro de registry e o timeout debug
permanecem observações abertas, separadas dos achados Wave 1 de spawn/VFS.
