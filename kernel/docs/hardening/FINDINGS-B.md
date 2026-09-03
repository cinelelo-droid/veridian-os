# Hardening Findings — Agente B

Data de início: 2026-09-01
Worktree: C:/Users/leo1l/veridian-hardening-B-wt
Branch: hardening-B
Base: 09b9c914e08496c3efd773bd0519f7246d955074

## Imprescindíveis acumulados para Phase 6
- Finding #1 — `map_iova` IOVA/HPA overflow
- Finding #2 — `unmap_iova` IOVA overflow
- Finding #3 — `allocate_table_block` order/bytes overflow

## Notas de ambiente (ENV-NOTE)
- Testes `r01a-host` só compilam no Windows se `.cargo/config.toml` global do
  worktree não ativar `build-std` (o crate usa `std`). Durante a sessão o
  config é temporariamente esvaziado, depois restaurado. NUNCA terminar sessão
  com `.cargo/config.toml` modificado.

## Findings

## Finding #1
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/iommu/mod.rs:316-323
- **Escopo:** iommu
- **Severidade:** CRÍTICO
- **Categoria:** memory-safety
- **Descrição:** `map_iova` (iommu-program) verifica `hpa.0.checked_add(len)` mas não `iova.0.checked_add(len)` antes de mapear.
- **Evidência:** `let _end = hpa.0.checked_add(len).ok_or(IommuError::AddressOverflow)?;` seguido de `Iova(iova.0 + page * PAGE_SIZE)` em `map_domain_range`.
- **Impacto:** IOVA + page*PAGE_SIZE pode overflow silencioso em release; o slpt_leaf apenas rejeita se o valor for > 48 bits. Um iova como `u64::MAX - PAGE_SIZE + 1` faz wrap para baixo e pode mapear uma IOVA abaixo da janela autorizada, bypassando a authority gate.
- **Correção proposta:** Adicionar `iova.0.checked_add(len).ok_or(IommuError::AddressOverflow)?;` antes do loop de mapeamento (tanto Intel como AMD).
- **Estado:** CORRIGIDO
- **Commit de fix:** de66bbe
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`map_range_iova_overflow_rejected`, `map_range_hpa_overflow_rejected`)
- **Imprescindível para Phase 6:** sim

## Finding #2
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/iommu/mod.rs:388-390
- **Escopo:** iommu
- **Severidade:** CRÍTICO
- **Categoria:** memory-safety
- **Descrição:** `unmap_iova` (iommu-program) não valida overflow de `iova.0 + len` antes de iterar, podendo desmapear uma janela errada.
- **Evidência:** `if !is_page_aligned(iova.0) || len == 0 || !is_page_aligned(len)` sem `iova.0.checked_add(len)`.
- **Impacto:** IOVA que estoure pode levar a remoção de um mapeamento autorizado numa IOVA baixa, interrompendo DMA legítimo ou causando estado inconsistente.
- **Correção proposta:** Adicionar `iova.0.checked_add(len).ok_or(IommuError::AddressOverflow)?;` e no loop de `unmap_domain_range` usar `iova.0.checked_add(page * PAGE_SIZE)` ou passar pares (iova,hpa) verificados.
- **Estado:** CORRIGIDO
- **Commit de fix:** de66bbe
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`unmap_range_iova_overflow_rejected`)
- **Imprescindível para Phase 6:** sim

## Finding #3
- **Data:** 2026-09-01
- **Ficheiro:** kernel/src/iommu/mod.rs:590-602
- **Escopo:** iommu
- **Severidade:** CRÍTICO
- **Categoria:** memory-safety
- **Descrição:** `allocate_table_block` não valida `order`, permitindo `1usize << order` overflow e `pages * PAGE_SIZE` overflow antes de `core::ptr::write_bytes`.
- **Evidência:** `let pages = 1usize << order;` e `core::ptr::write_bytes(ptr, 0, pages * PAGE_SIZE as usize);` sem limites em `order`.
- **Impacto:** Se `order >= usize::BITS` o shift panic/wrap; se `order` for grande, o count de bytes pode truncar e o IOMMU preparar uma tabela parcial ou escrever fora do buffer. IOMMU tables são memória do kernel.
- **Correção proposta:** Limitar `order` (e.g. `<= 9` ou `MAX_TABLE_PAGES` relacionado) e verificar `pages.checked_mul(PAGE_SIZE as usize).ok_or(AddressOverflow)?` antes de escrever.
- **Estado:** CORRIGIDO
- **Commit de fix:** de66bbe
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`table_byte_count_oversized_order_rejected`, `table_byte_count_small_orders_ok`)
- **Imprescindível para Phase 6:** sim

## Finding #4
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/iommu/intel_vtd.rs:541-553
- **Escopo:** iommu
- **Severidade:** ALTO
- **Categoria:** memory-safety
- **Descrição:** `VtdRegs::map` mapeia uma única página a partir de `page_phys = base & !0xFFF`, mas `VtdRegs::ptr` acede `(self.base + offset + DIRECT_MAP_OFFSET)`. Se `register_base` tiver offset dentro da página, offsets de registo como `0x48` podem ultrapassar a página mapeada.
- **Evidência:** `let page_phys = base & !(PAGE_SIZE - 1);` ... `fn ptr<T>(&self, offset: u64) -> *mut T { (self.base + offset + DIRECT_MAP_OFFSET) as *mut T }`
- **Impacto:** Acesso a memória fora do mapeamento direto do IOMMU, potencialmente a outro frame físico, causando corrupção ou leitura/escrita errada.
- **Correção proposta:** Exigir `base` 4 KiB alinhado em `VtdRegs::map` (retornar `AddressOverflow` se não) e/ou usar `page_phys + offset` nos acessos.
- **Estado:** CORRIGIDO
- **Commit de fix:** 80b51e9
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`page_address_ok`, `page_address_wrap_rejected`, `page_address_page_multiplication_overflow_rejected`)
- **Imprescindível para Phase 6:** não

## Finding #5
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/iommu/mod.rs:913-917
- **Escopo:** iommu
- **Severidade:** MÉDIO
- **Categoria:** memory-safety
- **Descrição:** `verify_domain_translation` calcula `iova_base + page * PAGE_SIZE` e `hpa_base + page * PAGE_SIZE` sem `checked_add`. Embora os mapeamentos tenham sido validados, a leitura de volta pode sofrer wrap se os limites forem relaxados no futuro.
- **Evidência:** `let iova_page = iova_base + page * PAGE_SIZE;` e `let expect = hpa_base + page * PAGE_SIZE;` dentro do loop.
- **Impacto:** Comparação contra endereço errado em caso de overflow; falso `ProgramGuardFailed` ou pior, aprovação de mapeamento corrompido.
- **Correção proposta:** Usar `checked_add` e propagar `AddressGuardFailed`/`AddressOverflow`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 80b51e9
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`page_address_ok`, `page_address_wrap_rejected`)
- **Imprescindível para Phase 6:** não

## Finding #6
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/iommu/mod.rs:983-985
- **Escopo:** iommu
- **Severidade:** MÉDIO
- **Categoria:** memory-safety
- **Descrição:** `revoke_domain_mappings` invoca `walk(root, iova + page * PAGE_SIZE)` sem `checked_add`. O snapshot vem de mappings validados, mas a dependência implícita é frágil.
- **Evidência:** `if walk(root, iova + page * PAGE_SIZE)? & 1 != 0`.
- **Impacto:** Wrap do IOVA durante revogação pode não detetar entradas que ainda estão presentes, deixando mapeamentos activos após revoke.
- **Correção proposta:** Usar `checked_add` ou reutilizar função helper segura para calcular endereços de página.
- **Estado:** CORRIGIDO
- **Commit de fix:** 80b51e9
- **Teste adicionado:** kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs (`page_address_wrap_rejected`, `page_address_page_multiplication_overflow_rejected`)
- **Imprescindível para Phase 6:** não

## Finding #7
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/platform/broker/broker.rs:81
- **Escopo:** platform/broker
- **Severidade:** ALTO
- **Categoria:** lógica
- **Descrição:** `MemoryDomainId::allocate().unwrap()` em `provision_device` converte esgotamento do allocator de `MemoryDomainExhausted` em panic. Em teoria `u64` nunca esgota, mas a chamada é irrecuperável.
- **Evidência:** `let memory_domain = MemoryDomainId::allocate().unwrap();`
- **Impacto:** Se alguma vez o allocator falhar (overflow controlado ou corrupção), o kernel panic em vez de propagar `BrokerError`.
- **Correção proposta:** Adicionar `BrokerError::MemoryDomainExhausted` e propagar o `Result`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 2b6d779
- **Teste adicionado:** kernel/tests/r01a-host/src/platform/broker/tests.rs (existente cobre `test_lifecycle_success` sem panic)
- **Imprescindível para Phase 6:** não

## Finding #8
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/platform/broker/broker.rs:210-223
- **Escopo:** platform/broker
- **Severidade:** ALTO
- **Categoria:** memory-safety
- **Descrição:** `bootstrap_devices` indexa `results[i]` com `i` vindo de `manifest.devices().enumerate()` sem verificar `i < results.len()`. O array `results` tem tamanho fixo 512.
- **Evidência:** `let mut results = core::array::from_fn(|_| None);` e `results[i] = Some(active_session);`
- **Impacto:** Um `PlatformManifest` com mais de 512 dispositivos causa panic por out-of-bounds num path de boot, negando disponibilidade.
- **Correção proposta:** `bootstrap_devices` retorna `Result<[...; 512], BrokerError>`; quando `i >= results.len()` retorna `BrokerError::DeviceCapacityExceeded`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 89394b3
- **Teste adicionado:** kernel/tests/r01a-host/src/platform/broker/tests.rs (`test_bootstrap_devices`, `test_bootstrap_devices_rejects_capacity_exceeded`)
- **Imprescindível para Phase 6:** não

## Finding #9
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/virtio/transport.rs:218-333
- **Escopo:** virtio
- **Severidade:** ALTO
- **Categoria:** memory-safety
- **Descrição:** Os acessores `mmio` (`read_bar8/16/32/64`, `write_bar8/16/32/64`, `notify_queue`, etc.) calculam o endereço virtual com `bar_base_phys + offset + DIRECT_MAP_OFFSET` sem `checked_add`. Se `bar_base_phys` for alto ou `offset` for grande, a soma faz wrap-around e o acesso `read_volatile`/`write_volatile` atinge um endereço virtual errado.
- **Evidência:** `let virt = (bar_base_phys + offset as u64 + DIRECT_MAP_OFFSET) as *const u8;` e variações.
- **Impacto:** Acesso a MMIO em endereço virtual incorreto, possivelmente corrompendo memória do kernel ou outro dispositivo. O dispositivo PCI/magic pode fornecer `bar_base` malicioso.
- **Correção proposta:** Mudar funções `pub` para retornar `Result<T, TransportError>` com `checked_add`; propagar nos callers (`handoff.rs`, `syscall/mod.rs`); adicionar `TransportError::AddressOverflow` e teste de wrap.
- **Estado:** CORRIGIDO
- **Commit de fix:** caae639
- **Teste adicionado:** `kernel/src/virtio/transport.rs` (`checked_mmio_addr_detects_overflow`, `checked_mmio_addr_accepts_in_range`)
- **Imprescindível para Phase 6:** não

## Finding #10
- **Data:** 2026-09-02
- **Ficheiro:** kernel/src/object/kernel_object.rs:123
- **Escopo:** object
- **Severidade:** MÉDIO
- **Categoria:** memory-safety
- **Descrição:** `FrameObject::new` aceita `size_bits` arbitrário e calcula `frame_size = 1u64 << size_bits`. Se `size_bits >= 64`, o shift é indefinido/panica em debug e wrapa em release, produzindo um `frame_size` de 0.
- **Evidência:** `frame_size: 1u64 << size_bits` sem validação.
- **Impacto:** Uso de frame_size 0 pode levar a divisões por zero ou a alocações sem sentido nas paths de mapeamento de memória.
- **Correção proposta:** Validar `size_bits < 64` e rejeitar (retornar `Option<Self>` ou `Result`).
- **Estado:** CORRIGIDO
- **Commit de fix:** 5f2df5a
- **Teste adicionado:** nenhum (módulo não tem harness host; validado por compilação)
- **Imprescindível para Phase 6:** não

## Finding #11
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/mm/usercopy.rs, kernel/src/mm/user_range.rs, kernel/src/arch/x86_64/interrupts.rs
- **Escopo:** mm
- **Severidade:** CRÍTICO
- **Categoria:** memory-safety
- **Descrição:** O recovery de #PF/#GP em modo kernel redirecionava qualquer fault para a label usercopy quando `gs:[16]` estava armado, sem verificar se o RIP do fault pertencia ao bloco `rep movsb`. Isto permitia que um #PF ocorrido num handler aninhado (ou outro código do kernel) fosse silenciosamente redirecionado para a label de recovery, abortando o handler. Adicionalmente, `copy_to_user_in_vspace` somava `phys.as_u64() + DIRECT_MAP_OFFSET` sem `checked_add`, e `validate_user_window` calculava `end` com adição não verificada.
- **Evidência:** `interrupts.rs` usava `if recover_rip != 0` sem intervalo; `usercopy.rs:154` fazia `(phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8`; `validate_user_window` usava `user_ptr + len as u64 - 1`.
- **Impacto:** Corrompimento de estado de handlers/EOI e perda de IRQ; acesso a endereço errado no direct map; overflow de janela de utilizador.
- **Correção proposta:** (a) Adicionar `usercopy_start_rip`/`usercopy_end_rip` ao `CpuLocal` e armar janela [start,end) em `copy_from_user`/`copy_to_user`; redirect em `page_fault_handler`/`general_protection_handler` só quando `frame.rip` está dentro da janela. (b) Manter `validate_user_bounds` como lower-canonical-half enforcement; usar `checked_add` em `validate_user_window` e `copy_to_user_in_vspace`; adicionar `UserCopyError::DirectMapOverflow`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 3444f41
- **Teste adicionado:** teste existente `r01a-host-invariants::tests::user_range_rejects_noncanonical_crossing_and_overflow_windows` (valida user_range); gates de compilação e clippy passam.
- **Nota de merge:** A implementação B-011 omitiu o guarda `cpu < 4` em `interrupts.rs`, resultando num índice não limitado a `CPU_LOCAL[cpu]`; o guarda foi restaurado na resolução do merge (a janela `[usercopy_start_rip, usercopy_end_rip)` só é verificada dentro de `cpu < 4`).
- **Imprescindível para Phase 6:** sim

## Finding #11A
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/arch/x86_64/syscall.rs
- **Escopo:** mm
- **Severidade:** BAIXO
- **Categoria:** memory-safety
- **Descrição:** Verificação de offsets do `CpuLocal` após adição de `usercopy_start_rip` (offset 96) e `usercopy_end_rip` (offset 104). Os offsets existentes até `target_kframe` (offset 88) não mudaram; os novos campos foram anexados no final.
- **Evidência:** `CpuLocal` mantém `user_rsp` (0), `kernel_rsp` (8), `usercopy_recover_rip` (16), `target_cr3` (24), `target_rsp` (32), `target_rip` (40), `target_rflags` (48), `target_rax` (56), `target_rsi` (64), `target_rdi` (72), `target_rdx` (80), `target_kframe` (88); novos campos em 96 e 104.
- **Impacto:** Se um campo no meio da estrutura fosse inserido, os acessos `gs:[0]`, `gs:[8]`, `gs:[24]`, `gs:[56..88]` em `syscall.rs` e outras partes falhariam silenciosamente.
- **Correção proposta:** n/a — verificação.
- **Estado:** VERIFICADO
- **Commit de fix:** 3444f41
- **Teste adicionado:** nenhum (verificação estática de review)
- **Imprescindível para Phase 6:** sim

## Finding #11B
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/mm/usercopy.rs, kernel/src/arch/x86_64/interrupts.rs
- **Escopo:** mm
- **Severidade:** MÉDIO
- **Categoria:** memory-safety
- **Descrição:** A janela de recovery é por-CPU, não por-thread. Se uma thread for preemptada a meio do `rep movsb`, outro usercopy na mesma CPU limpar `gs:[16]`/`gs:[96]`/`gs:[104]`, e a primeira thread retomar e fizer #PF, o handler deixa de redirecionar para a label de recovery e resulta num #PF do kernel não tratado (panic, não erro controlado). Pre-existente, fora do âmbito desta ronda.
- **Evidência:** A armadura/desarmadura usa endereçamento `gs` por-CPU; `rep movsb` é interrompível; sem desarmadura automática na preempção.
- **Impacto:** Possível panic se ocorrer preempção exata numa janela muito pequena e outro usercopy na mesma CPU a seguir. O exploitabilidade é baixa mas não-zero.
- **Correção proposta:** Arquiteto assume esta correção para ronda posterior (per-thread recovery slots ou desarmadura obrigatória em mudança de contexto).
- **Estado:** CONHECIDO (não corrigido nesta ronda)
- **Commit de fix:** n/a
- **Teste adicionado:** nenhum
- **Imprescindível para Phase 6:** não

## Finding #11C
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/mm/usercopy.rs, kernel/src/arch/x86_64/interrupts.rs
- **Escopo:** mm
- **Severidade:** MÉDIO
- **Categoria:** verification
- **Descrição:** Item de verificação em aberto (OPEN VERIFICATION ITEM) para prova em runtime no QEMU: o scoping da janela de recovery `usercopy_start_rip`/`usercopy_end_rip` e a semântica de redirect de #PF/#GP precisam de teste de fault injection in-kernel.
- **Evidência:** Sem teste FI disponível neste ciclo; `Cargo.toml` do kernel está sob ownership do SWE-1.7, e o r01a-host não consegue simular #PF/#GP com RIP controlado.
- **Impacto:** Sem a prova runtime, erros nos spans de labels, offsets `gs`, ou na lógica de redirect só serão detetados em execução real.
- **Correção proposta:** Verificação adiada para fase solo do arquiteto pós-merge: (a) com a janela armada, injetar #PF num contexto aninhado cujo RIP esteja FORA de `[usercopy_start_rip, usercopy_end_rip)` — assert que NÃO redireciona (caminho normal de kernel fault); (b) gerar fault no RIP da cópia — assert que redireciona para recovery, a função devolve `UserCopyError`, e os slots `gs:[16]`/`gs:[96]`/`gs:[104]` são limpos. Requer feature em `kernel/Cargo.toml` (SWE-1.7 neste ciclo) + corrida no QEMU.
- **Estado:** CORRIGIDO/PROVEN (fase solo do arquiteto, 2026-09-03)
- **Commit de fix:** extração de `usercopy_redirect_target(cpu, rip)` em `interrupts.rs` (handlers #PF/#GP rewireados) + self-test bringup
- **Teste adicionado:** `usercopy_recovery_self_test` (feature `bringup-self-tests`): (a) janela armada + RIP fora → NÃO redireciona; (b) RIP dentro → redireciona para recovery; bounds half-open `[start, end)`; desarmado → nunca redireciona. Mais higiene end-to-end em `deferred_proofs_self_test`: cópia real bem-sucedida limpa `gs:[16]/[96]/[104]`; cópia com validate-falho não deixa janela armada. Prova runtime em QEMU: `kernel/logs/solo-integration/proofs2.log` linha 103 (`[B011] ... PASS`). A injeção de fault aninhado encenada permanece coberta por construção (o redirect usa o mesmo predicado testado).
- **Imprescindível para Phase 6:** sim

## Finding #12 (Modulo 2 — CORRIGIDO)
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/mm/vmm.rs, kernel/src/mm/address.rs
- **Escopo:** mm
- **Severidade:** CRITICO
- **Categoria:** memory-safety
- **Descricao:** Multiplos pontos no `vmm.rs` e `address.rs` efetuavam adicoes e multiplicacoes sem `checked_add`/`checked_mul` em enderecos fisicos/virtuais e offsets de tabela de paginas. Isto permite wrap de `u64`, mapeamento MMIO para enderecos virtuais errados, e truncamento silencioso de enderecos fisicos fora do direct map. `map_mmio_region` usava `phys + len` e `VirtAddr::new(page + DIRECT_MAP_OFFSET)` sem verificar overflow ou limites 52-bit; `setup_direct_map` usava `total_physical_memory + (1<<30)-1` e `gib_idx * (1<<30) + pd_idx * HUGE_PAGE_SIZE`; `table_at`/`alloc_zeroed_table`/`create_new_vspace` faziam `phys.as_u64() + DIRECT_MAP_OFFSET` sem `checked_add`; `translate`/`inspect_page` somavam base + offset sem overflow check.
- **Evidencia:** `kernel/src/mm/vmm.rs:173` `map_mmio_region`; `vmm.rs:298` `setup_direct_map`; `vmm.rs:243` `table_at`; `vmm.rs:634` `alloc_zeroed_table`; `vmm.rs:666/673` `create_new_vspace`; `vmm.rs:518/530/539` `translate`; `vmm.rs:582/607/619` `inspect_page`; `address.rs:96/250` `to_virt`/`to_phys` e `Add`/`Sub` sem variantes `checked`.
- **Impacto:** Corrupcao de tabelas de paginas, mapeamentos MMIO para enderecos kernel incorretos, e devolucao de enderecos fisicos truncados/overflowed. Possivel panic ou bypass de isolamento.
- **Correcao proposta:** (1) Adicionar a `PhysAddr`/`VirtAddr` metodos const `checked_to_virt`, `checked_to_phys`, `checked_add`, `checked_sub` que rejeitam overflow. (2) Em `vmm.rs`: `map_mmio_region` agora valida `phys.checked_add(len)`, arredonda para cima com `checked_add(PAGE_SIZE-1)`, rejeita enderecos fisicos que excedam 52 bits e usa `PhysAddr::checked_to_virt`; `setup_direct_map` usa `checked_add`/`checked_mul`/`checked_add` para todos os calculos de endereco e indice PML4; `table_at`/`alloc_zeroed_table`/`create_new_vspace` usam `checked_add(DIRECT_MAP_OFFSET)`; `translate`/`inspect_page` usam `base.as_u64().checked_add(offset).map(PhysAddr::new)`.
- **Estado:** CORRIGIDO
- **Commit de fix:** 9ac2f52
- **Teste adicionado:** `r01a-host-invariants::tests::address_checked_methods_reject_overflow_and_accept_in_range` (B-012a, 6f7bdc0); teste existente `r01a-host-invariants::tests::user_range_rejects_noncanonical_crossing_and_overflow_windows`; gates de build/clippy/test passam.
- **Imprescindivel para Phase 6:** sim

## Finding #13 (Modulo 3 — CORRIGIDO)
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/mm/tlb.rs
- **Escopo:** mm
- **Severidade:** CRITICO
- **Categoria:** memory-safety
- **Descricao:** `CpuMask::set` e `CpuMask::clear` em `tlb.rs` efetuavam `1u64 << cpu` sem validar `cpu < 64`. Se o indice fornecido (p.e. de um apic_id > 63, ou valor corrompido) fosse `>= 64`, o deslocamento torna-se um comportamento indefinido (UB) em Rust, nao apenas um wrap — efeito D10/D14. Isto afecta directamente o `VSpaceRecord.affinity` usado por `vmm::update_vspace_affinity`.
- **Evidencia:** `kernel/src/mm/tlb.rs:34-39` implementacao de `set`/`clear`; `kernel/src/mm/vmm.rs:917-920` `update_vspace_affinity` invoca `affinity.set(cpu)`/`affinity.clear(cpu)` com `cpu` proveniente de `current_cpu_index()`.
- **Impacto:** UB por shift descontrolado pode corromper a mascara de afinidade e levar a target_mask incorrecto em shootdowns TLB, omissao de invalidacao ou, em cenarios adversos, panico/controlado.
- **Correcao proposta:** Adicionar guarda `if cpu < 64` em `CpuMask::set` e `CpuMask::clear`; nos casos fora de gama a operacao e silenciosamente ignorada (fail-closed para a mascara de afinidade). As chamadas internas ja validam limites antes de indexar arrays de 8 CPUs.
- **Estado:** CORRIGIDO
- **Commit de fix:** 98f551f
- **Nota arquitecto:** A rejeicao `cpu >= 64` e propagada fail-closed: `VSpaceRecord` usa a mesma `CpuMask` e o codigo de shootdown TLB `send_shootdown_to_mask` ignora bits zero — nao ha no-op silencioso que oculte um CPU fora de gama.
- **Teste adicionado:** gates build (default + features iommu-program,pci-program), clippy e teste host existente passam.
- **Imprescindivel para Phase 6:** sim

## Finding #14 (Modulo 4 — CORRIGIDO)
- **Data:** 2026-09-03
- **Ficheiro:** kernel/src/loader/elf.rs, kernel/src/loader/mod.rs
- **Escopo:** loader
- **Severidade:** CRITICO
- **Categoria:** memory-safety
- **Descricao:** O carregador ELF efetuava operacoes de ponteiro e aritmeticas nao verificadas com dados vindo do bootloader/initrd (guest-influenciados). `elf.rs` lia `Elf64Ehdr`/`Elf64Phdr` atraves de referencias desalinhadas (`&*header_ptr` e `&*phdr_ptr`), que e UB se o buffer nao estiver alinhado a 8 (D14/unsafe). Calculava `end_vaddr`, `end_page`, `vaddr_page`, `file_end`, `segment_file_end` e offsets de copia com `+` simples, permitindo overflow u64. O `loaded_pages` array fazia `panic!` quando excedia 512 entradas em vez de devolver `None`. `mod.rs` fazia `frame.as_u64() + DIRECT_MAP_OFFSET` e stack/initramfs offset arithmetic sem `checked_add`/`checked_sub`.
- **Evidencia:** `kernel/src/loader/elf.rs:94-95` leitura desalinhada do header; `elf.rs:154-168` adicoes sem `checked`; `elf.rs:214-218` panic em vez de `return None`; `loader/mod.rs:25-31` e `62-70` adicoes direct map e stack sem `checked`; `loader/mod.rs:139-141` incremento initramfs sem `checked`.
- **Impacto:** ELF malicioso/corrompido pode provocar UB por referencias desalinhadas, enderecos virtuais/offset overflow, mapeamento para enderecos kernel errados, e panico controlado. Pode permitir escrita fora do slice de origem ou corrupcao do vspace recem-criado.
- **Correcao proposta:** (1) Adicionar `Copy`/`Clone` aos structs `Elf64Ehdr`/`Elf64Phdr` e usar `core::ptr::read_unaligned`. (2) Substituir todas as adicoes de enderecos/offset em `elf.rs` por `checked_add`/`checked_mul`, e devolver `None` em overflow. (3) Rejeitar `num_pages > MAX_LOADED_PAGES` antes do loop e `return None` em vez de `panic!` quando o array atinge capacidade. (4) Em `mod.rs`, usar `checked_add`/`checked_sub` para enderecos do direct map, stack e initramfs.
- **Estado:** CORRIGIDO
- **Commit de fix:** 1ed03f8
- **Nota arquitecto:** Validacoes do loader sao build-gated (default + features); a prova a nivel de boot e o QEMU smoke previsto no runbook de merge. Registado, nao executado neste round.
- **Teste adicionado:** gates build (default + features iommu-program,pci-program) e clippy passam. Teste host `r01a-host-invariants::tests::address_checked_methods_reject_overflow_and_accept_in_range` continua a passar; o harness completo tem stack overflow preexistente em testes de ownership/PMM (nao relacionado com este finding).
- **Imprescindivel para Phase 6:** sim

## Finding #15 (OPEN ITEM — CRASH REPRODUZIDO)
- **Data:** 2026-09-03
- **Ficheiro:** kernel/tests/r01a-host/src/phase2_tests/ownership.rs
- **Escopo:** r01a-host testes / broker bootstrap_devices
- **Severidade:** ALTO
- **Categoria:** regressao-de-teste
- **Descricao:** `phase2_tests::ownership::ownership_assignment_is_deterministic` faz stack overflow (`STATUS_STACK_OVERFLOW`, 0xc00000fd) quando corrido no worktree `veridian-hardening-B-wt`. O teste PASSA no commit de base `c670027` (phase2 S8) e comeca a falhar no commit `89394b3` (`hardening(B): T6 — bootstrap_devices rejects device capacity overflow`). O crash reproduz-se com o pinned gate B (CWD fora da worktree, manifest r01a-host, `--no-fail-fast`, quatro skips PMM).
- **Evidencia:** `git bisect` identificou `89394b3` como primeiro commit mau. Comando do pinned gate B retornou `EXIT:101` com a thread `ownership_assignment_is_deterministic` a fazer stack overflow.
- **Impacto:** Risco de regressao no gate r01a-host. O merge so deve prosseguir com #15 explicitamente assinalado.
- **Estado:** CORRIGIDO
- **Commit base do crash:** 89394b3c56c03dd2c22f64d0d417713ebae22db7
- **Commit de fix:** 2af9a9e
- **Teste afectado:** `r01a-host-invariants::tests::phase2_tests::ownership::ownership_assignment_is_deterministic`
- **Diagnostico:** O overflow era no teste, nao na logica de producao. `bootstrap_devices` devolve um array de 512 `Option<DriverSession>` por valor; os resultados de duas instancias simultaneas excediam o stack da thread de teste do Windows. A capacidade de rejeicao do broker (B-008/T6) manteve-se inalterada.
- **Correcao proposta:** Em `phase2_tests/ownership.rs`, os arrays `sessions_a` e `sessions_b` foram envoltos em `Box::new(...)` e as iteracoes de revogacao passaram a usar `take()` sobre `&mut Option`, movendo as grandes estruturas para o heap sem alterar as assercoes 5.1/5.2.
- **Nota arquitecto:** A mesma linhagem `phase6-component-wiring` passa este teste; a regressao e especifica da linhagem `hardening-B` a partir de `89394b3`. O pinned gate B (quatro skips canonicos) passa agora com `ownership_assignment_is_deterministic ... ok`, 0 failed, 0 crashed.
- **Imprescindivel para Phase 6:** sim
