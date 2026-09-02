# Hardening Findings — Agente A

Data de início: 2026-09-01
Worktree: C:/Users/leo1l/veridian-hardening-A-wt
Branch: hardening-A
Base: 09b9c914e08496c3efd773bd0519f7246d955074 (phase5-reconciled HEAD)

Escopo: NÚCLEO DO KERNEL
  kernel/src/arch/x86_64/  (context, gdt, idt, interrupts, smp, syscall,
                            vmx, svm, hypervisor, pre_if_hpet)
  kernel/src/acpi/         (madt, hpet, pm_timer, tables)
  kernel/src/mm/           (address, pmm, vmm, page_table)
  kernel/src/sched/        (scheduler, thread, context_switch)
  kernel/src/loader/       (elf, spawn_user_process)
  kernel/src/cap/          (capability, space, cnode, cdt, untyped)
  kernel/src/main.rs
  shared/
  bootloader/

## Imprescindíveis acumulados para Phase 6
- Finding #1 (host test harness PMM portabilidade — bloqueia verificação PMM em Windows) — talvez (depende do OS de validação de Phase 6)

## Findings

## Finding #1
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/mm/pmm.rs:184-196 (interage com kernel/tests/r01a-host/src/lib.rs:5241 stand-in `__kernel_end`)
- **Escopo:** tests (cross-boundary: produção pmm.rs é Agente A, harness é Agente B)
- **Severidade:** ALTO
- **Categoria:** inconsistência / teste-faltante (portabilidade OS do harness)
- **Descrição:** A bateria host `r01a-host` tem 4 falhas pré-existentes em phase5-reconciled quando corrida em Windows nativo (em WSL/Linux passam).
- **Evidência:**
  - pmm.rs:184-190:
    `let kernel_end_phys_raw = unsafe { (&__kernel_end as *const u8 as u64).wrapping_sub(0xFFFFFFFF80000000) }.wrapping_add(0x200000);`
  - harness lib.rs:5241: `#[unsafe(no_mangle)] pub static __kernel_end: u8 = 0;`
  - host-test.log: `test result: FAILED. 890 passed; 4 failed` — todas em `phase2_tests::pmm_reservation::*` com `left: 0` (free_frames == 0).
- **Impacto:** No host Windows, `__kernel_end` reside num endereço baixo; `wrapping_sub(0xFFFFFFFF80000000)` ≈ `addr + 0x80000000`, logo `kernel_end_phys` ≈ 2 GiB. A reserva da imagem do kernel `(0x200000, kernel_end_phys)` cobre toda a alocação heap do teste (`aligned_span` 2 MiB fica abaixo de ~2 GiB em Windows), reservando 100% das frames → 0 livres. Em WSL/Linux o alocador coloca o buffer acima de ~2 GiB e os testes passam. Isto bloqueia a verificação host de qualquer alteração ao PMM em Windows. NÃO é bug de produção (on-target `__kernel_end` é o símbolo real em KERNEL_VMA e o wrapping produz o phys correto).
- **Correção proposta:** Responsabilidade do Agente B / arquiteto: tornar o stand-in `__kernel_end` do harness determinístico e independente do sítio de alocação (ex: override do cálculo de `kernel_end_phys` em modo host, ou alocar o buffer de teste acima de `kernel_end_phys`, ou usar `cfg` para saltar a reserva da imagem do kernel em modo host). Agente A não modifica kernel/tests/.
- **Diretiva do arquiteto (2026-09-02):** Após fechar iommu, Agente B tria: se for bug real de kernel → novo finding com fix+teste; se for só harness/Windows → corrige o harness ou documenta no ledger com disposição. NÃO é waiver.
- **Estado:** ABERTO (cross-boundary — triagem delegada ao Agente B pós-iommu)
- **Commit de fix:** —
- **Teste adicionado:** — (teste existente `phase2_tests::pmm_reservation::*` já demonstra a falha)
- **Imprescindível para Phase 6:** talvez (se a validação de Phase 6 correr em Windows nativo; se correr em WSL/Linux, não)

## Finding #2
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/capability.rs:230-243
- **Escopo:** núcleo (cap)
- **Severidade:** BAIXO
- **Categoria:** lógica / segurança
- **Descrição:** `mint()` para IoPort/Interrupt valida que o sub-range filho está dentro do range pai (`child_start >= parent_start && child_end <= parent_end`) mas NÃO valida `child_start <= child_end`, permitindo mintar um capability com range invertido (ex: start=0x100, end=0x10).
- **Evidência:** capability.rs:237: `if child_start >= parent_start && child_end <= parent_end {`
- **Impacto:** Range invertido é consumido em syscall/mod.rs:2269 como `for port in start..=end` (range vazio em Rust quando start>end) → self-DoS (zero portas habilitadas), sem escalada de privilégios. `badge` é controlável pelo utilizador via SYS_MINT (space.rs:832 `mint_cap_to_cnode_slot`).
- **Correção proposta:** Adicionar `child_start <= child_end` à guarda em capability.rs:237.
- **Estado:** CORRIGIDO
- **Commit de fix:** 753bc3f
- **Teste adicionado:** kernel/src/cap/capability.rs `cap::capability::tests::mint_rejects_inverted_ioport_subrange` (+ `mint_accepts_valid_ioport_subrange`, `mint_without_grant_is_rejected`)
- **Imprescindível para Phase 6:** não

## Finding #3
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/untyped.rs:125-126
- **Escopo:** núcleo (cap)
- **Severidade:** MÉDIO
- **Categoria:** memory-safety / lógica (integer overflow latente)
- **Descrição:** `retype` calcula `total_size = object_size * count as u64` sem verificação de overflow. Para `count` grande, `total_size` faz wrap em u64, podendo passar o check `aligned_watermark + total_size > self.size()` e avançar a watermark por um valor incorreto, quebrando o invariante de contabilidade.
- **Evidência:** untyped.rs:125-126: `let object_size = 1u64 << object_size_bits; let total_size = object_size * count as u64;`
- **Impacto:** Atualmente NÃO alcançável via syscall: `validate_retype_request` (space.rs:469) força `count == 1` para todos os tipos suportados por SYS_RETYPE. Bug latente — `retype` é `pub` e pode ser chamado internamente com count>1 (ex: self_test chama count=4). Defensivo.
- **Correção proposta:** Usar `object_size.checked_mul(count as u64).ok_or(RetypeError::InsufficientMemory)?`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 9b10405
- **Teste adicionado:** kernel/src/cap/untyped.rs `cap::untyped::tests::retype_rejects_overflowing_count`
- **Imprescindível para Phase 6:** não

## Finding #4
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/space.rs:674
- **Escopo:** núcleo (cap)
- **Severidade:** MÉDIO
- **Categoria:** memory-safety / lógica (integer overflow latente, duplicado do #3)
- **Descrição:** `retype_into_slot` recalcula `total_size = (1u64 << object_size_bits) * count as u64` independentemente (para `is_address_in_usable_ram`) com o mesmo padrão de overflow do #3.
- **Evidência:** space.rs:674: `let total_size = (1u64 << object_size_bits) * count as u64;`
- **Impacto:** Mesmo do #3: não alcançável via syscall (count=1), latente.
- **Correção proposta:** `checked_mul` e propagar erro.
- **Estado:** CORRIGIDO
- **Commit de fix:** 14276a8
- **Teste adicionado:** não (latente, count=1 via syscall)
- **Imprescindível para Phase 6:** não

## Finding #5
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/cdt.rs:68-80
- **Escopo:** núcleo (cap)
- **Severidade:** BAIXO
- **Categoria:** lógica (panic/DoS)
- **Descrição:** `init(capacity)` com `capacity == 0` causa underflow/panic: `for i in 0..(actual_cap - 1)` e `self.nodes[actual_cap - 1]` com `actual_cap == 0`.
- **Evidência:** cdt.rs:74: `for i in 0..(actual_cap - 1) {` e cdt.rs:77: `self.nodes[actual_cap - 1].next_sibling = CDT_NONE;`
- **Impacto:** Não alcançável atualmente (apenas `cap::init()` chama `cdt.init(2048)`). Defensivo.
- **Correção proposta:** Guarda `if actual_cap == 0 { self.free_head = CDT_NONE; return; }` no topo de `init`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 5277378
- **Teste adicionado:** kernel/src/cap/cdt.rs `cap::cdt::tests::init_zero_capacity_does_not_panic` (+ `init_normal_capacity_works`)
- **Imprescindível para Phase 6:** não

## Finding #6
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/cdt.rs:144-155
- **Escopo:** núcleo (cap)
- **Severidade:** BAIXO
- **Categoria:** memory-safety (defensivo, index out of bounds)
- **Descrição:** Em `revoke`, o traversal de siblings faz `child = self.nodes[child_idx].next_sibling` FORA da guarda `if child_idx < MAX_CDT_NODES`. Se um `child` corrompido/inválido (>= MAX_CDT_NODES) aparecer, indexa fora do array → panic.
- **Evidência:** cdt.rs:154: `child = self.nodes[child_idx].next_sibling;` (executa mesmo quando `child_idx >= MAX_CDT_NODES` na linha 148)
- **Impacto:** Inalcançável em prática (ids vêm de `alloc_node` que retorna ids < MAX_CDT_NODES e `next_sibling` só contém ids válidos ou CDT_NONE). Defensivo.
- **Correção proposta:** Mover a leitura de `next_sibling` para dentro da guarda, ou fazer `break` se `child_idx >= MAX_CDT_NODES`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 14276a8
- **Teste adicionado:** não (inalcançável sem corrupção prévia)
- **Imprescindível para Phase 6:** não

## Finding #8
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/mm/vmm.rs:626-631 (alloc_zeroed_table); kernel/src/syscall/mod.rs:3226 (SYS_VSPACE_MAP_ANON), 647, 800, 1368, 2175
- **Escopo:** núcleo (mm + syscall cross-boundary dentro do escopo A)
- **Severidade:** MÉDIO-ALTO
- **Categoria:** DoS (kernel panic via syscall)
- **Descrição:** `alloc_zeroed_table` faz `.expect("Out of memory for page table")` → panic. É chamado por `map_page_no_flush`/`map_page` para alocar PDPT/PD/PT intermediárias. Vários syscalls user-reachable chamam `map_page` em loop: `SYS_VSPACE_MAP_ANON` (mod.rs:3226), `SYS_FRAME_MAP` (647), re-map (800), spawn stack (1368), map-com-flags (2175). O data-frame OOM é tratado (mod.rs:3219-3224 retorna u64::MAX), mas o page-table OOM NÃO — panic. Um user mapeando páginas esparsas em muitas regiões 2MiB distintas (cada uma força nova PT = 1 frame) exaure o PMM via page-tables e panic o kernel.
- **Evidência:** vmm.rs:630 `.expect("[VMM] Out of memory for page table")`; syscall/mod.rs:3226 `vmm.map_page(...)` em loop sem catch.
- **Impacto:** DoS — kernel panic por utilizador não privilegiado via syscall válido (só precisa de cap VSpace do próprio processo). Não há escalada de privilégios nem corrupção de memória; é um crash determinístico.
- **Correção proposta:** `alloc_zeroed_table` → `Option<PhysAddr>`; `map_page_no_flush` e `map_page` → `Result<(), &'static str>`; syscall callers propagam (retornam u64::MAX / Err); callers boot/test mantêm `.expect()` (não user-triggered).
- **Estado:** CORRIGIDO
- **Commit de fix:** 2c02b7f
- **Teste adicionado:** estrutural (compiler-enforced Result propagation em todos os callers; PMM OOM já coberto por testes host existentes). VMM não é host-testable (raw pointers via direct map).
- **Imprescindível para Phase 6:** sim (DoS por syscall)

## Finding #9
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/mm/tlb.rs:181-183 (current_cpu_index sem feature); kernel/src/arch/x86_64/syscall.rs:19,257,267; kernel/src/arch/x86_64/interrupts.rs:243,309; kernel/src/sched/scheduler.rs:2707
- **Escopo:** núcleo (arch + mm + sched)
- **Severidade:** MÉDIO
- **Categoria:** robustess/defensivo (OOB access em per-CPU arrays)
- **Descrição:** Sem a feature `r02b-i1-logical-topology` (NÃO é default — `default = []` em Cargo.toml), `current_cpu_index()` retorna `current_apic_id() as usize` — o APIC ID raw, que NÃO é garantido 0-3 em hardware com > 4 cores ou APIC IDs não-contíguos. O comentário em `current_apic_id()` (tlb.rs:148) diz "it is never an array index", mas a implementação default de `current_cpu_index()` usa-o como tal. Vários sítios indexam arrays per-CPU sem bounds check: `CPU_LOCAL[cpu]` (syscall init, set_kernel_stack, interrupt handlers), `CORE_QUEUES[cpu]` (fastpath). `tss::init_core` tem `if cpu_id >= 4 { return; }` mas `syscall::init_core` e os interrupt handlers NÃO tinham.
- **Evidência:** tlb.rs:182 `current_apic_id() as usize`; syscall.rs:45 `CPU_LOCAL[cpu_id]` sem check; interrupts.rs:307 `CPU_LOCAL[cpu]` sem check; smp_bootstrap_model.rs:6 `MAX_CPUS = 4`.
- **Impacto:** Em hardware com APIC IDs não-contíguos (comum em sistemas modernos), o kernel acede OOB a `CPU_LOCAL`/`CORE_QUEUES` → corrupção de memória ou panic. Não é user-exploitável (depende da configuração de hardware/firmware), mas causa crash do kernel em hardware comum. A feature `r02b-i1-logical-topology` resolve o mapeamento APIC→logical mas não é default.
- **Correção proposta:** (1) Defensivo imediato: adicionar bounds check `if cpu >= 4 { return/0; }` em todos os sítios que indexam arrays per-CPU sem guarda (consistente com `tss::init_core`). (2) ~~Correção estrutural: tornar `r02b-i1-logical-topology` default~~ — **REJEITADO pelo arquiteto (ARCH-NOTE-9)**: o default permanece mínimo; o bounds-check é a correção correta. Qualquer fallback APIC→lógico, se feito, vive dentro da feature non-default.
- **Estado:** CORRIGIDO (defensivo — bounds checks adicionados; correção estrutural rejeitada por ARCH-NOTE-9)
- **Estado:** CORRIGIDO (defensivo — bounds checks adicionados)
- **Commit de fix:** 7ad39b6
- **Teste adicionado:** estrutural (bounds checks em compile-time; não host-testable por depender de APIC ID hardware)
- **Imprescindível para Phase 6:** talvez (se Phase 6 correr em hardware com APIC IDs não-contíguos sem a feature de topology)

## Finding #10
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/loader/elf.rs:163,167,235,237,94,146,279
- **Escopo:** núcleo (loader)
- **Severidade:** MÉDIO
- **Categoria:** memory-safety + integer-overflow + address-space-validation
- **Descrição:** O parser ELF tinha múltiplas vulnerabilidades:
  1. **Integer overflow não-verificado** em `start_vaddr + phdr.p_memsz` (linha 163), `end_vaddr + PAGE_SIZE - 1` (linha 167), `file_start + PAGE_SIZE` (linha 235), `phdr.p_vaddr + phdr.p_filesz` (linha 237), e `phdr.p_offset + (copy_start - segment_file_start)` (linha 258). Um ELF malicioso com `p_vaddr` ou `p_memsz` próximos de u64::MAX causaria wrap-around, levando a `num_pages` enorme → PMM exhaustion/crash, ou a cópia de dados para offsets inválidos.
  2. **Sem validação de address space**: `p_vaddr` e `e_entry` não eram validados como estando no espaço de usuário (lower half). Um ELF malicioso poderia mapear segmentos no espaço do kernel (upper half), sobrepondo mapeamentos do kernel.
  3. **Unaligned read UB**: `&*header_ptr` e `&*phdr_ptr` assumiam alinhamento de 8 bytes, mas `&[u8]` tem alinhamento 1. Isto é UB se os dados ELF não estiverem alinhados.
- **Evidência:** elf.rs:163 `start_vaddr + phdr.p_memsz` (sem checked_add); elf.rs:94 `&*header_ptr` (sem read_unaligned); sem check de USER_SPACE_LIMIT.
- **Impacto:** O ELF do init é tipicamente embarcado no kernel (não user-supplied), mas o parser deve ser defensivo. Em hardware onde o init ELF vem de fonte externa (e.g., initrd), um ELF malicioso poderia causar crash do kernel ou mapear código no espaço do kernel.
- **Correção proposta:** (1) Usar `checked_add` em toda aritmética de endereços ELF. (2) Validar `p_vaddr`, `end_vaddr`, e `e_entry` < `USER_SPACE_LIMIT` (0x8000_0000_0000_0000). (3) Usar `core::ptr::read_unaligned` para ler o header e program headers.
- **Estado:** CORRIGIDO
- **Commit de fix:** 7ec9a6c
- **Teste adicionado:** estrutural (checked_add em compile-time; não host-testable por depender de raw pointer ELF parsing no kernel)
- **Imprescindível para Phase 6:** sim (se init ELF vier de fonte externa)

## Finding #11
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/main.rs:999
- **Escopo:** núcleo (boot)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (boot-time)
- **Descrição:** `initrd_start + mm::address::DIRECT_MAP_OFFSET` era uma adição u64 não-verificada. Se `initrd_start` (vindo de BootInfo) fosse próximo de u64::MAX, o endereço virtual wrap-around causaria um slice apontando para um endereço inválido → crash/corruption no boot.
- **Evidência:** main.rs:999 `initrd_start + mm::address::DIRECT_MAP_OFFSET` (sem checked_add).
- **Impacto:** Baixo — `initrd_start` é um endereço físico tipicamente < 4GB, validado pelo bootloader. Mas defensivamente deve usar checked_add.
- **Correção proposta:** Usar `checked_add` e panicar se overflow (boot-time, não user-reachable).
- **Estado:** CORRIGIDO
- **Commit de fix:** 482db0a
- **Teste adicionado:** não (boot-time path, não host-testable)
- **Imprescindível para Phase 6:** não

## Finding #7
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/cap/cnode.rs:130-131
- **Escopo:** núcleo (cap)
- **Severidade:** BAIXO
- **Categoria:** lógica (shift overflow / panic)
- **Descrição:** `CNode::new(radix_bits, ...)` calcula `1usize << radix_bits` sem validar `radix_bits`. Para `radix_bits >= 64` (u8), shift overflow → panic em debug / comportamento definido-em-mascara em release.
- **Evidência:** cnode.rs:131: `let num_slots = 1usize << radix_bits;`
- **Impacto:** Não alcançável via syscall: `validate_retype_request` (space.rs:497) limita `object_size_bits` a `[4..12]` para CNode. `CNode::new` é `pub` e chamado internamente com constantes. Defensivo.
- **Correção proposta:** Validar `radix_bits` (ex: `if radix_bits > 20 { return None; }`) ou usar `checked_shl`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 7f27064
- **Teste adicionado:** kernel/src/cap/cnode.rs `cap::cnode::tests::new_rejects_overflowing_radix_bits`
- **Imprescindível para Phase 6:** não

---

## Notas de Arquitetura

### ARCH-NOTE-9 (2026-09-02) — Default binário permanece mínimo; bounds-check é a correção para #9
- **Decisão:** NÃO tornar `r02b-i1-logical-topology` default. Mudar o default altera o binário default e quebra as provas de identidade C-10/C-11 e o cfg-split.
- **Correção correta:** O bounds-check defensivo que o Agente A adicionou (commit `7ad39b6`) é a correção correta para o binário default. Segurança sob topologia non-default é garantida pelo bounds-check.
- **Fallback APIC→lógico:** Se for implementado, vive dentro da feature `r02b-i1-logical-topology` (non-default). Não deve alterar o comportamento do binário default.
- **Aplica-se a:** Finding #9.

## Finding #12
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/cap/untyped.rs:77-79 (`size()`)
- **Escopo:** núcleo (cap)
- **Severidade:** BAIXO
- **Categoria:** memory-safety (shift overflow / UB)
- **Descrição:** `size()` calcula `1u64 << self.size_bits` sem validar `size_bits`. Como `size_bits` é `u8` (0–255), valores ≥ 64 causam shift-overflow — undefined behaviour em Rust (shift por ≥ bit width). Em debug mode panica ("shift left by N is too large"); em release é UB. `UntypedMemory::new()` é `pub` e não valida `size_bits`. Todos os callers atuais usam valores ≤ 30, mas qualquer código futuro que passe `size_bits ≥ 64` invoca UB.
- **Evidência:** untyped.rs:78: `1u64 << self.size_bits` (sem checked_shl); untyped.rs:67: `pub fn new(base, size_bits: u8)` sem validação.
- **Impacto:** Baixo — não alcançável via syscall (callers internos usam constantes ≤ 30). Defensivo.
- **Correção proposta:** Usar `1u64.checked_shl(self.size_bits as u32).unwrap_or(0)` em `size()`. Para `size_bits ≥ 64`, retorna 0 → `retype` falha com `InsufficientMemory` (space check `aligned_watermark + total_size <= 0`), `is_exhausted()` retorna true, `free_space()` retorna 0. Comportamento seguro.
- **Estado:** CORRIGIDO
- **Commit de fix:** f7420f8
- **Teste adicionado:** `cap::untyped::tests::size_does_not_panic_on_invalid_size_bits` — cria `UntypedMemory` com `size_bits=64`, verifica `size()=0` e `retype` retorna erro (sem panic).
- **Imprescindível para Phase 6:** não

## Finding #13
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/smp.rs:939-957 (legacy), 1474-1480 (R2)
- **Escopo:** núcleo (arch/smp)
- **Severidade:** BAIXO
- **Categoria:** memory-safety (OOB access em boot_buf)
- **Descrição:** `boot_buf` é `[(u8, u32); 4]` e `boot_n` incrementa sem bounds check em três loops que populam a lista de APs a bootar. Se o iterador da topologia (`ap_targets.iter()` ou `a1_selected_targets.iter()`) retornar mais de 4 alvos, `boot_buf[boot_n]` acede OOB. O modelo de topologia limita a `MAX_CPUS=4`, mas não há guarda explícita no loop.
- **Evidência:** smp.rs:947 `boot_buf[boot_n] = ...; boot_n += 1;` sem check `boot_n < 4`; smp.rs:1477 igual.
- **Impacto:** Baixo — o modelo de topologia (`smp_bootstrap_model`) valida `logical < R02A1_MAX_CPUS=4` em `r02a1_configure`, e `frozen_ap_targets` é limitado pela topologia congelada. Mas defense-in-depth: se o modelo for alterado ou um bug corromper a topologia, OOB → corrupção de stack.
- **Correção proposta:** Adicionar `if boot_n >= 4 { break; }` antes de cada `boot_buf[boot_n]` nos três loops (legacy A.1, legacy I.1, R2).
- **Estado:** CORRIGIDO
- **Commit de fix:** d19a85d
- **Teste adicionado:** estrutural (bounds check em compile-time; não host-testable por ser feature-gated e depender de topologia/hardware)
- **Imprescindível para Phase 6:** não

## Finding #14
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/smp.rs:775 (`lapic_set_oneshot`)
- **Escopo:** núcleo (arch/smp)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (timer correctness)
- **Descrição:** `lapic_set_oneshot` calculava `initial_count = (micros * ticks_per_10ms) / 10000` sem `checked_mul`. Para valores muito grandes de `micros` (e.g., timeout de scheduler com deadline distante), o produto `micros * ticks_per_10ms` pode exceder `u64::MAX`, causando wrap-around para um valor pequeno → o timer LAPIC dispara imediatamente em vez de após o delay pretendido. Isto não causa crash, mas interrompe a corretude do scheduler.
- **Evidência:** smp.rs:775: `(micros * ticks_per_10ms) / 10000` (sem checked_mul).
- **Impacto:** Baixo — os callers atuais (`schedule_next_timer`, fallbacks) passam valores tipicamente < 10ms. Mas `schedule_next_timer` pode passar `entry.sched_ctx.remaining` ou `evt.deadline - q.local_ticks` que são u64 e teoricamente grandes. O overflow produz um timer incorreto, não crash.
- **Correção proposta:** Extrair a fórmula para `lapic_oneshot_count(micros, ticks_per_10ms)` usando `checked_mul`. Em overflow, retornar `u64::MAX` que é depois clamped pelo caller ao máximo 32-bit do registo APIC (0xFFFFFFFF).
- **Estado:** CORRIGIDO
- **Commit de fix:** d19a85d
- **Teste adicionado:** `lapic_oneshot_count_no_overflow` no harness host (r01a-host/src/lib.rs) — testa a fórmula com valores normais e overflow.
- **Imprescindível para Phase 6:** não

## Finding #15
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/syscall/mod.rs:2104 (SYS_VSPACE_MAP_FRAME), 3196 (SYS_VSPACE_MAP_ANON)
- **Escopo:** núcleo (syscall)
- **Severidade:** MÉDIO
- **Categoria:** security (null-page mapping)
- **Descrição:** `SYS_VSPACE_MAP_FRAME` e `SYS_VSPACE_MAP_ANON` validavam o endereço virtual do utilizador inline, mas não rejeitavam `vaddr=0`. O syscall `SYS_FRAME_MAP` usa `validate_user_page_vaddr` que rejeita vaddr=0 (linha 75-77 de helpers.rs), mas estas duas paths tinham validação inline inconsistente que omitia o check de null. Mapear uma página em vaddr=0 permite ataques de null pointer dereference: um processo malicioso pode mapear código executável em vaddr=0 e depois desreferenciar um function pointer nulo para executar código arbitrário.
- **Evidência:** mod.rs:2104: `if user_vaddr > USER_CANONICAL_TOP || user_vaddr >= DIRECT_MAP_OFFSET` (sem check `== 0`); mod.rs:3196: `if user_vaddr % PAGE_SIZE != 0 || user_vaddr > USER_CANONICAL_TOP` (sem check `== 0`); helpers.rs:75: `if raw_vaddr == 0 { return Err(...) }` (o check que faltava).
- **Impacto:** Médio — um processo com capability de Frame/IoMem e VSpace pode mapear em vaddr=0, contornando a null-page protection que SYS_FRAME_MAP impõe. Isto é uma inconsistência de segurança entre paths de mapeamento equivalentes.
- **Correção proposta:** Adicionar `user_vaddr == 0` às condições de rejeição em ambos os syscalls, consistente com `validate_user_page_vaddr`.
- **Estado:** CORRIGIDO
- **Commit de fix:** e872ea6
- **Teste adicionado:** `vspace_map_rejects_null_vaddr` no harness host (r01a-host/src/lib.rs) — verifica que vaddr=0 é rejeitado e vaddr=PAGE_SIZE é aceito em ambas as paths.
- **Imprescindível para Phase 6:** sim (null-page protection é uma barreira de segurança fundamental)

## Finding #16
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/interrupts.rs:141-145, 179 (`device_not_available_handler`)
- **Escopo:** núcleo (arch/interrupts)
- **Severidade:** BAIXO
- **Categoria:** memory-safety (OOB array index)
- **Descrição:** `device_not_available_handler` (#NM, vector 7) indexa `CORE_QUEUES[cpu_id]` sem bounds check. No path non-r02b, `current_cpu_index()` retorna o APIC ID raw que pode exceder 3 (CORE_QUEUE_COUNT=4). Os handlers #GP e #PF já têm `if cpu < 4` mas #NM não. Se `cpu_id >= 4`, o acesso a `CORE_QUEUES[cpu_id]` causa panic (OOB array index).
- **Evidência:** interrupts.rs:145: `crate::sched::scheduler::CORE_QUEUES[cpu_id].lock()` sem check; interrupts.rs:243: `if cpu < 4 {` (o check que faltava em #NM).
- **Impacto:** Baixo — o kernel é desenhado para max 4 cores e o path r02b usa `.index()` que é bounded. Mas no path non-r02b com APIC IDs não-contíguos, #NM pode panic. O #NM é disparado por FPU usage lazy, que é comum.
- **Correção proposta:** Adicionar `if cpu_id >= crate::sched::placement::CORE_QUEUE_COUNT { fninit; return; }` antes de indexar `CORE_QUEUES`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 91001d5
- **Teste adicionado:** `nm_handler_bounds_check_cpu_index` no harness host — verifica que índices 0-3 são válidos e >=4 são rejeitados.
- **Imprescindível para Phase 6:** não

## Finding #17
- **Data:** 2026-09-02
- **Ficheiro:** shared/src/boot_info.rs:72 (`MemoryMap::regions`)
- **Escopo:** shared (boot info)
- **Severidade:** BAIXO
- **Categoria:** memory-safety (OOB slice panic)
- **Descrição:** `MemoryMap::regions()` usa `&self.entries[..self.entry_count as usize]` sem clamp. Se `entry_count > MAX_MEMORY_MAP_ENTRIES (256)`, o slicing causa panic (OOB). O campo `entry_count` é u32 setado pelo bootloader; `add_region` valida com `assert!`, mas se o bootloader setar `entry_count` diretamente (bypassing `add_region`) ou se a struct for corrompida em memória, o kernel panic no boot.
- **Evidência:** boot_info.rs:72: `&self.entries[..self.entry_count as usize]` (sem clamp para MAX_MEMORY_MAP_ENTRIES).
- **Impacto:** Baixo — o bootloader é trusted e usa `add_region` que valida. Mas defense-in-depth: corrupção de memória ou bug do bootloader pode causar panic no boot antes de qualquer recuperação ser possível.
- **Correção proposta:** Clamp `entry_count` a `MAX_MEMORY_MAP_ENTRIES` em `regions()` usando `core::cmp::min`.
- **Estado:** CORRIGIDO
- **Commit de fix:** efff533
- **Teste adicionado:** `memory_map_regions_clamps_oversized_entry_count` no harness host — verifica que valores normais e overflow (>256, u32::MAX) são clamped corretamente.
- **Imprescindível para Phase 6:** não

## Finding #18
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/vmx.rs:1024 (`Ept::map_range_4k`), 1188 (`direct_ptr_for_gpa`)
- **Escopo:** núcleo (arch/vmx, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (address arithmetic)
- **Descrição:** `Ept::map_range_4k` calculava `gpa + offset` e `hpa.as_u64() + offset` sem `checked_add`, ao contrário de svm.rs (`Npt::map_range_4k`) que já usa `checked_add`. Para mapeamentos grandes com gpa/hpa near u64::MAX, o overflow causa wrap-around → mapeamento EPT incorreto → falha de guest ou corrupção de memória host. `direct_ptr_for_gpa` tinha o mesmo issue com `gpa_start + len` e `hpa_start.as_u64() + offset + DIRECT_MAP_OFFSET`.
- **Evidência:** vmx.rs:1024: `gpa + offset` (sem checked_add); svm.rs:535-537: `checked_add` (o padrão correto); vmx.rs:1188: `region.gpa_start + region.len` (sem checked_add).
- **Impacto:** Baixo — feature-gated (`hypervisor`), valores kernel-controlled (não guest-controlled) no smoke test atual. Mas defense-in-depth: se o guest RAM for mapeado em endereços altos, overflow → EPT incorreto.
- **Correção proposta:** Usar `checked_add` em ambas as funções, retornando `GuestMemoryOutOfRange` / `None` em overflow, consistente com svm.rs.
- **Estado:** CORRIGIDO
- **Commit de fix:** a7d791b
- **Teste adicionado:** estrutural (compile-time com features hypervisor; não host-testable por depender de VMX hardware)
- **Imprescindível para Phase 6:** não

## Finding #19
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:545 (`Npt::map_range_4k`), kernel/src/arch/x86_64/vmx.rs:1033 (`Ept::map_range_4k`)
- **Escopo:** núcleo (arch/vmx + arch/svm, feature-gated)
- **Severidade:** MÉDIO
- **Categoria:** integer-overflow (loop counter)
- **Descrição:** `map_range_4k` usava `offset += PAGE_SIZE` sem `checked_add`. Embora `gpa`/`hpa` usassem `checked_add` para cada iteração, o contador do loop `offset` (u64) não tinha proteção. Para `len` próximo de `u64::MAX & !0xfff`, `offset` faz wrap-around → loop infinito em release mode, remapeando as mesmas entradas repetidamente.
- **Evidência:** svm.rs:545: `offset += PAGE_SIZE;` (sem checked_add); vmx.rs:1033: mesmo padrão.
- **Impacto:** Médio — feature-gated (`hypervisor`), mas `len` é passado pelo caller e poderia ser malicioso em cenários futuros. Loop infinito = DoS do kernel host.
- **Correção proposta:** Substituir `offset += PAGE_SIZE` por `offset = offset.checked_add(PAGE_SIZE).ok_or(...)?` em ambos os ficheiros.
- **Estado:** CORRIGIDO
- **Commit de fix:** 22f7b67
- **Teste adicionado:** estrutural (compile-time com features hypervisor)
- **Imprescindível para Phase 6:** não

## Finding #20
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:1856 (`is_acpi_pm_port`)
- **Escopo:** núcleo (arch/svm, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (u16 arithmetic)
- **Descrição:** `is_acpi_pm_port` calculava `self.acpi_pm_base + 0x0b` com aritmética u16. Se `acpi_pm_base` ≥ 0xFFF5, a soma faz wrap-around modulo 2^16, e a comparação de range torna-se incorreta — o guest pode programar um ACPI PM base alto e a porta nunca é reconhecida como ACPI PM.
- **Evidência:** svm.rs:1856: `port <= self.acpi_pm_base + 0x0b` (u16 + u16 = u16 wrap).
- **Impacto:** Baixo — feature-gated (`hypervisor-linux-smoke`), afeta apenas reconhecimento de portas ACPI PM em smoke test de guest Linux.
- **Correção proposta:** Promover aritmética para u32 com `checked_add`, retornando `None` em overflow.
- **Estado:** CORRIGIDO
- **Commit de fix:** 22f7b67
- **Teste adicionado:** nenhum (smoke-test code, não host-testable)
- **Imprescindível para Phase 6:** não

## Finding #21
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:418,674,683; kernel/src/arch/x86_64/vmx.rs:919,1134,3442
- **Escopo:** núcleo (arch/vmx + arch/svm, feature-gated)
- **Severidade:** MÉDIO
- **Categoria:** integer-overflow (direct-map address calculation)
- **Descrição:** Conversão de phys→virt para direct map usava `phys.as_u64() + DIRECT_MAP_OFFSET` sem `checked_add`. `DIRECT_MAP_OFFSET = 0xFFFF_8000_0000_0000`; para phys ≥ 2^47 (endereços físicos altos suportados por x86_64 de 52 bits), a soma u64 faz wrap-around → ponteiro virtual incorreto → corrupção de memória ou fault. Afeta `SvmPage::new_zeroed_order`, `npt_alloc_zeroed_page`, `npt_table_mut` (svm.rs), e `EptPage::new_zeroed`, chunk zeroing, `table_mut` (vmx.rs).
- **Evidência:** svm.rs:418: `phys.as_u64() + DIRECT_MAP_OFFSET` (sem checked_add); mesmo padrão em 5 outras localizações. Nota: `PhysAddr::to_virt()` em address.rs tem o mesmo issue sistémico, mas está fora do escopo do Lote 3.
- **Impacto:** Médio — feature-gated (`hypervisor`), PMM tipicamente aloca memória baixa (< 4GB), mas defense-in-depth: se PMM alocar de região alta, overflow → write em endereço errado.
- **Correção proposta:** Usar `checked_add(DIRECT_MAP_OFFSET)` em todas as 6 localizações. Funções que retornam `Result` retornam erro; `npt_table_mut`/`table_mut` usam `expect` (panic em overflow, preferível a silently corrupt).
- **Estado:** CORRIGIDO
- **Commit de fix:** 22f7b67
- **Teste adicionado:** estrutural (compile-time com features hypervisor)
- **Imprescindível para Phase 6:** não

## Finding #22 (INFORMATIONAL)
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:538-543 (`Npt::map_range_4k`); kernel/src/mm/address.rs:35 (`PhysAddr::new`)
- **Escopo:** núcleo (arch/svm + mm/address)
- **Severidade:** BAIXO (informational)
- **Categoria:** integer-overflow (52-bit phys addr truncation)
- **Descrição:** `PhysAddr::new` trunca silenciosamente para 52 bits (`addr & 0x000F_FFFF_FFFF_FFFF`). Em `Npt::map_range_4k`, `checked_add` detecta overflow u64 mas não overflow do espaço de 52 bits. Se `hpa_start + offset` exceder 2^52, `PhysAddr::new` trunca os bits altos e o check `hpa.as_u64() & !NPT_ADDR_MASK != 0` em `map_4k_inner` é inefetivo (bits já limpos pela máscara de PhysAddr::new). Resultado: HPA trunca para frame físico baixo (possivelmente frame 0).
- **Evidência:** address.rs:36: `Self(addr & 0x000F_FFFF_FFFF_FFFF)`; svm.rs:538: `PhysAddr::new(hpa_start.as_u64().checked_add(offset)?)` — se resultado > 2^52, truncado silenciosamente.
- **Impacto:** Baixo — requer hpa > 2^52 (4 PB), impossível em hardware atual. Defense-in-depth.
- **Correção proposta:** Validar `hpa_start.as_u64() + offset` contra `0x000F_FFFF_FFFF_FFFF` ANTES de chamar `PhysAddr::new`, ou adicionar método `PhysAddr::new_checked` que retorna erro em truncamento.
- **Estado:** DOCUMENTADO (não corrigido — risco prático nulo, requires hardware não existente)
- **Commit de fix:** N/A
- **Teste adicionado:** N/A
- **Imprescindível para Phase 6:** não

## Finding #23 (INFORMATIONAL)
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:396-448 (`SvmPage`), 894-903 (`VmcbPage`)
- **Escopo:** núcleo (arch/svm, feature-gated)
- **Severidade:** MÉDIO
- **Categoria:** resource leak (missing Drop) — D9/I6 violation
- **Descrição:** `SvmPage` e `VmcbPage` são `Copy` e não implementam `Drop`. Páginas PMM alocadas para `SvmSmokeGuest` (code/stack/iopm/msrpm) e `SvmLinuxGuest` (iopm/msrpm) são leaked quando os objetos saem de scope. O único `Drop` no módulo é para `Npt`. Em execuções repetidas de SVM, isto pode exaurir a PMM.
- **Evidência:** svm.rs:396: `#[derive(Debug, Clone, Copy)] struct SvmPage` — sem Drop; svm.rs:894: `#[derive(Debug, Clone, Copy)] pub struct VmcbPage` — sem Drop.
- **Impacto:** Médio — feature-gated (`hypervisor`), mas D9 classifica convention-owned resource como defect. DoS por exaustão de PMM em lançamentos repetidos.
- **Correção proposta:** Remover `Copy`/`Clone` de `SvmPage`/`VmcbPage`, implementar `Drop` que chama `PMM.lock().free(self.phys, self.order)`. Fixar `ensure_hsave`/`ensure_vmcb` para retornar `&mut`. Fixar callers que copiavam `VmcbPage` out of `MutexGuard` para usar `Option::take()` + restore.
- **Estado:** CORRIGIDO (T7)
- **Commit de fix:** (a commitar)
- **Teste adicionado:** E0184 compile-time guard (Drop impede Copy); verificado temporariamente adicionando `#[derive(Copy)]` → `error[E0184]: the trait Copy cannot be implemented for this type; the type has a destructor`
- **Imprescindível para Phase 6:** não
- **Commit de fix:** N/A
- **Teste adicionado:** N/A
- **Imprescindível para Phase 6:** não

## Finding #24
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/vmx.rs:3417 (`advance_guest_rip_by`)
- **Escopo:** núcleo (arch/vmx, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (guest RIP advancement)
- **Descrição:** `advance_guest_rip_by` calculava `rip + len` sem `checked_add`. `rip` é lido de `VMCS_GUEST_RIP` (guest-controlled) e `len` é o VM-exit instruction length. Para `rip` próximo de `u64::MAX`, a soma faz wrap-around → RIP não-canónico escrito de volta ao VMCS → guest resumido no endereço errado.
- **Evidência:** vmx.rs:3417: `vmwrite_checked(VMCS_GUEST_RIP, rip + len, ...)` (sem checked_add).
- **Impacto:** Baixo — feature-gated (`hypervisor`), guest-controlled, mas resultado é crash do guest (não do host).
- **Correção proposta:** Usar `rip.checked_add(len).ok_or(VmxError::GuestMemoryOutOfRange)?` antes de `vmwrite_checked`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 47b4d87
- **Teste adicionado:** estrutural (compile-time com features hypervisor)
- **Imprescindível para Phase 6:** não

## Finding #25
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/vmx.rs:1837 (`record_first_marker`)
- **Escopo:** núcleo (arch/vmx, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (marker encoding)
- **Descrição:** `record_first_marker` armazenava `value + 1` (encoding: 0 = sentinel "none", value N → stored N+1). Se `value == u64::MAX`, `value + 1` faz wrap para `0` = `LINUX_FIRST_UNSUPPORTED_NONE` (sentinel), e o marker é perdido. O guest pode programar `guest_physical_address = u64::MAX` num unsupported exit e o marker colide com "none".
- **Evidência:** vmx.rs:1837: `marker.store(value + 1, ...)` (sem checked_add); sentinel = 0.
- **Impacto:** Baixo — feature-gated (`hypervisor-linux-smoke`), afeta apenas diagnóstico de smoke test.
- **Correção proposta:** Usar `value.checked_add(1)` — em overflow, o marker não é armazenado (permanece sentinel "none"). D10: overflow rejeita, nunca clampa.
- **Estado:** CORRIGIDO (re-corrigido D10: saturating_add → checked_add+reject)
- **Commit de fix:** 47b4d87 (saturating_add), (a commitar) (checked_add)
- **Teste adicionado:** nenhum (smoke-test code, não host-testable)
- **Imprescindível para Phase 6:** não

## Finding #26
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/vmx.rs:2907 (`handle_vmexit`)
- **Escopo:** núcleo (arch/vmx, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (safety counter)
- **Descrição:** `LINUX_VMEXIT_COUNT.fetch_add(1, ...) + 1` podia fazer wrap após 2^64 exits. O valor wrapped (`0`) faz `exit_count > LINUX_MAX_EXITS` ser falso, desativando o safety check de runaway guest. Embora impraticável atingir 2^64 exits, é um guest-triggered overflow que desativa um limite de segurança.
- **Evidência:** vmx.rs:2907: `fetch_add(1, ...) + 1` (sem saturating_add/checked_add).
- **Impacto:** Baixo — feature-gated (`hypervisor`), impraticável de atingir, mas defense-in-depth.
- **Correção proposta:** Usar `fetch_add(1, ...).checked_add(1).unwrap_or(u64::MAX)` — em overflow, `exit_count = u64::MAX > LINUX_MAX_EXITS`, mantendo o safety check ativo. D10: overflow rejeita (tratado como limit reached), nunca clampa.
- **Estado:** CORRIGIDO (re-corrigido D10: saturating_add → checked_add+unwrap_or(MAX))
- **Commit de fix:** 47b4d87 (saturating_add), (a commitar) (checked_add)
- **Teste adicionado:** estrutural (compile-time com features hypervisor)
- **Imprescindível para Phase 6:** não

## Finding #27
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/vmx.rs:379-392 (`VmxRegion`), 864-869 (`Vmcs`), 904-918 (`VmxRegion::new`/`new_zeroed`), 930-954 (`GuestPage`), 3363-3380 (`vmxoff_bsp`), 3444-3446 (`alloc_zeroed_page`)
- **Escopo:** núcleo (arch/vmx, feature-gated)
- **Severidade:** MÉDIO
- **Categoria:** resource leak (missing Drop + error path leaks) — D9/I6 violation
- **Descrição:** `VmxRegion`, `Vmcs`, e `GuestPage` são `Copy` sem `Drop`. `vmxoff_bsp` limpa `state.ept`/`state.linux_guest` (que têm Drop) mas não liberta VMXON/VMCS/VMX-stack/guest-code pages nem os seta a `None`. Cada `launch_smoke_guest`/`launch_linux_guest_smoke` sobrescreve estes `Option` `Copy` com novas páginas, leaking as antigas. Adicionalmente, `VmxRegion::new_zeroed` tem 2 error paths (alignment fail, direct-map overflow) onde `phys` é leaked antes de `Self` ser construído. Em lançamentos repetidos/falhados, PMM pode ser exaurida.
- **Evidência:** vmx.rs:379: `#[derive(Debug, Clone, Copy)] pub struct VmxRegion` — sem Drop; vmx.rs:3363: `vmxoff_bsp` não seta `state.vmcs`/`state.vmx_stack`/`state.guest_code` a None; vmx.rs:916: error path sem `PMM.lock().free(phys, 0)`.
- **Impacto:** Médio — feature-gated (`hypervisor`), mas D9 classifica convention-owned resource como defect. DoS por exaustão de PMM em lançamentos repetidos/falhados.
- **Correção proposta:** Remover `Copy`/`Clone` de `VmxRegion`/`Vmcs`/`GuestPage`, implementar `Drop` que chama `PMM.lock().free(phys, 0)`. Em `vmxoff_bsp`, setar `state.vmxon`/`state.vmcs`/`state.vmx_stack` a `None`. Em `VmxRegion::new_zeroed`, chamar `PMM.lock().free(phys, 0)` antes de retornar `Err`. Reescrever `alloc_zeroed_page` para alocar diretamente (não via `VmxRegion`). Usar `core::mem::forget` em `GuestPage::new_smoke_code` para transferir ownership sem Drop. Fixar `configure_vmcs_host_state` para tomar `&VmxRegion`. Fixar `init_bsp_vmxon` para usar `as_ref()` em vez de `expect()` out of MutexGuard.
- **Estado:** CORRIGIDO (T7)
- **Commit de fix:** (a commitar)
- **Teste adicionado:** E0184 compile-time guard (Drop impede Copy); verificado temporariamente adicionando `#[derive(Copy)]` → `error[E0184]: the trait Copy cannot be implemented for this type; the type has a destructor`
- **Imprescindível para Phase 6:** não

## Finding #28 (A3 cross-check)
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/arch/x86_64/svm.rs:954-993 (`VmcbPage` read/write accessors), 815 (`SvmSmokeGuest::verify_instruction`); kernel/src/arch/x86_64/vmx.rs:2668 (`configure_vmcs_host_state`)
- **Escopo:** núcleo (arch/svm + arch/vmx, feature-gated)
- **Severidade:** BAIXO
- **Categoria:** integer-overflow (base + offset in VMCB/VMCS field math) — A3 cross-check
- **Descrição:** VMCB field accessors (`write_u8/16/32/64`, `read_u8/16/32/64`) calculavam `self.virt() + offset as u64` sem `checked_add`. `check_offset` valida `offset + len <= PAGE_SIZE` mas não protege contra overflow do endereço virtual (virt + offset). Mesma classe que B-009 (virtio/transport.rs mmio wrap). Adicionalmente, `configure_vmcs_host_state` tinha `stack.virt + PAGE_SIZE` sem checked_add, e `verify_instruction` tinha `self.code.virt + (offset + i) as u64` sem checked_add.
- **Evidência:** svm.rs:954: `(self.virt() + offset as u64) as *mut u8` (sem checked_add); vmx.rs:2668: `(stack.virt + PAGE_SIZE) & !0xf` (sem checked_add); svm.rs:815: `self.code.virt + (offset + i) as u64` (sem checked_add).
- **Impacto:** Baixo — HOST-DERIVED offsets (constantes VMCB < 4096, PAGE_SIZE = 4096), mas D10 requer overflow rejects. Se virt for near u64::MAX (phys ≥ 2^47), wrap → write em endereço errado.
- **Correção proposta:** Extrair `field_ptr()` helper com `checked_add` em VMCB accessors. Usar `checked_add` em `configure_vmcs_host_state` e `verify_instruction`.
- **Estado:** CORRIGIDO
- **Commit de fix:** (a commitar)
- **Teste adicionado:** estrutural (compile-time com features hypervisor)
- **Imprescindível para Phase 6:** não

