# Reclamação do Untyped de spawn (watermark sem rebobinagem)

Estado: proposta de desenho, 2026-12-14. Bloqueia Native Alpha, critério 8 (ciclo de vida estável em corridas longas).
Evidência: `docs/validation/2026-12-14-soak-ciclo-de-vida.md` (+43008 B/spawn no Untyped 0; o 57.º `run` falha com `free=0`).

## 1. Estado actual

- O pm (`pm/src/pm_loader.rs:268 spawn_driver_domain`) faz todos os retypes a partir de **uma só** fonte, `CPTR_BOOTSTRAP_UNTYPED` (`pm/src/runtime.rs:41-74`), o Untyped de 4 MiB. Os retypes são `retype_tcb` (l.324), `retype_cnode_into(.,12)` (l.329) e `retype_frame_4k_into` por página de ELF, de pilha e de DDENV (l.472, 543, 580). Há ainda um frame de scratch por página de pilha, que é o mesmo `stage` zerado e remapeado.
- O kernel serve isso em `retype_into_slot` (`kernel/src/cap/space.rs:3608`), que chama `Untyped::retype` (`kernel/src/cap/untyped.rs:151`). Esta função alinha o watermark e avança `watermark = aligned + count*size` (l.182-191). O pm não faz mais nenhuma chamada ao Untyped.
- Soma por spawn: TCB 2^11 = 2048 B (`TCB_OBJECT_SIZE_BITS`, space.rs:173), CNode radix 12 = 4096 B (`1<<object_size_bits`, space.rs:3646-3650) e 9 frames de 4 KiB = 36864 B (hello/bye: ~4 de ELF + `DOMAIN_STACK_PAGES`=4 + 1 DDENV). O total é 2048+4096+36864 = **43008 B**, igual aos 43008 B medidos. A partição ELF/stack é inferida do código e não foi medida em runtime; o preenchimento de alinhamento do TCB de 2 KiB não está resolvido. O VSpace (PMM, `vspace_create`) não sai do Untyped e não foge, como mostra `pmm_free` constante.
- Saída ou kill: `reap_dead_band`/`revoke_band` (`pm/src/spawn_door.rs:446-510`) fazem `cnode_revoke` do TCB, do CNode e do stage span. O kernel apaga os registos dos frames (`free_frame_object`, space.rs:17798). Quando o pai é `ParentRef::Untyped`, o comentário diz "the parent owns the range" e **não devolve nada** (l.~17850). `free_untyped_object` (l.~17740) só devolve ao PMM Untypeds `PmmOwned`.
- Porque o watermark nunca recua: `Untyped::reset` (untyped.rs:206) é só de self-test (`cap/mod.rs:175`) e o doc-comment diz "no production path rewinds a watermark". O alocador é bump puro: um buraco a meio não é reutilizável e o fim só recuaria se tudo abaixo morresse. No Untyped 0 isso nunca acontece, porque vivem lá os objectos de longa duração do boot (~1,7 MiB).

## 2. Como o seL4 resolve, e o que já temos

No seL4, o `revoke` sobre o Untyped apaga todos os filhos (CDT) e, quando já não há filhos, repõe `freeIndex = 0`. O Untyped funciona como arena de uma vida, de preferência por tarefa. Já temos: a árvore CDT com `ParentRef::Untyped`, `revoke_cap_in_slot` (space.rs:14102), o scan autoritativo `has_live_child_with_parent` (space.rs:18621, sem contadores, DESIGN §2.2), o pin `UntypedChildren` (l.18182) e o scrub do retype de Frame (F-UR-1, l.3839, que torna seguro reutilizar a memória). Falta o passo "sem filhos, logo watermark = 0". O comentário de untyped.rs:201-204 diz que o revoke nunca o faz. F-UR-2 observa que os bytes carvados de tipos só de registo (TCB, CNode, Endpoint) são fantasma, pelo que só os Frames ocupam RAM real.

## 3. Opções

| Opção | Ideia | Risco | Tamanho |
|---|---|---|---|
| A | Untyped-filho por spawn, retypado do pool e revogado no reap | O buraco que ele deixa no pai bump não é reutilizável: sem free-list no pai nada se ganha | M, e acaba por exigir B |
| B | Free-list/slab de slots de tamanho fixo no Untyped | Mexe no núcleo do CDT, no alinhamento e na quota F-UR-2; superfície maior de auditoria | L (3+ lanes) |
| C | pm cria uma vez, no arranque, K sub-Untypeds (um por banda) e recicla-os inteiros | Pequeno rewind no kernel; K bandas ocupam RAM fixa | S/M |

Detalhe de C: K = nº de bandas (4, `spawn bands used 0/4`). Cada sub-Untyped é 2^17 (128 KiB), o que cobre 24 páginas de PT_LOAD + 4 de pilha + 1 de DDENV + TCB + CNode (<=127 KiB); o custo fixo é 512 KiB, uma vez. O pm passa a carvar TCB/CNode/frames da banda a partir do sub-Untyped da banda. O reap já faz `revoke_band`. No kernel, uma função nova `rewind_if_childless(untyped)` é chamada no fim de `revoke_cap_in_slot` e de `destroy_cspace_on_exit`, sob o `CAP_SPACE` já detido. Ela só actua em Untypeds marcados `rewindable` (filhos de Untyped criados com um flag no retype, sem tocar no PMM) e só se `!has_live_child_with_parent`; então `watermark = 0`. Pinos (DMA, IPC buffer, frame ainda mapeado/retido) deixam o filho vivo e o rewind adia-se; a segurança vem do scan, e a ausência de mapeamentos vem de `unmap_frame_translations`, que corre antes da libertação do frame (space.rs:17809). O scrub F-UR-1 corre no próximo retype de Frame. O custo é um scan por revoke (O(registos), só em Untypeds marcados).

**ABI e locking.** A opção C não acrescenta syscalls nem altera os braços `SYS_*` hasheados por `tools/check-abi-freeze.sh`: `SYS_RETYPE` já recebe o cptr de origem, e o rewind vive em `cap/space.rs` e `cap/untyped.rs`. A marcação `rewindable` deve derivar do contexto (retype de Untyped a partir de Untyped) e não de um argumento novo; se mesmo assim obrigar a mexer em `syscall/mod.rs`, trata-se como excepção sujeita à regra de congelação. Locking: nada de novo, a ordem é CAP_SPACE -> EDIT -> PMM e o rewind é só aritmética sob CAP_SPACE. Em SMP, `revoke` e `retype` já se serializam em CAP_SPACE, logo não há janela entre o scan e o reset.

## 4. Recomendação e plano

**C, com o rewind-quando-sem-filhos no kernel**, e a opção B como evolução futura (não bloqueia o Alpha). Reutiliza o CDT existente, tem o menor raio de auditoria, e corrige também o limite de ~55 spawns.

1. **Lane 1, kernel (S):** `Untyped::rewind_if_childless` + flag `rewindable` (untyped.rs) e hook em `revoke_cap_in_slot`/`destroy_cspace_on_exit` (space.rs). Testes em `kernel/tests/r01a-host`: (a) com um filho vivo não recua; (b) sem filhos, `watermark == 0`; (c) um frame ainda pinado ou mapeado impede o rewind; (d) o frame reutilizado é zerado (F-UR-1); (e) o Untyped não marcado nunca recua (regressão do Untyped 0).
2. **Lane 2, pm (M):** fazer `retype_*` receber o cptr de origem; criar K sub-Untypeds no arranque (slots novos no `slot_layout`, a orçamentar); ligar cada um à banda em `spawn_pool.rs`; o `revoke_band` fica igual. O caminho de falha (`spawn_unwind`) tem de ficar com rewind depois do desenrolar.
3. **Lane 3, validação (S):** `tools/check-boot-smoke.sh --soak-probe 50` e depois `--soak-probe 200` com `SOAK_UT_BYTES_PER_SPAWN=0` (estrito, delta do Untyped 0 = 0), PMM/registos/bandas a 0; mais um caso de ELF grande e de kill a meio do spawn. Actualizar `ALPHA-ACCEPTANCE` linha 8.

Critério de aceitação: os testes r01a-host passam, a sonda estrita de 50 e a de 200 passam, o smoke por omissão e `check-abi-freeze.sh` ficam inalterados.

## 5. Passo 1 — feito (lane/rewind)

- Kernel: `CapabilitySpace::rewind_childless_sub_untypeds` (`cap/space.rs`) e `UntypedMemory::rewind` (`cap/untyped.rs`, delega em `reset`). É chamada no fim de `revoke_cap_in_slot` (caminho `Ok`) e em `destroy_cspace_on_exit` (depois de `destroy_cspace_with`), sob o `CAP_SPACE` já detido; é só aritmética, sem EDIT nem PMM.
- "Sub-Untyped" deriva do contexto, sem flag nem ABI nova: a ranhura do Untyped tem `parent == ParentRef::Untyped`. Os Untypeds de arranque, de raiz e `Foreign` têm `ParentRef::None` e nunca recuam. Nenhum braço de `syscall/mod.rs` foi tocado.
- Segurança: só recua se `watermark > 0` e `!has_live_child_with_parent` (o scan autoritativo). Um frame ainda mapeado (registo de tradução sem VSpace registado ou unmap falhado) ou com pin DMA/IPC fica retido por `free_frame_object`, logo a ranhura continua ocupada e o recuo adia-se; filhos, caps e sub-Untypeds aninhados contam todos como filhos vivos.
- Zeragem (F-UR-1): o scrub vive no carve de Frame em `retype_into_slot` (só bare-metal); a memória recarvada é zerada no retype seguinte, não no rewind.
- Testes: módulo `orch4_rewind_tests` em `r01a-host/src/r19_untyped_a1.rs` (recuo com todos os filhos mortos, filho vivo, frame mapeado/DMA, Untyped de raiz, saída de domínio, pin do scrub).
- Em aberto: `SYS_RETYPE` ainda não aceita `CapType::Untyped` como produto (`validate_retype_request`), logo o pm ainda não consegue criar sub-Untypeds; isso é o passo 2. O runtime não muda enquanto isso.

## 6. Passo 2 — nota de progresso (orch4-pmut)

- Implementado na árvore de trabalho de `lane/pmut` (por commitar): `validate_retype_request` ganha o braço `CapType::Untyped` (count=1, size_bits 12..=22), `retype_alloc` cria o sub-Untyped (`new_foreign`, `ParentRef::Untyped`), quota e `clear_registry_object` estendidos; só `cap/space.rs`, nenhum braço de `syscall/mod.rs` (sem emenda ABI). O pm cria 4 sub-Untypeds de 128 KiB no arranque (slot `anchor_base` de cada banda, livre em pm) e `spawn_driver_domain` carva TCB/CNode/frames a partir do da banda.
- Verde: build, `check-boot-smoke.sh`, `--lifecycle-probe`, `SOAK_UT_BYTES_PER_SPAWN=0 --soak-probe 50` (delta Untyped 0 = 0 B em 100 spawns). `check-abi-freeze.sh` falha igual no HEAD limpo (proveniência pré-existente).
- Pendente: dois pinos semânticos do r01a (`r_cap_audit1::retype_whitelist_count_one_and_no_nested_untyped`, `r_mem_audit1::untyped_lifecycle_conformant_anchors`) afirmam "sem braço Untyped" e precisam de re-aim deliberado; os pinos de LoC já foram re-aimados (+27 em space.rs). Falta voltar a correr o r01a completo e commitar.
