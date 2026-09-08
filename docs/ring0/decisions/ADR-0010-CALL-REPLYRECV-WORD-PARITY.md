# ADR-0010: SYS_CALL / SYS_REPLY_RECV word-parity

- **Data:** 2026-09-08
- **Estado:** **RATIFIED — Opção B** (veredicto do arquiteto, 2026-09-08;
  ver o Registo de Veredicto no fim). As duas formas candidatas estão
  escritas com análise de custo. Nenhum código mudou; a única acção de
  follow-through é a nota de política em `shared/src/syscall_abi.rs`
  (já aplicada — comment-only).
- **Âmbito:** `shared/src/syscall_abi.rs` (convenção de registos ~13-84,
  `SYS_CALL=33`/`SYS_REPLY_RECV=34` ~120-121), arms do dispatcher em
  `kernel/src/syscall/mod.rs`, wrappers em `libveridian/src/syscalls.rs`
  (~62-266), fastpaths arch (register-switch CALL/REPLY_RECV).

## Contexto

A assimetria registada em R0.1B.3: `SYS_SEND`/`SYS_CALL` carregam o payload
completo de mensagem (word0 + label + até 7 extra-words via apontador + até
3 caps via apontador), mas `SYS_REPLY_RECV` — o arm que um servidor usa
para responder e já ficar à espera do próximo pedido — **não consegue
carregar extra-words na direcção da resposta**.

### Alocação de registos actual (x86_64 `syscall`, fonte: dispatcher + wrappers)

| Reg | `SYS_SEND` (1) | `SYS_RECV` (2) | `SYS_CALL` (33) | `SYS_REPLY_RECV` (34) |
|---|---|---|---|---|
| RDI | ep_cptr | ep_cptr | ep_cptr | ep_cptr |
| RSI | word0 | out_ptr (zero-copy: vazio) | word0 → out.badge | word0 → sender_tid |
| RDX | label | recv_window | label → out.label | label → out.label |
| R10 | extra_count | — | extra_count (≤7) | **0 (extra words rejeitados)** |
| R8  | extra_ptr | — | **extra_ptr** | **recv_window** |
| R9  | num_caps | — | num_caps → count | num_caps → count |
| R12 | caps_ptr | — | caps_ptr → slots | caps_ptr → slots |
| R13 | — | — | **recv_window** | — |
| R14 | — | out_ptr | out_ptr | out_ptr |
| R15 | timeout | timeout | timeout | timeout |

RCX/R11 são destruídos pela própria instrução `syscall`. RBX/RBP/R13-R15
são callee-saved; R13/R14/R15 já foram consumidos pelo contrato estendido.

**Onde a divergência nasceu:** `SYS_CALL` coloca a receive-window em R13
(registo livre), preservando R8 para `extra_ptr` — paridade total com
`SYS_SEND` no lado de envio, mais window e out_ptr no lado de recepção.
`SYS_REPLY_RECV` colocou a window em **R8** — exactamente o registo que
`SYS_SEND`/`SYS_CALL` usam para `extra_ptr` — esgotando o orçamento de
registos: não sobra nenhum registo para o apontador de extra-words da
resposta. O kernel falha fechado (`extra_words > 0` →
"reply extra words unsupported", syscall/mod.rs arm REPLY_RECV) e o
wrapper `ipc_reply_recv` falha fechado do lado user (`msg.info.length > 1`
→ `u64::MAX`, syscalls.rs:215-217). Um dev-note extenso dentro do próprio
arm documenta a descoberta — a assimetria é conhecida e enforced, não
latente.

### Consequência observável

A resposta de um servidor fica limitada a `word0 + label + até 3 caps`.
O cliente chamador recebe o seu `RecvOutput` completo (words[8] +
cap_slots[3]) via copyout, mas as words[1..8] só podem ser preenchidas por
aquilo que o servidor conseguiu enviar — hoje apenas word0. Protocolos
actuais não precisam de mais: as respostas D3 são uma word de estado
(`D3_OP_DONE`/`D3_OP_ACK`/`D3_OP_ERR`, `D3_VFS_*` devolve handle/ack) e
bulk data corre no stream de chunks SEND separado (ADR-0009), nunca nas
words da resposta.

## Formas candidatas

### Opção A — estender o contrato de frame até paridade

Reorganizar a alocação para devolver a R8 o papel de `extra_ptr` no
REPLY_RECV:

- **A1** — mover a window do REPLY_RECV para R13 (alinhando com CALL):
  R8 fica livre para `extra_ptr`, e REPLY_RECV ganha extra-words na
  resposta. Custo: wire-change flag-day — o kernel e `ipc_reply_recv`
  mudam juntos (monorepo, pre-R0.12); qualquer binário antigo armado com a
  convenção anterior interpretaria R8 como window e o extra_ptr seria
  lido como endereço de recepção — corrupção silenciosa se algum binário
  stale correr. Mitigação: bump simultâneo kernel+libveridian + rejeição
  fail-closed enquanto a convenção divergir não é detectável — não há
  campo de versão no frame; a disciplina pre-R0.12 aceita flag-day porque
  todos os componentes são construídos da mesma árvore, mas a mudança
  tem de ser *total* (não há coexistência).
- **A2** — manter R8=window e gastar um registo callee-saved novo
  (RBX/RBP) para `extra_ptr`: estende o contrato de frame para 8+
  registos de argumento — custo permanente de ABI por uma capacidade
  que nenhum protocolo consome.
- **A3** — multiplexar: quando `num_caps == 0`, reinterpretar R12 como
  `extra_ptr` — ambíguo, propenso a erro, quebra o princípio
  "registo = papel único" que tornou a convenção auditável.

### Opção B — ratificar a assimetria como final

Congelar a forma actual: respostas são `word0 + label + caps`; dados
bulk de resposta movem-se pelo stream de chunks do protocolo de serviço
(ADR-0009) ou por uma shared window concedida — nunca por words de
resposta. Custo: zero código, zero wire change; a restrição já está
enforced fail-closed nos dois lados (kernel + wrapper), o que a torna
segura de ratificar — não é uma fragilidade latente. O preço é de
expressividade: um protocolo futuro que precise de respostas multi-word
teria de usar chunks (o padrão já estabelecido) — ou reabrir este ADR.

## Custo de compatibilidade sob disciplina pre-R0.12

Pre-R0.12 não há garantia de estabilidade de ABI e todos os binários
nascem da mesma árvore — um flag-day é *possível*. Mesmo assim:
A1 consome a última margem do orçamento de registos (R13 passa a ser
universalmente ocupado) e cria um hazard de convenção-divergente
indetectável durante a transição; A2/A3 degradam a clareza do contrato.
A evidência de custo inclina-se para **B** — nenhum consumidor precisa de
respostas multi-word e a assimetria já falha fechado — mas o veredicto
é do arquiteto.

## Checklist de ratificação (para o arquiteto)

- [ ] Veredicto escolhido: A (qual variante, com plano de transição
      fail-closed) ou B (congelar).
- [ ] Se B: a nota de política em `syscall_abi.rs` ganha uma linha
      declarando a assimetria como contrato final ("replies carry
      word0+label+caps only — bulk replies use the service chunk stream").
- [ ] Se A: lista de todos os call-sites a migrar (wrapper +
      componentes), prova de que nenhum binário stale pode correr, e o
      dev-note no arm REPLY_RECV substituído por código.
- [ ] `ipc_reply_recv` e o arm do kernel permanecem fail-closed sob
      qualquer das formas até implementação ratificada.
- [ ] Impacto no THREAT_MODEL registado (canal de resposta limitado é uma
      propriedade de segurança — menos superfície de copyin).

## Referências

- `shared/src/syscall_abi.rs` — convenção de registos + números (33/34).
- `kernel/src/syscall/mod.rs` — arms `SYS_SEND`/`SYS_RECV`/`SYS_CALL`/
  `SYS_REPLY_RECV`; o dev-note in-arm documenta a exaustão de registos.
- `libveridian/src/syscalls.rs:62-266` — wrappers; `ipc_reply_recv`
  falha fechado em `length > 1` (215-217).
- PLAN-PHASE10 (a) — assimetria de pairing reply-chain (defeito distinto,
  já corrigido); PLAN-PHASE11 — "SYS_CALL/SYS_REPLY_RECV word-parity —
  still without an ADR; candidate for a phase-12 design step".
- ADR-0009 — o stream de chunks D3 é o canal de bulk-data que torna a
  Opção B viável.

## Registo de Veredicto (arquiteto-of-record, 2026-09-08)

**Veredicto: RATIFIED � Op��o B (a assimetria � o contrato final).**

Raz�es (sobre a an�lise de custo do pr�prio ADR, que se verificou
correcta):

1. A assimetria j� � enforced fail-closed nos dois lados (o arm do kernel
   rejeita `extra_words > 0`; `ipc_reply_recv` rejeita `length > 1` em
   `syscalls.rs:215-217`) � ratificar B n�o muda comportamento, apenas
   declara o contrato.
2. Nenhum protocolo consome respostas multi-word: as respostas D3 s�o uma
   word de estado e o bulk corre no stream de chunks (ADR-0009) � o canal
   de bulk de resposta j� existe e est� provado.
3. A1 queima a �ltima margem do or�amento de registos (R13 fica
   universalmente ocupado) e cria um hazard de conven��o-divergente
   *indetect�vel* durante a transi��o � n�o h� campo de vers�o no frame;
   um bin�rio stale leria o `extra_ptr` como window. Custo desproporcional
   a uma capacidade sem consumidor.
4. A2 gasta um registo callee-saved por capacidade n�o consumida; A3
   quebra o princ�pio "registo = papel �nico" que tornou a conven��o
   audit�vel. Ambos rejeitados.

Checklist de ratifica��o (disposto):

- [x] Veredicto: **B** (congelar).
- [x] Nota de pol�tica em `shared/src/syscall_abi.rs` estendida com a
      declara��o da assimetria como contrato final (comment-only, mesmo
      commit deste veredicto).
- [x] `ipc_reply_recv` e o arm do kernel permanecem fail-closed � nenhuma
      mudan�a de c�digo; a rejei��o actual passa a ser comportamento
      ratificado, n�o limita��o tempor�ria.
- [x] THREAT_MODEL: o canal de resposta limitado (word0+label+caps) � uma
      propriedade de superf�cie � menos copyin de resposta; registado.

Reabertura: este ADR pode ser reaberto por um novo ADR se surgir um
protocolo que exija respostas multi-word *e* demonstre que o canal de
chunks n�o serve � at� l�, a assimetria � final.
