# ADR-0005: Least-privilege bootstrap (resolves REV-5 / debt D11)

- **Data:** 2026-09-03
- **Estado:** aceite e implementado (fase solo do arquiteto)
- **Âmbito:** kernel/src/cap/space.rs, kernel/src/loader/mod.rs, kernel/src/arch/x86_64/interrupts.rs

## Contexto

O audit à fronteira Ring 3 (AUD-09/REV-5) e ao motor de revogação registou que
`create_process_root_cspace` embutia política de system-manager em **toda** a
raiz de processo que criava: IoPort(0..65535) ALL, Interrupt(0..255) ALL,
Policy ALL, Untyped de frames, MMIO reservado e framebuffer. O inquérito de
consumo desta sessão estabeleceu os factos:

1. O loader do kernel carrega **um único** processo directamente (o init); o
   root completo era, na prática, o root do init apenas.
2. Os filhos do init (registry, llm_agent, vision_agent, virtio-blk) **já**
   recebem apenas caps mintados especificamente (self, registry endpoint,
   scratch frame, virtio device, TCBs/notifs de workers) — least-privilege
   por construção, sem alteração necessária.
3. O init usa os caps globais como **fontes de mint** (ex.: mint de IoPort
   estreito para o driver de teclado) — o padrão de capability-manager
   pretendido.
4. O caminho legado de pager por slot fixo 31 em `handle_user_fault` estava
   **morto** (o pager real do init vive no seu próprio CPTR 170, registado
   via `SYS_TCB_SET_FAULT_HANDLER` por TCB) e o slot 31 colidia com a região
   de slots de root (ROOT_POLICY_SLOT=30).

## Decisão

1. O factory de raiz passa a ser parametrizado por perfil
   (`RootCspaceProfile`): **Minimal** = self CNode + um Untyped bootstrap;
   **SystemManager** = Minimal + fontes de mint de autoridade global
   (IoPort, Interrupt, Policy) + Untyped de frames + MMIO + framebuffer.
2. O loader do kernel concede SystemManager **apenas** ao processo de
   sistema carregado directamente (init), de forma explícita no código;
   qualquer carga directa futura usa Minimal. `create_process_root_cspace()`
   permanece como wrapper nominal de SystemManager (compatibilidade);
   `create_minimal_root_cspace()` é o default para novos criadores.
3. O caminho legado de slot-31 foi removido; o `fault_handler` por TCB é o
   único mecanismo de encaminhamento de faults.
4. Sem feature flag: o único consumidor de produção (loader→init) mantém
   comportamento idêntico; a alteração restringe apenas criadores futuros.
5. Follow-up registado (fora deste ADR): centralizar as constantes de slot
   (root do kernel + CHILD_CSPACE_* do libveridian) em `veridian-shared`.

## Consequências

- Nenhum processo pode obter autoridade de system-manager por via genérica;
   autoridade adicional chega por mint/IPC explícito e é revogável via CDT
   (cobertura confirmada na sessão de revogação).
- A invariância "filhos do init são mint-limitados" fica registada como
   contrato; o loader do init deve mantê-la.
- Boot smoke default obrigatório após qualquer mudança nestes ficheiros
   (executado e PASS nesta sessão).

## Adenda 2026-10-25 — F-10 (direito REVOKE em `SYS_CNODE_REVOKE`)

O cap de self-TCB (slot 0 dos filhos do init) continua **WRITE-only**.
O F-10 passou a exigir `CapRights::REVOKE` apenas para um revoke de
**subtree** (o cap alvo tem descendentes vivos na CDT); apagar uma
**folha** (sem descendentes) remove só a autoridade do próprio chamador e
continua permitido sem REVOKE (opção (b), divisão Delete/Revoke ao estilo
seL4). Assim o `spawn_exit`/`hello` continuam a libertar o self-TCB antes
de `SYS_PROCESS_EXIT` sem que o loader tenha de lhes dar REVOKE, o que
violaria este ADR. Detalhe em `docs/hark-security-findings-c3073c1.md`
§F-10.
