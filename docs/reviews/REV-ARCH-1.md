# REV-ARCH-1 — review of a-arch-corr (audit-arch-1 corrective)

Lane: **arch-rev-1** — adversarial + fidelity review of merged
**a-arch-corr** (`corr/arch-1`, corrective `e497f52f`, merge
`126c9551`, reviewed at merge HEAD `126c9551`) against
`docs/audits/AUDIT-REPORT-ARCH-1.md`. Review lane: findings are
reported, never fixed — the only edits are this lane's own
`r_arch_rev1` pins, this report, one `## U-ledger` row, and the
sidecar. Branch `review/arch-1`; base `hoplite/parion-f1e092d0` @
`126c9551`.

Verdict: **REVISE** — 0 critical / 1 major / 2 minor / 3 notes
(compact `0c/1M/2m/3n`).

## Door census (per-CPU init paths, exception vectors, FPU-hold sites, ThreadState consumers)

Every CPU path that programs `IA32_GS_BASE` — `init_core` census
(`126c9551`):

| path | site | order after `mov gs` zeroing |
|------|------|------------------------------|
| BSP | `arch/x86_64/mod.rs:193-199` + `main.rs:1429` | `tss::init` → `gdt::init` → `idt::init` … `syscall::init` — GS MSR writes land after the only segment reload |
| AP legacy (`not r02b-i3ar2-linearizable`) | `smp.rs:1915-1924` | `tss::init_core` → `gdt::init_core` → `syscall::init_core` → `idt::load`; `ap_entry_64` zeroes `gs` at `:154` before Rust entry; nothing reloads a segment or rewrites the MSRs afterward |
| AP R2 (`r02b-i3ar2-linearizable`) | `smp.rs:2144-2147` | same canonical triple; `idt::load` only |

No hotplug/`init_core` path exists outside these three (grep census).

Every exception vector with a ring-3 reach — the park-or-halt census
(`interrupt_dispatch` `idt.rs:157-176` → `interrupts.rs`):

| vector | handler | ring-3 disposition post-corr |
|--------|---------|------------------------------|
| 0 #DE | `divide_error_handler` `:55` | `handle_user_fault` → park/forward |
| 1 #DB | `debug_handler` `:65-67` | **print + return — TF-set ⇒ per-instruction #DB serial-spam livelock** |
| 3 #BP | `breakpoint_handler` `:76-79` | print + return (log spam only, RIP advances) |
| 4 #OF | `overflow_handler` `:82-84` | print + return (`into` is #UD in long mode anyway) |
| 5 #BR | `bound_range_handler` `:87-92` | halt on ring-3 — `bound` is #UD in 64-bit mode, dead vector |
| 6 #UD | `invalid_opcode_handler` `:96-133` | `handle_user_fault` → park/forward |
| 8 #DF | `double_fault_handler` `:199` | halt — kernel-context, IST — correct |
| 10 #TS | `invalid_tss_handler` `:222-228` | halt on ring-3 — not reachable from CPL3 in practice |
| 11 #NP | `segment_not_present_handler` `:232-238` | **halt on ring-3 — reachable via `mov ds/es` a non-present descriptor if the GDT/LDT ever carries one** |
| 12 #SS | `stack_segment_handler` `:242-248` | halt on ring-3 — same conditional reach |
| 13 #GP | `general_protection_handler` `:321-374` | `handle_user_fault` → park/forward; **false arm (stale handler cap) → halt** |
| 14 #PF | `page_fault_handler` `:378-478` | `handle_user_fault` → park/forward; same false-arm halt |
| 16 #MF | `x87_fpu_handler` `:482-484` | halt on ring-3 — unreachable: `init_fpu` never sets CR0.NE (`context.rs:332-337`), x87 errors route to legacy IRQ13 |
| 17 #AC | `alignment_check_handler` `:488-494` | **halt on ring-3 — reachable: `popfq` sets AC at CPL3, then any misaligned access** |
| 19 #XM | `simd_fp_handler` `:505-510` | **halt on ring-3 — reachable: `ldmxcsr` unmasks at CPL3, then any faulting SSE op** |
| 20 #VE | `virtualization_handler` `:514-516` | halt — not produced by native ring-3 |

Every FPU-class instruction under a `CORE_QUEUES` hold:

| site | TS state at execution |
|------|------------------------|
| `scheduler.rs:3945` `fpu_save` (`ensure_fpu_saved_in_queue`) | bracketed `clear_ts`/`set_ts` :3944/:3946 ✓ |
| `interrupts.rs:165` `fpu_save` / `:172` `fpu_restore` (#NM) | `clear_ts()` at `:139` precedes the CQ lock at `:159` — no re-trap ✓ |
| `context.rs:367` `fninit` (`init_fpu`) | bring-up only, never under CQ ✓ |

No other `xsave`/`fxsave`/`xrstor`/`fn*`/`ldmxcsr` site exists under a
CQ hold (grep census of `fpu_save`/`fpu_restore`/`fpu_init`/`fninit`).

Every `match`-on-`ThreadState` consumer vs `Faulted` (=7, pre-existing
variant made reachable by this corrective):

| site | disposition of `Faulted` |
|------|--------------------------|
| `pick_next_inner` `scheduler.rs:1843` | `== Ready && !is_migrating` gate — never scheduled ✓ |
| timer drain match `scheduler.rs:2327-2347` | `_` → no spurious wakeup ✓ |
| `unblock_thread` `scheduler.rs:2818-2845` | `_` → stays parked ✓ |
| `suspend_thread` `scheduler.rs:3034` | `Faulted \| BlockedOnException → Suspended` explicit ✓ |
| fault-reply gate `scheduler.rs:3435-3439` | `!= Faulted && != BlockedOnException` → refuse; restart/resume/restart-at arms explicit ✓ |
| `delete_thread` `scheduler.rs:3681` | `Faulted` in the delete-allowed arm — purge :3591/:3619 + binding sweep :3605-3609 + `release_pending_exit` :3728 run identically to Dead (i-saga precedent) ✓ |
| `block_current` `scheduler.rs:2405-2411` | `Faulted` an accepted source state — `block_current(Faulted)` from Running parks ✓ |
| fastpath gates `arch/x86_64/syscall.rs:398/589` | `!= BlockedOnReceive` → refused ✓ |
| equality checks `syscall/mod.rs` ×44 / `sched/mod.rs` / `mm/tlb.rs:514` / `main.rs` | all `==`/`!=` specific-state — Faulted falls out of every arm correctly ✓ |

Every `regsel→IOWIN` sequence (`ioapic.rs` whole-file census):
`write_register`/`read_register` are called only inside
`without_interrupts(|| { let _guard = IOAPIC_LOCK.lock(); … })` —
`configure_irq_shaped` :157-163 (hi+lo in one hold), `mask` :175-181
(read-modify-write in one hold), `unmask` :193-199 — plus no external
caller of the raw `pub unsafe fn`s exists. Leaf lock: no
CAP_SPACE/CORE_QUEUES/BOUND_INTERRUPTS hold crosses an IOAPIC call
(`syscall/mod.rs:3060/3159/4510/5835/6592`, `abi.rs:671`,
`idt.rs:183`, `mod.rs:229/231` all reach it bare or before their
registry holds).

Every `validate_user_window` caller: `usercopy.rs:53` (`false`),
`:114` (`true`), `:322` (`true`) — complete; the gmem paths
(`gmem_map`/`gmem_map_range`/`provision_gmem_state`) map HPA→GPA into
EPT/NPT and never consult user-VA windows — nothing to plumb.

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| F-ARCH-REV-1-1 | **major** | `interrupts.rs:505-510` (`simd_fp_handler` print+`halt_loop`), `:488-494` (`alignment_check_handler`), `:65-67` (`debug_handler` return), `:232-248` (`segment_not_present_handler`/`stack_segment_handler`) | **The Faulted park covers only the four doors the audit named (#DE/#UD/#GP/#PF); the other ring-3-reachable exception vectors still kill or livelock the CPU.** `ldmxcsr` at CPL3 unmasks MXCSR bits 0-5 (default 0x1F80 masks all — `interrupts.rs:179-180` arms that mask only on the first-touch arm, and a thread can re-unmask at will): a following `divss`/`divps` by zero raises #XM → `simd_fp_handler` → `halt_loop` → CPU down. `popfq` sets AC at CPL3 → a misaligned `mov` raises #AC → `alignment_check_handler` → `halt_loop`. `popfq` sets TF → every instruction raises #DB → `debug_handler` prints and returns → the core is livelocked on serial output — availability-equivalent to a halt. #NP/#SS are conditional reaches (ring-3 `mov ds/es` against a non-present descriptor, needs a GDT/LDT entry to exist — none today, filed for the day one does). #MF is NOT reachable (CR0.NE never set — `context.rs:332-337` leaves bit 5 clear → legacy IRQ13) and #BR is a dead vector in long mode — recorded for completeness, not filed. The corrective's ledger row claims "`halt_loop` is unreachable from ring-3-caused faults" — true only for the four wired doors. | corrective owner — route #XM/#AC/#DB (and #NP/#SS behind the same gate) through `handle_user_fault` or park-or-forward them identically; the message vector is already carried (`frame.vector` reaches the handler message at `interrupts.rs:584`). |
| F-ARCH-REV-1-2 | minor | `scheduler.rs:4352-4355` (flush return discarded — a contended `THREADS[old_idx].try_lock` leaves `q.fpu_owner` standing); `arch/x86_64/syscall.rs:155-199,500` (the fastpath performs a real switch — `q.current = Some(receiver_idx)` — without `execute_switch`, so the flush never runs); no `fpu_owner` write anywhere on the delete path (`scheduler.rs:3591-3728` purges queues/bindings/pending-exit, never `q.fpu_owner`); `interrupts.rs:163-166` (`with_tcb_mut(last_idx)` then `fpu_save` into whatever occupies the slot) | **Stale `fpu_owner` lifecycle: the owner record survives fastpath switch-outs and contended-flush switch-outs, and `delete_thread` never clears it — a dead/reused slot can stay named as owner indefinitely while the owner CPU stays FPU-quiet.** Consequences: (a) remote `ensure_fpu_saved` refuses `SYS_TCB_MIGRATE`/`SYS_SET_AFFINITY` (`scheduler.rs:3247` "thread FPU state is busy", `:3131` same) until the owner CPU's next #NM or switch-out — a fail-closed but unbounded refusal window; (b) after owner-delete + slot recycle, the next #NM's `fpu_save` writes a dead thread's stale live registers into the NEW occupant's `fpu_state` — semantically wrong though observationally inert today (`Tcb::new` sets `fpu_init=false` `:543`, so a fresh occupant's first #NM takes the `fninit` arm `:174-181` and never reads the polluted buffer — the pollution propagates only if the occupant's `fpu_init` were already true). The claim "a live owner record never survives a switch" is false on the fastpath arm (the comment acknowledges only the "contended try-lock" case — `scheduler.rs:4349-4351`). | corrective owner — clear `q.fpu_owner` (under its own queue's lock) in `delete_thread`, and either flush-or-fence the fastpath switch or document the fastpath exception in the claim. |
| F-ARCH-REV-1-3 | minor | `interrupts.rs:559-581` (park only on `fault_handler.is_none()`), `:602-604` + `:662` (`with_endpoint_mut` → `None` → `return false`), `cap/space.rs:1517-1520` (`cap_usable` = slot generation match + CDT edge validity — a revoked cap or freed endpoint fails it), callers' `halt_loop` (`interrupts.rs:61`, `:133`, `:374`, `:478`) | **A registered-but-dead handler still kills the CPU: the `Some` arm resolves the retained `fault_handler` cap through `cap_usable` — a revoked cap edge or freed endpoint yields `None` → `handle_user_fault` returns false → the caller's `halt_loop`.** The park arm keys on *absence* of the cap, not on the send actually landing. Reachable through ordinary capability lifecycle: supervisor registers a handler via `SYS_TCB_SET_FAULT_HANDLER` (`syscall/mod.rs:2354-2388` — the cap is validated Endpoint+WRITE at set time but stored as a copy), then the endpoint is freed or the cap's derivation edge is revoked — the next ring-3 fault in the domain bricks the executing CPU, exactly F-ARCH-1-4's consequence on a narrower trigger. The comment at `interrupts.rs:599-601` already names the stale-cap arm ("falls back to the default handler") — the fallback is `halt_loop`. | corrective owner — the `None` outcome of `with_endpoint_mut` should take the same park arm as `is_none()` (or a refused send should park identically). |
| F-ARCH-REV-1-4 | note | `context.rs:435-443` (`set_ts`: `mov rax, cr0` / `or rax, 8` / `mov cr0, rax` with `options(nomem, nostack, preserves_flags)`) | **`preserves_flags` is false: `or` writes SF/ZF/PF.** The block tells LLVM EFLAGS survives it — a flag-dependent branch sunk across an inlined `set_ts()` could read the `or`'s flags. Today's callers are statement-level (no observed miscompile — latent contract violation in the new asm). | corrective owner — drop `preserves_flags` (or `pushfq`/`popfq` around the `or`). |
| F-ARCH-REV-1-5 | note | `ioapic.rs:50/:58` (`pub unsafe fn write_register`/`read_register`) | **The serialized-pair invariant rests on doc'd caller discipline: the raw regsel→IOWIN primitives remain `pub`, so any future direct caller bypasses `IOAPIC_LOCK` silently.** Today the whole-file census shows zero external callers — filed as the encapsulation nit it is. | corrective owner — `pub(crate)` the primitives, or wrap them in a `RegselGuard` type the lock returns. |
| F-ARCH-REV-1-6 | note | claim text in the `a-arch-corr` ledger row (`TRACK-U-NATIVE-USERLAND.md:456`) vs `syscall.rs:155-199`; recount cells | **Claim-vs-code precision:** "a live owner record never survives a switch into migration reach" — false on the SYS_CALL/SYS_REPLY_RECV fastpath (the asm switch updates `q.current`, `active_on_cpu`, CR3 and RSP without `execute_switch`; the comment acknowledges only the try-lock case). Recount cells re-derived at the merge head: `248 .rs / 143,215 LoC / 558 lexical unsafe / 133 asm!` — matches the merge commit's record; the corrective's own `142,690` at its branch head is honest (+525 net = the mem-r1/virt-rev lanes merged between `e497f52f` and `126c9551`). No evidence inflation found. | architect — wording-only; optionally re-anchor the claim to "the slowpath switch". |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-ARCH-1-1 (TSS→GDT→syscall-MSR canonical order on every CPU path) | **VERIFIED** | All three bring-up paths program `IA32_GS_BASE`/`IA32_KERNEL_GS_BASE` after `gdt::init_core`'s `mov gs` reload: BSP `mod.rs:193-199`+`main.rs:1429`; legacy AP `smp.rs:1915-1921`; R2 AP `smp.rs:2144-2146` — with `// F-ARCH-1-1 (a-arch-corr)` markers at both AP sites explaining the ordering constraint verbatim. Trampoline `ap_entry_64` zeroes `gs` at `smp.rs:154` before Rust entry. Nothing reloads a segment register or the GS MSRs afterward on any path (`lidt`, LAPIC/timer setup, `sti` only). No hotplug/`init_core` caller outside the census. `syscall::init_core` `:58-61` writes both MSRs guarded `cpu_id >= 4`. |
| F-ARCH-1-2 (in-hold `fpu_save` bracketed `clear_ts`/`set_ts`) | **VERIFIED** | `ensure_fpu_saved_in_queue` `scheduler.rs:3944-3946` — `clear_ts(); fpu_save(&mut entry.tcb.fpu_state); set_ts();` inside the held CQ; the only other CQ-held FPU ops are the #NM handler's, which runs `clear_ts()` at `interrupts.rs:139` BEFORE taking the queue lock at `:159` — no self-deadlock and no unbracketed FPU instruction under TS=1 in a CQ hold (grep census: `xsave`/`fxsave`/`xrstor`/`fninit`/`ldmxcsr` sites are `:3945`, `:165`, `:172`, `:176`, `:180`, `context.rs:367` only). New `set_ts` `context.rs:435-444` (+1 unsafe, +1 asm — accounted in the recount). `preserves_flags` nit filed F-ARCH-REV-1-4. |
| F-ARCH-1-3 (same-CPU guard + switch-out owner flush) | **VERIFIED with F-ARCH-REV-1-2** | Guard: `ensure_fpu_saved_in_queue` `scheduler.rs:3933` refuses `current_cpu_index() != cpu_id` — a remote CPU can never write a migrated TCB's saved area; both call doors fail closed (`set_affinity` :3131 → "thread FPU state is busy during affinity migration"; `migrate_thread_core` :3247 → same; in-queue `reschedule_current_inner` :1927 aborts the remote placement and re-queues; pull-task IPI :4498 runs on the owner CPU so the guard passes). Flush: `execute_switch` `scheduler.rs:4352-4355` runs `ensure_fpu_saved_in_queue(&mut q, cpu, old_idx)` after the `cpu >= 4` guard and before the GS wrmsr/CR3/`switch_to` — `switch_to` `scheduler.rs:4406` is the only switch call site on the slowpath. Every `execute_switch` caller runs under `disable_interrupts` (:2248/:2388/:2429/:3052/:3846). Residue: the flush's return is discarded (contended try-lock leaves the record), the fastpath asm switch bypasses `execute_switch` entirely, and `delete_thread` never clears `q.fpu_owner` — F-ARCH-REV-1-2. |
| F-ARCH-1-4 (`ThreadState::Faulted` park replaces `halt_loop` on handlerless ring-3 faults) | **VERIFIED-AT-CLAIMED-SHAPE on the four wired doors, with F-ARCH-REV-1-1/-3** | `handle_user_fault` `interrupts.rs:530-664`: `cs&3!=3` gate :532 (kernel faults still false → halt, as intended); `fault_snapshot` written at :541-551 BEFORE handler resolution (covers park + stale-cap + forward arms); `fault_handler.is_none()` → serial note + `block_current(ThreadState::Faulted)` :570-579 → `true`; handler present → `with_endpoint_mut` send :602 → `Delivered` arm `commit_pending_ipc`+`unblock_thread(receiver)` then `block_current(Faulted)` :655; `Blocked` arm (sender queued via `ep.send` `endpoint.rs:1141-1146`, `blocked_on=Endpoint` bound) → `block_current(Faulted)` :659 → `true`. The parked thread cannot hide a registered-handler fault — every `Some` arm forwards first. State-machine totality verified (census above): never schedulable (`pick_next_inner` Ready-gate), delete/suspend/fault-reply/timer/unblock arms all explicit or correctly `_`-refused; queued-Faulted senders still deliver, and `delete_thread` purges their queue link + sweeps bindings + releases pending-exit identically to Dead (i-saga precedent holds). `Faulted` itself is pre-existing (`tcb.rs:30`, commit `29cb8798`) — the corrective only adds the reachability. Residue: unwired vectors #DB/#AC/#XM/#NP/#SS (F-ARCH-REV-1-1); stale/dead handler cap `None` arm → halt (F-ARCH-REV-1-3). |
| F-ARCH-1-5 (`IOAPIC_LOCK` inside `without_interrupts` on every regsel→IOWIN) | **VERIFIED** | `ioapic.rs:26` `static IOAPIC_LOCK: Mutex<()>`; the raw primitives are called only inside `without_interrupts(|| { let _guard = IOAPIC_LOCK.lock(); … })` closures — `configure_irq_shaped` :157-163 (both RTE dwords in one hold), `mask` :175-181 and `unmask` :193-199 (read→modify→write in one hold). External-call census: `idt.rs:183` (ISR — IF already 0, `without_interrupts` no-ops, lock gives cross-CPU exclusion), `mod.rs:229/231`, `abi.rs:671`, `syscall/mod.rs:3060/3159/4510/5835/6592` — none taken under CAP_SPACE or CORE_QUEUES or BOUND_INTERRUPTS (the :5835 reap masks BEFORE its CAP_SPACE hold; `abi.rs` evicts outside BOUND_INTERRUPTS). Leaf lock, no nesting edge vs CAP_SPACE/CORE_QUEUES. Latent encapsulation nit filed F-ARCH-REV-1-5. |
| F-ARCH-1-6 (all-4-slot `usercopy_redirect_target` scan) | **VERIFIED** | `interrupts.rs:263-277` iterates `CPU_LOCAL` (all four entries) for `recover!=0 && start<=rip<end`; the armed values are universal kernel code addresses so the source CPU's abandoned window legitimately covers a migrated fault. Callers `#GP` :337 and `#PF` :417 consult it before `handle_user_fault`. The arm/disarm writes stay `gs:[16]/[96]/[104]` on the *executing* CPU (`usercopy.rs`) — the source residue is harmless (window only names the movsb block). |
| F-ARCH-1-7 (phantom `tick % 50` IRQ1 deleted) | **VERIFIED** | `timer.rs` — the `if cpu == 0 && tick % 50 == 0 { trigger_hardware_interrupt(1) }` block is gone (comment marker :90-92 records the removal); code-scan shows zero `trigger_hardware_interrupt` call sites in `timer.rs`. Real dispatch intact: `idt.rs:184` (INTx band) and `:196` (MSI band). |
| F-ARCH-1-8 (per-level U/S + leaf WRITABLE with `for_write`) | **VERIFIED** | `usercopy.rs:249-311` `validate_user_window(user_ptr, len, for_write)` — `vmm.inspect_page` walks each level; `levels_user` requires `PageFlags::USER` on every `[pml4e, pdpte, pde, pte]` :287-295; `for_write && leaf & WRITABLE != WRITABLE → NotWritable` :296-303. All three callers plumb direction correctly: `copy_from_user` :53 `false`, `copy_to_user` :114 `true`, `validate_optional_user_output` :322 `true` (SYS_RECV out-buffer door `syscall/mod.rs:464`). `copy_to_user_in_vspace` keeps its own `REQUIRED_LEAF_FLAGS` hold `usercopy.rs:219`. `translate` stays PRESENT-only as a pure query — consistent with the claim. gmem paths don't consult user-VA windows (HPA→GPA) — nothing missed. |
| F-ARCH-1-9 (CLGI leads `svm_vmrun_stub`) | **VERIFIED** | `svm.rs:1416` `.byte 0x0f, 0x01, 0xdd` (CLGI) is the stub's first instruction; exit path `VMSAVE guest` :1465 → `VMLOAD host` :1467 → `.byte 0x0f, 0x01, 0xdc` (STGI) :1468 — CLGI→VMSAVE→VMLOAD→VMRUN→exit→VMLOAD→STGI is one GIF-atomic transaction vs NMI/#MC. |
| A-ARCH-1-1..5 note dispositions | **VERIFIED** | A-1 (ring-3 GS=CPU_LOCAL leak) closed by the same ordering — GS bases land after the last segment reload on every path. A-2 (CQ→THREADS in interrupt context) documented in-place — the try_lock is the standing ABBA break, unchanged. A-3 (unbounded PIT-calibration spin), A-4 (unchecked dying-path stack derefs), A-5 (guard-less BSS stacks) recorded as carried notes — none need a wire change. |
| Evasion hunt | **CLEAR** | No `#[allow]`/`cfg`/`debug_assert` smuggling in the corrective diff; the re-aimed `r_arch_audit1` ×9 assert post-fix truth (never bug-presence — "Re-aim (a-arch-corr)" markers present). Claim-vs-code: the `None`-park and TS-bracket claims are verbatim-true on their stated doors; the two over-scoped claims ("never survives a switch", "`halt_loop` unreachable from ring-3 faults") are filed F-ARCH-REV-1-2/-1-1/-1-6 as claim-shape gaps, not evidence inflation. Recount cells re-derived: 248 / 143,215 / 558 / 133 — both recorded heads are honest. |

## Residuals carried forward (pre-existing, corrective-adjacent)

Recorded for the ledger — none introduced by this corrective; each sits
on a surface the corrective touched:

- The uncovered ring-3 exception doors (#DB/#AC/#XM/#NP/#SS) —
  F-ARCH-REV-1-1; the halt behavior there predates the corrective.
- The `fpu_owner` record's missing delete-time clear and the fastpath
  bypass — F-ARCH-REV-1-2; the record's lifecycle predates the
  corrective (the flush narrowed but did not close it).
- The stale-cap `None` arm's `return false` — F-ARCH-REV-1-3;
  `cap_usable`'s refusal contract is pre-existing REV-01 machinery.
- Carried audit notes A-ARCH-1-2..A-5 remain as the corrective
  dispositioned them (documented/carried, no wire change).
- `commit_pending_ipc` refusal drops a fault-forward delivery but the
  refused receiver's timeout/drain machinery owns its wakeup — the
  sch-family commit discipline, unchanged by this corrective.

## Evidence record

- F-ARCH-REV-1-1 anchors (verbatim at `126c9551`): `interrupts.rs:505-510`
  `simd_fp_handler` → `halt_loop()` at `:510`; `:488-494`
  `alignment_check_handler` → `halt_loop()` at `:494`; `:65-67`
  `debug_handler` print+return (TF livelock); `:232-248`
  `segment_not_present_handler`/`stack_segment_handler` → `halt_loop()`;
  dispatch table `idt.rs:157-176`; reachability knobs `context.rs:332-337`
  (CR0.NE never set → #MF dead), `interrupts.rs:179-180` (default MXCSR
  0x1F80 — user-rewritable via `ldmxcsr`).
- F-ARCH-REV-1-2 anchors: `scheduler.rs:4352-4355` discarded return;
  `syscall.rs:155-199` fastpath switch (`mov cr3` :170, `mov rsp` :173,
  `sysretq` :199) with `q.current = Some(receiver_idx)` at `:500` — no
  `execute_switch`; `fpu_owner` writes only at `scheduler.rs:3949` /
  `interrupts.rs:186`/`:194` — `delete_thread` `scheduler.rs:3591-3728`
  touches queue links, bindings, pending-exit, never `fpu_owner`;
  fresh-slot `fpu_init=false` `tcb.rs:543` (why the pollution is inert
  today); refusal doors `scheduler.rs:3247`/`:3131`.
- F-ARCH-REV-1-3 anchors: `interrupts.rs:559-581` `is_none()`-only park;
  `:602-604` `with_endpoint_mut`; `:662` `None => false`; `cap/space.rs:1517-1520`
  `cap_usable`; `cap/space.rs:7993-8003` `with_endpoint_mut`; callers'
  `halt_loop` at `:61`/`:133`/`:374`/`:478`.
- F-ARCH-REV-1-4 anchors: `context.rs:437-442`.
- F-ARCH-REV-1-5 anchors: `ioapic.rs:50`/`:58` `pub unsafe fn`.
- F-ARCH-REV-1-6 anchors: ledger row `TRACK-U-NATIVE-USERLAND.md:456`;
  merge-commit recount vs branch-head recount both recorded
  (142,690 → 143,215, +525 = mem-r1 + virt-rev lane content).
- Verified-fix anchors: `smp.rs:1915-1921`/`:2144-2146`,
  `mod.rs:193-199`, `main.rs:1429`, `scheduler.rs:3926-3954`,
  `scheduler.rs:4352-4355`, `interrupts.rs:137-196`, `:530-664`,
  `:263-277`, `ioapic.rs:157-199`, `timer.rs:90-92`, `usercopy.rs:249-311`,
  `svm.rs:1416`/`:1465-1468`, `tcb.rs:30`, `endpoint.rs:1141-1146`,
  `scheduler.rs:2405-2411`/`:2818-2845`/`:3034`/`:3435-3439`/`:3681`/`:1834-1858`.
- Pin coverage: `r_arch_rev1.rs` — report exists + verdict shape; each
  F-ARCH-REV-1-N anchor asserted on source; per-fix verdict anchors;
  no-ghost (finding ids, severities, and disposition text consistent
  with the table); `| arch-rev-1 |` ledger END + sidecar fields; its
  successor-family whitelist admits `| arch-` for the next arch-* lane.
  Prior lanes' whitelist pins are untouched (review lanes never edit
  another lane's pins): the scans that reject `| arch-rev-1 |` after
  their own row are the standard lane fallout, recorded verbatim in
  the sidecar — the next corrective's re-aim owns them.
- Gates: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml`
  and `tools/check-abi-freeze.sh` — verbatim output in
  `kernel/logs/solo-integration/arch-rev-1.cmd.txt`. TCG-only evidence;
  the concurrency/config classes (AP-order, torn regsel, cross-CPU FPU)
  a single-CPU TCG leg cannot express are mechanism-pinned at source.
