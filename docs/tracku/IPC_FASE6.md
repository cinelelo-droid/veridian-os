# IPC-FASE6 — Honestidade de herança de prioridade + registo da decisão CAP_SPACE

**Lane:** `impl-ipc-fase6` — branch `feat/ipc-fase6` off `origin/wave1/integration` (tip `@f0f833ca6`, IPC Fase 5 fundida).
**ADR:** `docs/adr/IPC-FASE6.md`. **Pins:** `kernel/tests/r01a-host/src/r_ipc_fase6.rs`. **Sidecar:** `kernel/logs/solo-integration/ipc-fase6.cmd.txt`.

## O que a fase é

Doc-heavy, code-light. Duas lacunas de honestidade: (1) a ordenação de entrega por prioridade sob `pi-inheritance-order` é observável mas o contrato não a nomeava — e a mecânica (scan O(n) `try_lock` que aborta inteiro sob contenção, `effective_priority` com staleness limitado D4/D8, doação priority-only D6) não sustenta qualquer garantia hard-RT; (2) a serialização `CAP_SPACE` do IPC-com-caps em SMP nunca tinha sido registada como decisão. Zero mudança de semântica: edições em `kernel/src` limitam-se a comentários que passam a corresponder ao código.

## Decisões do ADR (adr/IPC-FASE6.md)

1. **`pi-inheritance-order` é best-effort.** Um scan com sucesso entrega o waiter vivo de maior `effective_priority` observado (FIFO entre iguais); uma única contenção `try_lock` em qualquer nó — mesmo um que seria descartado — aborta a selecção inteira: o pop falha, o caller enfileira-se ou toma `SYS_ERR_IPC_WOULD_BLOCK`, a leg-1 do fastpath devolve 0 ao slowpath e a leg encadeada do REPLY_RECV parqueia o servidor (não é fallback). Um scan abortado lê-se como fila vazia em toda consulta: peers vivos já enfileirados ficam stranded (as duas filas podem ter waiters vivos) e só desbloqueiam por nova chegada ao endpoint ou pelo prazo R15 do próprio waiter. Nunca degrade silencioso para FIFO. Os valores comparados são de instantes diferentes e só recomputam no conjunto fechado D4; D6 mantém `SchedContext` única autoridade de CPU-time — prioridade doada não executa servidor sem budget.
2. **Features não-default.** `pi-inheritance-order` implica `pi-inheritance`; o perfil default não carrega PI — a entrada da lista de features foi repartida: `pi-inheritance` invisível, `pi-inheritance-order` observável-best-effort.
3. **"Head" = candidato de selecção.** As células `MAX-20` e as dispositions Fase-1/Fase-2 que dizem "head receiver/sender" passam a ler-se como cabeça FIFO no default e pick ordenado sob a feature; o veto de janela Fase-1 mantém a forma (consulta UM candidato; nunca desce a fila à procura de fit — entrega ordenada pode desligar um receiver mid-queue sem dequeue-cascata dos anteriores).
4. **Zero hard-RT.** Auditoria do contrato não encontrou nenhuma frase de bound temporal — um deadline R15 limita a ESPERA, nunca a ordem de acordar ou o tempo de serviço. Nenhuma promessa nova criada.
5. **`CAP_SPACE` não-decomposição registada.** Um `spin::Mutex<CapabilitySpace>` global serializa todo IPC-com-caps em SMP; aceite a `CORE_QUEUE_COUNT = 4` (hold e conjunto de competidores ambos limitados). Decomposição GATED no modelo Fase-0 verificar uma ordem de lock formal para um esquema mais fino — o modelo reproduz `CAP_SPACE -> THREADS[i]` verbatim. Scheduling contexts estilo MCS → ADR separado (nomeado, não escrito).
6. **Modelo: zero estados novos.** O consult de pop modela "primeiro waiter vivo" como representante canónico de "um waiter entregável"; invariáveis são selection-agnostic — registado no mapa de fidelidade e no header do modelo.

## Arquivos tocados

- `docs/adr/IPC-FASE6.md` — o ADR (Problema / Decisões A-B-C / sweep tabelado / Consequências).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — lista de features repartida + `### Recorded dispositions (IPC Fase 6 — ...)`.
- `kernel/src/ipc/endpoint.rs` — doc de `select_max_effective` + comentários de `pop_send`/`pop_recv` qualificados best-effort.
- `kernel/src/arch/x86_64/syscall.rs` — dois comentários C2-D5 qualificados.
- `kernel/tests/ipc-model/src/lib.rs` + `model.rs` — nota de pressupostos (selecção não-modelada) + header Fase-4..6.
- `kernel/tests/r01a-host/src/r_ipc_fase6.rs` — bateria de pins doc-content + âncoras + bookkeeping.
- `kernel/tests/r01a-host/src/lib.rs` — admits x3 (MODS sorted, ROWS sorted, decl END) + re-aim `recount:kernel_loc`.
- `TRACK-U-NATIVE-USERLAND.md` — linha END `| ipc-fase6-pi-honesty |`.
- `kernel/logs/solo-integration/ipc-fase6.cmd.txt` — sidecar com gates verbatim.

## Testes

- **r_ipc_fase6 (host):** pins de conteúdo documental — a redacção best-effort está no contrato e nos comentários, o registo CAP_SPACE existe, as âncoras do modelo/ADR/lane-doc/TRACK-U/sidecar estão presentes, admits/END/successor hatch verificados.
- **Re-aims:** `recount:kernel_loc` (comentários novos em `kernel/src`) — literal re-derivado ao vivo na cabeça da lane.
- **Expected-red:** census pins de siblings cujos literais de censo são pré-tip — classificados no sidecar, não perseguidos.
