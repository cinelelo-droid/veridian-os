# SEC-01 — Aplicabilidade e prova em falta para F-IRQ-11

Revisão documental em 01/11/2026, baseada em
`2a974c4c30c524f1dbc5ecf680e3e345892cf0ce`, na frente
`docs/sec01-irq11-applicability`, com destino a `solo-integration`.
**F-IRQ-11 continua aberto na Wave 1.** Esta revisão não contém uma correção
do kernel nem fecha o item SEC-01.

## Baselines consultadas

As referências remotas foram atualizadas antes da leitura. Os SHAs abaixo
identificam as fontes efetivamente consultadas; não são promessas sobre pontas
futuras. O [recibo](evidence/sec01-irq11/review.json) fixa os blobs, SHA-256,
árvores de `kernel/src`, pontos encontrados, comandos e saídas dos modelos.

| Linha e SHA | Estado do mecanismo canónico |
|---|---|
| `solo-integration`, `cb528d97a1648ce30521f2f763d418d82de4fc8b` | Os quatro helpers de reap/drain/consult/unbind deste achado não existem em `kernel/src`. O registo guarda `irq: u8`, `notification_id` e `badge`. |
| Cadeia local validada, `2a974c4c30c524f1dbc5ecf680e3e345892cf0ce` | Mesmo mecanismo IRQ de solo. As correções locais de boot/IOPB e os testes Ring 3 não introduzem o reaper Wave 1. |
| Native Alpha, `be9d07cb693ccc5a4baa11d00f6313b115d3d305` | Os quatro helpers canónicos também não existem em `kernel/src`. O registo conserva uma Capability de notification e um discriminante de delivery, incluindo MSI-X. |
| `wave1/integration` e `wave1-integration`, `c1c46da607a1bdfb5a3d015860be15412c201089` | O reap/drain e os cinco efeitos tardios estão presentes. O registo inclui linha `u16`, Capability de notification, claim, rota MSI e handler. O ledger mantém F-IRQ-11 OPEN. |

Helpers procurados: `reap_dead_bound_interrupts`,
`drain_pending_irq_deliveries`, `irq_line_still_bound` e
`unbind_irq_lines_for_claim`. A ausência destes percursos nas outras árvores
não demonstra segurança global das respetivas implementações IRQ. Em solo,
por exemplo, `SYS_IRQ_ACK` consulta a capacidade Interrupt e chama `unmask`
sem o percurso de reap/rebind analisado aqui. Não se transfere uma disposição
de segurança entre estas baselines apenas pela semelhança dos nomes de syscall.

## Janela ainda presente na Wave 1

A fonte de partida do levantamento já contém o guard de F-E2E-SVC-2:
os quatro loops só mascaram se `!irq_line_still_bound(dead_irq)`.
O helper adquire `BOUND_INTERRUPTS` dentro de uma closure IRQ-atomic, calcula
o resultado e liberta o lock antes de devolver o booleano. O caller executa
`ioapic::mask` depois desse retorno. Assim, a sequência prejudicial relevante é:

1. O reap remove corretamente a associação A da linha L.
2. O consult conclui que L está livre e liberta `BOUND_INTERRUPTS`.
3. Outro ator instala B em L, inicialmente masked, e faz ACK/unmask de B.
4. O caller anterior aplica o mask autorizado pelo booleano já desatualizado.

B continua registada e autorizada, mas fica sem entregas até novo ACK. Se o
rebind ocorrer **antes** do consult, o guard protege esse interleaving; isso
não cobre um rebind entre o consult e o efeito. Sem ACK, B já começa masked e
o mesmo mask não demonstra a perda de uma linha entretanto armada.

Os números de linha seguintes foram obtidos no SHA Wave 1 acima, em vez de
copiados dos números antigos do dossier:

| Caller em `kernel/src/syscall/mod.rs` | Loop | Guard | Mask |
|---|---:|---:|---:|
| `SYS_CNODE_REVOKE` | 3995 | 4003 | 4005 |
| `SYS_INTERRUPT_BIND` | 5026 | 5034 | 5036 |
| `SYS_INTERRUPT_MSI_BIND` | 8548 | 8557 | 8559 |
| `SYS_IRQ_CONTROL` | 8961 | 8970 | 8972 |

O quinto ponto é o ramo dead-notification de
[`drain_pending_irq_deliveries`, abi.rs:1413](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/kernel/src/syscall/abi.rs#L1413).
O seu `if evicted` prova que a associação anterior foi removida por esse sweep;
não conserva a exclusão entre essa remoção e o mask. O predicado de identidade
do sweep e a proteção da rota MSI não tornam atual a identidade de uma linha
INTx depois de terminado o hold.

Mantém-se a exclusão documentada de `unbind_irq_lines_for_claim`
([abi.rs:1477](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/kernel/src/syscall/abi.rs#L1477)):
o seu caller, `resolve_swept_claims` → `kill_claim_edges`, conserva CAP_SPACE
na cadeia de revogação; um BIND concorrente precisa desse mesmo hold. Isso
não é equivalente aos cinco pontos anteriores, que o libertaram. A máscara
do ISR também tem outro contexto e fica fora desta disposição.

O [dossier herdado](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/docs/tracku/AUDIT_INTX_LATEMASK.md)
deriva a possibilidade de preempção BSP para o drain em reclaim/idle a IF=1.
As quatro janelas dentro de syscalls, a IF=0, exigem outro CPU; não se atribui
a essas portas uma preempção local que a máscara de SYSCALL impede. Esta
revisão não executou o scheduler nem confirmou esses interleavings em hardware.

## Modelos executados e respetivos limites

O [modelo herdado](evidence/sec01-irq11/intx_late_mask_model.rs) foi reutilizado
byte a byte a partir do SHA Wave 1 fixado. É uma transcrição manual de folhas
mais antigas, com IOAPIC substituída por estado; o caller mask desse modelo é
incondicional. Os seus cinco cenários A–E foram novamente compilados e
executados com saída zero. A sua aprovação não verifica o guard atual dos
quatro callers e não constitui uma execução do kernel.

O [modelo focado](evidence/sec01-irq11/guard_window.rs) representa separadamente
o consult já existente e o efeito tardio. Os seis cenários passaram as
asserções: rebind/ACK depois do consult mantém o dano; rebind antes do consult
é protegido; `if evicted` no drain mantém a janela; mask antes de rebind é
benigno; sem ACK não se demonstra perda de uma linha armada; consult+mask
tratados como um único passo indivisível evitam o dano nesse modelo.

Este último cenário é uma **forma proposta, model-only**, não uma implementação
aprovada nem prova de que um lock real cobre todos os caminhos. Ambos os modelos
usam sequências explícitas de atores; não executam concorrência, dispatch de
syscalls, locks do kernel, MMIO, TCG, SMP ou hardware. Não são somados aos 990
testes host da campanha anterior, que não foi repetida nesta alteração documental.

## Trabalho executável que permanece

A correção deve partir da implementação Wave 1 fixada, ou de uma integração
que efetivamente a contenha, após reconfirmar os pontos e soluções existentes.
Transportar apenas um mask para solo não corrige este achado. Antes de alterar
binários entre linhas, respeitar a conciliação de ABI registada em BASE-01.

O critério de aceitação para a futura correção deve cobrir:

- Um único domínio de exclusão ou protocolo de identidade que cubra a decisão
  e o efeito INTx perante BIND, ACK, reap e drain, com ordem de locks explícita.
  Desativar interrupções locais, por si só, não exclui outro CPU.
- Os quatro callers e o ramo dead-notification, incluindo rebind/ACK antes e
  depois do consult, binding já reassociado, linha partilhada sobrevivente e
  remoção por notification/handler mortos. Preservar os direitos e o lifetime
  da identidade observada; não revalidar apenas o número da linha.
- Regressões de F-IRQ-1, F-E2E-SVC-2 e CLASS2, exclusão do claim-unbind,
  separação das rotas MSI e uma ordem compatível entre CAP_SPACE,
  BOUND_INTERRUPTS e acesso à IOAPIC, sem novas inversões.
- Um seam que execute o código de produção para a decisão e efeito, seguido
  de campanha nativa aplicável: readback do estado de máscara/entrega de IRQ
  após rebind+ACK e prova SMP para os quatro caminhos de syscall.

O modelo manual pode orientar esses testes, mas não satisfaz esse fecho. Até
existirem implementação, revisão de concorrência, gates e integração, o item
global fica aberto.

## Reverificar este levantamento

Sem compilar ou iniciar guests:

```bash
python3 -B docs/baselines/evidence/sec01-irq11/review.py
```

Para repetir os modelos, num checkout com os objetos Git referidos e a toolchain
instalada, criar um recibo novo com `--record`:

```bash
. "$HOME/.cargo/env"
python3 -B docs/baselines/evidence/sec01-irq11/review.py --record
```

O script fixa `RUSTUP_TOOLCHAIN=nightly-2026-09-02`, compila num diretório
temporário exclusivo e não usa Cargo nem os targets de campanhas anteriores.
`--record` substitui somente o recibo e os logs documentais desta revisão;
a verificação normal não os altera. A leitura das fontes recusa alterações
nos ficheiros de produção consultados em relação à baseline local fixada.
