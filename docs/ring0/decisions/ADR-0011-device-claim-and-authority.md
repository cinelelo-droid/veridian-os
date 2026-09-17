# ADR-0011: SYS_DEVICE_CLAIM e a capability Authority (R0.8)

- **Data:** 2026-09-17
- **Estado:** **RATIFICADO** (direcção do arquiteto, Phase 23.3; a forma
  registada aqui é a que a direcção fixou — desvio só por reabertura de
  ADR). Nenhum código mudou; as linhas de contrato aterram em
  `R0_E1_RING3_ABI_CONTRACT.md` §2/§3/§4/§9 e a implementação segue na
  Phase 24.
- **Âmbito:** `docs/ring0/R0_8_DRIVER_DOMAINS.md` (semântica normativa),
  `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (linhas ABI), Phase 24
  (twins, `abi_gates`, dispatcher, wrappers).

## Contexto

A auditoria de superfície R0.8 (`R0_8_SURFACE_AUDIT.md`, `73bf7107`)
estabeleceu quatro factos que forçam esta decisão:

1. **GAP-23-3** — nenhuma porta cria untyped "foreign" sobre um intervalo
   físico arbitrário: `Untyped` não é retypable e `new_foreign` só corre
   no boot (duas regiões fixas). Sem uma nova *fonte* de autoridade IoMem,
   nenhum driver Ring 3 alcança um BAR real.
2. **GAP-23-4** — a autoridade VM/DMA nunca é emitida em produção
   (`register_vm_authority`/`bind_vm_authority_to_cnode_slot` não têm
   chamador); o overload `VirtioDevice`+`VM_AUTHORITY_TAG` mistura dois
   significados num só CapType.
3. **GAP-23-1/2** — não existe relação de posse dispositivo→domínio nem
   registos de recurso no inventário de plataforma para a consultar.
4. O DQ-23-2 ratificado exige entrega declarativa ao spawn — o driver
   aprende BAR/IRQ por um bloco de ambiente (DDENV), não por syscall de
   consulta.

A decisão tem quatro partes: **uma** operação de claim, release por
âncora revogável, o encoding do alvo por namespace, e a autoridade como
*tipo* em vez de tag.

## Opção escolhida

**`SYS_DEVICE_CLAIM` = 70** (bloco dispositivo/broker 70–79, Provisional).

- `RDI` = alvo packed: bits 63:56 = namespace (0=PCI-BDF, 1=Platform,
  2=Authority record), bits 47:0 = id.
- `RSI` = CNode de destino (caller-addressed; `OwningRoot` = a raiz desse
  CSpace). `RDX` = slot base da janela. `R10` = access (0=Exclusive,
  1=Shared→resolve Exclusive por R0.8 §1.5). `R8` = slot de âncora na
  raiz do *caller*.
- Retorna `RAX=0` + `RDX=claim_generation`; erros tipados
  `SYS_ERR_DEVICE_*` = `MAX-11..MAX-15` (UNKNOWN / CLAIMED /
  INDETERMINATE / FAILED / CLAIM_INVALID).
- O kernel cunha o conjunto inteiro na janela (IoMem por janela MMIO
  declarada, Interrupt singleton por fonte declarada, `Authority`
  `DEVICE_DMA` quando o registo declara scope DMA, handle
  `VirtioDevice` puro) e deposita a âncora — um `Authority` de grant
  class `BROKER_FACING` — no slot do caller. Todo o conjunto deriva
  CDT-filho da âncora: `SYS_CNODE_REVOKE(âncora)` é o caminho de release
  (R0.8 §4.2 passo 3 tornado mecânico).

**`CapType::Authority` = 18** — campo grant-class u8 em `object_ref`
(1=`VM_HOSTING`, 2=`DEVICE_DMA`, 3=`BROKER_FACING`), direitos fixos
`R|W`, não-retypable, mint-once por claim, geração-exacta,
**não-delegável** (COPY/MINT/MOVE rejeitam incondicionalmente). Linhas
50/60 re-apontadas; `VirtioDevice` volta a ser handle de dispositivo puro
(linhas 64/65 inalteradas).

## Alternativas consideradas

| Alternativa | Porque rejeitada |
|---|---|
| **Untyped round-trip** (init retypa foreign-untyped → IoMem e delega) | Não existe porta para criar foreign untypeds sobre ranges arbitrários (GAP-23-3); criar uma equivaleria a entregar autoridade *não-limitada* a init — pior que o claim, que só emite caps limitados a registos declarados. |
| **Mint pelo loader** (a spawn faz os mints cap-a-cap) | O loader corre no domínio init — a criação ficaria fora da tabela de posse e o gate DQ-23-1 teria de confiar em política; o claim põe criação e posse na mesma transacção `CAP_SPACE`, all-or-nothing. |
| **Release por um segundo syscall** (`DEVICE_RELEASE`) | Superfície extra sem semântica nova: `CNODE_REVOKE` já é a porta de revogação ratificada. A âncora CDT-filha torna o release uma cascata existente — verificado na Phase 23.3 que a topologia o suporta (árvore global, filhos cross-CNode já existem via `mint_cap_to_cnode_slot`, o sweep de `revoke_cap_in_slot` remove caps inválidos de *todos* os CNodes). |
| **Namespace por registos separados** (um syscall por família de alvo) | Três opcodes para uma semântica idêntica; o byte alto de `RDI` é grátis e deixa espaço para namespaces futuros sem novo número. |
| **Autoridade como tag em `VirtioDevice`** (manter `VM_AUTHORITY_TAG`) | A auditoria provou o overload frágil: mesmo tipo, dois significados, zero emissão em produção. Um tipo próprio torna a não-delegabilidade e a mint-once propriedades *estruturais* (linha 18 da tabela §4) em vez de convenção de `object_ref`. |

## Consequências

- Positivas: uma única porta cobre dispositivos e autoridades; o release
  é a cascata CDT já provada; `DEVICE_DMA` uniforme — *claims entregam
  autoridade, nunca domínios* (o domínio corre `DMA_DOMAIN_CREATE` ele
  próprio).
- Custos aceites: +1 syscall, +1 CapType, +5 códigos de erro — todos
  Provisional até à Phase 24; `abi_gates` e o twin partilhado actualizam
  com o código (registado no contrato §2/§9).
- TCB: a porta só atende o perfil SystemManager; a tabela de posse fica
  na coluna kernel-enforced (R0.8 §9).
- **Correcção C1 (F-23-01):** a revisão externa C1 identificou que o
  gate de delegação cobria os verbos CNode (linhas 7/21/22) mas omitia a
  transferência de caps por IPC (`SYS_SEND`/`CALL`/`REPLY_RECV` —
  `deposit_ipc_caps_transactional`). O gate foi estendido: um cap de
  recurso de dispositivo deposita só quando a raiz do receptor é o
  `OwningRoot`; `Authority` é incondicionalmente não-transferível por
  IPC; rejeição fail-closed antes do commit da mensagem. O canal que os
  verbos CNode não cobrem fica assim fechado — INV-DD-3 vale nos dois
  caminhos.

Reabertura: por novo ADR se a Phase 24 provar que a âncora única não
cobre um caso de teardown (ex.: claim com sub-domínios associados) — até
lá, a forma registada é final.
