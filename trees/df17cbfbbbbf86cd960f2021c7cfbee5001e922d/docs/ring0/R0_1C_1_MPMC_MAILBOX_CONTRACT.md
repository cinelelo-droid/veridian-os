# R0.1C.1 — Contrato MPMC e saturação segura de mailboxes

**Estado:** concluído para diagnóstico e prova limitada da fila; a validação de
wakeup inter-CPU legítimo e migração de TCB permanece para R0.1C.2.

**Baseline (2026-07-12):** `HEAD` `3ae589a72a9840afc1d9a826518db761cafd1cb3`;
`git hash-object Cargo.lock` `5149b7970df5edac241e01e4471823c911858c56`;
`sha1sum Cargo.lock` `d291d35ef35e085433ab5c6cdf1d147ab817bc6f`.
O `Cargo.lock` raiz não foi modificado.

## Contrato da fila

O kernel usa `heapless::mpmc::Q8<T>`, uma fila MPMC bounded, lock-free e de
capacidade exatamente oito. A fila é criada estaticamente no scheduler; não há
handles de produtor ou consumidor e cada chamada pública recebe `&self`.
`heapless` sincroniza as posições e a sequência de cada célula com atómicos;
`Q8<T>` é `Sync` quando `T: Send`. A implementação interna guarda `T` em
`UnsafeCell<[Cell<T>; 8]>`, onde a célula contém `MaybeUninit<T>`, mas o kernel
não obtém aliases crus dessa storage nem chama os métodos internos.

O elemento de produção é um índice `usize` para `THREADS`. Um índice só pode
entrar na `PUSH_MAILBOXES[target]` depois de a migração lhe atribuir aquele
CPU; o consumidor valida `assigned_cpu`, `Ready` e `!is_migrating` antes de o
colocar na run queue. Assim, copiar ou reinserir um índice de TCB vivo para
simular pressão seria uma segunda alegação de ownership e não é um teste
válido. `PULL_REQUESTS` transporta somente IDs de CPU: o pedido pode ser
perdido quando cheio, mas não perde um TCB.

| Symbol | Producer | Consumer | Element | Locks | IRQ context | SMP context |
| --- | --- | --- | --- | --- | --- | --- |
| `PUSH_MAILBOXES[target]` | `reschedule_current_inner`, `set_affinity`, `handle_pull_task_ipi`, via `enqueue_remote_ready` | `drain_push_mailbox` no loop local/AP e no caminho de reschedule | `usize`: índice único de TCB migrante | a fila é lock-free; `THREADS[idx]` e a `CoreQueue` destino são bloqueadas ao entregar | IPI de preempção acorda o CPU depois de admissão | array global, uma mailbox por CPU destino; N produtores, um dreno lógico por CPU |
| `PULL_REQUESTS[victim]` | loop idle de AP (CPU ladrão) | `handle_pull_task_ipi` no CPU vítima | `usize`: ID do CPU ladrão | fila lock-free; `CoreQueue` vítima e `THREADS[idx]` no tratamento | IPI vector 252 processa pedidos | array global, uma mailbox por CPU vítima; vários ladrões podem pedir |
| `R01C1_REMOTE_MAILBOX` | AP3, uma única vez no seu primeiro loop idle feature-gated | BSP, uma única vez depois de `STI` | mensagem `Copy` com producer/sequence/checksum | só os atómicos internos de `Q8`; não toca em `THREADS` nem `CoreQueue` | o PULL_TASK IPI já existente AP3→BSP é confirmado no seu handler | queue estática de diagnóstico; 1 produtor AP, 1 consumidor BSP |

O inventário incluiu inicialização (`Q8::new` estático), todos os
`enqueue`/`dequeue`, vetores IPI, loops idle e caminhos de mudança de contexto.
Não há acesso cru a `PUSH_MAILBOXES`/`PULL_REQUESTS`, `static mut`, casts,
`UnsafeCell`, `MaybeUninit` ou `copy_nonoverlapping` no código do kernel que
usa estas filas. `static mut KERNEL_STACKS` e os ponteiros de context switch
são independentes da storage MPMC e não foram usados pelo harness.

## Incidente #UD anterior

O antigo hook `r01c-runtime-smp` foi removido. Ele inseria repetidamente um
token de TCB vivo numa mailbox real enquanto segurava uma run queue, violando o
contrato de ownership acima; por isso não é reproduzido. O `#UD` observado
corresponde ao `ud2` de debug em
`core::ptr::copy_nonoverlapping::precondition_check` (a instrução aborta se
origem/destino não forem alinhados e não-nulos, ou se a cópia não for
non-overlapping). A implementação `heapless::mpmc` não chama
`copy_nonoverlapping`: escreve com `MaybeUninit::write` e lê com `ptr::read`.

Uma imagem temporária com checkpoints demonstrou que as duas chamadas locais
do loader (`loader/mod.rs` cópia do PML4 e `loader/elf.rs` cópia de segmento)
passaram antes e depois do carregamento ELF, sem `#UD`. O artefacto histórico
não preservou caller, registos ou backtrace; portanto não é correcto atribuir
o primeiro predicado violado a uma dessas chamadas nem à mailbox. A causa
material identificada é a instrução `ud2` da precondição de
`copy_nonoverlapping`; a origem exacta da chamada não é recuperável sem um novo
reprodutor legítimo. Não foi introduzido bypass de precondição, `unsafe` novo,
ou injeção de token duplicado.

## Regressões e runtime

O harness host usa a API pública `Q8<MailboxMessage>` e mensagens
`{ producer_id, sequence_number, payload_checksum }`. Cobre fila vazia,
capacidade oito e rejeição com devolução do item, wraparound acima de 256
operações, rounds de saturação, ordem FIFO apenas na sequência sem concorrência,
interleaving determinístico e dois produtores/dois consumidores reais em
threads host, verificando ausência de perda e duplicação.

O feature `r01c1-runtime-mpmc` primeiro executa uma `Q8` stack-local no BSP
antes de `STI`: empty/full, capacidade, wraparound e fill/drain não recebem
IRQ. Depois arma uma mailbox estática de diagnóstico antes do arranque dos APs.
AP3 produz uma única mensagem e emite o PULL_TASK IPI já existente para o BSP;
o BSP, após `STI`, confirma tanto a mensagem como o wakeup real. QEMU temporário
`-smp 4` registou todos os marcadores e as linhas `remote producer cpu=3`,
`real wakeup cpu=0 producer=3` e `remote consumer cpu=0`, sem `INVALID OPCODE`.
Os marcadores multi produtor/consumidor no kernel continuam uma agenda
determinística no BSP; a concorrência paralela 2P/2C é prova host, não uma
alegação de migração de TCB.

## Limites e próxima fase

Isto prova a queue MPMC entre dois CPUs e o wakeup PULL_TASK observado, mas não
prova contenção de TCB nem migração com TCBs legítimos. R0.1C.2 deve criar essa
prova runtime de scheduler com identidades únicas e confirmação explícita de
wakeup por CPU, sem alterar ABI ou usar tokens fabricados. Não avançar para
R0.1D nesta fase.
