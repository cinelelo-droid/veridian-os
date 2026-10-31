# VeridianOS Master Repository Audit — Findings (Engagement G-1)

## Ledger of Findings

| Finding ID | Trees | Rubric | Axis | Severity Proposal | Confidence | Flags | Summary |
|------------|-------|--------|------|-------------------|------------|-------|---------|
| AUD-001 | phase6, hardening-A, hardening-B | R1, R8 | A, G | ALTO | high | - | Unchecked raw pointer dereference of user-controlled frame.rsp in exception debug dump |
| AUD-002 | phase6, hardening-A, hardening-B | R7 | E | ALTO | high | - | Unsynchronized indirect IOREGSEL/IOWIN MMIO access raced between interrupt and process/SMP contexts |
| AUD-003 | phase6, hardening-A, hardening-B | R3, R8 | B | MEDIO | high | - | Unchecked u8 arithmetic and missing pin bounds check on I/O APIC redirection table register calculation |
| AUD-004 | phase6, hardening-A, hardening-B | R1, R7 | D, E | ALTO | high | REWORK-IN-FLIGHT | Missing CLGI execution prior to VMLOAD and VMRUN in SVM guest dispatch loop |
| AUD-005 | phase6, hardening-A, hardening-B | R1, R8, R9 | A, G, P | ALTO | high | - | Cross-address-space usercopy memory corruption in IPC fastpath try_fastpath_lookup for SYS_REPLY_RECV |
| AUD-006 | phase6, hardening-A, hardening-B | R1, R8 | A, G, P | ALTO | high | - | Missing write/user permission checks in copy_to_user_in_vspace permits arbitrary overwrite of read-only/executable pages |
| AUD-007 | phase6, hardening-A, hardening-B | R8, R1 | G, E | MEDIO | high | - | Shared telemetry page mapped without PageFlags::NO_EXECUTE in user space, leaving kernel counters executable in Ring 3 |
| AUD-008 | phase6, hardening-A, hardening-B | R1, R5 | A, E | MEDIO | high | - | unmap_page_no_flush lacks huge-page detection, dereferencing 2 MiB / 1 GiB data pages as page tables and corrupting physical memory |
| AUD-009 | phase6, hardening-A, hardening-B | R11, R7 | D, R | BAIXO | high | - | Unused write-only VSpaceRecord.affinity introduces lock contention on context switch and silently drops affinity updates |
| AUD-010 | phase6, hardening-A, hardening-B | R1, R2 | B, G | ALTO | high | - | Slot 0 exclusion in CNode path resolution makes slot 0 unreachable and silently misroutes lookups to parent CNode |
| AUD-011 | phase6, hardening-A, hardening-B | R1, R8 | A, G | ALTO | high | - | CDT revoke leaves retyped object physical frames in live kernel allocations without zeroing or clearing active mappings |
| AUD-012 | phase6, hardening-A, hardening-B | R1, R2 | A, G | MEDIO | high | - | mint_device_capability allows escalating permissions by minting unrestricted device access from restricted parent capability |
| AUD-013 | phase6, hardening-A, hardening-B | R3, R8, R1 | B, G | ALTO | high | - | SYS_INTERRUPT_BIND accepts out-of-range IRQ vector numbers, corrupting IDT entries and hijacking CPU exception handlers |
| AUD-014 | phase6, hardening-A, hardening-B | R8, R1 | G | ALTO | high | - | SYS_TCB_BIND_CURRENT lacks capability authorization, allowing unprivileged threads to bind and control arbitrary kernel TCBs |
| AUD-015 | phase6, hardening-A, hardening-B | R8, R1 | G, A | ALTO | high | - | SYS_VSPACE_MAP_ANON allocates physical memory without untyped capability accounting, permitting infinite kernel memory exhaustion |
| AUD-016 | phase6, hardening-A | R8, R1 | G, A | CRÍTICO | high | REWORK-IN-FLIGHT | SYS_VIRTIO_DMA_MAP accepts arbitrary unvalidated physical and virtual addresses from Ring 3 driver |
| AUD-017 | phase6, hardening-A, hardening-B | R1, R2 | C, G | ALTO | high | - | SYS_REPLY_RECV chained handoff drops caller reply capability on sender lookup failure, causing permanent sender hang |
| AUD-018 | phase6, hardening-A, hardening-B | R8, R1 | G, B | ALTO | high | - | ELF loader does not enforce canonical address boundaries on PT_LOAD segments, permitting user mapping of kernel half |
| AUD-019 | phase6, hardening-A, hardening-B | R8, R1 | G, E | MEDIO | high | - | Initramfs TAR archive mapped with executable permissions in user VSpace, violating W^X security baseline |
| AUD-020 | phase6, hardening-A, hardening-B | R3, R1, R8 | B, A | MEDIO | high | - | ELF segment p_memsz underflow in spawn_virtio_driver causes out-of-bounds slice read and heap corruption |
| AUD-021 | phase6, hardening-A | R3, R1 | B, A | ALTO | high | REWORK-IN-FLIGHT | VirtIO notify doorbell MMIO register calculation overflows on unvalidated queue index, causing out-of-bounds MMIO writes |
| AUD-022 | phase6, hardening-A, hardening-B | R1, R8 | B, E | ALTO | high | - | AMD-Vi IVRS parser assumes fixed 4-byte device entries, causing desynchronization, phantom device generation, and IOMMU failure |
| AUD-023 | phase6, hardening-A, hardening-B | R1, R8 | B, E | ALTO | high | - | Intel VT-d VtdRegs::map maps only 4 KiB of MMIO aperture, causing kernel #PF when ECAP.IRO or CAP.FRO exceed 4096 |
| AUD-024 | phase6, hardening-A, hardening-B | R1, R2, R8 | D, E | MEDIO | high | - | Boot-time IOMMU self-test permanently leaks 4 physical memory frames and irrevocably consumes 1 of 8 DMA domain slots |
| AUD-025 | phase6, hardening-A | R1, R7 | F | ALTO | high | REWORK-IN-FLIGHT | alloc_slot non-atomic check-then-return TOCTOU race allows concurrent thread allocations to claim the same thread slot |
| AUD-026 | phase6, hardening-A | R1, R2, R8 | D, F | ALTO | high | REWORK-IN-FLIGHT | Synchronous IPC endpoint queue lacks thread generation checks and dying thread validation, risking delivery to stale TCBs |
| AUD-027 | phase6, hardening-A, hardening-B | R1, R7, R8 | F | ALTO | high | - | Notification signaling split-phase non-atomic dequeue: signal() pops waiter without extracting or clearing self.word |
| AUD-028 | phase6, hardening-A, hardening-B | R1, R7 | A, E | BAIXO | high | - | `pub static mut BOOT_INFO` read via `unsafe` in space.rs without locally-provable write-once invariant; unenforced type-system guarantee permits UB on any future concurrent or out-of-boot write |
| AUD-029 | phase6, hardening-A, hardening-B | R2, R8 | B, G | MEDIO | high | - | `(0, 0)` sentinel collision in IoPort range tracking makes port 0 silently ungrantable: scheduler `end > 0` guard skips port 0 in IOPM bitmap, and hardening-B `ioport_ranges_for_root` drops [0,0] caps on rebuild |
| AUD-030 | phase6, hardening-A, hardening-B | R1, R7 | A, E | BAIXO | high | - | `pub static mut TELEMETRY_PHYS_FRAME` read via `unsafe` in telemetry.rs without locally-provable write-once invariant; same pattern as AUD-028 (BOOT_INFO) |
| AUD-031 | phase6, hardening-A, hardening-B | R1, R7 | A, E, G | ALTO | high | - | `tcb.syscall_frame` stored as raw u64, dereferenced as `*mut SyscallFrame` in IPC paths without validating kernel-direct-map membership, alignment, or thread liveness |
| AUD-032 | phase6, hardening-A, hardening-B | R3, R2 | B, G | ALTO | high | - | `SYS_VSPACE_MAP_ANON` loop arithmetic `user_vaddr + i * PAGE_SIZE` can wrap past `USER_CANONICAL_TOP`; partial-failure does not roll back already-mapped pages |
| AUD-033 | phase6, hardening-A, hardening-B | R8 | H, G | ALTO | high | - | `SYS_VSPACE_MAP_FRAME` builds PTE flags manually, bypassing `decode_frame_page_flags`; does not check `CapRights::EXECUTE` for exec mappings or `CapRights::READ` |
| AUD-034 | phase6, hardening-A | R4 | D | MEDIO | high | - | `current_idx.unwrap()` in `SYS_REPLY_RECV` fastpath is a guest-reachable panic if `current_thread_idx()` returns None |
| AUD-035 | phase6, hardening-A, hardening-B | R7 | E | MEDIO | medium | - | TCB-targeting syscalls resolve `target_idx` under one lock acquisition, release lock, then re-acquire for mutation; concurrent `SYS_TCB_DELETE` can free target between check and use |
| AUD-036 | phase6, hardening-A, hardening-B | R6, R3 | F, B | MEDIO | medium | - | VirtIO roundtrip DMA readback `read_volatile(base + off)` does not validate `off` against BAR window length; out-of-bounds MMIO read |
| AUD-037 | phase6, hardening-A, hardening-B | R3, R2 | B, G | MEDIO | medium | - | Auto-provisioned user stack VA uses `wrapping_sub` and maps without checking `vmm.translate()` first; can overwrite existing user mapping |
| AUD-038 | phase6, hardening-A, hardening-B | R3, R8 | B, G | ALTO | high | - | `SYS_IRQ_ACK` extracts IRQ from cap `object_ref & 0xFFFF` as u8 and passes to `ioapic::unmask` without validating against IOAPIC pin count |
| AUD-039 | phase6, hardening-A, hardening-B | R2 | B, C | MEDIO | high | - | `FrameObject::add_mapping` silently drops mappings beyond `MAX_MAPPINGS=4`; untracked mappings cannot be revoked by `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` |
| AUD-040 | phase6, hardening-A, hardening-B | R8 | G, H | ALTO | medium | - | `SYS_VIRTIO_SETUP_QUEUE` passes unvalidated driver IOVAs (desc/avail/used) to device without translating or constraining to authorized DMA ranges |
| AUD-041 | phase6, hardening-A, hardening-B | R4 | D | MEDIO | high | - | IPC paths `SYS_CALL`/`SYS_REPLY_RECV` silently log and ignore `write_recv_output`/`write_recv_output_to_vspace` errors; bad user pointer causes silent message loss |
| AUD-042 | phase6, hardening-A, hardening-B | R8 | G, E | ALTO | high | - | `SYS_VIRTIO_DMA_MAP` uses `vmm.translate()` which only checks PRESENT, not USER/WRITABLE/NO_EXECUTE; IOMMU programmed with physical backing of read-only/exec-only pages, bypassing CPU W^X |
| AUD-043 | phase6, hardening-A, hardening-B | R7 | E | MEDIO | high | - | IoPort capability enable/revoke not reflected on remote CPU TSS bitmap until context switch; thread can use revoked ports on another core |
| AUD-044 | phase6, hardening-A, hardening-B | R1 | A | BAIXO | high | - | `acpi::phys_slice` / `table_bytes` create `from_raw_parts` slices from firmware-supplied physical addresses without verifying direct-map membership; boot-only but R1 invariant unenforced |

## Findings Detail

### Finding AUD-001
- **ID:** AUD-001
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Unsafe block invariant holds only by convention), R8 (Trust-boundary breach on guest/user value) / Axis A, G
- **LOCATION:**
  - `kernel/src/arch/x86_64/interrupts.rs:127-128` (phase6: 127-128, hardening-A: 127-128, hardening-B: 127-128)
  - `kernel/src/arch/x86_64/interrupts.rs:272-273` (phase6: 272-273, hardening-A: 288-289, hardening-B: 295-296)
  - `kernel/src/arch/x86_64/interrupts.rs:360-361` (phase6: 360-361, hardening-A: 378-379, hardening-B: 392-393)
- **EVIDENCE:**
```rust
    let rsp_aligned = frame.rsp & !7;
    for i in -8i64..24i64 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == frame.rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
        }
    }
```
- **MECHANISM:** When an exception (#UD, #GP, or #PF) occurs in user space (Ring 3) and cannot be handled by a userland fault handler, execution falls through to the panic dump path. In this path, the kernel computes `addr` from `frame.rsp` (which is user-controlled). It checks only `addr >= 0xffff_8000_0000_0000` under the assumption that all upper-half direct-map addresses are mapped and readable. If a user process sets RSP to an unmapped upper-half address (e.g. beyond physical RAM or non-canonical) and triggers an exception, the kernel dereferences `addr as *const u64` in Ring 0, causing a kernel page fault inside the exception handler. In #GP context, this triggers an unhandled nested fault / crash. Additionally, if the address is within mapped kernel RAM, it reads kernel memory across the privilege boundary without access checks.
- **REACHABILITY:** GUEST (User space Ring 3 via arbitrary RSP on fault)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Guard the debug stack dump with `if (frame.cs & 3) != 3`, and validate `addr` against the direct map physical bounds (`addr < DIRECT_MAP_OFFSET + total_physical_memory`).
- **FLAGS:** -

### Finding AUD-002
- **ID:** AUD-002
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R7 (Concurrency defect: shared mutable hardware state without synchronization) / Axis E
- **LOCATION:**
  - `kernel/src/arch/x86_64/ioapic.rs:18-37`
  - `kernel/src/arch/x86_64/ioapic.rs:58-59`
  - `kernel/src/arch/x86_64/ioapic.rs:67-68`
  - `kernel/src/arch/x86_64/ioapic.rs:76-77`
- **EVIDENCE:**
```rust
pub unsafe fn read_register(reg: u8) -> u32 {
    let ioapic = (IOAPIC_BASE + DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        // Write register index to IOREGSEL
        ioapic.add(IOREGSEL as usize / 4).write_volatile(reg as u32);
        // Read register value from IOWIN
        ioapic.add(IOWIN as usize / 4).read_volatile()
    }
}
```
- **MECHANISM:** The I/O APIC uses an indirect register indexing protocol: selecting a register requires writing its index to `IOREGSEL` (offset 0x00), then reading or writing data through `IOWIN` (offset 0x10). `read_register` and `write_register` perform these non-atomic two-step MMIO sequences without any lock, atomic flag, or interrupt masking. `ioapic::unmask(irq)` is invoked in process context from `SYS_IRQ_ACK` (`kernel/src/syscall/mod.rs:3110`), while `ioapic::mask(irq)` is invoked from interrupt context (`kernel/src/arch/x86_64/idt.rs:171`). If an interrupt arrives while `unmask` has written `IOREGSEL` but before it reads/writes `IOWIN`, the interrupt handler's `mask` operation changes `IOREGSEL`, causing `unmask` to read/write the wrong hardware register. Similarly, under SMP, concurrent calls across CPUs interleave `IOREGSEL` and `IOWIN` accesses, corrupting redirection table entries and destination APIC routing.
- **REACHABILITY:** SMP / GUEST (triggered whenever hardware interrupts interleave with user `SYS_IRQ_ACK` syscalls or across multiple active cores)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Protect all I/O APIC accesses with an IRQ-saving spinlock (`SpinLock<()>`) to prevent interleaving between process and interrupt contexts across all cores.
- **FLAGS:** -

### Finding AUD-003
- **ID:** AUD-003
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (Wrong-result arithmetic / integer overflow), R8 (Trust-boundary breach on unvalidated index) / Axis B
- **LOCATION:**
  - `kernel/src/arch/x86_64/ioapic.rs:43-44`
  - `kernel/src/arch/x86_64/ioapic.rs:65`
  - `kernel/src/arch/x86_64/ioapic.rs:74`
- **EVIDENCE:**
```rust
pub fn configure_irq(irq: u8, vector: u8, dest_apic_id: u8, masked: bool) {
    let low_reg = IOREDTBL_BASE + 2 * irq;
    let high_reg = IOREDTBL_BASE + 2 * irq + 1;
```
- **MECHANISM:** The redirection register index is computed as `IOREDTBL_BASE + 2 * irq` where `IOREDTBL_BASE = 0x10` and both operands are `u8`. Neither `configure_irq`, `mask`, nor `unmask` checks `irq` against the hardware pin limit (typically 24 pins, i.e., IRQs 0..23). In `SYS_INTERRUPT_BIND` (`kernel/src/syscall/mod.rs:2312`) and `SYS_IRQ_ACK` (`mod.rs:3109`), `irq` is extracted as `(interrupt_cap.object_ref & 0xFFFF) as u8`. If a capability specifies an IRQ >= 120 (e.g. 128), `2 * 128 = 256` overflows `u8`, causing a panic in debug mode and wrapping to an unexpected low register in release mode. Even for values 24 <= irq < 120, the calculation accesses reserved/out-of-bounds IOAPIC registers (offsets 0x40..0xFF), programming non-existent redirection table slots.
- **REACHABILITY:** GUEST (User syscall `SYS_INTERRUPT_BIND` or `SYS_IRQ_ACK` with an interrupt capability containing `object_ref >= 24`)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Add an explicit guard `if irq >= 24 { return; }` (or return `Result<(), IoApicError>`) and use checked arithmetic before computing redirection table register offsets.
- **FLAGS:** -

### Finding AUD-004
- **ID:** AUD-004
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Host kernel crash/panic vector in Ring 0), R7 (Interrupt/exception context violation: execution with guest segments under unmasked GIF) / Axis D, E
- **LOCATION:**
  - `kernel/src/arch/x86_64/svm.rs:3533-3576` (phase6)
  - `kernel/src/arch/x86_64/svm.rs:3601-3644` (hardening-A, hardening-B)
- **EVIDENCE:**
```rust
            "mov rax, [rsp]",
            ".byte 0x0f, 0x01, 0xdb",
            "mov rax, [rsp + 16]",
            ".byte 0x0f, 0x01, 0xda",
            "mov rbx, [rsi + 8]",
            "mov rcx, [rsi + 16]",
            "mov rdx, [rsi + 24]",
            "mov rbp, [rsi + 48]",
```
and
```rust
            "mov rax, [rsp + 16]",
            ".byte 0x0f, 0x01, 0xdb",
            "mov rax, [rsp]",
            ".byte 0x0f, 0x01, 0xda",
            ".byte 0x0f, 0x01, 0xdc",
            "add rsp, 24",
```
- **MECHANISM:** In `svm_vmrun_stub`, after saving host state (`VMSAVE host_save_pa`), `VMLOAD vmcb_pa` is executed to load the guest's segment registers and MSRs (including guest TR, FS, GS, STAR, LSTAR). The CPU remains in host CPL 0 until `VMRUN` is executed. Crucially, the Global Interrupt Flag (GIF) is NOT cleared with `CLGI` (`0f 01 dd`) prior to `VMLOAD`. Because `STGI` is executed at the end of the stub after `#VMEXIT`, GIF remains 1 across subsequent iterations of the guest dispatch loop. If any hardware interrupt, timer tick, or NMI fires between `VMLOAD` and `VMRUN`, the host interrupt handler is invoked while the CPU still has guest GS base, TR, and LSTAR loaded. Host interrupt routines executing `swapgs` or accessing per-CPU variables via `GS:0` (`CPU_LOCAL`, `current_thread`, `current_cpu_index`) access unmapped or corrupted guest memory, triggering double faults or immediate kernel panic in Ring 0. Per AMD APM Vol 2 §15.6, `CLGI` must precede `VMLOAD` and `VMRUN`.
- **REACHABILITY:** HOST / GUEST (any external hardware IRQ, LAPIC timer tick, or NMI arriving during guest dispatch in `launch_smoke_guest` or `launch_linux_guest_smoke`)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Insert `.byte 0x0f, 0x01, 0xdd` (`CLGI`) immediately before `VMLOAD` in `svm_vmrun_stub`. Ensure interrupts are disabled via `CLGI` throughout the guest register load sequence until hardware clears GIF on `#VMEXIT`.
- **FLAGS:** REWORK-IN-FLIGHT

### Finding AUD-005
- **ID:** AUD-005
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Memory safety: cross-address-space write), R8 (Silent data corruption / privilege separation breach), R9 (Fastpath divergence from slowpath specification) / Axis A, G, P
- **LOCATION:**
  - `kernel/src/arch/x86_64/syscall.rs:472` (phase6)
  - `kernel/src/arch/x86_64/syscall.rs:486` (hardening-A, hardening-B)
- **EVIDENCE:**
```rust
        // Perform reply usercopy if client is not in SYS_CALL (which uses registers)
        if tx_frame.rax != 33 {
            // SYS_CALL
            let tx_out_ptr = tx_frame.rsi;
            if tx_out_ptr != 0 {
                let msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
                let slots = [0u64; 3];
                let _ = crate::syscall::write_recv_output(tx_out_ptr, 0, &msg, &slots, 0);
            }
        }
```
- **MECHANISM:** In `try_fastpath_lookup`, when handling `SYS_REPLY_RECV` (`frame.rax == 34`) where the replying client is not in `SYS_CALL` (`tx_frame.rax != 33`), the kernel attempts to copy the reply output to the client's receive buffer pointer (`tx_out_ptr = tx_frame.rsi`) using `write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)`. However, `write_recv_output` calls `copy_to_user`, which operates directly on the *currently active* hardware address space (`CR3`). At this point in `try_fastpath_lookup`, `CR3` still belongs to the server (`current_entry.tcb.vspace_root`), NOT the client (`client_entry.tcb.vspace_root`). If the server and client reside in distinct address spaces:
  1. If `tx_out_ptr` is not mapped in the server's address space, `copy_to_user` fails via the page-fault recovery mechanism. The return value is discarded (`let _ = ...`), so the client silently receives no reply data in its buffer.
  2. If `tx_out_ptr` is mapped in the server's address space, the kernel overwrites the SERVER's private memory with the reply message.
  In both cases, the client's memory at `tx_out_ptr` in its own address space is NOT updated. The slowpath correctly uses `write_recv_output_to_vspace(client_entry.tcb.vspace_root, tx_out_ptr, ...)` at `kernel/src/syscall/mod.rs:2503, 2732`.
- **REACHABILITY:** GUEST (User IPC whenever a client invokes `SYS_RECV` or `SYS_REPLY_RECV` and a server replies via `SYS_REPLY_RECV` on the IPC fastpath)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Replace `write_recv_output(tx_out_ptr, ...)` with `write_recv_output_to_vspace(client_entry.tcb.vspace_root, tx_out_ptr, ...)` in `try_fastpath_lookup`, matching the slowpath implementation in `syscall/mod.rs`.
- **FLAGS:** -

### Finding AUD-006
- **ID:** AUD-006
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Memory safety / Silent data corruption), R8 (Trust-boundary / Privilege & W^X bypass) / Axis A, G, P
- **LOCATION:**
  - `kernel/src/mm/usercopy.rs:132-164` (phase6, hardening-A)
  - `kernel/src/mm/usercopy.rs:163-198` (hardening-B)
- **EVIDENCE:**
```rust
    let vmm = PageTableManager::new_for_process(vspace_root);
    let mut copied = 0usize;

    while copied < src.len() {
        let vaddr = user_ptr
            .checked_add(copied as u64)
            .ok_or(UserCopyError::RangeOverflow)?;
        let phys = vmm
            .translate(VirtAddr::new(vaddr))
            .ok_or(UserCopyError::Unmapped)?;
        let page_remaining = PAGE_SIZE as usize - (vaddr as usize & (PAGE_SIZE as usize - 1));
        let chunk_len = core::cmp::min(page_remaining, src.len() - copied);
        let dst = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;

        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr().add(copied), dst, chunk_len);
        }

        copied += chunk_len;
    }
```
- **MECHANISM:** `copy_to_user_in_vspace` is called during cross-address-space IPC output copying (e.g. `write_recv_output_to_vspace` in `syscall/helpers.rs:337`). It resolves the destination physical address using `vmm.translate(VirtAddr::new(vaddr))`. `vmm.translate` walks the 4-level page table hierarchy and only verifies that page table entries are present (`PageTable::pte_present(...)`). It NEVER verifies that the target mapping has `PageFlags::WRITABLE` (bit 1) or `PageFlags::USER` (bit 2) across the hierarchy levels. Once the physical address `phys` is obtained, the function writes directly to `dst = phys + DIRECT_MAP_OFFSET` using `core::ptr::copy_nonoverlapping`. Because `DIRECT_MAP_OFFSET` (the kernel direct physical map) is mapped with `WRITABLE` permissions in Ring 0, the CPU MMU does NOT enforce the target VSpace's page permissions. Consequently, if `user_ptr` corresponds to a read-only data page, a read-only `.text` code section, or a supervisor-only page, the write succeeds unconditionally. This allows any user-space process to overwrite its own read-only executable code segment (completely bypassing the kernel's W^X guarantee), tamper with read-only memory, or corrupt shared code frames across processes.
- **REACHABILITY:** GUEST (User IPC whenever a client or server supplies an address in non-writable or read-only/executable memory to `SYS_RECV`, `SYS_CALL`, or `SYS_REPLY_RECV`)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Modify `copy_to_user_in_vspace` to verify effective write and user permissions on the target virtual address (e.g. validating `PageFlags::WRITABLE` and `PageFlags::USER` at every level of the translation walk) before writing through the direct physical map.
- **FLAGS:** -

### Finding AUD-007
- **ID:** AUD-007
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (Security invariant breach: W^X violation), R1 (Memory permissions) / Axis G, E
- **LOCATION:**
  - `kernel/src/mm/vmm.rs:687-692` (phase6)
  - `kernel/src/mm/vmm.rs:696-704` (hardening-A)
  - `kernel/src/mm/vmm.rs:782-790` (hardening-B)
  - `kernel/src/loader/mod.rs:96-101` (phase6, hardening-A, hardening-B)
- **EVIDENCE:**
```rust
        // Map telemetry page read-only for user-space at 0x7FFF_FF00_0000
        let telemetry_phys = crate::syscall::TELEMETRY_PHYS_FRAME;
        if telemetry_phys != 0 {
            // Note: PageTableManager::map_page can be called directly or we can construct it
            let mut vspace_mgr = PageTableManager::new_for_process(new_pml4_phys).with_color(color);
            let telemetry_user_va = 0x7FFF_FF00_0000u64;
            let pte_flags = PageFlags::PRESENT | PageFlags::USER;
            vspace_mgr.map_page(
                VirtAddr(telemetry_user_va),
                crate::mm::address::PhysAddr::new(telemetry_phys),
                pte_flags,
            );
        }
```
- **MECHANISM:** When initializing user-space VSpaces in `create_new_vspace` and `loader/mod.rs`, the kernel maps the shared telemetry page at static virtual address `0x7FFF_FF00_0000` with `pte_flags = PageFlags::PRESENT | PageFlags::USER`. It omits `PageFlags::NO_EXECUTE`. On x86_64 with NX/XD enabled, omitting bit 63 marks the page as executable by user mode (CPL 3). Because the kernel continuously writes CPU tick counters, context switch counts, and syscall statistics into this physical frame, this data-only page is mapped as executable code at a predictable fixed address in user space, violating the W^X invariant and providing an executable staging surface for ROP/JOP payloads.
- **REACHABILITY:** GUEST (Any user-mode process running in a created VSpace)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Map the telemetry page with `PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE`.
- **FLAGS:** -

### Finding AUD-008
- **ID:** AUD-008
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Memory safety / Data corruption), R5 (Page table structural invariants) / Axis A, E
- **LOCATION:**
  - `kernel/src/mm/vmm.rs:448-467` (phase6)
  - `kernel/src/mm/vmm.rs:454-473` (hardening-A)
  - `kernel/src/mm/vmm.rs:514-533` (hardening-B)
- **EVIDENCE:**
```rust
            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));
            if !PageTable::pte_present(pd.entries[pd_idx]) {
                return None;
            }

            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return None;
            }

            let phys = PageTable::pte_addr(pt.entries[pt_idx]);
            pt.entries[pt_idx] = 0;

            Some(phys)
```
- **MECHANISM:** Unlike `translate`, `inspect_page`, and `map_page_no_flush`, which check `pte_huge` on PD and PDPT entries (handling huge pages or splitting them into 4 KiB pages), `unmap_page_no_flush` does not check `PageTable::pte_huge(...)`. If `unmap_page` is invoked on an address mapped with 2 MiB huge pages (e.g. in the direct physical map which is copied into all VSpaces, or any huge page mapping), `pd.entries[pd_idx]` contains the physical address of a 2 MiB data frame. `unmap_page_no_flush` casts this data frame to a `PageTable` pointer via `table_at(...)`, reads `pt.entries[pt_idx]` from the data frame, and if bit 0 is set, zeroes out that 8-byte word in the data frame and returns the data word's masked address as the unmapped physical frame. Callers then treat this arbitrary value as an allocated frame and pass it to `pmm.free(...)`, corrupting the PMM buddy allocator free lists.
- **REACHABILITY:** HOST / GUEST (Invoking unmap on any virtual address backed by huge pages)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Add `PageTable::pte_huge` checks in `unmap_page_no_flush` on `pdpt.entries[pdpt_idx]` and `pd.entries[pd_idx]`, and either reject unmapping of huge pages or split them prior to unmapping.
- **FLAGS:** -

### Finding AUD-009
- **ID:** AUD-009
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R11 (Structural refactoring candidate / Dead code), R7 (Concurrency / Synchronization) / Axis D, R
- **LOCATION:**
  - `kernel/src/mm/vmm.rs:818-837` (phase6)
  - `kernel/src/mm/vmm.rs:831-850` (hardening-A)
  - `kernel/src/mm/vmm.rs:917-936` (hardening-B)
  - `kernel/src/arch/x86_64/syscall.rs:385,551`
  - `kernel/src/sched/scheduler.rs:2641`
- **EVIDENCE:**
```rust
pub struct VSpaceRecord {
    pub root: PhysAddr,
    pub owner_cspace_root: u64,
    pub affinity: CpuMask,
}

pub static CREATED_VSPACES: Mutex<[Option<VSpaceRecord>; 128]> = Mutex::new([const { None }; 128]);

pub fn update_vspace_affinity(old_pml4: PhysAddr, new_pml4: PhysAddr, cpu: usize) {
    if let Some(mut registry) = CREATED_VSPACES.try_lock() {
        for entry in registry.iter_mut().flatten() {
            if entry.root == old_pml4 {
                entry.affinity.clear(cpu);
            }
            if entry.root == new_pml4 {
                entry.affinity.set(cpu);
            }
        }
    }
}
```
- **MECHANISM:** `VSpaceRecord.affinity` is write-only dead state. TLB shootdown target calculation exclusively uses `ACTIVE_VSPACES` and `PENDING_VSPACES` in `tlb.rs`. Despite never being read, `update_vspace_affinity` attempts to acquire a global `Mutex` on every thread context switch and IPC fastpath CR3 switch. Furthermore, under contention `try_lock()` returns `None`, causing updates to be silently dropped.
- **REACHABILITY:** HOST / SMP
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Remove `VSpaceRecord.affinity` and callers of `update_vspace_affinity` to eliminate lock contention on context switches and IPC fastpaths.
- **FLAGS:** -

### Finding AUD-010
- **ID:** AUD-010
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Specification / invariant violation), R2 (API contract / semantic asymmetry) / Axis B, G
- **LOCATION:**
  - `kernel/src/cap/space.rs:365-370,434-437` (phase6, hardening-A, hardening-B)
- **EVIDENCE:**
```rust
    fn cptr_has_remaining_bits(cptr: u64, bit_offset: u8) -> bool {
        if bit_offset >= 64 {
            return false;
        }
        (cptr >> bit_offset) != 0
    }
...
            let cap = match cnode.get(slot) {
                Some(c) => c.clone(),
                None => {
                    return None;
                }
            };
            if cap.cap_type != CapType::CNode || !Self::cptr_has_remaining_bits(cptr, bit_offset) {
                return Some(cap);
            }

            cnode_id = cap.object_ref;
```
- **MECHANISM:** When resolving a capability pointer (CPtr) across a multi-level CSpace radix tree, `lookup_slot_cap` terminates tree traversal if `!Self::cptr_has_remaining_bits(cptr, bit_offset)`. `cptr_has_remaining_bits` tests `(cptr >> bit_offset) != 0`. However, in radix addressing, slot 0 at any level is encoded with index 0 (all zeroes). When addressing slot 0 of a child CNode (or any deeper CNode where the remaining path and slot bits are zero), `(cptr >> bit_offset)` evaluates to `0`. Consequently, `cptr_has_remaining_bits` returns `false`, causing the loop to terminate prematurely at the intermediate CNode and return the `CNode` capability itself instead of descending into slot 0.
- **REACHABILITY:** HOST / GUEST / RING-3 (Any user application attempting to look up, invoke, send to, map, copy, or mint a capability placed at slot 0 of a child CNode)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** CSpace capability lookups must either accept an explicit depth parameter (the standard seL4 model, e.g. `(cptr, depth)`), or the radix tree must know the configured depth of the CSpace, rather than using non-zero bits as a termination heuristic.
- **FLAGS:** -

### Finding AUD-011
- **ID:** AUD-011
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Specification / invariant violation), R8 (Security / boundary / authorization flaw) / Axis A, G
- **LOCATION:**
  - `kernel/src/cap/space.rs:715-761,326-328,263-272` (phase6, hardening-A, hardening-B)
- **EVIDENCE:**
```rust
        let new_cap = match object_type {
            CapType::Endpoint => {
                let endpoint_id = self.alloc_endpoint(IpcEndpoint::new())?;
                Capability::new(CapType::Endpoint, CapRights::ALL, endpoint_id)
            }
            CapType::Notification => {
                let id = self.alloc_notification(Notification::new())?;
                Capability::new(CapType::Notification, CapRights::ALL, id)
            }
            CapType::CNode => {
                let cnode = CNode::new(object_size_bits, 0, 0)
                    .ok_or("failed to create CNode (slots pool full)")?;
                let cnode_id = self.alloc_cnode(cnode)?;
                Capability::new(CapType::CNode, CapRights::ALL, cnode_id)
            }
...
        self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone())?;
...
    fn insert_cap_slot(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
    ) -> Result<(), &'static str> {
...
        Self::ensure_root_cdt_node(&mut cap)?;
...
    fn ensure_root_cdt_node(cap: &mut Capability) -> Result<(), &'static str> {
        if cap.cdt_node != CDT_NODE_NONE {
            return Ok(());
        }
        let Some(root) = CDT.lock().create_root() else {
            return Err("failed to allocate CDT root node");
        };
        cap.cdt_node = root;
        Ok(())
    }
```
- **MECHANISM:** When kernel objects (Endpoints, Notifications, CNodes, TCBs, Frames) are retyped from an `UntypedMemory` capability via `retype_into_slot`, `Capability::new` initializes them with `cdt_node: CDT_NODE_NONE`. During insertion into the destination CNode slot, `insert_cap_slot` calls `ensure_root_cdt_node`, which creates a brand new, independent root node in the Capability Derivation Tree (`CDT.create_root()`). The retyped capability is never derived from the parent Untyped capability's CDT node (`cdt.derive(...)`). When `SYS_CNODE_REVOKE` is later invoked on the Untyped capability, `revoke_cap_in_slot` executes `CDT.revoke(untyped_cdt_node)`. Because none of the retyped child capabilities exist in the Untyped's CDT subtree, the revocation cascade completely misses them.
- **REACHABILITY:** HOST / GUEST / RING-3 (Revoking any Untyped capability via `SYS_CNODE_REVOKE`)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** `retype_into_slot` must receive the Untyped capability's CPtr/CDT node and call `cdt.derive(untyped_cdt_node)` for each retyped capability instead of allocating isolated CDT roots, ensuring recursive revocation cascades properly to all derived objects.
- **FLAGS:** -

### Finding AUD-012
- **ID:** AUD-012
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (Specification / invariant violation), R2 (API contract / semantic asymmetry) / Axis A, G
- **LOCATION:**
  - `kernel/src/virtio/handoff.rs:194-195` (phase6, hardening-A, hardening-B)
  - `kernel/src/cap/space.rs:845-860` (hardening-A, hardening-B)
- **EVIDENCE:**
```rust
    let cap = Capability::new(CapType::VirtioDevice, rights, device_handle);
    cnode.insert(slot, cap);
```
- **MECHANISM:** In `mint_device_capability`, the minted VirtIO device capability is created via `Capability::new(CapType::VirtioDevice, rights, device_handle)` and directly inserted into the CNode with `cnode.insert(slot, cap)`, bypassing `ensure_root_cdt_node`. Consequently, `cap.cdt_node` remains `CDT_NODE_NONE`. When a driver attempts to revoke the capability (`SYS_CNODE_REVOKE`), `revoke_cap_in_slot` checks `if cap.cdt_node == CDT_NODE_NONE { return Err("target capability has no CDT node"); }` and rejects the call. Similarly, attempts to derive or delegate the capability via `SYS_CNODE_COPY` or `SYS_CNODE_MINT` fail in `resolve_source_grantable` with `source capability missing CDT node`.
- **REACHABILITY:** HOST / GUEST / RING-3 (VirtIO device driver capability lifecycle: revoke, copy, mint)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Ensure `mint_device_capability` assigns a valid CDT root node (`ensure_root_cdt_node(&mut cap)`) prior to inserting into `cnode`, enabling `SYS_CNODE_REVOKE`, `SYS_CNODE_COPY`, and `SYS_CNODE_MINT` per Phase 4 Objective 5.
- **FLAGS:** -

### Finding AUD-013
- **ID:** AUD-013
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (Numeric conversions & arithmetic), R8 (Security / boundary / authorization flaw), R1 (Specification / invariant violation) / Axis B, G
- **LOCATION:**
  - `kernel/src/syscall/mod.rs:2312-2344` (phase6, hardening-A)
  - `kernel/src/syscall/mod.rs:2336-2368` (hardening-B)
  - `kernel/src/syscall/abi.rs:89`
  - `kernel/src/arch/x86_64/idt.rs:167-172`
- **EVIDENCE:**
```rust
            let irq = (interrupt_cap.object_ref & 0xFFFF) as u8;
            let notification_id = notification_cap.object_ref;
            let badge = frame.rdx;

            let mut registry = BOUND_INTERRUPTS.lock();
            for slot in registry.iter() {
                if let Some(bound) = slot {
                    if bound.irq == irq {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} is already bound",
                            irq
                        );
                        return u64::MAX;
                    }
                }
            }
...
            if bound_ok {
                let vector = crate::arch::x86_64::pic::IRQ_BASE + irq;
                crate::arch::x86_64::ioapic::configure_irq(irq, vector, 0, true);
```
- **MECHANISM:** `SYS_INTERRUPT_BIND` accepts any `irq: u8` derived from an Interrupt capability (minted up to IRQ 255 from the bootstrap capability). It performs no validation that `irq < 16` (the size of `BOUND_INTERRUPTS: Mutex<[Option<BoundInterrupt>; 16]>`) or `irq < 24` (the I/O APIC pin capacity). When `irq >= 224`, the unchecked addition `crate::arch::x86_64::pic::IRQ_BASE + irq` (`32u8 + irq`) overflows `u8`. In debug builds, this causes an immediate panic in the syscall dispatcher (`attempt to add with overflow`), allowing unprivileged user code holding an Interrupt capability to crash the kernel. In release builds, the addition wraps modulo 256 into range `0..31`, programming the I/O APIC redirection table to route external hardware interrupts onto CPU architectural exception vectors (`#DE`, `#PF`, `#GP`), corrupting kernel exception handling. Furthermore, the IDT only dispatches vectors 32..47 to hardware IRQs (`idt.rs:167-172`), so any `irq >= 16` routes to unhandled interrupt vectors.
- **REACHABILITY:** HOST / GUEST / RING-3 (Any thread holding an Interrupt capability calling `SYS_INTERRUPT_BIND`)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Enforce strict validation `if irq >= 16 { return u64::MAX; }` before accessing `BOUND_INTERRUPTS` and computing `vector`.
- **FLAGS:** -

### Finding AUD-014
- **ID:** AUD-014
- **TREE(S):** phase6, hardening-A
- **RUBRIC:** R8 (Security / boundary / authorization flaw), R1 (Specification / invariant violation) / Axis G
- **LOCATION:**
  - `kernel/src/syscall/mod.rs:3153-3173` (phase6)
  - `kernel/src/syscall/mod.rs:3171-3191` (hardening-A)
- **EVIDENCE:**
```rust
        SYS_SET_AFFINITY => {
            let target_tid = frame.rdi;
            let affinity_mask = frame.rsi;
            let target_idx = match scheduler::thread_idx_by_tid(target_tid) {
                Some(idx) => idx,
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SET_AFFINITY: Target thread not found for TID {}",
                        target_tid
                    );
                    return u64::MAX;
                }
            };
            match scheduler::set_affinity(target_idx, affinity_mask) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY error: {}", err);
                    u64::MAX
                }
            }
        }
```
- **MECHANISM:** Unlike all other thread-management system calls (`SYS_TCB_MIGRATE` which requires a `Policy` capability, or `SYS_TCB_SET_PRIORITY`, `SYS_TCB_SUSPEND`, `SYS_TCB_RESUME`, `SYS_TCB_CONFIGURE`, `SYS_TCB_START`, `SYS_TCB_DELETE` which require a `Tcb` capability with `CapRights::WRITE` and call `ensure_tcb_target_isolation`), `SYS_SET_AFFINITY` in `phase6` and `hardening-A` takes an unauthenticated raw TID in `rdi`. It performs no capability lookup, no CSpace boundary check, and no caller-target isolation check. Any unprivileged thread in ring 3 can arbitrarily manipulate the CPU affinity mask of any thread in the entire system (including init or isolated supervisor threads), pinning them to inactive cores or disrupting real-time scheduling guarantees. (Hardened in `hardening-B` via T7).
- **REACHABILITY:** RING-3 / UNPRIVILEGED
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Require a `Tcb` capability with `CapRights::WRITE` in `frame.rdi` and enforce `ensure_tcb_target_isolation`, matching the pattern implemented in `hardening-B` (T7).
- **FLAGS:** -

### Finding AUD-015
- **ID:** AUD-015
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (Security / boundary / authorization flaw), R1 (Specification / invariant violation) / Axis G, A
- **LOCATION:**
  - `kernel/src/syscall/mod.rs:3213-3227` (phase6)
  - `kernel/src/syscall/mod.rs:3231-3245` (hardening-A)
  - `kernel/src/syscall/mod.rs:3550-3566` (hardening-B)
- **EVIDENCE:**
```rust
            for i in 0..num_pages {
                let v = user_vaddr + i * PAGE_SIZE;
                if vmm.translate(VirtAddr::new(v)).is_some() {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: vaddr already mapped");
                    return u64::MAX;
                }
                let phys = match crate::mm::pmm::PMM.lock().allocate(0) {
                    Some(p) => p,
                    None => {
                        crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: OOM");
                        return u64::MAX;
                    }
                };
                vmm.map_page(VirtAddr::new(v), phys, pte_flags);
            }
```
- **MECHANISM:** `SYS_VSPACE_MAP_ANON` allocates physical pages directly from `PMM.lock().allocate(0)` and maps them into the caller's virtual address space with user-accessible PTE flags (`PageFlags::USER | PageFlags::WRITABLE`). At no point are the physical frames zero-initialized (unlike auto-provisioned stacks in `SYS_TCB_CONFIGURE:1378-1381` which explicitly write zeroes via `core::ptr::write_bytes`). The newly mapped pages contain arbitrary previous physical memory contents (stale kernel stacks, former process memory, cryptographic keys, boot structures). Furthermore, in `phase6` and `hardening-A`, `user_vaddr.checked_add(size)` is not checked against `USER_CANONICAL_TOP`, allowing large `size` allocations to cross into kernel canonical addresses or wrap around.
- **REACHABILITY:** RING-3 / UNPRIVILEGED
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Zero each allocated physical frame via `crate::mm::address::DIRECT_MAP_OFFSET` before mapping it into user space, and validate `user_vaddr.checked_add(size)` against `USER_CANONICAL_TOP`.
- **FLAGS:** -

### Finding AUD-016
- **ID:** AUD-016
- **TREE(S):** phase6, hardening-A
- **RUBRIC:** R8 (Security / boundary / authorization flaw), R1 (Specification / invariant violation) / Axis G, A
- **LOCATION:**
  - `kernel/src/syscall/mod.rs:3430-3440` (phase6)
  - `kernel/src/syscall/mod.rs:3448-3458` (hardening-A)
- **EVIDENCE:**
```rust
            let vmm = PageTableManager::new_for_process(vspace_root);
            let phys = match vmm.translate(VirtAddr::new(vaddr)) {
                Some(p) => p,
                None => return u64::MAX,
            };
            let iommu_perms = crate::iommu::DmaPerms {
                read: perms.read,
                write: perms.write,
            };
            drop(table);
            dma_map_and_record(cap.object_ref, vaddr, phys.as_u64(), len, iommu_perms)
```
- **MECHANISM:** In `phase6` and `hardening-A`, `SYS_VIRTIO_DMA_MAP` translates only the first virtual page of a user DMA buffer (`vmm.translate(VirtAddr::new(vaddr))`) and forwards `phys.as_u64()` alongside the full buffer length `len` to `dma_map_and_record`. User virtual memory is paged and can be backed by arbitrary, discontiguous physical frames. By assuming physical contiguity from `phys` to `phys + len`, the IOMMU is programmed to authorize DMA over physical frames that belong to other processes or the kernel, completely bypassing memory isolation and allowing the VirtIO device (or a compromised user driver) to read or overwrite arbitrary physical RAM. (Hardened in `hardening-B` via T6).
- **REACHABILITY:** RING-3 (User driver holding VirtIO device capability)
- **SEVERITY-PROPOSAL:** CRÍTICO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Iterate through every 4 KiB page in `[vaddr..vaddr + len]`, translate each page in the caller's VSpace, and verify that all backing physical pages are strictly contiguous before programming the IOMMU (matching `hardening-B` T6).
- **FLAGS:** -

### Finding AUD-017
- **ID:** AUD-017
- **TREE(S):** phase6, hardening-A
- **RUBRIC:** R1 (Specification / invariant violation), R2 (API contract / semantic asymmetry) / Axis C, G
- **LOCATION:**
  - `kernel/src/syscall/mod.rs:2773-2820` (phase6)
  - `kernel/src/syscall/mod.rs:2791-2838` (hardening-A)
- **EVIDENCE:**
```rust
                    if let Some(next_idx) = next_client_idx {
                        let next_frame_addr =
                            scheduler::with_tcb_mut(next_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
                        let next_tid =
                            scheduler::with_tcb_mut(next_idx, |tcb| tcb.tid).unwrap_or(0);

                        if next_frame_addr != 0 {
                            let next_frame =
                                unsafe { &mut *(next_frame_addr as *mut SyscallFrame) };
                            let msg = MessageRegisters::one_word(next_frame.rdx, next_frame.rsi);
                            let (cap_slots, cap_count) = ([0; 3], 0);
...
                        scheduler::with_tcb_mut(server_idx, |tcb| {
                            tcb.reply_thread = Some(next_idx)
                        });
                        scheduler::with_tcb_mut(next_idx, |tcb| {
                            tcb.state = ThreadState::BlockedOnReceive
                        });
                        scheduler::unblock_thread(tx_idx);
```
- **MECHANISM:** In the chained handoff path of `SYS_REPLY_RECV` (when a queued client `next_client_idx` is popped directly from the endpoint queue without blocking the server):
  1. It hardcodes `let (cap_slots, cap_count) = ([0; 3], 0);`. If the popped client sent capabilities via `extra_caps` in `msg.cap_transfer`, they are completely ignored and never deposited into the server's CSpace.
  2. It unconditionally puts `next_idx` into `ThreadState::BlockedOnReceive` and sets `tcb.reply_thread = Some(next_idx)`. If `next_idx` was a `SYS_SEND` client (a one-way message, not a `SYS_CALL`), it should be unblocked and made `Ready`. Instead, it is placed into `BlockedOnReceive`, causing the sender to hang indefinitely waiting for a reply that will never arrive.
  3. Cross-thread access to `next_frame_addr` is performed without holding the peer's `THREADS` lock, racing with SMP thread execution. (Hardened in `hardening-B` via T5/T9).
- **REACHABILITY:** RING-3 / IPC
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Read `tcb.ipc_message` under the peer's `THREADS` lock, invoke `try_deposit_received_caps`, and inspect whether the client called `SYS_CALL` (block on receive) or `SYS_SEND` (unblock immediately), matching `hardening-B` T9.
- **FLAGS:** -


### Finding AUD-018
- **ID:** AUD-018
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (Security invariant breach: Kernel/User address space isolation), R1 (Memory mapping violation) / Axis G, B
- **LOCATION:**
  - `kernel/src/loader/elf.rs:165,277` (hardening-A)
  - `kernel/src/loader/elf.rs:165,299` (hardening-B)
  - `kernel/src/loader/elf.rs:whole-file` (phase6 - check missing entirely)
- **EVIDENCE:**
```rust
    // Validate that the segment maps into user space (lower half).
    // Without this, a malicious ELF could map segments into the
    // kernel's upper-half address space, overlapping kernel mappings.
    const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000;
    let start_vaddr = phdr.p_vaddr;
    if start_vaddr >= USER_SPACE_LIMIT {
        serial_println!("[ELF] PT_LOAD vaddr in kernel space");
        return None;
    }

    let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?;
    if end_vaddr > USER_SPACE_LIMIT {
        serial_println!("[ELF] PT_LOAD segment extends into kernel space");
        return None;
    }
...
    // Validate entry point is in user space.
    const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000;
    if header.e_entry >= USER_SPACE_LIMIT {
        serial_println!("[ELF] Entry point in kernel space");
        return None;
    }
```
- **MECHANISM:** In x86_64 architecture with 4-level paging (48-bit canonical addressing):
  1. User space occupies the canonical lower half: `0x0000_0000_0000_0000 .. 0x0000_7FFF_FFFF_FFFF` (128 TiB, corresponding to PML4 entries 0..255).
  2. Kernel space occupies the canonical higher half: `0xFFFF_8000_0000_0000 .. 0xFFFF_FFFF_FFFF_FFFF` (128 TiB, corresponding to PML4 entries 256..511).
  3. Addresses where bit 47 is set but upper bits are not sign-extended (`0x0000_8000_0000_0000 .. 0xFFFF_7FFF_FFFF_FFFF`) are non-canonical. Any attempt to access them causes a `#GP(0)` CPU fault.
  In `kernel/src/loader/mod.rs:91-98`, the kernel PML4 is copied into the child process PML4 for entries 256..511 (`core::ptr::copy_nonoverlapping(src, dst, 256)`). Therefore, PML4 entries 256..511 are strictly reserved for kernel mappings.
  However, in `kernel/src/loader/elf.rs`, `USER_SPACE_LIMIT` was defined with 15 hexadecimal zeros (`0x8000_0000_0000_0000` = `1 << 63`) instead of 11 zeros (`0x0000_8000_0000_0000` = `1 << 47`).
  Consequently, any segment address or entry point from `0x0000_8000_0000_0000` to `0x7FFF_FFFF_FFFF_FFFF` passes `vaddr < USER_SPACE_LIMIT`.
  When `load_elf` executes `vspace.map_page(VirtAddr(vaddr), frame, seg_flags)`, `(vaddr >> 39) & 0x1FF` evaluates to PML4 indices 256..511. The loader maps user-accessible pages (`PageFlags::USER | PageFlags::WRITABLE`) into PML4 entries 256..511, corrupting the kernel page table hierarchy and violating kernel/user address space isolation.
  Furthermore, setting `header.e_entry` to any non-canonical address in this range passes validation, leading to an immediate `#GP(0)` CPU fault upon transition to user mode.
  In `phase6`, address space bounds checking is entirely absent.
- **REACHABILITY:** GUEST (Any ELF loaded via `spawn_user_process`)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Redefine `const USER_SPACE_LIMIT: u64 = 0x0000_8000_0000_0000;` (11 zeros, `1u64 << 47`). Validate that all segment virtual addresses, end virtual addresses, and entry point satisfy `vaddr < USER_SPACE_LIMIT`.
- **FLAGS:** -

### Finding AUD-019
- **ID:** AUD-019
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (Security invariant breach: W^X violation), R1 (Memory permissions) / Axis G, E
- **LOCATION:**
  - `kernel/src/loader/mod.rs:133-142` (phase6)
  - `kernel/src/loader/mod.rs:137-146` (hardening-A)
  - `kernel/src/loader/mod.rs:151-168` (hardening-B)
- **EVIDENCE:**
```rust
        // Map as Read-Only for user
        let tar_flags = PageFlags::PRESENT | PageFlags::USER;

        for _ in 0..pages {
            vspace
                .map_page(
                    VirtAddr(current_va),
                    crate::mm::address::PhysAddr::new(current_phys),
                    tar_flags,
                )
                .expect("Failed to map initramfs page");
```
- **MECHANISM:** When mapping the initramfs TAR archive at user virtual address `0x6000_0000_0000` in `spawn_user_process`, `tar_flags` is defined as `PageFlags::PRESENT | PageFlags::USER`, omitting `PageFlags::NO_EXECUTE`. Under x86_64 paging with NX enabled, omitting bit 63 leaves all mapped pages executable in user mode (Ring 3). The initramfs archive contains raw data (TAR headers, configuration, model weights). Mapping data pages without the NX bit violates W^X and the principle of least privilege, allowing user mode to execute instructions directly from data buffers.
- **REACHABILITY:** GUEST (Initial user process / Ring 3)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Define `let tar_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;`.
- **FLAGS:** -

### Finding AUD-020
- **ID:** AUD-020
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (Arithmetic underflow), R1 (Memory safety: out-of-bounds slice read), R8 / Axis B, A
- **LOCATION:**
  - `init/src/loader.rs:144-156` (phase6, hardening-A, hardening-B)
- **EVIDENCE:**
```rust
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = (phdr.p_vaddr + phdr.p_memsz + 0xFFF) & !0xFFF;
        let pages = ((end_page - start_page) / 4096) as u64;
        for p in 0..pages {
            let page_vaddr = start_page + p * 4096;
...
            unsafe {
                core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
                let file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr);
                let copy_file_end = phdr.p_offset + phdr.p_filesz;
                for byte in 0..4096usize {
                    let file_pos = file_off_base + byte as u64;
                    if file_pos < copy_file_end {
                        core::ptr::copy_nonoverlapping(
                            elf_data.as_ptr().add(file_pos as usize),
                            (scratch_base + byte as u64) as *mut u8,
                            1,
                        );
                    }
                }
            }
```
- **MECHANISM:** In `spawn_virtio_driver`, ELF PT_LOAD segments are loaded into child memory using an ad-hoc byte copy loop:
  1. `start_page = phdr.p_vaddr & !0xFFF`. If `phdr.p_vaddr` is not 4K-aligned (e.g. `0x400080`), on the first page (`p = 0`), `page_vaddr < phdr.p_vaddr`. The subtraction `page_vaddr - phdr.p_vaddr` evaluates an unsigned integer underflow (`u64`), causing an immediate panic in debug builds or wrapping to `~2^64` in release builds.
  2. The byte copy loop condition `if file_pos < copy_file_end` validates against `phdr.p_offset + phdr.p_filesz`, but NEVER verifies that `file_pos < elf_data.len()` or `copy_file_end <= elf_data.len()`. If an ELF header specifies `p_offset + p_filesz > elf_data.len()`, `elf_data.as_ptr().add(file_pos as usize)` reads memory past the end of the `elf_data` slice.
  In contrast, `spawn_agent` in the same file (lines 418-433) handles unaligned segment offsets safely using `core::cmp::max` and validates `(file_offset as usize) + (copy_size as usize) <= elf_data.len()`.
- **REACHABILITY:** GUEST (Root init process loading `virtio_blk_driver.elf` from initramfs)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Replace the byte copy loop in `spawn_virtio_driver` with the clamped and checked slice copy logic from `spawn_agent`.
- **FLAGS:** -


### Finding AUD-021
- **ID:** AUD-021
- **TREE(S):** phase6, hardening-A
- **RUBRIC:** R3 (Unchecked integer arithmetic in kernel space), R1 (Unchecked memory dereference) / Axis B, A
- **LOCATION:**
  - `kernel/src/virtio/transport.rs:218-278,332-335` (phase6, hardening-A)
- **EVIDENCE:**
```rust
    #[inline]
    pub fn read_bar32(bar_base_phys: u64, offset: u32) -> u32 {
        let virt = (bar_base_phys + offset as u64 + DIRECT_MAP_OFFSET) as *const u32;
        unsafe { core::ptr::read_volatile(virt) }
    }

    #[inline]
    pub fn write_bar32(bar_base_phys: u64, offset: u32, val: u32) {
        let virt = (bar_base_phys + offset as u64 + DIRECT_MAP_OFFSET) as *mut u32;
        unsafe { core::ptr::write_volatile(virt, val) }
    }
...
    pub fn notify_queue(notify_bar_base: u64, notify_offset: u64, queue_idx: u16) {
        let virt = (notify_bar_base + notify_offset + DIRECT_MAP_OFFSET) as *mut u16;
        unsafe { core::ptr::write_volatile(virt, queue_idx) }
    }
```
- **MECHANISM:** In `phase6` and `hardening-A`, the VirtIO MMIO transport accessors calculate virtual addresses by directly summing `bar_base_phys + offset + DIRECT_MAP_OFFSET` using raw integer addition (`+`). Because `DIRECT_MAP_OFFSET` is located at `0xFFFF_8000_0000_0000`, any `bar_base_phys + offset >= 0x8000_0000_0000` (or corrupted/untrusted values passed to `notify_queue` from `SYS_VIRTIO_NOTIFY`) overflows `u64`. This wraps around to low memory addresses, causing `read_volatile` and `write_volatile` to read and write arbitrary physical memory locations. Furthermore, `read_bar64` and `write_bar64` perform `offset + 4` using raw `u32` addition without overflow checks. In `hardening-B`, this vulnerability was mitigated by implementing `checked_mmio_addr` which performs checked addition on both the offset and direct-map base, returning `Result<u64, TransportError>`.
- **REACHABILITY:** GUEST (via `SYS_VIRTIO_NOTIFY` syscall and device MMIO operations)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** high
- **FIX-DIRECTION:** Port `checked_mmio_addr` from `hardening-B` into `phase6` and `hardening-A`, ensuring that all MMIO accessors perform checked addition and return `Result<T, TransportError>`.
- **FLAGS:** REWORK-IN-FLIGHT (corrected in hardening-B)


### AUD-022 (ALTO | R1, R8 | Axis B, E)
- **Title:** AMD-Vi IVRS parser assumes fixed 4-byte device entries, causing desynchronization, phantom device generation, and complete IOMMU initialization failure on systems with 8-byte entries
- **Tree(s):** phase6, hardening-A, hardening-B
- **Rubric:** R1 (Semantic Correctness), R8 (Hardening & Isolation)
- **Axes:** Axis B (Boundary Safety), Axis E (Kernel/Firmware Boundary)
- **Flags:** none
- **Location:** `kernel/src/acpi/ivrs.rs:223-249`
- **Evidence:**
```rust
fn parse_ivhd_device_entries(
    bytes: &[u8],
    start: usize,
) -> Result<Vec<IvhdDeviceEntry, MAX_IVHD_DEVICE_ENTRIES>, AcpiError> {
    let mut entries = Vec::new();
    let mut offset = start;
    while offset + 4 <= bytes.len() {
        let raw_type = bytes[offset];
        let device_id = read_u16(bytes, offset + 1).ok_or(AcpiError::InvalidIvrs)?;
        let data = bytes[offset + 3];
        crate::serial_println!(
            "[IOMMU][AMD-Vi] device entry type={:#04x} device={:#06x} data={:#04x}",
            raw_type,
            device_id,
            data
        );
        if entries
            .push(IvhdDeviceEntry {
                raw_type,
                device_id,
                data,
            })
            .is_err()
        {
            crate::serial_println!("[IOMMU][AMD-Vi] device entry list full; entries truncated");
            break;
        }
        offset += 4;
    }

    if offset != bytes.len() {
        return Err(AcpiError::InvalidIvrs);
    }
    Ok(entries)
}
```
- **Mechanism:** The AMD I/O Virtualization Technology (IOMMU) Specification (Publication #48882, Section 3.2.3) defines IVHD device entries as variable-length structures whose size is determined by bits [7:6] of the entry `Type` field (`raw_type`): `00b` = 4 bytes (e.g. `DEV_ALL` 0x01, `DEV_SELECT` 0x02), `01b` = 8 bytes (e.g. `DEV_RANGE` 0x03, `DEV_ALIAS_SELECT` 0x42, `DEV_ALIAS_RANGE` 0x43, `DEV_SPECIAL` 0x48 for I/O APIC and HPET), `10b` = 16 bytes, and `11b` = 32 bytes. `parse_ivhd_device_entries` hardcodes an unconditional increment of `offset += 4`. When an 8-byte entry (such as 0x48 `DEV_SPECIAL`, present in standard AMD ACPI firmware for I/O APIC and HPET) is encountered, the parser consumes only the first 4 bytes. The remaining 4 bytes of that entry are then parsed on the next iteration as an unintended "phantom" device entry with garbage `raw_type` and `device_id`. Furthermore, at line 247, `if offset != bytes.len() { return Err(AcpiError::InvalidIvrs); }` is enforced. If capacity is exhausted (line 242 breaks early at 32 entries) or if entry alignment leaves trailing bytes, the parser aborts with `AcpiError::InvalidIvrs`. This causes `acpi::ivrs::parse` to return an error, permanently disabling AMD-Vi IOMMU initialization and leaving all DMA devices unprotected.
- **Reachability:** Boot-time initialization when AMD-Vi ACPI IVRS table is parsed on bare metal or QEMU with AMD-Vi configurations featuring 8-byte entries (such as HPET or I/O APIC routing).
- **Severity-Proposal:** ALTO
- **Confidence:** High
- **Fix-Direction:** Decode the entry length from the upper two bits of `raw_type` (`(raw_type >> 6) & 0x3`), advancing offset by the true entry size (4, 8, 16, or 32 bytes). Validate bounds before reading, record range/alias/special semantics properly, and avoid rejecting the entire IVRS table on capacity truncation.

### AUD-023 (ALTO | R1, R8 | Axis B, E)
- **Title:** Intel VT-d `VtdRegs::map` maps only 4 KiB of MMIO aperture, causing kernel page fault (#PF) when `ECAP.IRO` or `CAP.FRO` offsets exceed 4096
- **Tree(s):** phase6, hardening-A, hardening-B
- **Rubric:** R1 (Semantic Correctness), R8 (Hardening & Isolation)
- **Axes:** Axis B (Boundary Safety), Axis E (Kernel/Firmware Boundary)
- **Flags:** none
- **Location:** `kernel/src/iommu/intel_vtd.rs:249-257, 541-554`
- **Evidence:**
```rust
#[cfg(feature = "iommu-program")]
fn iotlb_global_invalidate(regs: &VtdRegs, ecap: u64) -> Result<(), IommuError> {
    let offset = (((ecap >> 8) & 0x3ff) * 16) as u64;
    if offset == 0 {
        return Err(IommuError::UnsafeToEnable);
    }
    let iotlb_reg = offset + 8;
    regs.write64(iotlb_reg, IOTLB_IVT | IOTLB_GLOBAL);
    poll_status64(regs, iotlb_reg, IOTLB_IVT, 0)
}
...
#[cfg(feature = "iommu-program")]
impl VtdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
        let page_phys = base & !(PAGE_SIZE - 1);
        let virt = page_phys
            .checked_add(DIRECT_MAP_OFFSET)
            .ok_or(IommuError::AddressOverflow)?;
        let flags = PageFlags::PRESENT
            | PageFlags::WRITABLE
            | PageFlags::NO_CACHE
            | PageFlags::WRITE_THROUGH
            | PageFlags::NO_EXECUTE;
        VMM.lock()
            .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags);
        Ok(Self { base })
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
    }
```
- **Mechanism:** In the Intel VT-d Architecture Specification (Section 10.4.3 / 10.4.4), the IOTLB registers are located at an offset defined by `ECAP.IRO` (bits 17:8 of `ECAP_REG`), which specifies an offset in 16-byte units up to 1023 * 16 = 16,368 bytes (page 3). Similarly, Fault Recording registers reside at `CAP.FRO` (bits 33:24 of `CAP_REG`), which also spans multiple pages. `VtdRegs::map` maps only a single 4 KiB page (`page_phys` to `page_phys + 4096`). When running on platforms where `offset + 8 >= 4096` (standard on modern Intel chipsets and server systems), `regs.write64(iotlb_reg, ...)` dereferences `self.base + offset + 8 + DIRECT_MAP_OFFSET` in an unmapped page table slot in virtual memory, immediately causing an unrecoverable kernel Page Fault (#PF) panic. Contrast with `AmdRegs::map` (`amd_vi.rs:441-455`), which explicitly maps all 4 pages (16 KiB) of the AMD-Vi aperture. In addition, `VT_D_FRCD_LOW_REG = 0x40` and `VT_D_FRCD_HIGH_REG = 0x48` in lines 36-38 are hardcoded constants rather than computed from `CAP.FRO`, which can misdirect fault reporting on hardware where `FRO != 4`.
- **Reachability:** Triggered during `program_blocked_unit`, `program_device_context`, and `flush_domain` whenever Intel VT-d translation is enabled on physical hardware or hypervisors with extended capabilities located outside page 0.
- **Severity-Proposal:** ALTO
- **Confidence:** High
- **Fix-Direction:** Expand `VtdRegs::map` to map the full Intel VT-d register window (e.g. 16 KiB / 4 pages, or dynamically based on `max(ECAP.IRO + 16, CAP.FRO + 16)`), compute `FRCD` offsets from `CAP.FRO`, and bounds-check register offsets against the mapped size.

### AUD-024 (MEDIO | R1, R2, R8 | Axis D, E)
- **Title:** Boot-time IOMMU self-test permanently leaks 4 physical memory frames and irrevocably consumes 1 of 8 DMA domain slots
- **Tree(s):** phase6, hardening-A, hardening-B
- **Rubric:** R1 (Semantic Correctness), R2 (Resource & Lifecycle Leaks), R8 (Hardening & Isolation)
- **Axes:** Axis D (Resource Management), Axis E (Kernel/Firmware Boundary)
- **Flags:** none
- **Location:** `kernel/src/iommu/selftest.rs:84-136`, `kernel/src/iommu/mod.rs:31, 463-480`
- **Evidence:**
```rust
// kernel/src/iommu/selftest.rs:84-136
    let authority = build_test_authority()?;
    let domain = manager.create_authorized_domain(authority)?;

    let perms = DmaPerms {
        read: true,
        write: true,
    };
    manager.map_iova(
        domain,
        Iova(SELFTEST_IOVA_BASE),
        Hpa(hpa.as_u64()),
        SELFTEST_IOVA_LEN,
        perms,
    )?;
...
    manager.unmap_iova(domain, Iova(SELFTEST_IOVA_BASE), SELFTEST_IOVA_LEN)?;
    manager.flush_iotlb()?;
    crate::serial_println!("[PHASE3] iommu roundtrip unmap+flush ok");
...
    PMM.lock().free(hpa, 0);
    Ok(())

// kernel/src/iommu/mod.rs:31
pub const MAX_DMA_DOMAINS: usize = 8;
```
- **Mechanism:** During boot initialization with `iommu-program` enabled, `run_selftest` invokes `manager.create_authorized_domain(authority)`. This allocates a physical root page for `second_level_root` and pushes a `DmaDomain` into `manager.domains`. When `manager.map_iova` executes, `slpt_leaf` allocates intermediate second-level page table pages (PDPT, PD, PT) via `manager.allocate_table_page`. At test completion, `unmap_iova` zeroes leaf PTEs and `PMM.lock().free(hpa, 0)` frees the backing test page. However, the `DmaDomain` entry in `manager.domains` is never deleted, and the physical frames backing the page table hierarchy (`second_level_root`, PDPT, PD, PT — 4 frames in total) are never returned to PMM. Because `MAX_DMA_DOMAINS` is strictly bounded to 8 entries (`Vec<DmaDomain, MAX_DMA_DOMAINS>`), and `IommuManager` provides no domain reclamation or destruction mechanism, every boot permanently leaks 4 physical memory pages and permanently exhausts 1 of only 8 available DMA domain slots (12.5% of total system capacity).
- **Reachability:** Executed on every boot when `iommu-program` is enabled and at least one IOMMU unit has translation enabled.
- **Severity-Proposal:** MEDIO
- **Confidence:** High
- **Fix-Direction:** Add a domain reclamation method (e.g. `reclaim_test_domain` or general `destroy_domain`) to `IommuManager` that traverses and frees all intermediate and root page table pages back to PMM and removes or resets the domain slot in `manager.domains`.

### AUD-025 (ALTO | R1, R7 | Axis F | Flags: REWORK-IN-FLIGHT)
- **Title:** `alloc_slot` non-atomic check-then-return TOCTOU race allows concurrent thread allocations to claim and overwrite the same thread slot
- **Tree(s):** phase6, hardening-A (repaired in hardening-B via T1 atomic placeholder reservation)
- **Rubric:** R1 (Semantic Correctness), R7 (Concurrency & Deadlocks)
- **Axes:** Axis F (Concurrency / Race Safety)
- **Flags:** REWORK-IN-FLIGHT
- **Location:** `kernel/src/sched/scheduler.rs:828-835`, `1263`, `1313`
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:828-835 [phase6, hardening-A]
fn alloc_slot() -> Option<usize> {
    // Scan threads starting from slot 4 (slots 0-3 are reserved for core idle threads)
    for i in 4..MAX_THREADS {
        if THREADS[i].lock().is_none() {
            return Some(i);
        }
    }
    None
}
```
- **Mechanism:** In `phase6` and `hardening-A`, `alloc_slot()` scans for a free thread slot by locking `THREADS[i]`, checking `is_none()`, and immediately dropping the lock before returning `Some(i)` without marking the slot as reserved. Between `alloc_slot()` returning and the caller (`create_user_thread` or `create_managed_user_thread`) acquiring `THREADS[idx]` to initialize the `ThreadEntry`, `THREADS[idx]` remains `None` (unreserved). On multi-core SMP systems, concurrent calls to thread creation on different cores execute `alloc_slot()` simultaneously, both observe the same empty slot `i`, and both return `Some(i)`. Both cores then proceed to write their own `ThreadEntry` into `THREADS[i]`, destroying the first thread's TCB, stack allocation, and registers. In `hardening-B`, this race condition was repaired by installing an atomic placeholder `ThreadEntry` with `ThreadState::Inactive` and `Tcb::reserved_placeholder()` under the lock before returning `Some(i)`.
- **Reachability:** Concurrent thread creation via syscalls across multiple AP cores or when interrupts preempt thread allocation before completion.
- **Severity-Proposal:** ALTO
- **Confidence:** High
- **Fix-Direction:** Backport the atomic slot reservation mechanism from `hardening-B`: under the lock of an empty slot, install an inactive placeholder `ThreadEntry` so concurrent allocations skip the slot.

### AUD-026 (ALTO | R1, R2, R8 | Axis D, F | Flags: REWORK-IN-FLIGHT)
- **Title:** Synchronous IPC endpoint queue lacks thread generation checks and dying thread validation, risking message delivery to reallocated thread slots (ABA / UAF)
- **Tree(s):** phase6, hardening-A (repaired in hardening-B via PoppedPeer generation tracking and tcb.dying checks)
- **Rubric:** R1 (Semantic Correctness), R2 (Resource & Lifecycle Leaks), R8 (Hardening & Isolation)
- **Axes:** Axis D (Resource Management & Lifecycle), Axis F (Concurrency / Race Safety)
- **Flags:** REWORK-IN-FLIGHT
- **Location:** `kernel/src/ipc/endpoint.rs:271-318`, `kernel/src/sched/tcb.rs`
- **Evidence:**
```rust
// kernel/src/ipc/endpoint.rs:271-280 [phase6, hardening-A]
    pub fn send(&mut self, sender_idx: usize, msg: MessageRegisters, badge: u64) -> SendResult {
        if let Some(receiver_idx) = self.pop_recv() {
            // Receiver is waiting — deliver directly
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            }
        } ...
```
- **Mechanism:** In `phase6` and `hardening-A`, `IpcEndpoint::send` and `receive` pop thread indices (`receiver_idx`, `sender_idx`) from the intrusive wait queues and drop the endpoint and thread locks. Because thread slots in `THREADS` are bounded (0..64) and actively reused upon thread termination, a waiting thread popped by `pop_recv()` can exit, be torn down, and have its slot index reused by an entirely different process before `SYS_SEND` finishes delivering the message. In the absence of slot generation tracking (`generation: u64`), `SYS_SEND` unblocks and delivers the message to the new unrelated thread, causing arbitrary memory corruption and cross-domain data leakage. Additionally, threads in the process of termination (`dying`) can be enqueued into `send_head`/`recv_head`, inducing deadlocks. In `hardening-B`, this was fixed by introducing `PoppedPeer { idx, generation }`, incrementing `tcb.generation` on allocation, validating generations via `take_last_delivered`/`take_last_received`, and verifying `!entry.tcb.dying` before queue insertion.
- **Reachability:** Any IPC exchange where a waiting thread terminates or is destroyed while a peer is delivering a message to it.
- **Severity-Proposal:** ALTO
- **Confidence:** High
- **Fix-Direction:** Backport `PoppedPeer` generation validation and `tcb.dying` checks from `hardening-B` into `phase6` and `hardening-A`.

### AUD-027 (ALTO | R1, R7, R8 | Axis F)
- **Title:** Notification signaling split-phase non-atomic dequeue: `signal()` pops waiter without extracting or clearing `self.word`, causing wait queue corruption and lost signals on race
- **Tree(s):** phase6, hardening-A, hardening-B
- **Rubric:** R1 (Semantic Correctness), R7 (Concurrency & Deadlocks), R8 (Hardening & Isolation)
- **Axes:** Axis F (Concurrency / Race Safety)
- **Flags:** none
- **Location:** `kernel/src/ipc/notification.rs:131-153`, `kernel/src/syscall/mod.rs:1653-1675, 3887-3903`
- **Evidence:**
```rust
// kernel/src/ipc/notification.rs:131-138
    pub fn signal(&mut self, bits: u64) -> Option<usize> {
        self.word |= bits;
        if self.word != 0 {
            self.pop_wait()
        } else {
            None
        }
    }

// kernel/src/syscall/mod.rs:1653-1675 [SYS_SIGNAL path]
            let waiter =
                match crate::cap::space::with_notification_mut(notif_cap.object_ref, |notif| {
                    notif.signal(bits)
                }) {
                    Some(w) => w,
                    None => { ... return u64::MAX; }
                };
...
            if let Some(thread_idx) = waiter {
                let final_word =
                    crate::cap::space::with_notification_mut(notif_cap.object_ref, |notif| {
                        notif.wait(thread_idx)
                    })
                    .flatten();

                let val = final_word.unwrap_or(0);
                scheduler::with_tcb_mut(thread_idx, |tcb| tcb.notification_bits = val);
                // unblocks waiter...
            }
```
- **Mechanism:** In `Notification::signal`, setting `self.word |= bits` and calling `self.pop_wait()` pops the waiting thread `thread_idx` from the notification queue, but leaves `self.word` uncleared and does not return the word to the caller. To compensate, the caller in `kernel/src/syscall/mod.rs` (in both `sys_notification_signal` and `deliver_irq_notification`) drops the notification lock, and then executes a SECOND call: `notif.wait(thread_idx)`. `Notification::wait` is intended for threads that want to block waiting for bits. If another thread or CPU calls `wait()` between the signaler's `signal()` and `wait()` calls, it consumes `self.word`, setting it to 0. When the signaler's subsequent `notif.wait(thread_idx)` executes with `self.word == 0`, `notif.wait` sets `entry.tcb.state = ThreadState::BlockedOnNotification` and calls `self.push_wait(thread_idx)`, re-enqueuing the thread into the notification wait queue! Immediately afterwards, the signaler continues and calls `scheduler::unblock_thread(thread_idx)`. As a result: (1) `thread_idx` is placed on the runqueue and runs in user space while SIMULTANEOUSLY remaining linked inside the notification's intrusive wait queue (`prev_blocked`/`next_blocked`), leading to list corruption on the next signal or block; and (2) `thread_idx` receives `val = 0`, completely dropping the notification signal.
- **Reachability:** SMP execution whenever multiple threads or an interrupt handler signal and wait on the same notification object concurrently.
- **Severity-Proposal:** ALTO
- **Confidence:** High
- **Fix-Direction:** Make `Notification::signal` atomic: when a waiter is popped, atomically read and clear `self.word` under the same lock acquisition, returning `Option<(usize, u64)>` (the waiter index and the cleared word). Eliminate the secondary call to `notif.wait(thread_idx)` from the signal/interrupt delivery paths.

### Finding AUD-028
- **ID:** AUD-028
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe block must carry a locally-provable safety invariant), R7 (concurrency: data race on shared mutable state)
- **AXIS:** A (unsafe), E (concurrency)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/main.rs:42` (declaration), `kernel/src/main.rs:756-760` (sole write), `kernel/src/cap/space.rs:578, 1325` (unsafe reads, phase6/hardening-A), `kernel/src/cap/space.rs:578, 1355` (unsafe read, hardening-B); also read sites in other modules (e.g. `mm/`, `arch/`) — see cross-file note.
- **Evidence:**
```rust
// kernel/src/main.rs:42
pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

// kernel/src/main.rs:756-760 (sole write site, boot path)
    unsafe {
        let virt_addr =
            boot_info as *const BootInfo as usize + mm::address::DIRECT_MAP_OFFSET as usize;
        BOOT_INFO = Some(&*(virt_addr as *const BootInfo));
    }

// kernel/src/cap/space.rs:578 (phase6 + hardening-A; hardening-B at :1355)
        let boot_info = unsafe { crate::BOOT_INFO };

// kernel/src/cap/space.rs:1325 (phase6 + hardening-A; hardening-B at :1355)
    let boot_info = unsafe { crate::BOOT_INFO };
```
- **Mechanism:** `BOOT_INFO` is declared `pub static mut`, granting every module in the crate write access without any synchronization or lifecycle guard. The unsafe read blocks at `space.rs:578` and `space.rs:1325` (and equivalent sites in other modules) copy the `Option<&'static BootInfo>` value out of the static with no comment documenting the invariant they rely on. The intended invariant is "written exactly once in the single-threaded boot path at `main.rs:759` before the scheduler or any secondary CPU starts, and never mutated thereafter" — but this invariant is (a) not enforced by the type system (`pub static mut` permits arbitrary writes), (b) not documented at the declaration or any read site, and (c) not provable locally at the read site. Per R1, an `unsafe` block must carry a safety argument that is locally provable or enforced; here the safety argument depends on a global, undocumented, unenforced "no post-boot writes" contract. If a future change writes `BOOT_INFO` after boot (e.g. a hot-reload of the memory map, or a debug path), or if a read races with that write on SMP, the read is undefined behavior (data race on a `static mut` → UB per Rust's memory model). The `unsafe` block provides no protection against this.
- **Reachability:** Not reachable as a live bug today (single write at boot, no post-boot writes exist in the codebase). Reachable as a latent UB hazard on any future write to `BOOT_INFO` from any module, or on any read concurrent with such a write. The hazard is structural: the `pub static mut` declaration makes the invariant unenforceable.
- **Severity-Proposal:** BAIXO — latent/defense-in-depth; no live exploit path in the current codebase, but the unsafe block's invariant is unenforced and undocumented, violating R1.
- **Confidence:** High — declaration, sole write site, and read sites all verified verbatim; invariant is demonstrably unenforced by the type system.
- **Fix-Direction:** Replace `pub static mut BOOT_INFO: Option<&'static BootInfo>` with a synchronized-once wrapper: either (a) `pub static BOOT_INFO: Mutex<Option<&'static BootInfo>>` (lock-based, simplest), (b) `pub static BOOT_INFO: AtomicPtr<BootInfo>` with `Acquire`/`Release` ordering (lock-free, matches the write-once-read-many pattern), or (c) a `OnceCell`/`OnceLock` equivalent for `no_std` (e.g. `spin::Once`). Option (c) is the most idiomatic for a write-once boot constant: it makes the invariant enforceable (the value can only be set once, ever) and eliminates the `unsafe` at every read site. At minimum, if the `static mut` is retained, add a `// SAFETY:` comment at every read site documenting the "written once before SMP/scheduler start, never written again" invariant and make the declaration `pub(crate)` (not `pub`) to narrow the write surface to the kernel crate.

### Finding AUD-029
- **ID:** AUD-029
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R2 (correctness: the capability system silently fails to enforce a validly-granted capability), R8 (security: privilege loss — valid cap becomes non-functional)
- **AXIS:** B (arithmetic/bounds: sentinel value collision), G (guest trust: user-minted cap with valid range is silently dropped)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/tcb.rs:242-245` (field decl, all trees), `kernel/src/sched/tcb.rs:324/368` (init to `[(0, 0); 4]`, all trees), `kernel/src/sched/scheduler.rs:1568-1569` (phase6/hardening-A) / `:1600-1601` (hardening-B) (IOPM bitmap guard), `kernel/src/cap/space.rs:912-934` (hardening-B only, `ioport_ranges_for_root` sentinel), `kernel/src/syscall/mod.rs:2321-2336` (hardening-B, `SYS_IOPORT_ALLOW` slot search)
- **Evidence:**
```rust
// kernel/src/sched/tcb.rs:242-245 (all trees)
    /// Allowed I/O port ranges for direct port access.
    pub allowed_io_ranges: [(u16, u16); 4],

// kernel/src/sched/tcb.rs:324 (phase6/hardening-A) / :368 (hardening-B)
            allowed_io_ranges: [(0, 0); 4],

// kernel/src/sched/scheduler.rs:1568-1569 (phase6/hardening-A) / :1600-1601 (hardening-B)
                for &(start, end) in &entry.tcb.allowed_io_ranges {
                    if start <= end && end > 0 {

// kernel/src/cap/space.rs:916-927 (hardening-B only)
    pub(crate) fn ioport_ranges_for_root(&self, root_cnode_id: u64) -> [(u16, u16); 4] {
        let mut ranges = [(0, 0); 4];
        ...
                        for i in 0..4 {
                            if ranges[i] == (0, 0) {
                                ranges[i] = (start, end);
                                break;
                            }
                        }
```
- **Mechanism:** The IoPort capability system encodes port ranges as `(start: u16, end: u16)` packed into `object_ref` and stored in `tcb.allowed_io_ranges: [(u16, u16); 4]`. The value `(0, 0)` — which represents the valid single-port range [0x0000, 0x0000] (port 0, the DMA channel 0 address register) — is used as the "empty slot" sentinel throughout:
  1. **IOPM bitmap guard (all trees):** `scheduler.rs:1569/1601` — `if start <= end && end > 0` skips any range with `end == 0`. A cap for range [0, 0] passes the `start <= end` check (`0 <= 0` is true) but fails `end > 0` (`0 > 0` is false). The port is never enabled in the IOPM bitmap, so the thread's `in`/`out` instructions to port 0 trigger a #GP despite holding a valid IoPort cap.
  2. **Rebuild sentinel (hardening-B only):** `ioport_ranges_for_root` (space.rs:924) checks `if ranges[i] == (0, 0)` to find empty slots. A cap with range [0, 0] is indistinguishable from the sentinel: setting `ranges[i] = (0, 0)` is a no-op, and subsequent caps overwrite it. After any IoPort cap revoke triggers `recompute_ioport_ranges`, a [0, 0] cap is silently dropped from `allowed_io_ranges`, permanently revoking port 0 access even though the cap remains in the CNode.
  3. **SYS_IOPORT_ALLOW slot search (hardening-B):** `syscall/mod.rs:2321-2335` searches `allowed_io_ranges` for an empty slot (using `(0, 0)` as empty) — a cap for [0, 0] would be treated as occupying no slot, or would be unable to find a distinct slot.
- **Reachability:** A thread mints (or is granted) an IoPort capability with `object_ref = 0x00000000` (start=0, end=0, port 0 only). This is reachable via `Capability::mint` with `badge = 0` on an IoPort parent covering port 0 (the default root IoPort cap covers [0x0000, 0xFFFF]). On context switch, the scheduler's IOPM bitmap update skips the range due to `end > 0`. The thread's `in`/`out` to port 0 faults with #GP. In hardening-B, after any IoPort cap revoke triggers a rebuild, the [0, 0] range is also silently dropped from `allowed_io_ranges`.
- **Severity-Proposal:** MEDIO — port 0 is rarely granted to userspace (it's the DMA controller), but the cap system silently fails to enforce a validly-granted capability, violating the R10 invariant "capabilities are the only way userspace can reference kernel objects" (a cap that doesn't work is worse than no cap — it misleads the holder).
- **Confidence:** High — sentinel collision and guard condition verified verbatim in all three trees; `object_ref = 0` is a valid mint output for a [0, 0] sub-range.
- **Fix-Direction:** Use a separate validity flag or a sentinel outside the valid range space. Options: (a) use `Option<(u16, u16)>` instead of `(u16, u16)` for `allowed_io_ranges` (makes `None` the empty sentinel, eliminates collision); (b) use `u16::MAX` as the sentinel for "empty" (port 0xFFFF is rarely granted, and `end = 0xFFFF` with `start = 0xFFFF` is a valid single-port cap for 0xFFFF but at least doesn't collide with port 0); (c) add a separate `allowed_io_count: u8` field and only iterate the first `count` entries. Also remove the `end > 0` guard in `scheduler.rs` and replace with `start <= end` only (or just iterate all non-sentinel entries). The `ioport_ranges_for_root` function must use the same sentinel scheme as `allowed_io_ranges`.

### Finding AUD-030
- **ID:** AUD-030
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe block must carry a locally-provable safety invariant), R7 (concurrency: data race on shared mutable state)
- **AXIS:** A (unsafe), E (concurrency)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/telemetry.rs:6` (declaration), `kernel/src/syscall/telemetry.rs:14` (sole write, boot path), `kernel/src/syscall/telemetry.rs:43,58,69,81` (unsafe reads), `kernel/src/syscall/telemetry.rs:44,59,70,82` (raw pointer derefs)
- **Evidence:**
```rust
// kernel/src/syscall/telemetry.rs:6
pub static mut TELEMETRY_PHYS_FRAME: u64 = 0;

// kernel/src/syscall/telemetry.rs:8-33 (sole write site, boot path)
pub fn init_telemetry_page() {
    unsafe {
        let frame = crate::mm::pmm::PMM
            .lock()
            .allocate(0)
            .expect("[TELEMETRY] Failed to allocate physical frame");
        TELEMETRY_PHYS_FRAME = frame.as_u64();
        let ptr =
            (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET) as *mut TelemetryData;
        core::ptr::write(ptr, TelemetryData { ... });
    }
}

// kernel/src/syscall/telemetry.rs:40-53 (representative read site)
pub fn record_context_switch() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).context_switches.fetch_add(1, Ordering::Relaxed);
            ...
        }
    }
}
```
- **Mechanism:** `TELEMETRY_PHYS_FRAME` is declared `pub static mut u64`, granting every module in the crate write access without synchronization. The unsafe read blocks at `telemetry.rs:43/58/69/81` copy the value out of the static, then dereference it as a raw pointer to `TelemetryData` in the direct map. The intended invariant is "written exactly once in `init_telemetry_page` at boot, never mutated thereafter, and the value is a valid PMM-allocated physical frame address" — but this invariant is (a) not enforced by the type system (`pub static mut` permits arbitrary writes), (b) not documented at the declaration or any read site (no `// SAFETY:` comments), and (c) not provable locally at the read sites. Per R1, the `unsafe` blocks must carry a safety argument; here they rely on a global, undocumented, unenforced contract. If a future change writes `TELEMETRY_PHYS_FRAME` after boot, or if a read races with such a write on SMP, the read is undefined behavior (data race on `static mut`). Additionally, the raw pointer dereference `(*ptr).field.fetch_add(1, Relaxed)` relies on the frame being mapped in the direct map and the `TelemetryData` layout matching — also undocumented. Same root-cause pattern as AUD-028 (`pub static mut BOOT_INFO`).
- **Reachability:** Not reachable as a live bug today (single write at boot, no post-boot writes exist). Reachable as a latent UB hazard on any future write to `TELEMETRY_PHYS_FRAME` from any module, or on any read concurrent with such a write. The hazard is structural: the `pub static mut` declaration makes the invariant unenforceable.
- **Severity-Proposal:** BAIXO — latent/defense-in-depth; no live exploit path in the current codebase, but the unsafe blocks' invariants are unenforced and undocumented, violating R1. The `.expect` at :13 is boot-time (R4-excluded).
- **Confidence:** High — declaration, sole write site, and read sites all verified verbatim; invariant is demonstrably unenforced by the type system.
- **Fix-Direction:** Replace `pub static mut TELEMETRY_PHYS_FRAME: u64` with `pub static TELEMETRY_PHYS_FRAME: AtomicU64` (use `Acquire`/`Release` ordering for the boot write and `Acquire` for reads), or use a `spin::Once<u64>` to make the write-once invariant enforceable. Add `// SAFETY:` comments at each read site documenting the "valid PMM frame, mapped in direct map, layout matches TelemetryData" invariant. Make the declaration `pub(crate)` (not `pub`) to narrow the write surface.

### Finding AUD-031
- **ID:** AUD-031
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe without locally-provable invariant), R7 (concurrency: use-after-free on stale pointer)
- **AXIS:** A (unsafe), E (concurrency), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :350-354, :444-448, :2446-2448, :2706-2710, :2779-2782, :2858-2862, :2893-2897, :2986-2990, :3044-3048; hardening-A/B: equivalent sites (line numbers shifted)
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:2706-2710 (phase6, SYS_REPLY_RECV fastpath)
let tx_frame_addr =
    scheduler::with_tcb_mut(tx_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
if tx_frame_addr != 0 {
    let tx_frame = unsafe { &mut *(tx_frame_addr as *mut SyscallFrame) };

// kernel/src/syscall/mod.rs:350-354 (phase6, SYS_RECV pending path)
if f_addr != 0 {
    let f = unsafe { &*(f_addr as *const SyscallFrame) };
    if f.rax == SYS_CALL {
```
- **Mechanism:** `tcb.syscall_frame` is stored as a raw `u64` address in the TCB. Multiple IPC syscall paths dereference it as `*mut SyscallFrame` / `*const SyscallFrame` inside `unsafe` blocks. The only validation is `!= 0`. There is no check that: (a) the address is within the kernel direct-map window, (b) the address is aligned to `mem::align_of::<SyscallFrame>()`, (c) the target thread is still alive and its kernel stack is still valid, or (d) the target thread hasn't been migrated or had its syscall frame relocated. No `// SAFETY:` comments are present at any of the unsafe blocks. If `tcb.syscall_frame` is stale (thread deleted, migrated, or kernel stack freed), the dereference becomes use-after-free or arbitrary kernel read/write.
- **Reachability:** Any IPC path that reads another thread's `syscall_frame` (SYS_RECV, SYS_CALL, SYS_REPLY_RECV). A concurrent `SYS_TCB_DELETE` or migration that frees the target's kernel stack between the `with_tcb_mut` read of `syscall_frame` and the `unsafe` dereference makes this a live UAF.
- **Fix-Direction:** Store the `SyscallFrame` directly inside the TCB struct (not as a raw pointer), or validate the address against the kernel direct-map range and alignment before dereferencing. Add `// SAFETY:` comments documenting the invariant. Use generation/version tags on the TCB to detect stale references.

### Finding AUD-032
- **ID:** AUD-032
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (integer overflow), R2 (bounds: missing upper-bound check)
- **AXIS:** B (arithmetic), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :3210-3218; hardening-A: :3223-3233; hardening-B: :3509-3579
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:3210-3218 (phase6, SYS_VSPACE_MAP_ANON)
let num_pages = size / PAGE_SIZE;
for i in 0..num_pages {
    let v = user_vaddr + i * PAGE_SIZE;
    if vmm.translate(VirtAddr::new(v)).is_some() {
        crate::serial_println!("vaddr already mapped");
        return u64::MAX;
    }
    let phys = crate::mm::pmm::PMM.lock().allocate(0);
    ...
    vmm.map_page(VirtAddr::new(v), phys, pte_flags);
}
```
- **Mechanism:** `user_vaddr` is validated at the start (`> USER_CANONICAL_TOP || >= DIRECT_MAP_OFFSET`), but `user_vaddr + size` and `user_vaddr + i * PAGE_SIZE` are never bounded. The loop uses plain `u64` wrapping arithmetic. A caller can request a `size` that wraps `v` past `USER_CANONICAL_TOP` into the kernel half. Before the loop aborts (on a translate or map failure), it maps at least one valid user page, but returns `u64::MAX` without unmapping already-mapped pages, leaving unaccounted mappings and leaked physical frames. Companion to AUD-015 (which covers the untyped-cap accounting aspect).
- **Reachability:** Any caller of `SYS_VSPACE_MAP_ANON` with a `size` that would cause `user_vaddr + i * PAGE_SIZE` to exceed `USER_CANONICAL_TOP`.
- **Fix-Direction:** Check `user_vaddr.checked_add(size)` against `USER_CANONICAL_TOP` before the loop. Use `checked_add`/`checked_mul` inside the loop. On any failure, unmap all already-mapped pages and free their frames before returning.

### Finding AUD-033
- **ID:** AUD-033
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (capability bypass: missing rights check)
- **AXIS:** H (caps/permissions), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :2048-2125; hardening-A: equivalent; hardening-B: :2121-2198
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:2048-2051 (phase6, SYS_VSPACE_MAP_FRAME)
let frame_cap = match lookup_cptr(frame.rdi) {
    Ok(cap)
        if (cap.cap_type == CapType::Frame || cap.cap_type == CapType::IoMem)
            && cap.has_right(CapRights::WRITE) =>
    // NOTE: only WRITE is checked, not READ or EXECUTE

// kernel/src/syscall/mod.rs:2110-2125 (phase6, manual PTE flag construction)
let mut pte_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
if (map_flags & FRAME_MAP_WRITE) != 0 {
    pte_flags = pte_flags | PageFlags::WRITABLE;
}
if (map_flags & FRAME_MAP_EXEC) != 0 {
    if (map_flags & FRAME_MAP_WRITE) != 0 { return u64::MAX; } // W^X check
    pte_flags = PageFlags::PRESENT | PageFlags::USER; // clears NO_EXECUTE
    // NOTE: no check for cap.has_right(CapRights::EXECUTE)
}
```
Compare to `kernel/src/syscall/helpers.rs:87-119` (`decode_frame_page_flags`, used by `SYS_FRAME_MAP`):
```rust
if !cap.has_right(CapRights::READ) { return Err("frame capability missing READ right"); }
if wants_exec && !cap.has_right(CapRights::EXECUTE) { return Err("..."); }
```
- **Mechanism:** `SYS_VSPACE_MAP_FRAME` builds PTE flags manually instead of using `decode_frame_page_flags`. It only checks `CapRights::WRITE` on the capability. When `FRAME_MAP_EXEC` is set, it clears `NO_EXECUTE` without checking `cap.has_right(CapRights::EXECUTE)`. It also never checks `CapRights::READ`. On x86, `PRESENT` implies readable, so any `WRITE`-only Frame/IoMem cap can be mapped executable, bypassing the W^X and capability-rights model that `SYS_FRAME_MAP` enforces.
- **Reachability:** Any caller with a `Frame` or `IoMem` capability that has `WRITE` but not `EXECUTE` can map it executable via `SYS_VSPACE_MAP_FRAME`.
- **Fix-Direction:** Reuse `decode_frame_page_flags(&frame_cap, map_flags)` inside `SYS_VSPACE_MAP_FRAME`, or at minimum add `if (map_flags & FRAME_MAP_EXEC) != 0 && !frame_cap.has_right(CapRights::EXECUTE) { return u64::MAX; }` and require `CapRights::READ`.

### Finding AUD-034
- **ID:** AUD-034
- **TREE(S):** phase6, hardening-A
- **RUBRIC:** R4 (guest-reachable panic)
- **AXIS:** D (errors/panics)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs:2711` (phase6); hardening-A: equivalent site
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:2706-2714 (phase6, SYS_REPLY_RECV fastpath)
let tx_frame_addr =
    scheduler::with_tcb_mut(tx_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
if tx_frame_addr != 0 {
    let tx_frame = unsafe { &mut *(tx_frame_addr as *mut SyscallFrame) };
    let (cap_slots, cap_count) = match try_deposit_received_caps(
        current_idx.unwrap(),  // <-- panics if current_idx is None
        tx_idx,
        &msg,
    ) {
```
- **Mechanism:** `current_idx` is an `Option<usize>` from `scheduler::current_thread_idx()`. While `current_idx` is checked earlier in the syscall path, the `unwrap()` at :2711 is a separate code path that can panic if `current_idx` is `None`. This is a guest-reachable panic (R4) in a high-privilege syscall path. (Note: hardening-B may have fixed this — the subagent did not report it as live in hardening-B.)
- **Reachability:** If `scheduler::current_thread_idx()` returns `None` at the point of the `unwrap()` call, the kernel panics. This is reachable from any Ring 3 caller of `SYS_REPLY_RECV`.
- **Fix-Direction:** Replace `current_idx.unwrap()` with `if let Some(current_idx) = current_idx { ... } else { return u64::MAX; }`.

### Finding AUD-035
- **ID:** AUD-035
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R7 (concurrency: TOCTOU)
- **AXIS:** E (concurrency)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — multiple TCB-targeting syscalls: `SYS_TCB_SET_PRIORITY`, `SYS_TCB_CONFIGURE`, `SYS_TCB_FAULT_*`, `SYS_IOPORT_ENABLE`, `trigger_hardware_interrupt`
- **Evidence:** (Representative pattern)
```rust
// Pattern: resolve target_idx under one lock, release, re-acquire for mutation
let target_idx = bound_tcb_thread_idx(&tcb_cap)?;  // lock + release
// ... lock released here ...
scheduler::with_tcb_mut(target_idx, |tcb| { ... });  // re-acquire
```
- **Mechanism:** Many TCB-targeting syscalls resolve `target_idx` via `bound_tcb_thread_idx` or `thread_idx_by_tid` inside one `with_tcb_mut`/`with_tcb` call, release the scheduler lock, then re-acquire it later for the actual mutation. A concurrent `SYS_TCB_DELETE` or migration can free or replace the target between the isolation/capability check and the mutation, leading to use-after-free or mutations applied to the wrong thread. `trigger_hardware_interrupt` reads a `BoundInterrupt` from `BOUND_INTERRUPTS`, drops the lock, then notifies the bound object; the binding may be revoked before delivery.
- **Reachability:** SMP execution whenever a TCB-targeting syscall runs concurrently with `SYS_TCB_DELETE` or migration on the same target.
- **Fix-Direction:** Hold the TCB/scheduler lock across the full target validation + mutation, or use generation/version tags so a stale `target_idx` cannot be used after the target is deleted.

### Finding AUD-036
- **ID:** AUD-036
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R6 (volatile/MMIO without bounds), R3 (arithmetic: unchecked add)
- **AXIS:** F (volatile), B (arithmetic)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :3664-3708; hardening-A/B: equivalent (feature-gated `virtio`)
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:3664-3708 (phase6, VirtIO roundtrip readback)
let read16 = |off: u64| unsafe {
    core::ptr::read_volatile((base + off) as *const u16)
};
...
let status = read16(14);
```
- **Mechanism:** `base` is built from `win.hpa + DIRECT_MAP_OFFSET`. The `read16` closure computes `base + off` without checking `off + 2 <= win.len`. `read_volatile` only prevents compiler reordering; it does not provide CPU-level memory ordering for DMA. Corrupted or malicious window metadata can cause out-of-bounds reads in the kernel direct map.
- **Reachability:** Any VirtIO roundtrip syscall with a window whose `len` is less than the offsets being read (14, etc.).
- **Fix-Direction:** Add `off + 2 <= win.len` checks before each `read_volatile`. Insert `core::arch::x86_64::_mm_mfence()` or `compiler_fence(SeqCst)` around DMA reads.

### Finding AUD-037
- **ID:** AUD-037
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (wrapping arithmetic), R2 (missing alias check)
- **AXIS:** B (arithmetic), G (guest trust)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :1344-1381; hardening-A/B: equivalent
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:1344-1381 (phase6, auto-provisioned stack)
let stack_va_base = 0x7FFE_FFFF_0000u64.wrapping_sub((target_idx as u64) * 2 * PAGE_SIZE);
let stack_va = VirtAddr::new(stack_va_base - PAGE_SIZE);
...
vmm.map_page(stack_va, stack_phys, pte_flags);
```
- **Mechanism:** The stack base uses `wrapping_sub`, then ` - PAGE_SIZE` without `checked_sub`. The code maps the page without checking `vmm.translate(stack_va).is_some()` first. If the user has already mapped a page at the deterministic auto-provision VA, the kernel overwrites the PTE and the new thread gets an attacker-controlled physical page as its stack.
- **Reachability:** A process that maps a page at the deterministic stack VA before the kernel auto-provisions the stack for a new thread.
- **Fix-Direction:** Use `checked_sub`/`checked_add`, validate the resulting VA is in user canonical range, and call `vmm.translate(stack_va)` to refuse aliasing before `map_page`.

### Finding AUD-038
- **ID:** AUD-038
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (missing bounds check), R8 (capability bypass: unvalidated capability data)
- **AXIS:** B (arithmetic), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs:3109-3110` (phase6); hardening-A/B: equivalent
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:3098-3110 (phase6, SYS_IRQ_ACK)
let interrupt_cap =
    match lookup_typed_cptr(frame.rdi, CapType::Interrupt, CapRights::READ) {
        Ok(cap) => cap,
        Err(err) => { ... return u64::MAX; }
    };
let irq = (interrupt_cap.object_ref & 0xFFFF) as u8;
crate::arch::x86_64::ioapic::unmask(irq);
```
- **Mechanism:** `SYS_IRQ_ACK` extracts the IRQ from the capability's `object_ref & 0xFFFF` cast to `u8`, then passes it to `ioapic::unmask(irq)` without validating against the IOAPIC pin count (typically 24). Values 24-255 cause out-of-range IOAPIC register writes. This is an extension of AUD-013 (which covers `SYS_INTERRUPT_BIND`) into the IRQ acknowledgement path.
- **Reachability:** Any caller with an `Interrupt` capability whose `object_ref` encodes an IRQ ≥ 24 (the IOAPIC pin count).
- **Fix-Direction:** Validate `irq < NUM_IOAPIC_PINS` before calling `ioapic::unmask`. The capability should also store the IRQ range bounds and validate against them.

### Finding AUD-039
- **ID:** AUD-039
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R2 (silent truncation/drop of tracking data)
- **AXIS:** B (bounds), C (ownership: stale alias)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/cap/space.rs:79-98` (all trees); triggered from `kernel/src/syscall/mod.rs` `SYS_FRAME_MAP` and `SYS_FRAME_PROTECT`
- **Evidence:**
```rust
// kernel/src/cap/space.rs:79-98 (all trees, FrameObject::add_mapping)
pub(crate) fn add_mapping(
    &mut self,
    vspace_root: PhysAddr,
    user_vaddr: u64,
    map_flags: u64,
    mapper_cspace_root: u64,
) {
    let mapping = FrameMapping { vspace_root, user_vaddr, map_flags, mapper_cspace_root };
    for slot in self.mappings.iter_mut() {
        if slot.is_none() {
            *slot = Some(mapping);
            break;
        }
    }
    // If all 4 slots are occupied, silently falls through without adding.
}
```
- **Mechanism:** `FrameObject` tracks mappings in a fixed-size array `mappings: [Option<FrameMapping>; MAX_MAPPINGS]` where `MAX_MAPPINGS = 4`. `add_mapping` iterates and breaks on the first `None` slot. If all 4 slots are occupied, the mapping is silently dropped — no error is returned (the function returns `()`). The page table still holds the mapping, but `SYS_FRAME_UNMAP` and `SYS_FRAME_PROTECT` rely on this metadata to revoke/protect mappings. A frame mapped into more than 4 VSpaces has untracked mappings that cannot be revoked.
- **Reachability:** Map a single `Frame` capability into 5+ VSpaces via `SYS_FRAME_MAP` or `SYS_VSPACE_MAP_FRAME`. The 5th mapping is untracked.
- **Fix-Direction:** Return an error when `MAX_MAPPINGS` is reached, or replace the fixed array with a growable mapping list. At minimum, log a warning when the drop occurs.

### Finding AUD-040
- **ID:** AUD-040
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (capability bypass: unvalidated device inputs)
- **AXIS:** G (guest trust), H (I/O & VirtIO)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — phase6: :3265-3276; hardening-A/B: equivalent (feature-gated `virtio`)
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs:3265-3276 (phase6, SYS_VIRTIO_SETUP_QUEUE)
let desc_iova = frame.r8;
let avail_iova = frame.r9;
let used_iova = frame.r10;
let res = entry.device.setup_queue(queue_idx, queue_size, desc_iova, avail_iova, used_iova);
```
- **Mechanism:** `SYS_VIRTIO_SETUP_QUEUE` forwards user-supplied `frame.r8/r9/r10` as `desc_iova`, `avail_iova`, and `used_iova` to `setup_queue` without translating or constraining them to the device's authorized DMA ranges. A malicious driver can program the device to consume/interpret arbitrary physical (or IOVA) memory as a virtio queue, enabling DMA to pages the driver should not access. Combined with AUD-016, this can be used to DMA to arbitrary physical pages.
- **Reachability:** Any VirtIO driver caller of `SYS_VIRTIO_SETUP_QUEUE` with IOVAs outside the authorized DMA range.
- **Fix-Direction:** Validate each IOVA through the same `domain.translate`/`authority.authorize` path used for `SYS_VIRTIO_DMA_MAP`; ensure they are within already-mapped DMA regions and page-aligned.

### Finding AUD-041
- **ID:** AUD-041
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R4 (silent error swallow in security-critical path)
- **AXIS:** D (errors/panics)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — multiple IPC paths; `kernel/src/arch/x86_64/syscall.rs:486-487`
- **Evidence:**
```rust
// kernel/src/arch/x86_64/syscall.rs:484-487 (all trees, IPC fastpath)
let _ = crate::syscall::write_recv_output(tx_out_ptr, 0, &msg, &slots, 0);
// Result is silently discarded with `let _`

// kernel/src/syscall/mod.rs:2816-2818 (phase6, SYS_REPLY_RECV slowpath)
if let Err(e) = write_recv_output_to_vspace(...) {
    crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: failed to write output: {}", e);
}
// Error is logged but syscall continues as if successful
```
- **Mechanism:** IPC paths in `SYS_CALL`, `SYS_REPLY_RECV`, and the assembly fastpath discard the `Result` of `write_recv_output`/`write_recv_output_to_vspace`. An attacker-controlled bad `out_ptr` causes silent message loss rather than a syscall error. This can break IPC security handshakes (the receiver thinks it received a message but the output buffer was never written) and leak whether a page is mapped (the error message reveals translation state).
- **Reachability:** Any IPC caller with a bad `out_ptr` (unmapped, read-only, or kernel-address).
- **Fix-Direction:** Return the `UserCopyError` to the caller (fail the syscall) instead of just logging it. In the fastpath, check the result and fall through to the slowpath on error.

### Finding AUD-042
- **ID:** AUD-042
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (capability bypass: IOMMU ignores CPU page permissions)
- **AXIS:** G (guest trust), E (I/O & VirtIO)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — `SYS_VIRTIO_DMA_MAP` in all trees; underlying `kernel/src/mm/vmm.rs:564-607` (`PageTableManager::translate`)
- **Evidence:**
```rust
// kernel/src/mm/vmm.rs:564-607 (translate — only checks PRESENT)
pub fn translate(&self, virt: VirtAddr) -> Option<PhysAddr> {
    ...
    if !PageTable::pte_present(pml4.entries[pml4_idx]) { return None; }
    ...
    let base = PageTable::pte_addr(pt.entries[pt_idx]);
    base.as_u64().checked_add(virt.page_offset()).map(PhysAddr::new)
}

// kernel/src/syscall/mod.rs (SYS_VIRTIO_DMA_MAP, all trees)
let pa = match vmm.translate(va) { ... };
// pa is programmed into IOMMU without checking USER/WRITABLE/NO_EXECUTE
```
- **Mechanism:** `SYS_VIRTIO_DMA_MAP` translates each user page with `vmm.translate()`, which only checks `PRESENT` — not `USER`, `WRITABLE`, or `NO_EXECUTE`. The IOMMU is then programmed with the backing physical address. A user can register read-only or executable-only pages for DMA write access. The device can then bypass CPU page-table W^X/read-only protections and modify those frames. Additionally, `vaddr` is not validated against `USER_CANONICAL_TOP` before translation, so an authorized window reaching the top of the user canonical range can cross into the kernel half.
- **Reachability:** Any VirtIO driver caller of `SYS_VIRTIO_DMA_MAP` with a `vaddr` pointing to read-only or executable-only pages, requesting write DMA permission.
- **Fix-Direction:** Use `inspect_page` (or extend `translate` with a flags parameter) to require `PageFlags::USER` at every level and `PageFlags::WRITABLE` when `perms.write` is requested. Validate `vaddr` against `USER_CANONICAL_TOP` before the walk.

### Finding AUD-043
- **ID:** AUD-043
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R7 (concurrency: stale per-CPU state)
- **AXIS:** E (concurrency)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/syscall/mod.rs` — `SYS_IOPORT_ENABLE` (all trees); `kernel/src/sched/scheduler.rs:1568-1569/1600-1601` (context switch IOPM rebuild)
- **Evidence:**
```rust
// kernel/src/syscall/mod.rs (SYS_IOPORT_ENABLE, all trees)
if current_idx == Some(target_idx) {
    for port in start..=end {
        crate::arch::x86_64::tss::enable_io_port(port);
    }
}
// For remote target: only updates tcb.allowed_io_ranges, no TSS update

// kernel/src/sched/scheduler.rs:1600-1606 (hardening-B, context switch)
crate::arch::x86_64::tss::reset_io_ports();
for &(start, end) in &entry.tcb.allowed_io_ranges {
    if start <= end && end > 0 {
        for port in start..=end {
            crate::arch::x86_64::tss::enable_io_port(port);
        }
    }
}
```
- **Mechanism:** `SYS_IOPORT_ENABLE` only calls `tss::enable_io_port` when the target is the current thread. For a remote target, it updates `tcb.allowed_io_ranges` but does not update the running CPU's TSS bitmap. The per-CPU IOPM is rebuilt from `allowed_io_ranges` only during context switches. After an `IoPort` capability is revoked (or a new one enabled for a thread on another core), the thread can continue using the old I/O bitmap until it is preempted and rescheduled. For revocation, this means a thread can `in`/`out` on ports it no longer holds.
- **Reachability:** SMP execution: thread A on CPU 0 revokes an IoPort cap from thread B on CPU 1. Thread B can still access the revoked ports until its next context switch.
- **Fix-Direction:** Add an IPI or TSS-shootdown path for IoPort changes. At minimum, set a per-CPU pending-IOPM flag and force a reschedule on the target core before the syscall returns.

### Finding AUD-044
- **ID:** AUD-044
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe without locally-provable invariant)
- **AXIS:** A (unsafe)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/acpi/mod.rs:215-218` (`phys_slice`), `kernel/src/acpi/rsdp.rs:27,42,62-64,77` (callers), `kernel/src/acpi/sdt.rs:80,86,99-101` (`table_bytes` + `read_descriptor`)
- **Evidence:**
```rust
// kernel/src/acpi/mod.rs:215-218
pub(crate) unsafe fn phys_slice<'a>(phys: u64, len: usize) -> Result<&'a [u8], AcpiError> {
    let virt = phys_to_virt(phys)?;
    Ok(unsafe { core::slice::from_raw_parts(virt as *const u8, len) })
}

// kernel/src/acpi/sdt.rs:99-101 (safe function wrapping unsafe)
pub fn table_bytes(desc: &SdtDescriptor) -> Result<&'static [u8], AcpiError> {
    unsafe { phys_slice(desc.phys, desc.length as usize) }
}
```
- **Mechanism:** `phys_slice` creates a `&[u8]` from a firmware-supplied physical address via `from_raw_parts`. The `phys_to_virt` helper adds `DIRECT_MAP_OFFSET`, but neither function verifies that `phys..phys+len` lies within the direct-mapped physical memory region. A malicious or buggy bootloader can supply an `rsdp_address` or ACPI table pointer outside the direct map, causing `from_raw_parts` to create an invalid reference — immediate UB or a boot-time #PF. The `table_bytes` function in `sdt.rs` wraps this in a safe API, propagating the unvalidated slice to all downstream ACPI parsers (DMAR, IVRS, MCFG, FADT, HPET, MADT). No `// SAFETY:` comments are present.
- **Reachability:** Boot-only. `acpi::probe()` is called once from `main.rs` during early boot with `BootInfo` from the bootloader. No guest syscall path re-parses ACPI tables. The trust boundary is the bootloader/firmware, not Ring 3.
- **Severity-Proposal:** BAIXO — boot-only, firmware trust boundary, not guest-reachable. The invariant "firmware-supplied addresses are valid and direct-mapped" is real but unenforced and undocumented, violating R1.
- **Confidence:** High — `phys_slice` and all callers verified verbatim; no direct-map membership check exists.
- **Fix-Direction:** Add a `phys_in_direct_map(phys, len)` check inside `phys_slice` that verifies `phys + len <= DIRECT_MAP_SIZE` (or equivalent). Add `// SAFETY:` comments documenting the "firmware-supplied address is within the direct map" invariant. Alternatively, validate all physical addresses against the boot memory map before calling `phys_slice`.

### Finding AUD-045
- **ID:** AUD-045
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R2 (API contract asymmetry), R8 (hardening/isolation)
- **AXIS:** G (guest trust), H (caps/permissions)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/iommu/mod.rs:336-343` (phase6/hardening-A), `:337-344` (hardening-B); `kernel/src/iommu/domain.rs:100-113`
- **Evidence:**
```rust
// kernel/src/iommu/mod.rs:336-343 (phase6/hardening-A)
match self
    .domain(domain)?
    .authorize_mapping(iova.0, len, permissions)
{
    Ok(_kind) => {}   // <- DmaBufferKind is bound and ignored
    Err(AuthorityRejection::NotBound) => return Err(IommuError::PermissionDenied),
    Err(AuthorityRejection::Rejected(_)) => return Err(IommuError::PermissionDenied),
}

// Then the caller-supplied hpa is written straight into the IOMMU page tables:
if has_intel {
    intel_vtd::map_domain_range(self, root, iova, hpa, len, perms)?;
} else if has_amd {
    amd_vi::map_domain_range(self, root, iova, hpa, len, perms)?;
}

// kernel/src/iommu/domain.rs:100-113
pub fn authorize_mapping(...) -> Result<DmaBufferKind, AuthorityRejection> {
    let authority = self.authority.as_ref().ok_or(AuthorityRejection::NotBound)?;
    authority.authorize(iova, len, permissions).map_err(AuthorityRejection::Rejected)
}
```
- **Mechanism:** `DmaDomainAuthority::authorize` returns `DmaBufferKind::Pinned` or `DmaBufferKind::Bounce` to indicate the approved backing. `map_iova` binds the result to `_kind` and discards it, then programs the caller-supplied `hpa` argument directly into the IOMMU second-level tables. The IOMMU subsystem never enforces that the HPA belongs to the authorized memory domain or that the backing kind matches the authority. A kernel caller of `map_domain_iova` (or the virtio DMA path after `vmm.translate`) can map any physical frame for an authorized IOVA. A `Bounce` authority can be silently ignored, breaking the intended DMA buffer model.
- **Reachability:** Runtime. `map_domain_iova` is called from `SYS_VIRTIO_DMA_MAP` (`syscall/mod.rs`) via the virtio handoff path. The HPA comes from `vmm.translate(vaddr)`, which is guest-influenced. The authority check passes for any authorized IOVA range, but the HPA is never validated against the domain's authorized memory.
- **Severity-Proposal:** ALTO — capability/trust-boundary bypass between broker authority and IOMMU; guest-reachable via SYS_VIRTIO_DMA_MAP.
- **Confidence:** High — verbatim evidence shows `_kind` discarded and `hpa` passed unmodified to backends.
- **Fix-Direction:** Use the `DmaBufferKind` returned by `authorize_mapping` to determine the HPA: for `Pinned`, validate `hpa` lies within the authorized pinned region; for `Bounce`, use the bounce buffer HPA instead of the caller-supplied HPA. Never program a caller-supplied HPA without validating it against the authority.

### Finding AUD-046
- **ID:** AUD-046
- **TREE(S):** phase6, hardening-A (FIXED in hardening-B)
- **RUBRIC:** R3 (unchecked integer arithmetic), R8 (trust-boundary breach)
- **AXIS:** B (arithmetic), G (guest trust), H (caps/permissions)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/iommu/mod.rs:316-320` (map_iova), `:388-399` (unmap_iova)
- **Evidence:**
```rust
// kernel/src/iommu/mod.rs:316-320 (map_iova, phase6/hardening-A)
if !is_page_aligned(iova.0) || !is_page_aligned(hpa.0) || len == 0 || !is_page_aligned(len) {
    return Err(IommuError::AddressOverflow);
}
let _end = hpa.0.checked_add(len).ok_or(IommuError::AddressOverflow)?;
// ^ no iova.0.checked_add(len)

// kernel/src/iommu/mod.rs:388-399 (unmap_iova, phase6/hardening-A)
if !is_page_aligned(iova.0) || len == 0 || !is_page_aligned(len) {
    return Err(IommuError::AddressOverflow);
}
// ^ no iova wrap check at all
match self.domain(domain)?.state { ... }
```
- **Mechanism:** `map_iova` checks `hpa + len` overflow but not `iova + len` overflow. `unmap_iova` checks neither. The `map_iova` path is saved because `authorize_mapping` internally checks `iova + len` overflow. However, `unmap_iova` only checks that *some* authority is bound, not that `(iova, len)` is authorized. A guest calling `unmap_domain_iova` with an `iova` close to `u64::MAX` and a `len` that wraps can cause `unmap_domain_range` to iterate through low IOVA addresses, clearing leaf PTEs outside the intended range. hardening-B delegates to `bounds::validate_unmap_range`, which rejects wrap.
- **Reachability:** Runtime. `unmap_domain_iova` is called from `SYS_VIRTIO_DMA_UNMAP` syscall path. Guest-supplied `iova` and `len` are used directly.
- **Severity-Proposal:** MEDIO — wrap can clear arbitrary low IOVA PTEs, but requires `iova` near `u64::MAX` and a domain with bound authority.
- **Confidence:** High — verbatim evidence shows no `iova` wrap check in `unmap_iova` for phase6/hardening-A; hardening-B adds `bounds::validate_unmap_range`.
- **Fix-Direction:** Add `iova.0.checked_add(len).ok_or(IommuError::AddressOverflow)?` to both `map_iova` and `unmap_iova`. hardening-B's `bounds::validate_unmap_range` is the correct fix; backport to phase6/hardening-A.

### Finding AUD-047
- **ID:** AUD-047
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** F (volatile/MMIO), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/iommu/amd_vi.rs:357-412` (phase6/hardening-A), `:365-420` (hardening-B)
- **Evidence:**
```rust
// kernel/src/iommu/amd_vi.rs:357-412 (phase6)
pub fn flush_domain(manager: &mut IommuManager) -> Result<(), IommuError> {
    for unit_index in 0..manager.units.len() {
        ...
        for _ in 0..AMD_POLL_LIMIT {
            let done = unsafe { core::ptr::read_volatile(store_virt) };
            if done == 0x5A5A_0000 {
                return Ok(());   // <- returns after the FIRST AMD unit
            }
            core::hint::spin_loop();
        }
        return Err(IommuError::HardwareTimeout); // <- also returns after first unit
    }
    Ok(())
}
```
- **Mechanism:** `IommuManager::flush_iotlb` calls both `intel_vtd::flush_domain` (which correctly loops over every Intel unit) and `amd_vi::flush_domain`. The AMD implementation returns `Ok(())` or `Err(HardwareTimeout)` after processing only the first AMD-Vi unit in the loop. On machines with more than one AMD-Vi IOMMU, the second and later units retain stale second-level/IOTLB entries. A DMA request from a device attached to a later unit can hit a mapping that was unmapped or reprogrammed, breaking device isolation. Reached from every runtime `map_domain_iova`/`unmap_domain_iova`/`flush_domain_iotlb` call.
- **Reachability:** Runtime. Every IOMMU map/unmap/flush operation calls `flush_iotlb` which calls `amd_vi::flush_domain`. Guest-reachable via SYS_VIRTIO_DMA_MAP/UNMAP.
- **Severity-Proposal:** ALTO — stale IOTLB entries break DMA isolation on multi-unit AMD-Vi systems; guest-reachable.
- **Confidence:** High — the `return Ok(())` and `return Err(...)` are inside the `for unit_index` loop, verbatim.
- **Fix-Direction:** Move the `return Ok(())` and `return Err(HardwareTimeout)` outside the `for unit_index` loop. Use a `break` or a flag variable to exit the inner poll loop, then continue to the next unit. Only return after all units have been flushed.

### Finding AUD-048
- **ID:** AUD-048
- **TREE(S):** phase6, hardening-A, hardening-B (Intel all trees; AMD phase6 only)
- **RUBRIC:** R4 (guest-reachable panic), R1 (semantic correctness)
- **AXIS:** D (panics), F (volatile/MMIO)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/iommu/intel_vtd.rs:541-553` (phase6), `:551-553` (hardening-A), `:563-565` (hardening-B); `kernel/src/iommu/amd_vi.rs:446-453` (phase6), `:453-454` (hardening-A), `:465-466` (hardening-B)
- **Evidence:**
```rust
// kernel/src/iommu/intel_vtd.rs:541-553 (phase6) — result discarded
impl VtdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
        ...
        VMM.lock()
            .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags);
        // ^ result discarded in phase6
        Ok(Self { base })
    }
}

// kernel/src/iommu/intel_vtd.rs:551-553 (hardening-A/B) — explicit panic
        VMM.lock()
            .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags)
            .expect("[VT-d] MMIO mapping: page table OOM during init");

// kernel/src/iommu/amd_vi.rs:446-453 (phase6) — result discarded
let mut vmm = VMM.lock();
for page in 0..4u64 {
    ...
    vmm.map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(phys), flags);
    // ^ result discarded in phase6
}

// kernel/src/iommu/amd_vi.rs:453-454 (hardening-A/B) — proper error propagation
vmm.map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(phys), flags)
    .map_err(|_| IommuError::OutOfMemory)?;
```
- **Mechanism:** `VtdRegs::map` is invoked on every Intel IOMMU operation (`flush_domain`, `map_domain_range`, `unmap_domain_range`, `program_device_context`, `read_fault_regs`). If `VMM::map_page_no_flush` returns `Err` (page-table OOM), hardening-A/B panic via `.expect(...)` and phase6 silently proceeds with an unmapped register window. The runtime wrappers `map_domain_iova`, `unmap_domain_iova`, `flush_domain_iotlb`, and `attach_and_program_device` all reach `VtdRegs::map` via `flush_domain`, making the panic/#PF guest-reachable on a path that should return `IommuError::OutOfMemory`. `AmdRegs::map` had the same silent-drop bug in phase6 and was repaired in A/B with `.map_err(|_| IommuError::OutOfMemory)?`.
- **Reachability:** Runtime. All Intel IOMMU operations call `VtdRegs::map`. Guest-reachable via SYS_VIRTIO_DMA_MAP/UNMAP and attach paths.
- **Severity-Proposal:** ALTO — guest-reachable kernel panic on VMM OOM (hardening-A/B) or #PF on unmapped MMIO (phase6).
- **Confidence:** High — verbatim evidence shows `.expect` in A/B and discarded result in phase6 for Intel; discarded in phase6 and `.map_err` in A/B for AMD.
- **Fix-Direction:** Replace `.expect(...)` with `.map_err(|_| IommuError::OutOfMemory)?` in `VtdRegs::map` for hardening-A/B (matching the AMD fix). For phase6, add the same error propagation to both `VtdRegs::map` and `AmdRegs::map`.

### Finding AUD-049
- **ID:** AUD-049
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** F (volatile/MMIO), H (caps/permissions)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/iommu/selftest.rs:73-97` (identical in all trees)
- **Evidence:**
```rust
// kernel/src/iommu/selftest.rs:73-97
fn run_roundtrip(manager: &mut IommuManager) -> Result<(), IommuError> {
    let hpa = PMM.lock().allocate(0).ok_or(IommuError::OutOfMemory)?; // <- one page
    ...
    manager.map_iova(
        domain,
        Iova(SELFTEST_IOVA_BASE),
        Hpa(hpa.as_u64()),
        SELFTEST_IOVA_LEN,    // <- 4 * PAGE_SIZE
        perms,
    )?;
```
- **Mechanism:** `SELFTEST_IOVA_PAGES` is 4 and `SELFTEST_IOVA_LEN = 4 * PAGE_SIZE`. `PMM.allocate(0)` returns one frame, but `map_iova` programs four consecutive leaf PTEs at `hpa`, `hpa + 4096`, `hpa + 8192`, and `hpa + 12288`. Only the first physical page is allocated. The test then reads back the leaf addresses and checks they equal `hpa + page * PAGE_SIZE`, confirming the bug rather than catching it. While the test domain is not attached to a device, the entries are live in a second-level page table and would translate DMA to unowned memory if the domain were ever attached or reused. `AUD-024` (domain/root/authority leak) remains live and is not re-filed here.
- **Reachability:** Boot-only. `run_selftest` is called from `mod.rs::program` → `run_selftest`, gated by `iommu-program` feature. No guest syscall path reaches the self-test.
- **Severity-Proposal:** MEDIO — boot-only, but live IOMMU PTEs reference unowned frames, violating memory-ownership invariants. Becomes ALTO if the self-test domain is ever attached to a device.
- **Confidence:** High — verbatim evidence shows 1-page allocation with 4-page map.
- **Fix-Direction:** Allocate `SELFTEST_IOVA_PAGES` pages (or a contiguous region of 4 pages) and map each IOVA page to its corresponding HPA. Alternatively, reduce `SELFTEST_IOVA_LEN` to `PAGE_SIZE` and map only one page.

### Finding AUD-050
- **ID:** AUD-050
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (guest trust / authorization bypass), R9 (caps/permissions)
- **AXIS:** G (guest trust), H (caps/permissions)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/platform/broker/authority.rs:263-266, 278-281, 384-386, 414-439`; `kernel/src/syscall/mod.rs:3417-3421`
- **Evidence:**
```rust
// kernel/src/platform/broker/authority.rs:263-266 (add_range rejects PROHIBITED)
if permissions == DmaPermissions::PROHIBITED {
    return Err(IntegrationError::PermissionDenied);
}

// kernel/src/platform/broker/authority.rs:278-281 (authorize does NOT reject PROHIBITED)
pub fn authorize(&self, iova: u64, len: u64, permissions: DmaPermissions)
    -> Result<DmaBufferKind, IntegrationError>
{
    if len == 0 { return Err(IntegrationError::EmptyDescriptor); }
    ...
    if allowed.permissions.contains(permissions) {
        return Ok(allowed.kind);
    }
}

// kernel/src/syscall/mod.rs:3417-3421
let perms = crate::platform::broker::DmaPermissions {
    read: (perms_raw & 1) != 0,
    write: (perms_raw & 2) != 0,
};
if entry.authority.authorize(vaddr, len, perms).is_err() { return u64::MAX; }
```
- **Mechanism:** `DmaPermissions::contains` returns `true` for `PROHIBITED` (all-zero) against any allowed range, because an empty permission set is a subset of any permission set. `add_range` explicitly rejects `PROHIBITED`, but `authorize` does not. A ring-3 driver can request a DMA map with `read=write=false` (perms_raw=0). `authorize` returns `Ok`, and the IOMMU programming code (`intel_vtd.rs:319-323`) always sets `SLPT_PRESENT` regardless of `perms.read`, producing a *readable* IOMMU mapping even though the policy gate was asked for no access. This is a capability/permissions bypass at the authority boundary.
- **Reachability:** Runtime. `SYS_VIRTIO_DMA_MAP` builds `DmaPermissions` directly from `frame.r10` (guest-controlled) and passes it to `authorize`. Guest-reachable.
- **Severity-Proposal:** ALTO — guest can obtain a readable DMA mapping with zero requested permissions; capability bypass.
- **Confidence:** High — `DmaPermissions::PROHIBITED` is all-zero; `contains` on bitflags returns true for empty vs. any; `authorize` lacks the `PROHIBITED` rejection that `add_range` has.
- **Fix-Direction:** Reject `permissions == DmaPermissions::PROHIBITED` in `DmaDomainAuthority::authorize` (mirror the `add_range` check). Consider making `DmaPermissions` fields non-`pub` and exposing a constructor that rejects `PROHIBITED`.

### Finding AUD-051
- **ID:** AUD-051
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R5 (ownership/state invariant)
- **AXIS:** C (capability correctness)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/platform/broker/broker.rs:60` (phase6/hardening-B), `:81` (allocation failure)
- **Evidence:**
```rust
// kernel/src/platform/broker/broker.rs:60
self.states[index] = DeviceLifecycle::Provisioned;   // state set BEFORE allocation

// kernel/src/platform/broker/broker.rs:81 (hardening-B)
let memory_domain = MemoryDomainId::allocate()
    .map_err(|_| BrokerError::MemoryDomainExhausted)?; // error return AFTER state set
```
- **Mechanism:** In hardening-B, if `MemoryDomainId::allocate()` returns `Err`, the function exits with `MemoryDomainExhausted` but `self.states[index]` is already `Provisioned`. The device can no longer be re-provisioned (`provision_device` will return `DeviceAlreadyProvisioned`) even though no session was ever returned. The same pattern exists in phase6, except it panics via `.unwrap()` instead of returning an error.
- **Reachability:** Boot-only. `provision_device` is called during broker initialization, not from guest syscalls.
- **Severity-Proposal:** MEDIO — state invariant violation; device becomes permanently stuck in `Provisioned` state with no session.
- **Confidence:** High — verbatim evidence shows state mutation before allocation.
- **Fix-Direction:** Move `self.states[index] = DeviceLifecycle::Provisioned` to after all allocations succeed, or roll the state back to `Unprovisioned` on the error path.

### Finding AUD-052
- **ID:** AUD-052
- **TREE(S):** phase6, hardening-A (FIXED in hardening-B)
- **RUBRIC:** R4 (panic), R11 (resource exhaustion)
- **AXIS:** D (panics)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/platform/broker/broker.rs:81` (phase6/hardening-A), `:214-244` (`bootstrap_devices`)
- **Evidence:**
```rust
// kernel/src/platform/broker/broker.rs:81 (phase6/hardening-A)
let memory_domain = MemoryDomainId::allocate().unwrap();

// phase6 bootstrap_devices has no explicit capacity guard:
for (i, device) in self.manifest.devices().enumerate() {
    ...
    results[i] = Some(active_session);
}
```
- **Mechanism:** If the global `MemoryDomainId` counter (an `AtomicU64`) reaches `u64::MAX`, `allocate()` returns `Err` and the `.unwrap()` panics. In phase6 `bootstrap_devices` also writes `results[i]` without an explicit `i < results.len()` guard. hardening-B added `MemoryDomainExhausted`/`DeviceCapacityExceeded` error variants and the capacity guard `if i >= results.len() { return Err(...); }` at line 217.
- **Reachability:** Boot-only. `bootstrap_devices` is called during broker initialization.
- **Severity-Proposal:** MEDIO — boot-time panic on resource exhaustion; not guest-reachable but causes kernel boot failure.
- **Confidence:** High — `.unwrap()` verbatim in phase6/hardening-A; hardening-B replaces with `map_err`.
- **Fix-Direction:** Replace `.unwrap()` with `.map_err(|_| BrokerError::MemoryDomainExhausted)?` (as hardening-B does). Add the `i < results.len()` guard to `bootstrap_devices`.

### Finding AUD-053
- **ID:** AUD-053
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R4 (panic), R5 (linear ownership)
- **AXIS:** C (capability correctness), D (panics)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/platform/broker/session.rs:23-43`
- **Evidence:**
```rust
// kernel/src/platform/broker/session.rs:23-43
#[derive(Debug)]
pub(super) struct DropBomb { armed: bool }

impl Drop for DropBomb {
    fn drop(&mut self) {
        if self.armed {
            panic!("DriverSession dropped without being revoked by the broker (lifecycle leak)");
        }
    }
}
```
- **Mechanism:** `Drop` is not a linear type; `core::mem::forget(session)` can suppress the bomb and leak a live session without revocation. The `broker.rs` comment even references this limitation. Any accidental drop of a live session also panics the kernel. This is a robustness/lifecycle enforcement issue rather than a guest-reachable bug, but it weakens the typestate guarantee.
- **Reachability:** Not directly guest-reachable. `DriverSession` is internal to the broker. The panic on accidental drop is a kernel reliability issue.
- **Severity-Proposal:** BAIXO — not guest-reachable; robustness/lifecycle enforcement weakness.
- **Confidence:** High — `Drop` impl with `panic!` is verbatim; `mem::forget` is a well-known Rust limitation.
- **Fix-Direction:** Replace the panic-based enforcement with an explicit revocation audit or a sealed RAII wrapper that cannot be forgotten (e.g. expose only `ManuallyDrop`-free consuming APIs). At minimum, document the `mem::forget` limitation.

### Finding AUD-054
- **ID:** AUD-054
- **TREE(S):** hardening-A only (NOT present in phase6; phase6 has the gate)
- **RUBRIC:** R8 (capability bypass / authorization flaw), R1 (semantic invariant regression)
- **AXIS:** C (capability correctness), G (guest trust)
- **SEVERITY-PROPOSAL:** BAIXO (current skeleton) / MEDIO-ALTO (if used as S3 base without fix)
- **CONFIDENCE:** High (that the gate is missing), Medium (current exploitability)
- **FLAGS:** regression
- **Location:** `veridian-hardening-A-wt/kernel/src/component/consumer.rs:176-205` (hardening-A); compare `kernel/src/component/consumer.rs:269-274` (phase6)
- **Evidence:**
```rust
// kernel/src/component/consumer.rs:269-274 (phase6) — F-16 gate present
// Step 7: F-16 hard gate — validate declared grant rights are a subset
// of the parent's rights (fail-closed at declaration).
validate_declared_grants(&parsed, RIGHTS_ALL)?;

// veridian-hardening-A-wt/kernel/src/component/consumer.rs:176-205 (hardening-A) — gate ABSENT
    // Step 6: Run semantic validation (V2/V3 only; V1 has no separate validator).
    match &parsed {
        ...
        crate::component::types::ParsedSourceManifest::V3(v3) => {
            crate::component::validate::validate_manifest_v3(v3)
                .map_err(map_v3_rejection)?;
        }
    }

    // Step 7: Build the BootSet (skeleton — no actual spawning yet).
    ...
    Ok(BootSet::new())
```
- **Mechanism:** Phase6 `consumer.rs` adds Step 7 (`validate_declared_grants`) and Step 8 after semantic validation, enforcing the F-16 declared-grant rights-subset gate at declaration time. The hardening-A worktree's `consume()` jumps from Step 6 (semantic validation) directly to building/returning an empty `BootSet`. The `validate_declared_grants` helper, the `capability_request_to_rights` mapping, and the `RIGHTS_*` constants are all absent in hardening-A. `validate_manifest_v3` checks local syntactic/semantic invariants of capability requests but does not verify that the requested rights are a subset of the parent capability's rights. Without `validate_declared_grants`, a V3 manifest could declare rights exceeding what the parent/spawner holds. Hardening-A also omits `validate_component_count`.
- **Reachability:** Boot-time. `consume()` is called during manifest parsing at boot. Not guest-reachable at runtime. The skeleton does not build a real `BootSpec`, so current exploitability is low.
- **Severity-Proposal:** BAIXO now (skeleton, no spawn path); becomes MEDIO/ALTO if hardening-A is used as the S3 baseline without restoring the gate.
- **Confidence:** High that the gate is missing (verbatim evidence); Medium for current exploitability (skeleton).
- **Fix-Direction:** Do not use hardening-A `consumer.rs` as the S3 base without first restoring the F-16 gate (`validate_declared_grants`) and `validate_component_count`. When S3 spawn wiring lands, replace the `RIGHTS_ALL` root placeholder with the actual parent capability rights.

### Finding AUD-055
- **ID:** AUD-055
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R4 (panic/UAF), R8 (hardening/isolation)
- **AXIS:** A (unsafe), E (concurrency), G (guest trust)
- **SEVERITY-PROPOSAL:** CRÍTICO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:2733-2741` (hardening-B; analogous in phase6/hardening-A)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:2733-2741 (hardening-B)
let old_ctx = {
    let mut lock = THREADS[old_idx].lock();
    &mut lock.as_mut().unwrap().switch_ctx as *mut crate::arch::Context as usize
} as *mut crate::arch::Context;
let new_ctx = {
    let lock = THREADS[new_idx].lock();
    &lock.as_ref().unwrap().switch_ctx as *const crate::arch::Context as usize
} as *const crate::arch::Context;
...
unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };
```
- **Mechanism:** The `MutexGuard` is dropped at the end of each `let` block. `execute_switch` then performs `wrmsr`, CR3 change, timer rearm, and finally `switch_to` — all using raw pointers into `THREADS` slots that are no longer locked. Meanwhile another CPU can call `delete_thread` on `old_idx` because `reschedule_current_inner` sets `state = ThreadState::Ready` and pushes `cur_idx` onto the ready queue **before** `do_switch_inner`/`execute_switch`. `delete_thread` checks `state`, not `active_on_cpu`; a `Ready` or `Blocked*` thread is deletable even though it is still executing on its CPU. The result is a use-after-free into the `switch_ctx` of a thread whose slot has been dropped and reused, potentially corrupting a new thread's context or leaking register state.
- **Reachability:** Runtime. Context switch happens on every scheduler tick and every blocking syscall. Guest-reachable via any syscall that triggers a schedule (SYS_SEND, SYS_RECV, SYS_YIELD, etc.).
- **Severity-Proposal:** CRÍTICO — UAF on context switch; guest-reachable; corrupts thread context or leaks register state.
- **Confidence:** High — verbatim evidence shows locks dropped before `switch_to`; `reschedule_current_inner` sets `Ready` before switch; `delete_thread` checks state not `active_on_cpu`.
- **Fix-Direction:** Do not release the `THREADS` lock until the architectural switch is complete, or introduce a per-CPU switch-in-progress flag that `delete_thread`/`unblock_thread`/`set_affinity` consult. At minimum, `delete_thread` must refuse to delete any thread whose `active_on_cpu.is_some()`.

### Finding AUD-056
- **ID:** AUD-056
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R4 (panic/UAF)
- **AXIS:** A (unsafe), E (concurrency)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:2667-2686` (hardening-B; analogous in phase6/hardening-A)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:2667-2686 (hardening-B)
pub static mut LAST_SWITCHED_OUT: [Option<usize>; CORE_QUEUE_COUNT] = [None; CORE_QUEUE_COUNT];

pub extern "C" fn clear_last_switched_out() {
    let cpu = crate::mm::tlb::current_cpu_index();
    let current_idx = current_thread_idx();
    unsafe {
        if let Some(idx) = LAST_SWITCHED_OUT[cpu] {
            ...
            let mut old_thread = THREADS[idx].lock();
            if let Some(ref mut entry) = *old_thread {
                entry.tcb.active_on_cpu = None;
            }
        }
    }
}
```
- **Mechanism:** `LAST_SWITCHED_OUT` is a `static mut` accessed via `unsafe`. More importantly, `idx` may have been freed and reused by `delete_thread` before `clear_last_switched_out` runs, so `active_on_cpu` is cleared on the wrong TCB. The `static mut` itself is a data race if multiple cores access the same index simultaneously (though each core accesses its own index).
- **Reachability:** Runtime. `clear_last_switched_out` is called after every context switch. Guest-reachable indirectly.
- **Severity-Proposal:** ALTO — `static mut` data race + UAF on freed slot; can clear `active_on_cpu` on wrong TCB.
- **Confidence:** Medium — the UAF depends on timing between `delete_thread` and `clear_last_switched_out`.
- **Fix-Direction:** Replace `static mut` with a per-CPU atomic `usize` sentinel or a cell protected by the scheduler lock. Ensure `delete_thread` cannot free a slot until `clear_last_switched_out` has run for that CPU.

### Finding AUD-057
- **ID:** AUD-057
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R4 (panic), R9 (caps/permissions)
- **AXIS:** D (panics), C (capability correctness)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:1787, 1919, 1954, 2014, 2253, 2286, 2326, 2466, 70, 78` (hardening-B; analogous in all trees)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:1787 (hardening-B)
pub fn unblock_thread(thread_idx: usize) { ... THREADS[thread_idx].lock() ... }
// :1919 set_thread_priority, :1954 suspend_thread, :2014 resume_thread,
// :2253 configure_user_thread, :2286 start_thread, :2326 fault_reply_thread,
// :2466 delete_thread, :70 get_kernel_stack_top, :78 get_kernel_stack_ptr
```
- **Mechanism:** Many public helpers index `THREADS[thread_idx]` without bounds checks. An out-of-bounds `thread_idx` (from a corrupted queue, a stale notification index, or a malicious capability wrapper) causes a Rust panic (index out of bounds). `set_affinity` is the only helper that bounds-checks. This is especially dangerous because `notification.rs` returns bare `usize` indices that can be stale (see IPC-N1).
- **Reachability:** Runtime. These helpers are called from syscall paths (SYS_SET_PRIORITY, SYS_SUSPEND, SYS_RESUME, etc.). Guest-reachable if a stale/corrupted thread index reaches them.
- **Severity-Proposal:** ALTO — guest-reachable panic via stale thread index; kernel DoS.
- **Confidence:** High — verbatim evidence shows direct indexing without bounds checks in 10+ public functions.
- **Fix-Direction:** Add `if thread_idx >= MAX_THREADS { return Err("invalid thread index"); }` at the start of every public `pub fn`, or change these helpers to use `THREADS.get(idx)`.

### Finding AUD-058
- **ID:** AUD-058
- **TREE(S):** hardening-B only (NEW)
- **RUBRIC:** R1 (semantic correctness), R4 (panic)
- **AXIS:** D (panics), E (concurrency), H (hardware)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** regression
- **Location:** `kernel/src/sched/scheduler.rs:2757-2761` (hardening-B only)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:2757-2761 (hardening-B)
if cpu >= 4 {
    // Defensive: without r02b-i1-logical-topology, cpu may be a raw APIC ID > 3.
    return;
}
```
- **Mechanism:** This early return is placed **after** `old_idx` is unwrapped and `old_ctx`/`new_ctx` are computed, and **after** `set_rsp0`/`set_kernel_stack`. It then returns without `wrmsr`, `LAST_SWITCHED_OUT`, `schedule_next_timer`, or `switch_to`. The scheduler has already updated `q.current` in `do_switch_inner`, so the CPU continues executing the old thread while the queues believe a new thread is current. This is a logic bug — the scheduler state diverges from actual CPU execution.
- **Reachability:** Runtime. Triggered when `current_cpu_index()` returns >= 4 (raw APIC ID on machines with > 4 cores or non-contiguous APIC IDs).
- **Severity-Proposal:** ALTO — scheduler/CPU state divergence; silent skip of context switch.
- **Confidence:** High — verbatim early return after state mutation.
- **Fix-Direction:** Map APIC IDs to logical IDs before entering the scheduler. Do not silently return from `execute_switch`. If the invariant is truly broken, `panic!` instead of silently returning.

### Finding AUD-059
- **ID:** AUD-059
- **TREE(S):** hardening-B only (NEW)
- **RUBRIC:** R5 (ownership/state invariant), R8 (hardening/isolation)
- **AXIS:** C (capability correctness), E (concurrency)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** regression
- **Location:** `kernel/src/sched/scheduler.rs:2466-2474` (hardening-B only)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:2466-2474 (hardening-B)
{
    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
    entry.tcb.dying = true;
}
...
match entry.tcb.state {
    ThreadState::Running => return Err("cannot delete running thread"),
    ...
}
```
- **Mechanism:** `delete_thread` sets `dying = true` **before** checking the thread state. If the thread is `Running`, the function returns `Err` but leaves `dying = true`. The thread continues executing but will be refused by `endpoint.rs` `push_send`/`push_recv` (which check `dying` in hardening-B). Meanwhile `push_ready_back_inner`/`unblock_thread` do not check `dying`, so the thread can be left in an inconsistent ready queue state — alive and running but unable to participate in IPC.
- **Reachability:** Runtime. `delete_thread` is called from `SYS_DELETE_THREAD` syscall. Guest-reachable if a malicious capability allows deleting a running thread.
- **Severity-Proposal:** ALTO — permanent `dying` flag leak on a live thread; breaks IPC for that thread.
- **Confidence:** High — verbatim evidence shows `dying = true` before state check.
- **Fix-Direction:** Move the `dying = true` assignment after the state check, or clear `dying` on the `Running` error path. Also check `dying` in `push_ready_back_inner` and `unblock_thread`.

### Finding AUD-060
- **ID:** AUD-060
- **TREE(S):** hardening-B only (NEW)
- **RUBRIC:** R11 (resource exhaustion), R1 (semantic correctness)
- **AXIS:** D (resource/lifecycle)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** regression
- **Location:** `kernel/src/sched/tcb.rs:320-324, 341-342` (hardening-B only)
- **Evidence:**
```rust
// kernel/src/sched/tcb.rs:320-324 (hardening-B)
pub fn reserved_placeholder() -> Self {
    let mut tcb = Self::new_internal("reserved", Some(None));
    tcb.tid = Self::PLACEHOLDER_TID;
    tcb
}
// kernel/src/sched/tcb.rs:341-342 (hardening-B)
fn new_internal(name: &str, cache_color: Option<Option<usize>>) -> Self {
    let tid = NEXT_TID.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    ...
}
```
- **Mechanism:** `new_internal` increments `NEXT_TID` and then `reserved_placeholder` overwrites the fetched value with `0` (`PLACEHOLDER_TID`), consuming a TID per placeholder. Every `alloc_slot` call in hardening-B creates a placeholder, wasting one TID. Over time, with repeated thread create/delete cycles, `NEXT_TID` advances faster than necessary, eventually reaching `u64::MAX` (though practically unreachable).
- **Reachability:** Runtime. `alloc_slot` is called on every thread creation.
- **Severity-Proposal:** MEDIO — TID waste; not directly exploitable but a correctness/resource issue.
- **Confidence:** High — verbatim evidence shows `fetch_add` then overwrite.
- **Fix-Direction:** Build the placeholder without calling `new_internal`, or make `new_internal` accept an explicit `tid` override that skips the `fetch_add`.

### Finding AUD-061
- **ID:** AUD-061
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (hardening/isolation), R9 (caps/permissions)
- **AXIS:** A (unsafe), C (capability correctness), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:2369-2404, 2253-2283` (hardening-B; analogous in all trees)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:2369-2404 (hardening-B)
entry.switch_ctx = crate::arch::Context::new_user_thread_with_state(
    entry.tcb.kernel_stack_top,
    entry_point,
    user_stack_top,
    user_rflags,
    user_rax,
    0, 0,
);
entry.tcb.context = super::tcb::CpuContext::new_user(entry_point, user_stack_top);
```
- **Mechanism:** `entry_point`, `user_stack_top`, `patch.rip`, `patch.rsp`, and `rflags`/`rax` are copied into the user context without checking they are user-canonical / non-kernel. `configure_user_thread` has the same issue. A non-canonical `rip` or `rsp` will cause a #GP when the thread switches to user mode. A kernel-range `rip` could potentially bypass user/kernel isolation if the architecture doesn't enforce it in iret.
- **Reachability:** Runtime. `create_user_thread` is boot-loader only, but `fault_reply_thread` and `configure_user_thread` may be reachable from fault handler paths with guest-influenced register values.
- **Severity-Proposal:** ALTO — potential kernel/user isolation bypass via non-canonical or kernel-range rip/rsp.
- **Confidence:** Medium — depends on whether guest-controlled values can actually reach `fault_reply_thread`/`configure_user_thread` (capability validation in syscall/mod.rs was only spot-checked).
- **Fix-Direction:** Validate `rip`/`rsp` against the user canonical window (lower half, canonical address) and sanitize `rflags` (clear IOPL, VM, etc.) before updating `switch_ctx`/`context`.

### Finding AUD-062
- **ID:** AUD-062
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R4 (panic)
- **AXIS:** D (panics)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:1289` (hardening-B; analogous in all trees)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs:1289 (hardening-B)
let idx = alloc_slot().expect("[SCHED] No free thread slots!");
```
- **Mechanism:** `create_user_thread` panics if `alloc_slot()` returns `None` (all thread slots exhausted). `create_user_thread` is boot-loader only, so not directly guest-reachable. However, `alloc_slot` is `pub` in hardening-B, and `sched/mod.rs::test_slot_reservation_sequential` can permanently consume slots (see AUD-066).
- **Reachability:** Boot-only. `create_user_thread` is called during boot, not from guest syscalls.
- **Severity-Proposal:** BAIXO — boot-only panic; not guest-reachable.
- **Confidence:** High — `.expect` verbatim.
- **Fix-Direction:** Return `Result` to the loader instead of panicking. Make the self-test free its reservations.

### Finding AUD-063
- **ID:** AUD-063
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R8 (hardening/isolation), R11 (resource exhaustion)
- **AXIS:** H (hardware/caps), G (guest trust)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** Low
- **FLAGS:** none
- **Location:** `kernel/src/sched/scheduler.rs:~1549-1574` (hardening-B; analogous in all trees)
- **Evidence:**
```rust
// kernel/src/sched/scheduler.rs ~1549-1574 (hardening-B)
for &(start, end) in &entry.tcb.allowed_io_ranges {
    if start <= end && end > 0 {
        for port in start..=end { ... enable_io_port(port); }
    }
}
```
- **Mechanism:** If `allowed_io_ranges` ever becomes attacker-controlled (4 entries of `(u16,u16)`), a `(0, 65535)` range causes 65k iterations while scheduler locks may be held and interrupts disabled. Currently `allowed_io_ranges` is set from IoPort capabilities, not directly guest-controlled, so this is a defense-in-depth concern.
- **Reachability:** Runtime. I/O port bitmap update happens during context switch. Not directly guest-controlled (set from capability-derived values).
- **Severity-Proposal:** BAIXO — not directly guest-controlled; defense-in-depth concern.
- **Confidence:** Low — depends on whether `allowed_io_ranges` can become attacker-controlled in future.
- **Fix-Direction:** Limit total ports, validate range overlaps, and program the I/O bitmap in bulk rather than one port at a time.

### Finding AUD-064
- **ID:** AUD-064
- **TREE(S):** hardening-B only (NEW/residual)
- **RUBRIC:** R8 (hardening/isolation), R5 (ownership/state invariant)
- **AXIS:** E (concurrency), G (guest trust)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** Medium
- **FLAGS:** residual
- **Location:** `kernel/src/ipc/endpoint.rs:451-467` (hardening-B only)
- **Evidence:**
```rust
// kernel/src/ipc/endpoint.rs:451-467 (hardening-B)
pub fn receive(&mut self, receiver_idx: usize) -> ReceiveResult {
    if let Some(sender) = self.pop_send() {
        if let Some(ref entry) = *THREADS[sender.idx].lock() {
            msg = entry.tcb.ipc_message.clone();
            badge = entry.tcb.ipc_badge;
        }
        ...
    }
}
```
- **Mechanism:** The message is copied while the slot is locked, but the result is only safe if `SYS_RECV` later re-validates `sender.generation`. If a caller forgets the check or if the validation and write are split across two `with_tcb_mut` calls, the wrong message can propagate. The `PoppedPeer` pattern is correct in principle, but `receive()` dereferences the sender slot before the caller has validated the generation, creating a window where the slot could be reused.
- **Reachability:** Runtime. `receive()` is called from `SYS_RECV` syscall. Guest-reachable.
- **Severity-Proposal:** MEDIO — residual race window after generation fix; requires caller to complete validation.
- **Confidence:** Medium — depends on whether `SYS_RECV` properly re-validates generation after `receive()` returns.
- **Fix-Direction:** Make the endpoint return only the `PoppedPeer`; let the caller lock `THREADS`, verify `generation`, and copy the message in a single locked section.

### Finding AUD-065
- **ID:** AUD-065
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** A (unsafe), H (hardware)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/mod.rs:46-51` (all trees)
- **Evidence:**
```rust
// kernel/src/sched/mod.rs:46-51 (all trees)
unsafe {
    core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
}
let vspace = PhysAddr::new(cr3 & 0x000F_FFFF_FFFF_F000);
```
- **Mechanism:** `test_tcb_creation` executes privileged inline assembly (`mov cr3`) and uses the result without validating `vspace` alignment beyond the mask. The `unsafe` block reads `cr3` directly. This is a self-test function, not production code, but it runs outside `#[cfg(test)]` in all trees.
- **Reachability:** Boot-only. Self-test function called during scheduler initialization.
- **Severity-Proposal:** BAIXO — boot-only self-test; not guest-reachable.
- **Confidence:** High — `unsafe` inline asm verbatim outside `#[cfg(test)]`.
- **Fix-Direction:** Gate the self-test to `#[cfg(test)]` builds. Validate `vspace` alignment before passing to `configure_kernel`.

### Finding AUD-066
- **ID:** AUD-066
- **TREE(S):** hardening-B only (NEW)
- **RUBRIC:** R11 (resource exhaustion), R5 (ownership/state invariant)
- **AXIS:** D (resource/lifecycle)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** regression
- **Location:** `kernel/src/sched/mod.rs:84-106` (hardening-B only)
- **Evidence:**
```rust
// kernel/src/sched/mod.rs:84-106 (hardening-B)
fn test_slot_reservation_sequential() {
    const CLAIMS: usize = 8;
    for i in 0..CLAIMS {
        let slot = scheduler::alloc_slot().expect("...");
        ...
    }
}
```
- **Mechanism:** The test calls `alloc_slot()` 8 times and never releases the slots. `alloc_slot` is `pub` in hardening-B, and this test permanently consumes 8 `THREADS` slots. With `MAX_THREADS` being a fixed-size array, this reduces the available thread slots by 8 for the entire kernel lifetime.
- **Reachability:** Boot-only. Self-test function called during scheduler initialization.
- **Severity-Proposal:** MEDIO — permanent resource leak of 8 thread slots; reduces system capacity.
- **Confidence:** High — verbatim evidence shows 8 `alloc_slot` calls with no corresponding free.
- **Fix-Direction:** Free the test reservations after the assertion, or use a separate test-only allocator. Keep `alloc_slot` `pub(crate)` rather than `pub`.

### Finding AUD-067
- **ID:** AUD-067
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R9 (caps/permissions), R5 (ownership/state invariant)
- **AXIS:** C (capability correctness)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** Low
- **FLAGS:** none
- **Location:** `kernel/src/sched/tcb.rs` (all trees) — `Tcb` struct fields
- **Evidence:**
```rust
// kernel/src/sched/tcb.rs (all trees) — Tcb struct has mostly pub fields:
pub context: CpuContext,
pub state: ThreadState,
pub priority: u8,
pub vspace_root: PhysAddr,
pub allowed_io_ranges: [(u16, u16); 4],
// ... etc
```
- **Mechanism:** `Tcb` fields are mostly `pub`, allowing any code in the kernel to mutate thread state, priority, vspace root, and I/O port ranges without going through setter methods that enforce invariants. This weakens defense-in-depth: a bug in one subsystem can corrupt another's TCB state without a capability check.
- **Reachability:** Not directly guest-reachable. Internal kernel API design issue.
- **Severity-Proposal:** BAIXO — defense-in-depth concern; not directly exploitable.
- **Confidence:** Low — structural/design issue, not a concrete defect.
- **Fix-Direction:** Encapsulate TCB mutation behind setters that re-validate capability rights and state invariants. Make fields `pub(crate)` or private with accessor methods.

### Finding AUD-068
- **ID:** AUD-068
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe without locally-provable invariant)
- **AXIS:** A (unsafe)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** duplicate-of-AUD-028 (same root cause, different file)
- **Location:** `kernel/src/main.rs:42, 756-760`
- **Evidence:**
```rust
// kernel/src/main.rs:42
pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

// kernel/src/main.rs:756-760
unsafe {
    let virt_addr =
        boot_info as *const BootInfo as usize + mm::address::DIRECT_MAP_OFFSET as usize;
    BOOT_INFO = Some(&*(virt_addr as *const BootInfo));
}
```
- **Mechanism:** `BOOT_INFO` is a `pub static mut`, so every module can write it at any time. The read sites (`cap/space.rs:578`, `:1325`, and others) copy the `Option<&'static BootInfo>` out with `unsafe` but no SAFETY comment proving "written exactly once, before SMP/scheduler, and never again." A future post-boot write or an SMP race would be UB on a `static mut`. This is the same root cause already recorded as AUD-028, observed from the `main.rs` declaration side.
- **Reachability:** Structural; not directly guest-reachable, but any future module write or concurrent read triggers UB.
- **Severity-Proposal:** MEDIO — `pub static mut` with no write-once enforcement; SMP race is UB.
- **Confidence:** High — verbatim evidence shows `pub static mut` with `unsafe` write and no SAFETY comment.
- **Fix-Direction:** Replace `pub static mut` with `spin::Once<&'static BootInfo>` (or `AtomicPtr` with `Acquire`/`Release`). If the `static mut` is kept, make it `pub(crate)`, document the invariant at the declaration and every read, and gate reads with the scheduler/CPU counter.

### Finding AUD-069
- **ID:** AUD-069
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe without locally-provable invariant), R8 (trust-boundary)
- **AXIS:** A (unsafe), F (volatile/MMIO)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/main.rs:781-794`; `kernel/src/framebuffer.rs:117-149`
- **Evidence:**
```rust
// kernel/src/main.rs:781-794
if let Some(fb_info) = boot_info.framebuffer {
    ...
    unsafe {
        let console = framebuffer::FramebufferConsole::new(fb_info);
        *framebuffer::CONSOLE.lock() = Some(console);
    }
}

// kernel/src/framebuffer.rs:117-135
pub unsafe fn new(info: FramebufferInfo) -> Self {
    let max_col = info.width as usize / font::GLYPH_WIDTH;
    let max_row = info.height as usize / font::GLYPH_HEIGHT;
    let mut console = Self {
        fb_ptr: info.address as *mut u32,
        info,
        ...
    };
    console.clear();
    console
}

// kernel/src/framebuffer.rs:138-149
pub fn clear(&mut self) {
    let bg_pixel = self.bg.to_pixel(self.info.pixel_format);
    let stride = self.info.stride as usize;
    let height = self.info.height as usize;
    for y in 0..height {
        for x in 0..self.info.width as usize {
            unsafe {
                let offset = y * stride + x;
                self.fb_ptr.add(offset).write_volatile(bg_pixel);
            }
        }
    }
}
```
- **Mechanism:** `fb_info` comes from the bootloader. The code does not verify `address`, `size`, `width`, `height`, `stride`, or `bytes_per_pixel` against the memory map before creating a raw pointer and enabling `kprintln` to write through it. A malformed framebuffer descriptor can point `fb_ptr` at arbitrary physical memory (kernel code, page tables, MMIO). `FramebufferConsole::new`'s `// SAFETY` comment only says "must be valid," which is exactly the unproven invariant (R1). Additionally, `info.size` is never used; `clear`, `draw_glyph`, and `scroll_up` compute `y * stride + x` and write through `fb_ptr.add(...)` with no check against the mapped framebuffer size. `info.stride` is documented as bytes/scanline but the code treats it as a `u32` element count (pixel stride for 4-byte pixels). A zero `height` makes `scroll_up` execute `0 - 16` and panic (or wrap in release).
- **Reachability:** Boot-only. Triggered by any `kprint` after the console is initialized with a malformed descriptor. Trust boundary is bootloader/firmware.
- **Severity-Proposal:** MEDIO — boot-only, but can write to arbitrary physical memory via malformed framebuffer descriptor; stride interpretation mismatch can cause out-of-bounds writes.
- **Confidence:** High — verbatim evidence shows no validation of framebuffer info; stride documented as bytes but used as pixel count.
- **Fix-Direction:** Validate `fb_info` in `main.rs` before calling `new`: verify `address` corresponds to a `MemoryRegionKind::Framebuffer` region, `size >= height * stride * bytes_per_pixel`, `bytes_per_pixel == 4`, `address` is page-aligned. Compute offsets in bytes, then divide by 4 for the `u32` pointer. Assert `info.size >= height * stride` and guard every `fb_ptr.add` against that bound. Handle zero `width`/`height` by disabling the console.

### Finding AUD-070
- **ID:** AUD-070
- **TREE(S):** phase6 (wrap); hardening-A, hardening-B (partial — panic on overflow, no range validation)
- **RUBRIC:** R1 (unsafe without locally-provable invariant), R3 (unchecked arithmetic)
- **AXIS:** A (unsafe), B (arithmetic)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/main.rs:999-1005`
- **Evidence:**
```rust
// phase6 — kernel/src/main.rs:999-1000
let direct_ptr = (initrd_start + mm::address::DIRECT_MAP_OFFSET) as *mut u8;
let initrd_data = unsafe { core::slice::from_raw_parts(direct_ptr, initrd_size as usize) };

// hardening-A/B — kernel/src/main.rs:999-1005
let direct_ptr = match (initrd_start as u64).checked_add(mm::address::DIRECT_MAP_OFFSET) {
    Some(vaddr) => vaddr as *mut u8,
    None => {
        panic!("[KERN] initrd physical address overflow with direct map offset");
    }
};
let initrd_data = unsafe { core::slice::from_raw_parts(direct_ptr, initrd_size as usize) };
```
- **Mechanism:** `initrd_start` and `initrd_size` are taken from `boot_info` without checking that the range is inside usable/reserved physical memory. `initrd_size as usize` can be arbitrarily large. In phase6 the pointer addition can wrap; in hardening-A/B it panics on overflow. Neither tree validates the range, so `spawn_user_process` may read unmapped memory, corrupt kernel state, or exhaust memory copying a huge slice.
- **Reachability:** Boot-only. Trust boundary is bootloader/firmware.
- **Severity-Proposal:** MEDIO — boot-only, but can create a slice from unmapped memory or cause boot panic.
- **Confidence:** High — verbatim evidence shows no memory-map validation; phase6 has unchecked add.
- **Fix-Direction:** Verify `initrd_start..initrd_start+initrd_size` lies within a `BootloaderReclaimable` or explicit reserved range and fits in `usize`. Return an error and fall back to "no initrd" instead of panicking. Use `checked_add` for the pointer computation (as hardening-A/B do).

### Finding AUD-071
- **ID:** AUD-071
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (unchecked integer arithmetic)
- **AXIS:** B (arithmetic)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/main.rs:801-812`
- **Evidence:**
```rust
// kernel/src/main.rs:801-812
let mut total_usable: u64 = 0;
for region in regions {
    if region.kind == veridian_shared::boot_info::MemoryRegionKind::Usable {
        total_usable += region.size;
    }
}
kprintln!(
    "[KERN] Total usable RAM: {} MiB",
    total_usable / (1024 * 1024)
);
```
- **Mechanism:** `region.size` comes from the bootloader memory map. The unchecked `+=` can overflow (panic in debug, wrap in release), causing a boot-only panic or a misleading RAM report. This is a diagnostic-only value used for `kprintln!`, so the impact is limited to a boot-time panic or incorrect log output.
- **Reachability:** Boot-only. Not guest-reachable.
- **Severity-Proposal:** BAIXO — boot-only diagnostic; overflow causes panic in debug or misleading output in release.
- **Confidence:** High — verbatim unchecked `+=` on bootloader-supplied values.
- **Fix-Direction:** Use `checked_add` and saturate or abort on overflow.

### Finding AUD-072
- **ID:** AUD-072
- **TREE(S):** phase6, hardening-A (FIXED in hardening-B)
- **RUBRIC:** R3 (unchecked integer arithmetic)
- **AXIS:** B (arithmetic)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/object/kernel_object.rs:123-135` (phase6/hardening-A), `:123-137` (hardening-B)
- **Evidence:**
```rust
// phase6 / hardening-A — kernel/src/object/kernel_object.rs:123-135
impl FrameObject {
    pub fn new(id: u64, phys_addr: PhysAddr, size_bits: u8) -> Self {
        Self {
            header: ObjectHeader {
                object_type: CapType::Frame,
                size_bits,
                id,
            },
            phys_addr,
            frame_size: 1u64 << size_bits,
            mapped: false,
        }
    }
}

// hardening-B — kernel/src/object/kernel_object.rs:123-137
impl FrameObject {
    pub fn new(id: u64, phys_addr: PhysAddr, size_bits: u8) -> Option<Self> {
        if size_bits >= 64 {
            return None;
        }
        Some(Self { ... frame_size: 1u64 << size_bits ... })
    }
}
```
- **Mechanism:** `1u64 << size_bits` overflows when `size_bits >= 64`, causing a debug panic or a wrapped/masked result (e.g., `size_bits == 64` yields `frame_size == 1`). The function is currently dead code (`#[allow(dead_code)]`, no callers), but it is the canonical constructor. Hardening-B already fixes it by returning `Option<Self>` and rejecting `size_bits >= 64`.
- **Reachability:** Not reachable today (dead code); latent.
- **Severity-Proposal:** BAIXO — dead code; latent issue if constructor is ever called with guest-derived `size_bits`.
- **Confidence:** High — verbatim evidence shows unguarded shift in phase6/hardening-A; hardening-B adds guard.
- **Fix-Direction:** Port the hardening-B `Option<Self>` guard into phase6/hardening-A, or remove the dead `FrameObject::new`.

### Finding AUD-073
- **ID:** AUD-073
- **TREE(S):** phase6 (silent); hardening-A, hardening-B (panic)
- **RUBRIC:** R4 (panic), R1 (semantic correctness)
- **AXIS:** D (panics), F (volatile/MMIO)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/pci/ecam.rs:181-191`
- **Evidence:**
```rust
// phase6 — kernel/src/pci/ecam.rs:181-191
fn map_ecam_page(phys: u64) {
    let page_phys = phys & !(PAGE_SIZE - 1);
    let virt = page_phys + DIRECT_MAP_OFFSET;
    let flags = ...;
    VMM.lock()
        .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags);
}

// hardening-A/B — kernel/src/pci/ecam.rs:189-191
VMM.lock()
    .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags)
    .expect("[ECAM] page table OOM during MMIO mapping");
```
- **Mechanism:** In phase6, `map_page_no_flush` returns `()` and the result is ignored; if page-table allocation failed, the subsequent `read_volatile`/`write_volatile` touches an unmapped address. In hardening-A/B, `map_page_no_flush` returns `Result<(), &'static str>` and `expect` converts any failure into a boot panic. Both are boot-only. Also, `map_ecam_page` computes `page_phys + DIRECT_MAP_OFFSET` without `checked_add`; although `config_phys` later checks the same sum before access, the page may already be mapped at a wrapped virtual address before the error is returned.
- **Reachability:** Boot-only PCI enumeration. Not guest-reachable.
- **Severity-Proposal:** BAIXO — boot-only; phase6 silent failure could cause #PF, hardening-A/B panic on OOM.
- **Confidence:** Medium — verbatim evidence shows silent ignore (phase6) and `.expect` (A/B); `checked_add` missing.
- **Fix-Direction:** Make `map_ecam_page` return `Result<(), PciError>`, use `checked_add` for the virtual address, and propagate the error from `read_config_u32`/`write_config_u32` instead of `expect` or ignoring it.

### Finding AUD-074
- **ID:** AUD-074
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R5 (ownership/state invariant)
- **AXIS:** A (unsafe)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/main.rs:826, 907, 973`
- **Evidence:**
```rust
// kernel/src/main.rs:826
mm::init(boot_info);

// kernel/src/mm/mod.rs:158-160
pdpt.entries[1] = 0;
pdpt.entries[2] = 0;
pdpt.entries[3] = 0;

// kernel/src/main.rs:907
run_phase11a_probe(boot_info);

// kernel/src/main.rs:973
if let (Some(initrd_start), Some(initrd_size)) = (boot_info.initrd_start, boot_info.initrd_size) {
```
- **Mechanism:** `mm::init` clears identity PDPT entries 1–3 (1 GiB–4 GiB). The kernel then continues to dereference the original `boot_info` reference, which is an identity-mapped address. If the bootloader placed the BootInfo frame above 1 GiB, those accesses page-fault. The `BOOT_INFO` global was intentionally created as a direct-mapped reference, but the post-`mm::init` paths do not use it.
- **Reachability:** Boot-only. Depends on bootloader placement of BootInfo frame.
- **Severity-Proposal:** BAIXO — boot-only; only triggers if bootloader places BootInfo above 1 GiB physical.
- **Confidence:** Medium — the identity map removal is verbatim; the assumption is that bootloaders place BootInfo in low memory, which is typical but not guaranteed.
- **Fix-Direction:** After `mm::init`, replace all `boot_info` accesses with the direct-mapped `BOOT_INFO.unwrap()` reference.

### Finding AUD-075
- **ID:** AUD-075
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R2 (API contract / semantic asymmetry)
- **AXIS:** G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `libveridian/src/syscalls.rs:186-247` (ipc_reply_recv); `kernel/src/syscall/mod.rs:2601-2664` (SYS_REPLY_RECV)
- **Evidence:**
```rust
// libveridian/src/syscalls.rs:220-228
inout("r8") extra_ptr => _,    // extra word array (non-page-aligned user pointer)
inout("r10") extra_count => _,  // msg.info.length - 1

// kernel/src/syscall/mod.rs:2612-2623
let recv_window = frame.r8;
if recv_window != 0 {
    if recv_window % crate::mm::address::PAGE_SIZE != 0
        || recv_window >= 0x8000_0000_0000
    {
        return u64::MAX;
    }
}
```
- **Mechanism:** `ipc_reply_recv` passes the extra-word pointer in `R8`, but `SYS_REPLY_RECV` treats `R8` as the receive window and requires it to be page-aligned. Any `ipc_reply_recv` call with `msg.info.length > 1` passes a non-page-aligned `extra_ptr` in `R8`; the kernel rejects it as an invalid receive window and the reply fails. The kernel comment at `:2641-2663` explicitly notes there is no register available for the extra-word pointer, so `extra_words` (`frame.r10`) is validated but not used.
- **Reachability:** Userspace. Any process calling `ipc_reply_recv` with multi-word messages.
- **Severity-Proposal:** ALTO — multi-word reply_recv is unusable; server/client may hang.
- **Confidence:** High — verbatim evidence shows R8 used for different purposes in wrapper vs kernel.
- **Fix-Direction:** Either (a) make `ipc_reply_recv` reject `msg.info.length > 1` and set `R8 = 0` until `SYS_REPLY_RECV` supports extra words, or (b) redesign the `SYS_REPLY_RECV` ABI (e.g., use `R13` for the receive window and `R8` for the extra-word pointer). Update `shared/src/syscall_abi.rs`.

### Finding AUD-076
- **ID:** AUD-076
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R2 (API contract / semantic asymmetry), R8 (hardening/isolation)
- **AXIS:** A (unsafe), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `libveridian/src/syscalls.rs:166-184` (ipc_receive_zero_copy); `kernel/src/syscall/mod.rs:267-269` (SYS_RECV)
- **Evidence:**
```rust
// libveridian/src/syscalls.rs:166-184
inout("rsi") out as *mut RecvOutput as u64 => _, // out buffer
inout("rdx") window as u64 => _,                 // receive window

// kernel/src/syscall/mod.rs:267-269
let out_ptr = frame.r14;
let recv_window = frame.rdx;
```
- **Mechanism:** `ipc_receive_zero_copy` passes the output pointer in `RSI`, but `SYS_RECV` reads the output pointer from `R14`. The wrapper does not set `R14`, so the kernel writes the received `RecvOutput` to whatever stale value `R14` held. The normal `ipc_receive` wrapper at `libveridian/src/syscalls.rs:102` correctly uses `R14`.
- **Reachability:** Userspace. Any process calling `ipc_receive_zero_copy`.
- **Severity-Proposal:** ALTO — writes received data to arbitrary/stale user memory; memory corruption or kernel data leak.
- **Confidence:** High — verbatim evidence shows RSI in wrapper vs R14 in kernel.
- **Fix-Direction:** Change `ipc_receive_zero_copy` to use `R14` for `out`. Correct `shared/src/syscall_abi.rs` (the table lists `RSI` for `SYS_RECV` output, which no longer matches the implementation).

### Finding AUD-077
- **ID:** AUD-077
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R2 (API contract), R9 (caps/permissions)
- **AXIS:** G (guest trust)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `libveridian/src/syscalls.rs:80` (ipc_send); compare `:128-130` and `:209-216` (ipc_call/ipc_reply_recv)
- **Evidence:**
```rust
// libveridian/src/syscalls.rs:80 (ipc_send — BROKEN)
inout("r12") msg.cap_transfer.as_ptr() as u64 => _,

// libveridian/src/syscalls.rs:128-130 (ipc_call — CORRECT)
let mut cptrs = [0u64; 3];
for i in 0..msg.info.extra_caps.min(3) {
    if let Some(ref cap) = msg.cap_transfer[i] {
        cptrs[i] = cap.object_ref;
    }
}
let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
```
- **Mechanism:** `ipc_send` passes `msg.cap_transfer.as_ptr()` directly in `R12`, which is a pointer to an `[Option<Capability>; 3]`. The kernel's `resolve_send_caps` (`helpers.rs:368-392`) copies `num_caps * 8` bytes from this pointer into a `[u64; 3]` and treats them as CPtr slot indices. The `Option<Capability>` discriminant/`cap_type` fields are read as CPtr values, producing garbage slot indices. `ipc_call` and `ipc_reply_recv` correctly flatten the array to `[u64; 3]` first.
- **Reachability:** Userspace. Any process calling `ipc_send` with capability transfer. No current callers, but the public API is unsafe to use.
- **Severity-Proposal:** MEDIO — capability transfer broken; no current callers but public API is incorrect.
- **Confidence:** High — verbatim evidence shows `as_ptr()` on `Option<Capability>` array vs correct flattening in other wrappers.
- **Fix-Direction:** Flatten `cap_transfer` to a `[u64; 3]` of CPtrs inside `ipc_send`, exactly as `ipc_call`/`ipc_reply_recv` already do.

### Finding AUD-078
- **ID:** AUD-078
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** A (unsafe), F (volatile/MMIO)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `crates/virtio-blk-driver/src/main.rs:127, 152-223`
- **Evidence:**
```rust
// crates/virtio-blk-driver/src/main.rs:127
let w: &mut DmaWindow = unsafe { &mut *w };

// :152-181 — driver writes to device-shared memory with plain assignment
w.descs[0] = SplitDesc { ... };   // line 154
w.req_type = g3::VIRTIO_BLK_T_IN; // line 174
w.avail_ring[0] = g3::CHAIN_HEAD; // line 179
core::ptr::write_volatile(&raw mut w.avail_idx as *mut u16, 1); // line 180
w.status[0] = 0xFF;               // line 181

// :211-220 — driver reads device-written memory with plain access
let elem_id = w.used_ring[0].id;  // line 211
let elem_len = w.used_ring[0].len; // line 212
let status_byte = w.status[0];    // line 213
```
- **Mechanism:** The only volatile read/write is `w.used_idx`. Mixing volatile and non-volatile accesses to the same object is UB in Rust — non-volatile accesses can be reordered or cached by the compiler. The `avail_idx` volatile write may be issued before the descriptor/header non-volatile writes are visible to the device, and device-written `used_ring`, `status`, and `data` may be read stale. The driver also takes `&mut *w` over a page that the device writes concurrently; the `&mut` exclusivity guarantee is violated by the device's concurrent writes.
- **Reachability:** Userspace driver. Triggered on every virtio-blk I/O operation.
- **Severity-Proposal:** ALTO — stale/cached DMA data, compiler reordering, UB from aliasing with DMA writer.
- **Confidence:** High — verbatim evidence shows mixed volatile/non-volatile access and `&mut` aliasing with device.
- **Fix-Direction:** Treat the whole `DmaWindow` as volatile MMIO/DMA memory. Use a raw `*mut DmaWindow` and `core::ptr::read_volatile`/`write_volatile` for every field the device observes. Insert `compiler_fence`/`sfence` between descriptor setup and the `avail_idx` publication. Consider a `VolatileCell`/`UnsafeCell` wrapper.

### Finding AUD-079
- **ID:** AUD-079
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R3 (unchecked integer arithmetic), R4 (panic)
- **AXIS:** B (arithmetic), D (panics)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `crates/veridian-vfs-core/src/memory.rs:85-92, 194-195`
- **Evidence:**
```rust
// crates/veridian-vfs-core/src/memory.rs:85-92
fn contains(&self, addr: u64, size: u32) -> bool {
    if size == 0 { return false; }
    let end = addr.wrapping_add(size as u64);
    let region_end = self.ptr.wrapping_add(self.len as u64);
    addr >= self.ptr && end <= region_end
}

// crates/veridian-vfs-core/src/memory.rs:194-195
let offset = (path.ptr - region.ptr) as usize;
let raw = &region.data[offset..offset + path.len as usize];
```
- **Mechanism:** `contains` uses `wrapping_add`, so if `path.ptr + path.len` wraps past `u64::MAX`, `end` can be below `region.ptr`, yet `contains` can still return `true` when `addr >= self.ptr && end <= region_end` (if the wrapped `end` happens to be <= `region_end`). The subsequent subtraction `(path.ptr - region.ptr)` underflows, `offset` becomes `usize::MAX`, and the slice index panics. `read_bytes`/`write_bytes` avoid the panic by capping `copy_len` to 0, but silently return `Ok` without copying.
- **Reachability:** Userspace VFS server. Triggered by a malformed `PathRef`/`BufferRef` from a VFS client.
- **Severity-Proposal:** MEDIO — VFS-server panic (DoS) or silent no-copy success on malformed input.
- **Confidence:** High — verbatim evidence shows `wrapping_add` in `contains` and unchecked subtraction in `read_path`.
- **Fix-Direction:** Use `checked_add`/`checked_sub` in `contains` and `read_path`. Return `InvalidPath`/`InvalidBuffer` on overflow. Add overflow-safe bounds checks in `read_bytes`/`write_bytes`.

### Finding AUD-080
- **ID:** AUD-080
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (unsafe without locally-provable invariant)
- **AXIS:** A (unsafe)
- **SEVERITY-PROPOSAL:** BAIXO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `libveridian/src/allocator.rs:7-10`
- **Evidence:**
```rust
// libveridian/src/allocator.rs:7-10
pub fn init_heap(heap_start: usize, heap_size: usize) {
    unsafe {
        ALLOCATOR.lock().init(heap_start as *mut u8, heap_size);
    }
}
```
- **Mechanism:** `LockedHeap::init` is `unsafe` because the caller must guarantee `heap_start..heap_start+heap_size` is valid, not aliased, and called exactly once. Exposing it as a safe function (`pub fn init_heap`) violates that contract — any caller can invoke it with arbitrary addresses without `unsafe`.
- **Reachability:** Userspace. Any code with access to `libveridian::allocator::init_heap`.
- **Severity-Proposal:** BAIXO — userspace library; caller is the same trust domain. But the safe wrapper hides the `unsafe` obligation.
- **Confidence:** High — verbatim evidence shows `pub fn` wrapping `unsafe` without validation.
- **Fix-Direction:** Make `init_heap` `pub unsafe fn` and document the one-call invariant, or validate the region against the VSpace / memory map before calling `init`.

### Finding AUD-081
- **ID:** AUD-081
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** E (concurrency), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** Medium
- **FLAGS:** related-to-AUD-027
- **Location:** `kernel/src/ipc/notification.rs:141-153` (all trees identical)
- **Evidence:**
```rust
// kernel/src/ipc/notification.rs:141-153 (all trees)
pub fn wait(&mut self, thread_idx: usize) -> Option<u64> {
    if self.word != 0 { self.word = 0; Some(val) } else { ... enqueue ... }
}
```
- **Mechanism:** `wait()` does not validate `thread_idx`; the word value is handed to whatever `thread_idx` the signaller provides. This couples with AUD-027/AUD-082: a stale `thread_idx` still receives the word. The notification word is consumed and handed to a thread without verifying that the thread is the intended waiter or that its generation matches the waiter that was enqueued.
- **Reachability:** Runtime. `wait()` is called from `SYS_RECV`/`SYS_SIGNAL` syscall paths. Guest-reachable.
- **Severity-Proposal:** ALTO — notification word delivered to wrong/stale thread; information leak or missed wakeup.
- **Confidence:** Medium — depends on whether stale thread_idx can reach `wait()`.
- **Fix-Direction:** Combine pop, generation check, and word handoff under the target TCB lock. Store `{ idx, generation }` in the notification queue (mirror endpoint.rs hardening-B PoppedPeer pattern).

### Finding AUD-082
- **ID:** AUD-082
- **TREE(S):** phase6, hardening-A, hardening-B
- **RUBRIC:** R1 (semantic correctness), R8 (hardening/isolation)
- **AXIS:** E (concurrency), G (guest trust)
- **SEVERITY-PROPOSAL:** ALTO
- **CONFIDENCE:** Medium
- **FLAGS:** none
- **Location:** `kernel/src/ipc/notification.rs:29-47` (all trees identical)
- **Evidence:**
```rust
// kernel/src/ipc/notification.rs:29-47 (all trees)
fn push_wait(&mut self, thread_idx: usize) { ... }
```
- **Mechanism:** `push_wait()` does not check `dying`. A thread marked `dying` by `delete_thread` (in hardening-B) can still be enqueued by `wait()`, leaving queue nodes pointing at a freed/reused slot. In phase6/hardening-A there is no `dying` flag at all, so any thread being deleted can be re-enqueued. hardening-B added `dying` to `Tcb` and `endpoint.rs` checks it, but `notification.rs` was not updated.
- **Reachability:** Runtime. `push_wait` is called from `Notification::wait()` which is reached from `SYS_RECV`. Guest-reachable.
- **Severity-Proposal:** ALTO — dying thread re-enqueued; queue node points at freed/reused slot; UAF or delivery to wrong thread.
- **Confidence:** Medium — requires timing between `delete_thread` and `wait()`.
- **Fix-Direction:** Add a `dying` check to `push_wait` (and `Notification::wait`). Ensure `delete_thread` sets `dying` before purging notification queues. Mirror the endpoint.rs hardening-B pattern.

### Finding AUD-083
- **ID:** AUD-083
- **TREE(S):** phase6, hardening-A (FIXED in hardening-B)
- **RUBRIC:** R1 (semantic correctness), R5 (ownership/state invariant)
- **AXIS:** A (unsafe), C (capability correctness)
- **SEVERITY-PROPOSAL:** MEDIO
- **CONFIDENCE:** High
- **FLAGS:** none
- **Location:** `kernel/src/sched/tcb.rs:346-348` (phase6/hardening-A)
- **Evidence:**
```rust
// kernel/src/sched/tcb.rs:346-348 (phase6/hardening-A)
cache_color: Some(
    (tid % (crate::mm::pmm::PMM.lock().get_num_colors() as u64).max(1)) as usize,
),
```
- **Mechanism:** Computing `cache_color` requires the PMM lock, so `Tcb::new` cannot be used for an atomic placeholder before the PMM is initialized. This prevents `alloc_slot` from creating a placeholder entry to reserve a thread slot atomically (the fix for AUD-025/SCHED-S1). The PMM lock dependency creates an initialization-order constraint that blocks the atomic slot reservation fix.
- **Reachability:** Boot-time. Affects thread creation during early boot before PMM is initialized.
- **Severity-Proposal:** MEDIO — prevents atomic slot reservation; enables AUD-025 TOCTOU race.
- **Confidence:** High — verbatim evidence shows PMM.lock() in Tcb::new constructor.
- **Fix-Direction:** hardening-B adds `new_internal(name, cache_color)` and `reserved_placeholder()` that pass `Some(None)` to skip the PMM access (`hardening-B` `tcb.rs` lines 314-395). Backport this pattern to phase6/hardening-A.
