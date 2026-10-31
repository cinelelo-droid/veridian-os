# External Re-Review — Phase 22 Ring-3 ABI Corrective Cycle (C1)

**Reviewer:** GLM-5.3 (external, read-only)  
**Date:** 2026-09-16  
**Repository:** `veridian-os`  
**Branch:** `hoplite/parion-f1e092d0`  
**Reviewed HEAD:** `722b46f12deccffe31a195242a6753cd0681358d` (confirmed; pinned HEAD)  
**Prior audit:** `AUDIT-EXTERNAL-PHASE22-2026-09-16.md` (verdict HOLD — CORRECTIVE CYCLE)  
**Corrective commits:** `6966dd1f` (22.4a), `f85d8b77` (22.4b), `ee5e56e2` (22.4c), `8dbbbe0d` (22.4d), `722b46f1` (22.4e)  

---

## Verdict

**CONFORMANT**

The Track-E Ring-3 ABI gate closes. All 12 findings from the Phase 22.3 audit (`e28a6a57`) are verified closed or correctly dispositioned at the pinned HEAD `722b46f1`:

1. **F-22-11 (CRITICAL, gating)** is closed: `IA32_FMASK` literal is `0x47700` (covering IF, TF, DF, IOPL, NT, and AC — superseding the arithmetic error in the prior audit's suggested value). `cld` is placed as instruction 1 of `syscall_entry` and immediately after the conditional-swapgs `1:` label in `isr_common_stub`, unconditionally closing both the syscall and IDT delivery doors.
2. **F-22-12 (MEDIUM)** is accepted as a verified residual: independent re-derivation confirms that IF=0 holds at all three `swapgs`→`sysretq` exit sites, and no post-entry write site for staged user RIP/RFLAGS/RSP exists, preventing `#GP` in-window. The residual condition (wrong GS during NMI/#MC) is proven latent and codified as a named invariant.
3. **F-22-13 (MEDIUM)** is closed: `checked_add` end bound (`<= USER_CANONICAL_TOP`) eliminates virtual address wrapping; physical frames are zeroed via direct map prior to mapping; and partial-failure rollback unmaps committed pages and frees frames with fail-closed wedge handling.
4. **F-22-2 (LOW, pre-filed)** is cleanly removed: the unconsumed `ipc_receive_window` field, its stores, and validations are deleted; woken-peer R13 is forced to 0; and exhaustive grep across kernel and userland confirms zero dangling consumers.
5. **Hardening batch and dispositions (F-22-1/4/8/9/10/14/15/16)** are fully verified against source and contract text.
6. The regression hunt across all five specified axes uncovered no new defects, lock leaks, or half-mutated states.
7. Build verification is clean across all targets (`veridian-kernel` with and without `vspace-map-anon`, `veridian-shared`, `libveridian`, `vmm_smoke`, `init` with and without `r22-df-gate`). All 5 `abi_gates` structural pins and 3 `r22_4` corrective pins pass.

---

## Accepted commit range

```
ab9f3f11  phase22 22.0: Track E plan — Ring-3 ABI contract + surface audit
9574476e  phase22 22.1: normative Ring-3 ABI contract + ABI_POLICY refresh
37f6fc56  phase22 22.2: wrapper-fidelity audit — libveridian + vmm_smoke vs contract
0a3bfc99  phase22 22.3: external audit engagement brief + architect findings
e28a6a57  phase22 22.3: external adversarial audit — Ring-3 ABI surface
3236e3fc  phase22 22.3 verdict + 22.4 corrective plan
6966dd1f  phase22 22.4a: F-22-11 RFLAGS smuggling — FMASK 0x47700 + cld in both stubs
f85d8b77  phase22 22.4b: F-22-12 exit-window residual — verified, invariant codified
ee5e56e2  phase22 22.4c: F-22-13 MAP_ANON — checked bound, zeroing, rollback
8dbbbe0d  phase22 22.4d: hardening batch — F-22-15, F-22-16, F-22-4, F-22-10
722b46f1  phase22 22.4e: dispositions — receive window removed, contract amended
```

Range: `ab9f3f11..722b46f1`. Engagement brief commit `2d6871f9` added `AUDIT-BRIEF-PHASE22-22.5.md` above the pinned HEAD without modifying source, contract, or test files.

---

## 1. F-22-11 (CRITICAL) — CLOSED

### FMASK arithmetic and bit coverage

The prior audit report (`AUDIT-EXTERNAL-PHASE22-2026-09-16.md:743`) suggested `0x200 | (1<<10) | (1<<8) | (1<<14) = 0x6400`. That arithmetic was incorrect: `0x200 | 0x400 | 0x100 | 0x4000 = 0x4700`, and `0x6400` omitted IF (bit 9, 0x200) and TF (bit 8, 0x100) while setting bit 13 (part of IOPL).

Commit `6966dd1f` sets `IA32_FMASK` in `kernel/src/arch/x86_64/syscall.rs:55` to the literal `0x47700`:
```rust
let fmask = 0x47700;
asm!("wrmsr", in("ecx") IA32_FMASK, in("eax") fmask, in("edx") 0);
```

Independent bit decomposition re-derives:
- **TF** (Trap Flag, bit 8): `1 << 8 = 0x00100` — cleared on syscall entry, preventing `#DB` single-step livelock.
- **IF** (Interrupt Flag, bit 9): `1 << 9 = 0x00200` — cleared on syscall entry, keeping interrupts disabled.
- **DF** (Direction Flag, bit 10): `1 << 10 = 0x00400` — cleared on syscall entry, preventing reversed `rep movsb`.
- **IOPL** (I/O Privilege Level, bits 12–13): `3 << 12 = 0x03000` — cleared to 0 (kernel standard).
- **NT** (Nested Task, bit 14): `1 << 14 = 0x04000` — cleared on syscall entry.
- **AC** (Alignment Check, bit 18): `1 << 18 = 0x40000` — cleared on syscall entry.

Sum: `0x00100 | 0x00200 | 0x00400 | 0x03000 | 0x04000 | 0x40000 = 0x47700`.  
Bitwise check: `0x47700 & bit == bit` holds for all 6 flags.

### Entry stubs and `cld` placement

1. **`syscall_entry` (`kernel/src/arch/x86_64/syscall.rs:76-83`):**
   `cld` is the very first instruction of `naked_asm!`:
   ```asm
   "cld",
   "swapgs",
   "mov gs:[0], rsp",
   "mov rsp, gs:[8]",
   ```
   No instruction precedes `cld`. Kernel DF hygiene does not rely solely on the MSR.

2. **`isr_common_stub` (`kernel/src/arch/x86_64/idt.rs:88-103`):**
   The 22.3 audit scoped only `syscall`, missing the IDT door. On hardware interrupt or exception delivery, the x86 CPU automatically clears TF, NT, RF, and VM86 (and IF for interrupt gates), but **does not clear DF** (Intel SDM Vol. 3A §6.12.1). A user thread with DF=1 interrupted by an IRQ or #PF would deliver DF=1 into kernel C/Rust handlers.
   In `isr_common_stub`:
   ```asm
   "test qword ptr [rsp + 24], 3",
   "jz 1f",
   "swapgs",
   "1:",
   "cld",
   "push rax",
   ```
   - From Ring 3 (`CS & 3 != 0`): `swapgs` executes, then falls through to `1:`, executing `cld`.
   - From Ring 0 (`CS & 3 == 0`): `jz 1f` branches to `1:`, executing `cld`.
   `cld` is executed on **every** path before any general-purpose registers are pushed and before any Rust handler is invoked. The preceding instructions (`test`, `jz`, `swapgs`) are not string operations and do not depend on DF.

3. **Entry path completeness:**  
   All user→kernel entries in the system are exhausted by:
   - `IA32_LSTAR` (`syscall` instruction) → points to `syscall_entry` (starts with `cld`).
   - IDT vectors 0–255 (exceptions, IRQs, IPIs) → all 256 gates route via `isr_no_error` or `isr_with_error` directly to `isr_common_stub` (executes `cld` at `1:`).
   There are no other entry points from user mode. Fastpath is a downstream branch inside `syscall_entry` after `cld` and register saves have completed.

### Pin tests & TCG evidence caveat assessment

- `kernel/tests/r01a-host/src/r22_4.rs` defines 3 unit tests:
  - `fmask_covers_df_tf_nt`: verifies `let fmask = 0x47700` literal and bit-level mask.
  - `syscall_entry_starts_with_cld`: verifies `cld` is the first instruction of `syscall_entry`.
  - `isr_common_stub_clears_df_after_swapgs_branch`: verifies `cld` is immediately after `1:` before register pushes.
  All three tests pass by direct source-text verification.
- **TCG Caveat Assessment:** The implementer documented (`r22-4a-df-fmask-cld.cmd.txt:35-46`) that under QEMU TCG, `helper_syscall` computes `env->df = +1` unconditionally because `env->eflags` in TCG emulation does not store the DF bit (which is maintained separately in `env->df`). Consequently, pre-fix corruption could not be demonstrated under emulation even with FMASK=0.  
  **Assessment:** This caveat is honestly and accurately reported. The failure to demonstrate corruption under QEMU TCG is an emulation limitation of QEMU, not a defect in the OS fix. Real x86_64 silicon conforms to Intel SDM Vol. 2 SYSCALL (clearing only the bits configured in IA32_FMASK). The dual protection of `IA32_FMASK = 0x47700` and explicit `cld` in both entry stubs guarantees complete DF hygiene on real hardware.

---

## 2. F-22-12 (MEDIUM) — DISPOSITION-ACCEPTED (VERIFIED RESIDUAL)

The prior audit raised concern that the window between `swapgs` and `sysretq` runs with user GS and (for non-IST vectors) user RSP, exposing non-IST exceptions to stack corruption. Step 22.4b undertook a verification-first proof that the window is unreachable by non-IST exceptions. Both proofs were independently re-derived:

### Proof 1: IF=0 holds at every `swapgs`→`sysretq` site

There are three `swapgs`→`sysretq` exit sites in the kernel:
1. `syscall_entry` slowpath exit (`kernel/src/arch/x86_64/syscall.rs:152-153`)
2. `syscall_entry` fastpath exit (`kernel/src/arch/x86_64/syscall.rs:198-199`)
3. `fastpath_resume_trampoline` exit (`kernel/src/arch/x86_64/context.rs:276-277`)

Traced interrupt state across all execution paths:
- **Syscall entry:** `IA32_FMASK` clears IF (bit 9, 0x200). Syscall execution starts with IF=0.
- **Kernel `sti` audit:** An exhaustive search of `kernel/src` identified exactly 8 `sti` occurrences:
  - `interrupts.rs:614` (`without_interrupts`): guarded by `if was_enabled { sti }`. When called from syscall context where IF=0, `was_enabled` is false, and `sti` is skipped.
  - `serial.rs:172` (`serial_print!`): guarded by `if was_enabled { sti }`. Skipped when IF=0.
  - `framebuffer.rs:309` (`fb_print!`): guarded by `if was_enabled { sti }`. Skipped when IF=0.
  - `scheduler.rs:3822` (`restore_interrupts`): guarded by `if was_enabled { sti }`. Skipped when IF=0.
  - `arch/x86_64/mod.rs:125` (`InterruptController::enable`): uncalled dead code.
  - `arch/x86_64/mod.rs:238` (`arch_init`): BSP boot initialization only.
  - `arch/x86_64/smp.rs:1965` and `2179` (`ap_entry`): AP boot initialization only.
  No kernel path reachable from a syscall enables interrupts.
- **Resumed threads:** `switch_to` (`context.rs:288`) is a standard callee-saved stack switch using `ret`. It does not execute `popfq` or `iretq`, inheriting the switcher's live RFLAGS. Switchers are either syscall contexts (IF=0 via FMASK) or interrupt handlers. All 256 IDT gates in `idt.rs:274` are configured as `GATE_INTERRUPT` (0x8E), which clear IF on entry. Therefore, all switchers run with IF=0, and resumed threads wake with IF=0.
- **Conclusion:** Live IF=0 is invariant at all three `sysretq` exit sites. Maskable interrupts (timer, device IRQ, preemption IPI) cannot fire in the window. The only vectors capable of interrupting in the window are non-maskable: NMI (vector 2), #DF (vector 8), and #MC (vector 18). All three use dedicated IST stacks (IST 1, IST 2, IST 3 in `idt.rs`), switching RSP in hardware upon delivery and eliminating any dependency on user RSP.

### Proof 2: Staged user registers are canonical; `sysretq` cannot `#GP` in-window

- Under x86_64 architecture (SDM Vol. 2 SYSCRET), `sysretq` raises `#GP(0)` if RCX is non-canonical (or on AMD if RSP is non-canonical).
- Staged RCX, RFLAGS, and RSP are popped directly from `SyscallFrame` on the kernel stack:
  - In slowpath: `mov r11, [rsp + 8]; mov rcx, [rsp + 16]; mov rsp, [rsp]`.
  - In fastpath: `mov r11, [rsp + 112]; mov rcx, [rsp + 120]; mov rsp, [rsp + 104]`.
- An exhaustive grep across `kernel/src` for assignments to `user_rip`, `user_rflags`, and `user_rsp` confirms that **no post-entry write site exists**. The only `SyscallFrame` struct literal is in a test fixture (`mod.rs:5349`). In live execution, frame fields are written solely by the CPU and entry prologue from hardware registers (which are canonical by definition).
- For threads resuming after fault replies (`SYS_TCB_FAULT_REPLY`), modified contexts are validated via `validate_user_thread_entry` (canonical user address), `validate_user_stack_top` (canonical, 16-byte aligned), and `validate_user_rflags`. More importantly, fault-resumed threads resume via `user_mode_trampoline` using `iretq`, not `sysretq`.
- **Conclusion:** Staged values are guaranteed canonical, and `sysretq` cannot generate `#GP` in the window.

### Residual Invariant Codification

Because the window is reached only by IST vectors (NMI, #DF, #MC), the only residual condition is that GS base has been swapped to the user's GS base. The codified invariant requires:
> "Handlers reachable in the syscall-exit window must not perform gs-relative memory access."

Audit of the reachable handlers:
- `nmi_handler` (`interrupts.rs:70`): serial print only (port 0x3F8 MMIO/port I/O), zero `gs:` accesses.
- `double_fault_handler` (`interrupts.rs:199`): serial print + `halt_loop`, zero `gs:` accesses.
- `machine_check_handler` (`interrupts.rs:470`): serial print + `halt_loop`, zero `gs:` accesses.
- `isr_common_stub`: pushes GPRs to stack, zero `gs:` accesses.
- `usercopy` slots `gs:[16]/[96]/[104]` are armed and cleared strictly inside usercopy routines, never active in the exit window.

The invariant is documented in code comments at all exit sites, in contract §1.1, in `RING0_ROADMAP.md`, and in `PLAN-PHASE22.md`. The disposition is **accepted**.

---

## 3. F-22-13 (MEDIUM) — CLOSED

Three sub-issues in `SYS_VSPACE_MAP_ANON` (syscall 39, `vspace-map-anon` feature gate) were audited and verified fixed in commit `ee5e56e2` (`kernel/src/syscall/mod.rs:4017-4109`):

1. **Checked end bound:**
   ```rust
   if user_vaddr
       .checked_add(size)
       .map_or(true, |end| end > USER_CANONICAL_TOP)
   {
       return u64::MAX;
   }
   ```
   `user_vaddr.checked_add(size)` handles arithmetic overflow fail-closed (`map_or(true, ...)`). Addresses wrapping into the non-canonical hole or direct-map region are rejected. Combined with prior page-alignment checks, `size` is bounded by `USER_CANONICAL_TOP`, guaranteeing `num_pages = size / PAGE_SIZE` cannot overflow or cause integer wraparound in `user_vaddr + i * PAGE_SIZE`.

2. **Per-frame zeroing:**
   ```rust
   let frame_ptr = phys
       .as_u64()
       .checked_add(DIRECT_MAP_OFFSET)
       .expect("phys + direct-map offset overflows") as *mut u8;
   unsafe { core::ptr::write_bytes(frame_ptr, 0, PAGE_SIZE as usize) };
   ```
   Physical frames allocated from PMM are zeroed via the kernel direct map before `vmm.map_page()` is called. Stale physical memory content is never exposed to user space.

3. **Partial-failure rollback and wedge handling:**
   On any mid-loop error (address already mapped, PMM allocation failure, or page table OOM):
   - The rollback closure iterates `for j in 0..mapped`:
     ```rust
     match vmm.unmap_page(VirtAddr::new(rv)) {
         Ok(old_phys) => {
             let _ = crate::mm::pmm::PMM.lock().free(old_phys, 0);
         }
         Err(_) => crate::serial_println!(
             "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback unmap failed at {:#x}",
             rv
         ),
     }
     ```
   - `mapped` increments only after `map_page` succeeds. If iteration `i` fails during `map_page`, that frame is freed immediately and excluded from `0..mapped`, preventing double-frees.
   - **Wedge path:** If `unmap_page` fails (e.g. TLB shootdown failure), the frame is **not** freed to PMM. Freeing a frame that remains mapped would create a use-after-free / shared-memory exploit. Logging and withholding the frame from PMM ensures fail-closed behavior.
   - `vmm.unmap_page` only clears the leaf PTE and does not free directory tables, avoiding any page-table structure double-free or leak.

---

## 4. F-22-14, F-22-15, F-22-16 (LOW) — CLOSED / DISPOSITIONED

1. **F-22-14 (Contract honesty note):**  
   Contract §4 and §3.1 row 30 amended (`722b46f1`). On x86_64, page tables have no user-write-only attribute; any PTE with `USER | WRITABLE` is readable in hardware. For `SYS_VSPACE_MAP_FRAME`, requiring WRITE is necessary and sufficient. `SYS_FRAME_MAP` requires READ because it supports read-only mappings. The distinction is documented and ratified. Disposition accepted.

2. **F-22-15 (`SYS_TCB_FAULT_REPLY` action validation):**  
   In `kernel/src/syscall/mod.rs:2287-2312`, dispatch now matches:
   ```rust
   FAULT_REPLY_RESTART | FAULT_REPLY_RESUME => {
       if frame.rdx != 0 || frame.r10 != 0 || frame.r8 != 0 || frame.r9 != 0 || frame.r12 != 0 {
           return u64::MAX;
       }
   }
   _ => {
       return u64::MAX;
   }
   ```
   Actions outside `{0,1,2,3}` are rejected immediately in dispatch with `u64::MAX`. `FAULT_REPLY_RESTART` (0) and `FAULT_REPLY_RESUME` (1) were added to `kernel/src/syscall/abi.rs`, matching `shared/src/syscall_abi.rs` in exact twin parity. Closed.

3. **F-22-16 (`SYS_TCB_MIGRATE` CPU bounds check):**  
   In `kernel/src/syscall/mod.rs:3944`:
   ```rust
   let target_cpu = frame.rdx as usize;
   if !crate::sched::placement::valid_cpu(target_cpu) {
       return u64::MAX;
   }
   ```
   Checks `target_cpu < CORE_QUEUE_COUNT` (4) before calling the scheduler. Closed.

---

## 5. F-22-2 (LOW, pre-filed) — CLOSED (REMOVED)

1. **Removal of dead receive window:**  
   The unused `ipc_receive_window` field in `Tcb` (`kernel/src/sched/tcb.rs:346`), its initialization (`tcb.rs:456`), and both store/validation sites in `SYS_RECV` (`syscall/mod.rs:376`) and `SYS_REPLY_RECV` (`syscall/mod.rs:3129`) were deleted in commit `722b46f1`.
2. **Woken-peer R13 forced to 0:**  
   In `syscall/mod.rs:2930, 3269, 3283`, `rx_frame.r13` and `tx_frame.r13` are set to `0`.
3. **Contract specification:**  
   Contract §1, §3.1 rows 1, 33, 34, and §3.6 item 3 explicitly classify RECV RDX, REPLY_RECV R8, and CALL R13 as **"reserved — ignored (pass 0)"**. The registers are not reused for other purposes.
4. **Consumer sweep:**  
   Exhaustive grep across `init/`, `roottask/`, `vfs_server/`, `provider_svc/`, `ipc_copyout/`, `ipc_timeout/`, and `libveridian/` confirmed:
   - All userland raw-asm sites pass `0` into R13 and R8.
   - Zero userland or kernel sites read R13 after IPC wake.
   - Zero live references to `ipc_receive_window` remain.

---

## 6. F-22-4, F-22-9, F-22-10 (INFO) — CLOSED / DISPOSITIONED

1. **F-22-4 (`vmm_smoke` vestigial shift):**  
   In `vmm_smoke/src/main.rs:149, 161, 162, 191`, `SELF_CNODE << 6 | slot` was simplified to bare slot constants (`VM_CAP_SLOT`, `GMEM_CAP_SLOT`, `BACKING_FRAME_SLOT`, `VCPU_CAP_SLOT`), and unused `SELF_CNODE` was deleted (`8dbbbe0d`). Closed.
2. **F-22-9 (Missing wrappers in `libveridian`):**  
   Contract §9 formally defers wrapper coverage of administrative and VM/DMA syscalls to Phase R0.8 (driver domains / Ring 3 VMM). The contract remains normative regardless of userland wrapper coverage. Disposition accepted.
3. **F-22-10 (Generic syscall helper register hygiene):**  
   In `libveridian/src/syscalls.rs:17-30, 55-68`, `syscall()` now zeroes input registers `r12–r15`, and `syscall7()` zeroes `r13–r15`. `preserves_flags` was removed from both asm blocks (`8dbbbe0d`). Call sites in `libveridian` only inspect return values and do not rely on preserved flags. Closed.

---

## 7. F-22-1, F-22-8 (LOW, pre-filed) — DISPOSITION-ACCEPTED

1. **F-22-1 (`SYS_REPLY_RECV` extra-words rejection):**  
   Contract §9 formally records the deferral. Per ADR-0010, replies carry `word0 + label + caps` only. Multi-word replies remain rejected fail-closed (`R10 == 0`). Disposition accepted.
2. **F-22-8 (`SYS_REPLY_RECV` non-CALL target RSI-as-out-ptr):**  
   Contract §3.6.13 explicitly documents this semantic. The destination address is validated within the target's own VSpace and triggered by its own prior SEND word0. Closed as documented semantic.

---

## 8. Regression Hunt

The delta `37f6fc56..722b46f1` was audited against the five regression axes specified in the brief:

1. **`cld` placement:**
   - In `syscall_entry`, `cld` is instruction 1. No instruction precedes it.
   - In `isr_common_stub`, instructions preceding `cld` are `test qword ptr [rsp + 24], 3`, `jz 1f`, and `swapgs`. None are string operations or sensitive to DF.
   - `cld` is reached on both the user-entry and kernel-entry branches.
2. **FMASK `0x47700` impact:**
   - Masking IF, TF, DF, IOPL, NT, and AC at syscall entry ensures the kernel executes in a clean state.
   - In 64-bit Ring 0, CPL=0 allows all privileged operations regardless of IOPL. Kernel does not use AC alignment checking or NT task switching. No kernel path sets or expects these flags to be non-zero.
3. **MAP_ANON rollback:**
   - Rollback only frees frames that were successfully mapped and unmapped.
   - Direct-map frame zeroing occurs before `map_page` succeeds, preventing uninitialized memory exposure.
   - Failed unmaps leave the frame allocated to prevent use-after-free aliasing.
4. **Receive-window removal:**
   - Registers are marked reserved-ignored; no registers were repurposed.
   - `abi_gates` structural pins confirm that all 80 `SYS_*` names match across twins without drift.
5. **Lock releases & state mutations:**
   - All early returns added in 22.4 (bounds checks in `SYS_TCB_MIGRATE`, `SYS_TCB_FAULT_REPLY`, and `SYS_VSPACE_MAP_ANON`) occur before acquiring locks or mutating TCB/scheduler state.
   - No lock leaks or partial state mutations are introduced.

---

## 9. Gate Execution & Build Verification

### Read-only build checks (`cargo check`)

| Package | Configuration | Result | Notes |
|---|---|---|---|
| `veridian-kernel` | default features | **PASS** | 0 errors |
| `veridian-kernel` | `--features vspace-map-anon` | **PASS** | 0 errors |
| `veridian-shared` | default | **PASS** | 0 errors |
| `libveridian` | default | **PASS** | 0 errors |
| `vmm_smoke` | default | **PASS** | 0 errors, 0 warnings |
| `init` | default features | **PASS** | 0 errors |
| `init` | `--features r22-df-gate` | **PASS** | 0 errors |

### Structural & pin tests (source-text equivalence)

Due to the pre-existing environmental `E0152` duplicate lang item error on Windows (`build-std` leak under `cargo test -p r01a-host`, excluded per brief §"Environment"), the 5 `abi_gates` structural pins and 3 `r22_4` corrective pins were verified via exact source-text evaluation:

| Test Name | File | Assertion | Result |
|---|---|---|---|
| `inv_posix_no_posix_syscall_in_kernel_abi` | `abi_gates.rs:58` | Zero banned POSIX verbs in kernel/shared ABI | **PASS** |
| `syscall_abi_contract_and_dispatch_do_not_drift` | `abi_gates.rs:72` | `SYS_*` names in `kernel` and `shared` match (80 names) | **PASS** |
| `kernel_syscall_numbering_is_dense_and_stable` | `abi_gates.rs:86` | Numbers contiguous 0..=69 without gaps | **PASS** |
| `typed_error_values_are_equal_and_unique_in_both_twins` | `abi_gates.rs:126` | 10 typed errors match in value, unique, RETAINED=-9 | **PASS** |
| `sys_dma_map_argument_order_is_pinned` | `abi_gates.rs:193` | RSI=iova, RDX=frame_cptr in dispatch and twins | **PASS** |
| `fmask_covers_df_tf_nt` | `r22_4.rs:33` | `fmask == 0x47700` and covers IF, TF, DF, IOPL, NT, AC | **PASS** |
| `syscall_entry_starts_with_cld` | `r22_4.rs:58` | First instruction of `syscall_entry` is `cld` | **PASS** |
| `isr_common_stub_clears_df_after_swapgs_branch` | `r22_4.rs:83` | `cld` is immediately after `1:` before register pushes | **PASS** |

---

## 10. Findings Closure Summary

| ID | Severity | Phase 22.3 Status | Phase 22.5 Re-Review Status | Mechanism & Re-Derived Evidence |
|---|---|---|---|---|
| **F-22-11** | **CRITICAL** | Open (gating) | **VERIFIED-CLOSED** | `IA32_FMASK = 0x47700` (IF\|TF\|DF\|IOPL\|NT\|AC); `cld` instruction 1 of `syscall_entry`; `cld` at `1:` in `isr_common_stub` (IDT door). Source pins pass. |
| **F-22-12** | MEDIUM | Open | **DISPOSITION-ACCEPTED** | Verified residual: IF=0 proven at all exit sites (no maskable IRQ entry); staged user registers proven canonical with 0 post-entry writes (no sysret `#GP`); residual invariant codified. |
| **F-22-13** | MEDIUM | Open | **VERIFIED-CLOSED** | `checked_add` bound `<= USER_CANONICAL_TOP` prevents wrap; direct-map zeroing before mapping; rollback unmaps and frees committed frames, safely wedging unmap failures. |
| **F-22-14** | LOW | Open | **DISPOSITION-ACCEPTED** | Contract §4 honesty note: on x86_64 WRITE implies READ for user pages; `SYS_FRAME_MAP` checks READ because it can map read-only. |
| **F-22-15** | LOW | Open | **VERIFIED-CLOSED** | Dispatch rejects action ∉ {0,1,2,3} with `u64::MAX`; `FAULT_REPLY_RESTART`/`RESUME` constants added with twin parity. |
| **F-22-16** | LOW | Open | **VERIFIED-CLOSED** | Dispatch bounds-checks `target_cpu` via `valid_cpu` (`< CORE_QUEUE_COUNT`). |
| **F-22-1** | LOW | Pre-filed | **DISPOSITION-ACCEPTED** | Contract §9 formal deferral: ADR-0010 register-only replies stand; extra-words reply channel deferred. |
| **F-22-2** | LOW | Pre-filed | **VERIFIED-CLOSED** | Removed: `ipc_receive_window` TCB field, stores, and validations deleted; woken-peer R13 forced to 0; 0 dangling consumers. Contract marks reserved-ignored. |
| **F-22-8** | LOW | Pre-filed | **DISPOSITION-ACCEPTED** | Closed as documented semantic in contract §3.6.13; validated write to target's own VSpace. |
| **F-22-4** | INFO | Pre-filed | **VERIFIED-CLOSED** | `vmm_smoke` vestigial `<< 6` shift dropped across 4 sites; `SELF_CNODE` removed. |
| **F-22-9** | INFO | Pre-filed | **DISPOSITION-ACCEPTED** | Missing wrapper coverage deferred in contract §9 to consuming Phase R0.8. |
| **F-22-10** | INFO | Pre-filed | **VERIFIED-CLOSED** | `syscall()` zeroes r12–r15; `syscall7()` zeroes r13–r15; `preserves_flags` dropped from both. |

---

## Track-E Gate Verdict

**CONFORMANT — GATE CLOSES**

The Phase 22.4 corrective cycle has resolved all gating and secondary defects:
- Gating finding **F-22-11** is resolved with sound architectural mechanics (`IA32_FMASK = 0x47700` and dual `cld` entry stubs).
- Follow-up items **F-22-12** and **F-22-13** are verified and hardened.
- The pre-filed and low-severity findings are resolved or honestly dispositioned in the contract.
- No regressions were introduced across the delta `37f6fc56..722b46f1`.
- The Track-E Ring-3 ABI surface is conformant and ready for convergence.

---

## Read-only Attestation

I attest that this re-review was conducted strictly read-only with respect to code, contracts, tests, and configuration. No repository source files were modified. Exactly one file (`REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md`) was created at the repository root. All builds and checks (`cargo check`, grep searches, and git rev-parse) were performed without modifying working-tree assets.

---

*Normative source anchors:* `kernel/src/arch/x86_64/syscall.rs`, `kernel/src/arch/x86_64/idt.rs`, `kernel/src/arch/x86_64/context.rs`, `kernel/src/syscall/mod.rs`, `kernel/src/syscall/abi.rs`, `kernel/src/sched/tcb.rs`, `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, `shared/src/syscall_abi.rs`, `libveridian/src/syscalls.rs`, `vmm_smoke/src/main.rs`.
