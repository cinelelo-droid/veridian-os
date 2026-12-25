//! # VeridianOS Syscall ABI
//!
//! Canonical definitions for system call numbers, capability types,
//! capability rights, and IPC message layout. This module is the single
//! source of truth shared by both the kernel and userland.
//!
//! **UNSTABLE (ARCH-DECISION-2 §5):** no stability promise before
//! Phase 8/9. INV-POSIX (§4): POSIX verbs live only in user-space
//! libraries. Components are spawned by the boot consumer, never by a
//! syscall (no SYS_SPAWN). The kernel dispatch twin is
//! `kernel/src/syscall/abi.rs` — the `abi_gates` drift test keeps both
//! in sync.
//! ## Register Convention (x86_64 `syscall`)
//!
//! | Register | Purpose             |
//! |----------|---------------------|
//! | RAX      | syscall number      |
//! | RDI      | arg1                |
//! | RSI      | arg2                |
//! | RDX      | arg3                |
//! | R10      | arg4                |
//! | R8       | arg5                |
//! | R9       | arg6 (extended ABI) |
//! | R12      | arg7 (extended ABI) |
//! | R14      | IPC `RecvOutput` out-ptr (RECV/CALL/REPLY_RECV) |
//! | R15      | IPC deadline — absolute instant in µs on `sched_now_us` (SEND/RECV/CALL/REPLY_RECV; 0 = forever; IPC Fase 5) |
//! | RAX (out)| return value        |
//!
//! ## Error Convention
//!
//! All syscalls return `u64::MAX` (`0xFFFF_FFFF_FFFF_FFFF`) on failure.
//! On success, the return value is syscall-specific (typically 0, or a
//! meaningful result like a provisioned address or TID).
//!
//! ## Per-Syscall Register Map
//!
//! | Syscall | RDI | RSI | RDX | R10 | R8 | R9 | R12 | Returns |
//! |---|---|---|---|---|---|---|---|---|
//! | `SYS_YIELD` | — | — | — | — | — | — | — | 0 |
//! | `SYS_SEND` | ep_cptr | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | 0 / MAX |
//! | `SYS_RECV` | ep_cptr | — | reserved† | — | — | — | — | word0 / MAX |
//! | `SYS_RETYPE` | ut_cptr | dest_cptr | obj_type | size_bits | count | — | — | 0 / MAX |
//! | `SYS_PRINT` | str_ptr | str_len | — | — | — | — | — | 0 / MAX |
//! | `SYS_THREAD_ID` | — | — | — | — | — | — | — | tid / MAX |
//! | `SYS_THREAD_ARG0` | — | — | — | — | — | — | — | arg0 / MAX |
//! | `SYS_CNODE_COPY` | src_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_MAP` | fr_cptr | vaddr | flags | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_UNMAP` | fr_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_PROTECT` | fr_cptr | flags | — | — | — | — | — | 0 / MAX |
//! | `SYS_CSPACE_ROOT_RADIX` | — | — | — | — | — | — | — | bits / MAX |
//! | `SYS_TCB_BIND_CURRENT` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_SET_PRIORITY` | tcb_cptr | priority | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_BIND_THREAD` | tcb_cptr | tid | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_SUSPEND` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_RESUME` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_CONFIGURE` | tcb_cptr | entry | stack† | vspace‡ | cspace§ | — | — | stack¶ / 0 / MAX |
//! | `SYS_TCB_START` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_CREATE` | tcb_cptr | arg0 | — | — | — | — | — | tid / MAX |
//! | `SYS_TCB_DELETE` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_CNODE_MINT` | src_cptr | dest_cn | dest_slot | rights | badge | — | — | 0 / MAX |
//! | `SYS_CNODE_MOVE` | src_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_CNODE_REVOKE` | tgt_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_SIGNAL` | notif_cptr | ignored | — | — | — | — | — | 0 / SYS_ERR_NOTIFICATION_UNBADGED |
//! | `SYS_WAIT` | notif_cptr | — | — | — | — | — | — | word / MAX |
//! | `SYS_TCB_SET_FAULT_HANDLER` | tcb_cptr | ep_cptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_FAULT_REPLY` | tcb_cptr | action | (varies) | (varies) | (varies) | (varies) | (varies) | 0 / MAX |
//! | `SYS_TCB_FAULT_GET_SNAPSHOT` | tcb_cptr | out_ptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_VSPACE_CREATE` | — | — | — | — | — | — | — | pml4 / MAX |
//! | `SYS_VSPACE_MAP_FRAME` | fr_cptr | vspace_phys | vaddr | flags | — | — | — | 0 / MAX |
//! | `SYS_IOPORT_ENABLE` | tcb_cptr | ioport | — | — | — | — | — | 0 / MAX |
//! | `SYS_INTERRUPT_BIND` | intr_cptr | notif_cptr | badge | — | — | — | — | 0 / MAX |
//! | `SYS_CALL` | ep_cptr | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | reply word0 / MAX |
//! | `SYS_REPLY_RECV` | ep_cptr | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | next word0 / MAX |
//! | `SYS_REPLY` | — | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | 0 / MAX |
//! | `SYS_POLICY_INJECT` | policy_cptr | rules_ptr | tcb_cptr | — | — | — | — | 0 / MAX |
//! | `SYS_IRQ_ACK` | intr_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_MIGRATE` | policy_cptr | tid | cpu | tcb_cptr | — | — | — | 0 / MAX |
//! | `SYS_SET_AFFINITY` | tcb_cptr | cpu_mask | — | — | — | — | — | 0 / MAX |
//! | `SYS_VSPACE_MAP_ANON` | vaddr | size | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_SETUP_QUEUE` | dev_cptr | queue_idx | queue_size | desc_iova | avail_iova | used_iova | — | notify_off / MAX |
//! | `SYS_VIRTIO_NOTIFY` | dev_cptr | queue_idx | — | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_READ_ISR` | dev_cptr | — | — | — | — | — | — | isr / MAX |
//! | `SYS_VIRTIO_GET_STATUS` | dev_cptr | — | — | — | — | — | — | status / MAX |
//! | `SYS_VIRTIO_SET_STATUS` | dev_cptr | status | — | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_DMA_MAP` | dev_cptr | vaddr | len | perms | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_DMA_UNMAP` | dev_cptr | iova | len | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_BIND` | cnode_cptr | slot | rights | handle | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_ROUNDTRIP_RESULT` | cap_cptr | verdict | used_idx | checksum | — | — | — | 0 / MAX |
//! | `SYS_PROCESS_EXIT` | code†† | — | — | — | — | — | — | noreturn / MAX |
//! | `SYS_VM_CREATE` | auth_cptr | dest_cn | dest_slot | backend_hint | — | — | — | backend / MAX |
//! | `SYS_VCPU_CREATE` | vm_cptr | dest_cn | dest_slot | — | — | — | — | idx / MAX |
//! | `SYS_VCPU_RUN` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_VCPU_PAUSE` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_VCPU_KICK` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_GMEM_MAP` | gmem_cptr | frame_cptr | gpa | perms | — | — | — | 0 / MAX |
//! | `SYS_GMEM_MAP_RANGE` | gmem_cptr | win_cn | gpa_base→pages | perms | pages | slot0 | — | 0 / MAX |
//! | `SYS_GMEM_MAP_IOMEM` | gmem_cptr | iomem_cptr | gpa | perms | — | — | — | 0 / MAX |
//! | `SYS_GMEM_UNMAP` | gmem_cptr | gpa | — | — | — | — | — | 0 / MAX |
//! | `SYS_VM_INJECT_INTERRUPT` | vm_cptr | vector | — | — | — | — | — | 0 / MAX |
//! | `SYS_VM_SET_MSR_INTERCEPT` | vm_cptr | msr | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VM_SET_IO_INTERCEPT` | vm_cptr | port | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VM_DERIVE_GMEM` | vm_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_DOMAIN_CREATE` | auth_cptr | dest_cn | dest_slot | — | — | — | — | domain id / MAX |
//! | `SYS_DMA_DOMAIN_QUIESCE` | domain_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_MAP` | domain_cptr | iova | frame_cptr | len | perms | — | — | 0 / MAX |
//! | `SYS_DMA_UNMAP` | domain_cptr | iova | len | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_ATTACH_DEVICE` | domain_cptr | — | — | — | dev_cptr | — | — | 0 / MAX |
//! | `SYS_DMA_DETACH_DEVICE` | domain_cptr | — | — | — | dev_cptr | — | — | 0 / MAX |
//! | `SYS_DMA_DOMAIN_GETFAULT` | domain_cptr | — | — | — | — | — | — | 0 (RSI=reason RDX=iova R10=attach id) / MAX |
//! | `SYS_DEVICE_CLAIM` | target | dest_cn | base_slot | access | anchor_slot | — | — | 0 (RDX=claim_gen) / MAX |
//! | `SYS_VCPU_REGS` | vcpu_cptr | op | reg_id | val_in | — | — | — | 0 (RDX=value, ops 0/3) / MAX |
//! | `SYS_VCPU_SREGS` | vcpu_cptr | op | sreg_id | val_in | — | — | — | 0 (RDX=value, op 0) / MAX |
//! | `SYS_DEVICE_CFG` | dev_cptr | offset | dir | value | — | — | — | 0 (RDX=dword, dir 0) / MAX |
//! | `SYS_INTERRUPT_MSI_BIND` | dev_cptr | tbl_idx | notif_cptr | badge | out_slot | — | — | 0 (RDX=msg addr, R8=msg data) / MAX |
//! | `SYS_SHAREDFRAME_DMA_BIND` | sf_cptr | domain_cptr | bind_perms | — | — | — | — | 0 / MAX |
//! | `SYS_SHAREDFRAME_DERIVE` | gmem/sf_cptr | dest_cn | dest_slot | gpa_base | len_pages | — | — | 0 / MAX |
//! | `SYS_SHAREDFRAME_MAP` | sf_cptr | vspace (0=own) | user_vaddr | map_flags | page_idx | — | — | 0 (RDX=hpa) / MAX |
//! | `SYS_SHAREDFRAME_UNMAP` | sf_cptr | — | — | — | — | — | — | 0 (RDX=removed) / MAX |
//! | `SYS_SHAREDFRAME_PROTECT` | sf_cptr | gpa_base | rights | — | — | — | — | 0 (RDX=protected) / MAX |
//! | `SYS_SHAREDFRAME_DMA_PROGRAM` | sf_cptr | dev_cptr | 0 | — | — | — | — | 0 (RDX=programmed) / MAX |
//! | `SYS_SHAREDFRAME_DMA_UNBIND` | sf_cptr | 0 | — | — | — | — | — | 0 (RDX=drained) / MAX |
//! | `SYS_SHAREDFRAME_DMA_WIDEN` | sf_cptr | widen_perms | 0 | — | — | — | — | 0 (RDX=replanted) / MAX |
//! | `SYS_IRQ_CONTROL` | intr_ctl_cptr | vector | notif_cptr | badge | — | out_slot | — | 0 / SYS_ERR_IRQ_* |
//! | `SYS_TCB_BIND_NOTIFICATION` | tcb_cptr | notif_cptr (0=unbind) | — | — | — | — | — | 0 / MAX |
//! | `SYS_VM_RESET` | vm_cptr | — | — | — | — | — | — | 0 (RDX=generation) / SYS_ERR_VM_* |
//! | `SYS_VM_VCPU_INIT` | vm_cptr | target_table_slot | phase (0 INIT, 1 SIPI-release) | reserved | reserved | reserved | reserved | 0 / SYS_ERR_VM_* |
//!
//! CALL/REPLY_RECV additionally take R14=receive out-ptr and R15=deadline
//! (see the convention table); CALL's R13 and REPLY_RECV's R8 are
//! reserved-ignored. Reserved rows take no args: 67–69
//! return `SYS_ERR_DMA_UNSUPPORTED`. (Rows 72, 78, 79 armed at
//! A-30-1, A-D1-4, A-D1-3.)
//!
//! †† ADR-0013: `SYS_PROCESS_EXIT` RDI was reserved-ignored pre-freeze
//! (the arm reads no argument register); it now carries the caller's
//! exit code into the kernel-carried status word read by
//! `SYS_TCB_EXIT_STATUS`. `SYS_TCB_EXIT_STATUS` takes row 80 — the
//! first past the device/broker block (the `_` arm's domain) — as the
//! §8 amendment's additive allocation.
//!
//! A-D1-1: `SYS_SHAREDFRAME_DERIVE`/`_MAP`/`_UNMAP` take rows 81–83 —
//! contiguous additive allocations for the SharedFrame window
//! (capability minted as a GuestMemory CDT child; `MAP` installs one
//! page's PTE plus its paired bookkeeping records inside the
//! capability-space hold; `UNMAP` batch-sweeps installs under the
//! frame-teardown consult discipline).
//!
//! A-D1-2: `SYS_SHAREDFRAME_MAP`'s `map_flags` arg gains
//! `SHAREDFRAME_MAP_HUGE` (bit 3, previously refused as unknown) —
//! set, the page_index window position must be 2 MiB-aligned, the
//! whole 512-page extent must resolve contiguously into one live
//! 2 MiB frame inside the delegated window, and the caller vaddr
//! must be 2 MiB-aligned, installing ONE huge-PDE leaf plus the
//! same paired FrameMapping/SharedInstall records keyed at the leaf
//! base. Wire shape unchanged; flag absent ⇒ 4 KiB semantics
//! verbatim. UC/IoMem-backed extent still refused (relaxed at
//! A-D1-7). UC/IoMem delegations and nested/shadow sharing remain
//! deferred (the delegation half consumed at A-D1-7).
//!
//! A-D1-3: `SYS_SHAREDFRAME_DMA_BIND` takes row 79 — armed off the
//! reserved slot (the `SYS_DEVICE_RESERVED_79` name stays pinned as
//! an alias); a bound window's `MAP` installs each plant a
//! domain-side `DmaMapping` record (iova = installed GPA) so its
//! pages are DMA-visible under the domain's iommu context, and the
//! window's unmap/destroy cascades release the domain rows.
//!
//! A-D1-4: `SYS_SHAREDFRAME_PROTECT` arms reserved row 78 — the
//! demote-only rights door for the window page's live installs
//! (WRITE-holder-only; widening and EXEC refuse).
//!
//! A-D1-5: `SYS_SHAREDFRAME_MAP`'s `map_flags` arg gains
//! `SHAREDFRAME_MAP_1G` (bit 4, previously refused as unknown) —
//! set, the page_index window position must be 1 GiB-aligned, the
//! whole 262144-page extent must resolve contiguously into one live
//! 1 GiB frame inside the delegated window, and the caller vaddr
//! must be 1 GiB-aligned, installing ONE PDPT-PS leaf plus the
//! same paired FrameMapping/SharedInstall records keyed at the leaf
//! base. Mutually exclusive with `SHAREDFRAME_MAP_HUGE`. Wire shape
//! unchanged; flag absent ⇒ existing leaf semantics verbatim.
//! `SYS_SHAREDFRAME_DERIVE`'s `len_pages` bound lifts 1024 → 524288
//! so a 1 GiB leaf's extent fits the window (the A-D1-2 named
//! out-of-scope item consumed).
//!
//! A-D1-6: `SYS_SHAREDFRAME_DERIVE`'s source cptr (previously
//! GuestMemory-only) also admits a GRANT-held `SharedFrame` cap —
//! a window delegates a sub-window to its own delegatee. The child
//! span is confined inside the parent window's [gpa_base, gpa_end),
//! re-binds the parent's bound gmem verbatim (generation-exact),
//! re-checks the bound gmem's CURRENT committed coverage, and hangs
//! its CDT edge off the parent window cap — revocation cascades
//! gmem → window → nested window. Wire shape unchanged; a
//! GuestMemory source ⇒ A-D1-1 semantics verbatim. EPT/NPT-side
//! shadow sharing (installs into a guest's own second-level tables)
//! remains deferred.
//! A-D1-7: UC/IoMem-backed window installs — the A-D1-1 named
//! residual (UC/device-type memory outside guest-RAM) consumed. The
//! derive coverage gate and the map resolution go class-blind: a
//! UC-covered window derives, and a gpa resolving through a UC
//! interval installs with the interval's memory type (PWT|PCD
//! uncacheable, or the `FRAME_MAP_WC` PAT attribute — `PAT` on a
//! 4 KiB leaf, `PAT_LARGE` bit 12 on a PS leaf). The backing must
//! still be a live frame-registry object at the leaf base — `IoMem`
//! shares `TableId::Frame`, so a 4 KiB install inside a coarser
//! IoMem chunk refuses as before; a huge UC extent must be
//! uniformly UC and contiguous into one live 2 MiB object.
//! `SYS_SHAREDFRAME_PROTECT` re-derives the UC/WC attribute per
//! install on demote (recorded on `SharedInstall.uc`) instead of
//! re-arming write-back. Wire shape unchanged — no new row, flag
//! bit, or arg; refusal shapes are otherwise preserved.
//!
//! A-D1-8: `SYS_SHAREDFRAME_DMA_PROGRAM` takes row 84 — the additive
//! allocation past the SharedFrame block — wiring a dma-bound window
//! down onto hardware. The door extends the bound domain's authority
//! by the window's span, plants every live install's
//! `iova = gpa -> hpa` second-level row at the install's effective
//! perms, and re-programs the named VirtioDevice's context-table slot
//! under the domain's DID. The window records the device — later
//! `SYS_SHAREDFRAME_MAP` installs plant their SLPT twin at commit and
//! the unmap/destroy cascades drain it with the claim row.
//!
//! A-D1-9: `SYS_SHAREDFRAME_DMA_UNBIND` takes row 85 — the lifecycle
//! counterpart to row 84's program door. On a dma-bound window whose
//! bound domain is live and DID-stamped, the door unmaps every live
//! install's second-level twin off the domain (drain-by-record, an
//! absent twin a no-op) and clears the window's recorded device —
//! the F-IOMMU-1-3 stamped-domain refusal re-arms. The claim-ledger
//! rows and the device↔domain attachment stay (the binding's and the
//! attach/detach pair's lifecycles, not this door's). Idempotent —
//! an unprogrammed window returns 0 drained.
//!
//! never observes it.
//!
//! A-D1-10: `SYS_SHAREDFRAME_DMA_BIND`'s RDX arg (previously ignored)
//! becomes `bind_perms` — a domain-visibility rights word over
//! `DMA_PERM_READ | DMA_PERM_WRITE`. 0 reproduces the pre-amendment
//! semantics verbatim (each bound plant plants
//! `install_perms & (R | W)`); a nonzero word narrows each planted
//! row to `install_perms & bind_perms` — pure narrowing, never a
//! widening. Bits outside the mask refuse; an install the ceiling
//! empties refuses pre-commit; a same-domain re-bind with a strict
//! subset re-stamps the ceiling (identical stays idempotent; widening
//! or disjoint refuses). A demote via `SYS_SHAREDFRAME_PROTECT`
//! narrows the planted domain row in lockstep (empty drops the row).
//!
//! A-D1-11: row 84's program coverage widens to the whole bound
//! device-set — RSI names the anchor member (cap + liveness +
//! assignment gates verbatim), and the door programs EVERY device
//! carrying the bound DID's live assignment, stamping the bounded
//! set. A member's refusal fails the door typed with the window left
//! un-stamped (not transactional; the idempotent re-run completes the
//! remaining members). Wire shape byte-identical — same args, same
//! RAX/RDX contract, same refusal alphabet.
//!
//! A-D1-12: `SYS_SHAREDFRAME_DMA_WIDEN` takes row 86 — the additive
//! allocation past row 84 (row 85 is named for the unbind chain) —
//! the A-D1-10 named residual: widening a live bound window's
//! domain-visibility ceiling on its live binding. RSI =
//! `widen_perms` over the row-79 `DMA_PERM_READ | DMA_PERM_WRITE`
//! mask alphabet (0 ≡ `R | W` unrestricted). The compare is over
//! effective masks: identical ⇒ `Ok(0)` idempotent; a word that
//! drops a held bit — narrowing or disjoint — refuses before any
//! record moves (narrowing stays with row 79's installs-free
//! strict-subset re-bind). Else the recorded ceiling re-stamps
//! FIRST, every live install's claim row + window-side record widen
//! in lockstep to `install_perms & widen_perms` (the install's own
//! post-demote rights still cap the row), and the SLPT twin drains
//! + replants through the recorded device-set in the same hold.
//!
//! IPC-FASE2: `SYS_NBSEND` takes row 89 and `SYS_NBRECV` row 90 —
//! the non-blocking poll variants of SEND/RECV (row 88 is armed by
//! `SYS_IRQ_CONTROL`, A-EXP-IRQ-1, at the merged tip). Register
//! maps verbatim from the blocking doors (`R15` unused — the row
//! itself is the zero-timeout); a poll with no deliverable peer
//! returns `SYS_ERR_IPC_WOULD_BLOCK` (`u64::MAX - 25`, adjoined
//! under the `SYS_ERR_IRQ_*` band — `LAPSE_BAND_FLOOR` re-points
//! to it) without queuing, stamping, or marking the caller's TCB.
//! The head-receiver window veto applies identically
//! (`SYS_ERR_IPC_NO_RECV_SLOTS`); a buffered NBRECV still runs
//! the refused-sender sweep.
//!

//! ### `SYS_TCB_CONFIGURE` Notes
//!
//! - **†** `stack_top=0`: kernel auto-provisions a 4 KiB stack frame, returns provisioned top in RAX.
//! - **‡** `vspace_root=0`: keep the target's current VSpace root.
//! - **§** `cspace_cptr=0`: keep the target's current CSpace root.
//! - **¶** When auto-provisioning, RAX = provisioned stack top. When manual, RAX = 0.
//!
//! ### `SYS_TCB_FAULT_REPLY` Extended Args by Action
//!
//! | Action | RDX | R10 | R8 | R9 | R12 |
//! |---|---|---|---|---|---|
//! | `RESTART` (0) | — | — | — | — | — |
//! | `RESUME` (1) | — | — | — | — | — |
//! | `RESTART_AT` (2) | entry | — | — | — | — |
//! | `PATCH_CONTEXT` (3) | mask | rip | rsp | rflags | rax |
//! Freeze status: the syscall-ABI const twin — frozen at R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md`); new numbers, error codes, and cap types are amendment-gated (§8).

// ── Syscall Numbers ────────────────────────────────────────────────

pub const SYS_YIELD: u64 = 0;
pub const SYS_SEND: u64 = 1;
pub const SYS_RECV: u64 = 2;
pub const SYS_RETYPE: u64 = 3;
pub const SYS_PRINT: u64 = 4;
pub const SYS_THREAD_ID: u64 = 5;
pub const SYS_THREAD_ARG0: u64 = 6;
pub const SYS_CNODE_COPY: u64 = 7;
pub const SYS_FRAME_MAP: u64 = 8;
pub const SYS_FRAME_UNMAP: u64 = 9;
pub const SYS_FRAME_PROTECT: u64 = 10;
pub const SYS_CSPACE_ROOT_RADIX: u64 = 11;
pub const SYS_TCB_BIND_CURRENT: u64 = 12;
pub const SYS_TCB_SET_PRIORITY: u64 = 13;
pub const SYS_TCB_BIND_THREAD: u64 = 14;
pub const SYS_TCB_SUSPEND: u64 = 15;
pub const SYS_TCB_RESUME: u64 = 16;
pub const SYS_TCB_CONFIGURE: u64 = 17;
pub const SYS_TCB_START: u64 = 18;
pub const SYS_TCB_CREATE: u64 = 19;
pub const SYS_TCB_DELETE: u64 = 20;
pub const SYS_CNODE_MINT: u64 = 21;
pub const SYS_CNODE_MOVE: u64 = 22;
pub const SYS_CNODE_REVOKE: u64 = 23;
pub const SYS_SIGNAL: u64 = 24;
pub const SYS_WAIT: u64 = 25;
pub const SYS_TCB_SET_FAULT_HANDLER: u64 = 26;
pub const SYS_TCB_FAULT_REPLY: u64 = 27;
pub const SYS_TCB_FAULT_GET_SNAPSHOT: u64 = 28;
pub const SYS_VSPACE_CREATE: u64 = 29;
pub const SYS_VSPACE_MAP_FRAME: u64 = 30;
pub const SYS_IOPORT_ENABLE: u64 = 31;
pub const SYS_INTERRUPT_BIND: u64 = 32;
pub const SYS_CALL: u64 = 33;
pub const SYS_REPLY_RECV: u64 = 34;
pub const SYS_POLICY_INJECT: u64 = 35;
pub const SYS_IRQ_ACK: u64 = 36;
pub const SYS_TCB_MIGRATE: u64 = 37;
pub const SYS_SET_AFFINITY: u64 = 38;
pub const SYS_VSPACE_MAP_ANON: u64 = 39;
pub const SYS_VIRTIO_SETUP_QUEUE: u64 = 40;
pub const SYS_VIRTIO_NOTIFY: u64 = 41;
pub const SYS_VIRTIO_READ_ISR: u64 = 42;
pub const SYS_VIRTIO_GET_STATUS: u64 = 43;
pub const SYS_VIRTIO_SET_STATUS: u64 = 44;
pub const SYS_VIRTIO_DMA_MAP: u64 = 45;
pub const SYS_VIRTIO_DMA_UNMAP: u64 = 46;
pub const SYS_VIRTIO_BIND: u64 = 47;
pub const SYS_VIRTIO_ROUNDTRIP_RESULT: u64 = 48;
/// A3 (PLAN-PHASE7 7.3): self process exit (never returns on success).
pub const SYS_PROCESS_EXIT: u64 = 49;

// ── R0.5 common virtualization ABI (Phase 14) ──────────────────────────
//
// Capability-mediated Vm/Vcpu/GuestMemory lifecycle
// (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`). There is deliberately
// NO destroy syscall — teardown is capability-lifecycle behavior (R0.5 §9).
// Creation is authority-gated (§1.4): `SYS_VM_CREATE` requires a
// `CapType::VirtioDevice` grant whose `object_ref` names a
// kernel-registered virtualization-authority object (tagged `object_ref`,
// mint-once, kernel-provisioned — never retypeable from Untyped).
/// `Vm::create` — RDI=authority_cptr RSI=dest_cnode RDX=dest_slot
/// R10=backend_hint → backend kind (`VM_BACKEND_*`) / `MAX`.
pub const SYS_VM_CREATE: u64 = 50;
/// `Vcpu::create` — RDI=vm_cptr (WRITE) RSI=dest_cnode RDX=dest_slot →
/// vcpu table index / `MAX`.
pub const SYS_VCPU_CREATE: u64 = 51;
/// `Vcpu::run` — RDI=vcpu_cptr → `0` / `MAX` (VmExit reporting: 14.3).
pub const SYS_VCPU_RUN: u64 = 52;
/// `Vcpu::pause` — RDI=vcpu_cptr → `0` / `MAX` (14.3).
pub const SYS_VCPU_PAUSE: u64 = 53;
/// `GuestMemory::map` — RDI=gmem_cptr RSI=frame_cptr RDX=gpa R10=perms →
/// `0` / `MAX` (14.2).
pub const SYS_GMEM_MAP: u64 = 54;
/// `GuestMemory::unmap` — RDI=gmem_cptr RSI=gpa → `0` / `MAX` (14.2).
pub const SYS_GMEM_UNMAP: u64 = 55;
/// `Vm::inject_interrupt` — RDI=vm_cptr RSI=vector → `0` / `MAX` (14.2).
pub const SYS_VM_INJECT_INTERRUPT: u64 = 56;
/// `Vm::set_msr_intercept` — RDI=vm_cptr RSI=msr RDX=flags → `0`/`MAX` (14.2).
pub const SYS_VM_SET_MSR_INTERCEPT: u64 = 57;
/// `Vm::set_io_intercept` — RDI=vm_cptr RSI=port RDX=flags → `0`/`MAX` (14.2).
pub const SYS_VM_SET_IO_INTERCEPT: u64 = 58;
/// `Vm::derive_gmem` — RDI=vm_cptr (GRANT) RSI=dest_cnode RDX=dest_slot →
/// `0` / `MAX`; the GuestMemory cap lands as a CDT child of the Vm cap.
pub const SYS_VM_DERIVE_GMEM: u64 = 59;

// ── R0.6 DMA-domain surface (Phase 18) ────────────────────────────────
/// `DmaDomain::create` — RDI=authority_cptr (WRITE on a VirtioDevice grant
/// or Vm cap) RSI=dest_cnode RDX=dest_slot → domain object id / `MAX` (§2.3).
pub const SYS_DMA_DOMAIN_CREATE: u64 = 60;
/// `DmaDomain::quiesce` — RDI=domain_cptr (WRITE) → `0` / `MAX` (§3.2).
pub const SYS_DMA_DOMAIN_QUIESCE: u64 = 61;
/// `DmaDomain::map(domain, iova, frame_cptr, len, perms)` —
/// RDI=domain_cptr RSI=iova RDX=frame_cptr R10=len R8=perms → `0` / `MAX`.
/// The RSI/RDX order is the ratified R0.6 §2.6 order (F-6, pinned by
/// `abi_gates::sys_dma_map_argument_order_is_pinned`).
pub const SYS_DMA_MAP: u64 = 62;
/// `DmaDomain::unmap` — RDI=domain_cptr RSI=iova RDX=len → `0` / `MAX` (§2.5).
pub const SYS_DMA_UNMAP: u64 = 63;
/// `DmaDomain::attach_device` — RDI=domain_cptr R8=device_cptr → `0`/`MAX` (§6).
pub const SYS_DMA_ATTACH_DEVICE: u64 = 64;
/// `DmaDomain::detach_device` — RDI=domain_cptr R8=device_cptr → `0`/`MAX` (§6.6).
pub const SYS_DMA_DETACH_DEVICE: u64 = 65;
/// `DmaDomain::get_fault` — RDI=domain_cptr → `0` / `MAX`; on a recorded
/// fault RSI=reason RDX=iova R10=device_attachment_id (§4.6).
pub const SYS_DMA_DOMAIN_GETFAULT: u64 = 66;
/// 67–69 reserved.
pub const SYS_DMA_RESERVED_67: u64 = 67;
pub const SYS_DMA_RESERVED_68: u64 = 68;
pub const SYS_DMA_RESERVED_69: u64 = 69;

// ── R0.8 device/broker block 70–79 (Phase 24, Provisional) ────────────
// Contract-ahead-of-code: the consts pin dense numbering and the block
// boundary; `SYS_DEVICE_CLAIM` dispatch lands in Phase 24.3.
/// `SYS_DEVICE_CLAIM` (R0_E1 §3.7): `claim(target, dest_cnode, base_slot,
/// access, anchor_slot)` — RDI=packed target (`ns<<56 | id`, bits 55:48
/// reserved-zero → SYS_ERR_CLAIM_INVALID), RSI=target CNode cptr,
/// RDX=base slot, R10=access (0=Exclusive, 1=Shared), R8=anchor slot →
/// RAX=0, RDX=claim_generation.
pub const SYS_DEVICE_CLAIM: u64 = 70;
/// Packed-target namespace values (RDI bits 63:56): PCI-BDF device.
pub const DEVICE_NS_PCI_BDF: u64 = 0;
/// Packed-target namespace: statically-declared platform device record.
pub const DEVICE_NS_PLATFORM: u64 = 1;
/// Packed-target namespace: §6 authority record.
pub const DEVICE_NS_AUTHORITY: u64 = 2;
/// `DeviceAccess` encoding in R10: at most one live claim generation.
pub const CLAIM_ACCESS_EXCLUSIVE: u64 = 0;
/// `DeviceAccess` encoding: Shared — resolves like Exclusive until a
/// per-class sharing row is amended in (R0.8 §1.5).
pub const CLAIM_ACCESS_SHARED: u64 = 1;
/// 72–79 reserved for the device/broker block; rows 71, 73, 74, 75,
/// 76, 77 are consumed (A-29-1/A-30-2 in PLAN-PHASE30, A-32-1/A-32-4 in
/// PLAN-PHASE32, A-36-1/A-36-2 in PLAN-PHASE36). The
/// `SYS_DEVICE_RESERVED_*` names stay pinned.
pub const SYS_DEVICE_RESERVED_71: u64 = 71;
/// `SYS_VCPU_REGS` (A-29-1, row 71 — the VMM register door, Phase 30.1):
/// a read/write door over the guest register image the kernel already
/// holds (`SvmExitFrame` GPRs + VMCB `RSP`/`RIP`/`RFLAGS`/`NRIP`).
/// Scalars in, scalars out — no user pointer (P30-R4 / DQ-30-2):
///   RDI = vcpu CPtr (WRITE), RSI = op (`VCPU_REGS_OP_*`),
///   RDX = reg_id (`VCPU_REG_*`; ignored by ops 2/3 — the op names the
///   register), R10 = value (ops 1/2), RAX = 0 / err,
///   RDX(out) = register value (ops 0/3).
/// Refusals: unallocated op or reg-id → `SYS_ERR_VM_INVALID`; `NRIP`
/// writes → `SYS_ERR_VM_INVALID` (read-only hardware field); a dying or
/// non-`Parked` vCPU → `SYS_ERR_VM_INVALID` (the register file is owned
/// by an in-flight entry); missing `WRITE`/CDT/cap shape → the usual
/// `SYS_ERR_VM_DENIED`/`SYS_ERR_VM_INVALID` bands. Under DQ-30-1(b) the
/// guest-state defaults are authored at `SYS_VCPU_CREATE`, so door
/// writes before the first entry stick — `SYS_VCPU_RUN` never touches
/// guest state.
pub const SYS_VCPU_REGS: u64 = 71;
pub const SYS_DEVICE_RESERVED_72: u64 = 72;
/// `SYS_VCPU_SREGS` (A-30-1, row 72 — the VMM segment door; DQ-31-3's
/// parked name consumed at the first K-capable phase): read/write the
/// guest segment state — per-segment selector/base/limit/access-rights
/// for ES..TR, GDTR/IDTR base+limit, CR0/CR3/CR4/EFER — the
/// protected-mode-entry block the VMM programs before first entry
/// (e.g. the Linux 32-bit boot-protocol entry state). Scalars in,
/// scalars out — same register map as row 71 (P30-R4 / DQ-30-2):
///   RDI = vcpu CPtr (WRITE), RSI = op (`VCPU_SREGS_OP_*`),
///   RDX = sreg_id (`VCPU_SREG_*`), R10 = value (op 1), RAX = 0 / err,
///   RDX(out) = field value (op 0).
/// Refusals: unallocated op or sreg-id → `SYS_ERR_VM_INVALID`; a dying
/// or non-`Parked` vCPU → `SYS_ERR_VM_INVALID`; missing `WRITE`/CDT/
/// cap shape → the usual `SYS_ERR_VM_DENIED`/`SYS_ERR_VM_INVALID`
/// bands. The authored block lands on the entry image: on VMX the
/// staged image is applied to the VMCS at every entry (the full image
/// at first entry, the door-dirty fields on resumes) and synced back
/// post-exit; on SVM the door reads/writes the VMCB save area
/// directly (`*_AR` translates to the `attrib` packing, bit16
/// unusable dropped). `*_AR` values are the VMCS access-rights word.
pub const SYS_VCPU_SREGS: u64 = 72;
pub const SYS_DEVICE_RESERVED_73: u64 = 73;
/// `SYS_GMEM_MAP_RANGE` (A-30-2, row 73 — the bulk guest-RAM door,
/// Phase 30.2 — architect allocation ratified in PLAN-PHASE30). The
/// `SYS_DEVICE_RESERVED_73` name stays pinned.
///
/// Walks a caller-owned *window* CNode from `slot_base` — the 4 KiB
/// arm: each visited slot must be a live 4 KiB `Frame` cap (WRITE +
/// valid CDT) — and commits the maximal contiguous-phys PREFIX run
/// (capped at `page_count`) into the guest in one translation
/// (`Npt::map_range_4k`). A-D1-9's leaf arm: a head slot holding a
/// live 2 MiB / 1 GiB `Frame` cap IS the whole commit — one 512- /
/// 262144-page WB leaf interval (`map_leaf`); the `page_count` vs
/// window-slots span bound applies to the 4 KiB arm only (a leaf
/// commit reads exactly the head slot — its covered interior indexes
/// are don't-care under the same page-indexed convention). RDX
/// returns the committed page count (the leaf's whole page count on
/// the leaf arm); the caller re-issues at `slot_base += ret`,
/// `gpa_base += ret * 4096` to cover a window whose backing a shared
/// untyped interleaved — each call commits ≤1 interval (P30-R5 /
/// DQ-30-5(a)). Scalars in, scalars out — no user pointer
/// (P30-R4 / DQ-30-2):
///   RDI = gmem CPtr (WRITE), RSI = window CNode CPtr (WRITE),
///   RDX = gpa base (4 KiB aligned; leaf-size aligned on the leaf
///   arm) → committed pages on success,
///   R10 = perms (`GMAP_PERM_*`), R8 = page count, R9 = window slot
///   base, RAX = 0 / err.
/// Refusals: empty/non-Frame/non-WRITE window slot, stale cap, or
/// non-4KiB frame at any visited non-head position →
/// `SYS_ERR_VM_INVALID` / `SYS_ERR_VM_DENIED`; leaf arm:
/// `page_count` smaller than the head frame's leaf or a `gpa_base`
/// that is not leaf-size aligned → `SYS_ERR_VM_INVALID`; gpa-range
/// overlap with a committed interval → `SYS_ERR_VM_INVALID`; window
/// out of cnode bounds / page_count 0 → `SYS_ERR_VM_INVALID`. All
/// checks precede any backend write; a mid-map backend failure
/// unwinds the mapped prefix in map-reverse leaf-unit order.
pub const SYS_GMEM_MAP_RANGE: u64 = 73;
pub const SYS_DEVICE_RESERVED_74: u64 = 74;
/// `SYS_GMEM_MAP_IOMEM` (A-32-1, row 74 — the passthrough device-page
/// guest map, Phase 32.1 — architect allocation ratified in
/// PLAN-PHASE32). The `SYS_DEVICE_RESERVED_74` name stays pinned.
///
/// Maps ONE claim-minted `IoMem` page (`size_bits == 12` — the only
/// claimable shape, 26.5) into the guest NPT as a **UC leaf**
/// (PWT|PCD; `DEFAULT_PAT` already makes the guest's PAT index 3 UC):
///   RDI = gmem CPtr (WRITE), RSI = iomem CPtr (WRITE), RDX = gpa
///   (4 KiB aligned), R10 = perms (`GMAP_PERM_READ|WRITE` — EXEC
///   refused), RAX = 0 / typed `SYS_ERR_VM_*`.
/// Gates: GuestMemory+WRITE and IoMem+WRITE with valid CDT nodes; the
/// IoMem object's `owner_cspace_root` must equal the caller's CSpace
/// root (live claim generation = CDT liveness); P32-R7 exclusivity —
/// any live tracker interval covering the page's hpa (under ANY
/// GuestMemory, including an alias inside the same one) is a typed
/// refusal; `SYS_GMEM_UNMAP(gpa)` (row 55, GPA-keyed) removes the leaf
/// uniformly.
pub const SYS_GMEM_MAP_IOMEM: u64 = 74;
pub const SYS_DEVICE_RESERVED_75: u64 = 75;
/// `SYS_DEVICE_CFG` (A-32-4, row 75 — the claimed-function config-space
/// door, Phase 32.1 — ratified in PLAN-PHASE32). The
/// `SYS_DEVICE_RESERVED_75` name stays pinned.
///
///   RDI = device CPtr (the claim-minted `VirtioDevice` handle — BOTH
///   mints resolve: a working handle → `VIRTIO_DEVICES` entry BDF, a
///   tagged-inert handle → packed-target decode, PCI namespace only),
///   RSI = offset (dword-aligned, `< 0x1000`), RDX = dir
///   (`DEVICE_CFG_DIR_*`), R10 = value (writes), RAX = 0 / err,
///   RDX(out) = the dword read (dir 0).
/// Reads reach any offset of the claimed function's config space over
/// `pci::ecam`; writes are refused unless `offset` is
/// `PCI_COMMAND_CFG_OFFSET` and `value & !PCI_COMMAND_DOOR_MASK == 0`
/// — the write is a read-modify-write of the PCI_COMMAND word so the
/// upper status half never sees a write-1-to-clear — or `offset` is
/// the function's walked MSI-X (`0x11`) capability base and
/// `value & !MSIX_MSG_CTRL_DOOR_MASK == 0` (36.4's bounded second
/// target: the MSI-X message-control dword — Enable + Function Mask
/// only, RMW so cap id/next/table-size never see the write).
/// Ownership: the caller's root must own the handle's claim
/// generation (CDT liveness + owner match) — the same gate shape as
/// A-32-1.
pub const SYS_DEVICE_CFG: u64 = 75;
/// `SYS_DEVICE_CFG` direction encodings (RDX).
pub const DEVICE_CFG_DIR_READ: u64 = 0;
pub const DEVICE_CFG_DIR_WRITE: u64 = 1;
/// The PCI config dword offset the write leg serves (PCI_COMMAND +
/// PCI_STATUS pair).
pub const PCI_COMMAND_CFG_OFFSET: u64 = 0x04;
/// The write-leg mask on `PCI_COMMAND`: IO | MEM | BME |
/// INTX_DISABLE — every other offset and bit is a typed refusal
/// (P32-R4 / DQ-32-4).
pub const PCI_COMMAND_DOOR_MASK: u64 = 0x0407;
/// 36.4's bounded second write target: the MSI-X message-control
/// dword at the walked cap-`0x11` base — Enable (msg-ctrl bit 15,
/// dword bit 31) + Function Mask (bit 14 → bit 30); every other bit
/// of the containing dword is read-only and preserved by the RMW.
pub const MSIX_MSG_CTRL_DOOR_MASK: u64 = 0xC000_0000;
pub const SYS_DEVICE_RESERVED_76: u64 = 76;
/// `SYS_VCPU_KICK` (A-36-1, row 76 — the async vCPU interrupt door,
/// Phase 36.1 — ratified in PLAN-PHASE36). The
/// `SYS_DEVICE_RESERVED_76` name stays pinned.
///
/// Latches the kick flag on the target `Vcpu` and, when the vCPU is
/// resident on a cpu (`Entered`), posts the kick IPI so the armed INTR
/// intercept forces the in-flight `vmrun` out (DQ-36-1(a)); a parked
/// vCPU consumes the flag at the next run entry. Either way the
/// consuming run reports the new exit class `VCPU_RUN_EXIT_KICK` (16)
/// — never a host-vector `ExternalInterrupt` (DQ-36-2(a)):
///   RDI = vcpu CPtr (WRITE), RAX = 0 / typed `SYS_ERR_VM_*`.
/// The door returns on latch+IPI, not on the exit — the contract is
/// "the vCPU's current or next run observes the kick", no latency
/// bound (P36-R2). A second kick on a latched flag coalesces to `Ok`.
/// Refusals: wrong cap type / missing `WRITE` / stale CDT →
/// `SYS_ERR_VM_DENIED`; unknown or dying vCPU → `SYS_ERR_VM_INVALID`.
pub const SYS_VCPU_KICK: u64 = 76;
pub const SYS_DEVICE_RESERVED_77: u64 = 77;
/// `SYS_INTERRUPT_MSI_BIND` (A-36-2, row 77 — the claim-authorized
/// MSI/MSI-X bind door, Phase 36.3 — ratified in PLAN-PHASE36). The
/// `SYS_DEVICE_RESERVED_77` name stays pinned.
///
/// Lazily mints a per-vector singleton `Interrupt` cap into the
/// caller's root slot `out_slot`, bound to one MSI/MSI-X table entry of
/// a claimed PCI function, and publishes the remappable-format message
/// (addr/data) the device's MSI-X table must carry for delivery
/// (DQ-36-4(a) — the kernel owns the IRTE index band; the attach-time
/// sid-indexed parked entry is untouched, P36-R3 — compatibility
/// format is never used):
///   RDI = device handle CPtr (the claim-minted `VirtioDevice` cap —
///   both mints resolve like `SYS_DEVICE_CFG`), RSI = MSI/MSI-X table
///   index, RDX = Notification CPtr (WRITE), R10 = badge, R9 = out_slot
///   in the caller's root CNode, RAX = 0 / err, RDX(out) = remappable
///   message address (`encode_remappable_msi_address`), R8(out) =
///   message data.
/// Typed refusals: interrupt remapping unarmed on the covering unit →
/// `SYS_ERR_MSI_IR_ABSENT`; the unit's IRTE band (indices above the
/// direct-mapped sid ceiling) exhausted → `SYS_ERR_MSI_BAND_EXHAUSTED`;
/// device unclaimed / caller not the claim authority → the
/// `SYS_DEVICE_CFG` owner-gate bands; no message-signaled source
/// declared for the device → `SYS_ERR_MSI_KIND_ABSENT`; occupied
/// out_slot / malformed index → `SYS_ERR_CLAIM_INVALID`. Dispatch: the
/// minted cap's line IS the IDT vector from the reserved band above
/// the IOAPIC ceiling; the vector routes to the binding and
/// `signal_and_consume`s the notification; `SYS_IRQ_ACK` on the cap
/// re-arms the binding slot (edge semantics — the singleton rule is
/// verbatim).
pub const SYS_INTERRUPT_MSI_BIND: u64 = 77;
pub const SYS_DEVICE_RESERVED_78: u64 = 78;
/// `SYS_SHAREDFRAME_PROTECT` (A-D1-4, row 78 — the demote-only
/// rights door for live SharedFrame installs; the A-D1-1 named
/// out-of-scope item). The `SYS_DEVICE_RESERVED_78` name stays
/// pinned. RDI = shared-frame CPtr (WRITE), RSI = the window page's
/// gpa_base (4 KiB-aligned, inside the minted span), RDX = the new
/// `FRAME_MAP_*` rights word — demote-only (widening refuses;
/// `FRAME_MAP_EXEC` refuses outright). Each live install's PTE is
/// re-flagged under one page-table-edit hold and both bookkeeping
/// records' `map_flags` rewrite in the same pass; stale records
/// drop, unproven owners fail closed, shootdown failure marks
/// pending and refuses with committed demotions persisted.
/// RAX = 0 (RDX = installs re-protected) / MAX.
pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;
pub const SYS_DEVICE_RESERVED_79: u64 = 79;
/// A-D1-3 (SharedFrame ↔ DMA domain, row 79 — armed off the kept
/// `SYS_DEVICE_RESERVED_79` alias): bind the window into the domain.
/// RDI = shared-frame CPtr (WRITE), RSI = domain CPtr (WRITE). Once
/// bound, `SYS_SHAREDFRAME_MAP` installs each plant a domain-side
/// `DmaMapping` (iova = installed GPA, R|W) — the window's pages
/// become DMA-visible under the domain's iommu context — and the
/// window's unmap/destroy cascades release them. A-D1-10: RDX =
/// `bind_perms`, the domain-visibility rights word over
/// `DMA_PERM_READ | DMA_PERM_WRITE` — 0 = unrestricted default, a
/// nonzero word narrows each planted row to
/// `install_perms & bind_perms` (pure narrowing; bits outside the
/// mask refuse; a same-domain strict-subset re-bind re-stamps the
/// ceiling). RAX = 0 / MAX.
pub const SYS_SHAREDFRAME_DMA_BIND: u64 = 79;

/// ADR-0013 (exit-status channel): read and consume a dead thread's
/// kernel-carried exit-status word. RDI = the TCB CPtr (READ right)
/// that stays bound to the thread's (index, generation) pair — the
/// read resolves the pair by the recorded binding even after the
/// thread entry is erased, so a post-reap binding still authenticates
/// the holder. Returns the status word in RAX, or MAX when no record
/// exists (alive thread, already reaped, foreign/unbound cap).
pub const SYS_TCB_EXIT_STATUS: u64 = 80;

/// A-D1-1 (SharedFrame): mint a GPA-scoped delegated window cap as a
/// CDT child of a GRANT-held `GuestMemory` cap — A-D1-7 also admits
/// a GRANT-held `SharedFrame` source cap (a window delegates a
/// sub-window confined inside the parent's span, re-binding its
/// bound gmem). The window covers a span of the bound gmem's
/// committed coverage — guest-RAM or claim-minted UC/IoMem
/// intervals alike (A-D1-7); no HPA is pinned — resolution happens
/// per page at `SYS_SHAREDFRAME_MAP`.
/// RDI = gmem or parent-window CPtr, RSI = dest CNode CPtr,
/// RDX = dest slot, R10 = gpa_base (4 KiB-aligned), R9 = len_pages
/// (1..=524288; A-D1-5 lifted the A-D1-1 1024-page bound so a 1 GiB
/// leaf's extent fits the window).
/// CDT child of a GRANT-held `GuestMemory` cap. The window covers a
/// span of the bound gmem's committed coverage — guest-RAM or
/// claim-minted UC/IoMem intervals alike (A-D1-7); no HPA is
/// pinned — resolution happens per page at `SYS_SHAREDFRAME_MAP`.
/// RDI = gmem CPtr, RSI = dest CNode CPtr, RDX = dest slot,
/// R10 = gpa_base (4 KiB-aligned), R9 = len_pages (1..=524288;
/// A-D1-5 lifted the A-D1-1 1024-page bound so a 1 GiB leaf's
/// extent fits the window).
/// RAX = 0 / MAX.
pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;
/// A-D1-1: install one window page into a user VSpace — RDI =
/// shared-frame CPtr (READ; +WRITE when the install maps writable),
/// RSI = target VSpace PML4 phys (0 = caller's own), RDX = user vaddr
/// (4 KiB-aligned, canonical, currently unmapped), R10 = map flags
/// (FRAME_MAP_WRITE; FRAME_MAP_EXEC refuses — a SharedFrame never
/// installs executable translations), R9 = page index inside the
/// window. The page's HPA resolves through the bound gmem's current
/// interval table and must be the phys_base of a live frame-registry
/// object — `Frame` and `IoMem` share `TableId::Frame`, so a
/// claim-minted UC page resolves to its IoMem object at its own
/// granularity (A-D1-7); the commit writes the PTE plus both
/// bookkeeping records (frame `FrameMapping` + window `SharedInstall`)
/// inside the capability-space hold. RAX = 0 (RDX = installed HPA) / MAX.
///
/// A-D1-2: `SHAREDFRAME_MAP_HUGE` (bit 3 of map_flags, previously
/// refused as unknown) installs ONE 2 MiB huge-PDE leaf instead —
/// the page index must be 2 MiB-aligned within the window, the
/// whole 512-page extent must resolve contiguously into one live
/// 2 MiB frame object inside the delegated window, and `user_vaddr`
/// must be 2 MiB-aligned. Flag absent ⇒ 4 KiB leaf semantics
/// verbatim.
///
/// A-D1-5: `SHAREDFRAME_MAP_1G` (bit 4 of map_flags, previously
/// refused as unknown) installs ONE 1 GiB PDPT-PS leaf instead —
/// the page index must be 1 GiB-aligned within the window, the
/// whole 262144-page extent must resolve contiguously into one live
/// 1 GiB FrameObject inside the delegated window, and `user_vaddr`
/// must be 1 GiB-aligned. Mutually exclusive with
/// `SHAREDFRAME_MAP_HUGE`; both absent ⇒ 4 KiB leaf semantics
/// verbatim.
///
/// A-D1-7: a UC-resolved install is no longer refused — the leaf
/// takes the interval's memory type: uncacheable by default
/// (PWT|PCD — the `SYS_VSPACE_MAP_FRAME` non-RAM leg verbatim), or
/// write-combining when `FRAME_MAP_WC` is armed (`PAT` on a 4 KiB
/// leaf, `PAT_LARGE` bit 12 on a PS leaf where bit 7 is the PS bit
/// itself); a RAM-backed install ignores WC exactly like the
/// sibling door. One huge PDE carries one memory type, so the
/// contiguous huge run must be uniformly RAM or uniformly UC — a
/// class seam mid-extent refuses; a 4 KiB request resolving into
/// a coarser IoMem chunk (or a huge request onto a 4 KiB object)
/// refuses on the frame-identity gate.

pub const SYS_SHAREDFRAME_MAP: u64 = 82;
/// A-D1-1: batch-uninstall the window's user-space translations —
/// RDI = shared-frame CPtr. The `owner_cspace_root` caller with WRITE
/// sweeps every install; a non-owner with REVOKE sweeps only the
/// installs its own CSpace root recorded as mapper. Each removal runs
/// the frame-teardown consult: dead owners drop stale records,
/// unproven ones fail closed, shootdown failures mark pending and
/// refuse; committed removals persist and the door is idempotent.
/// RAX = 0 (RDX = installs removed) / MAX.
pub const SYS_SHAREDFRAME_UNMAP: u64 = 83;
/// A-D1-8 (row 84): `SYS_SHAREDFRAME_DMA_PROGRAM` — wire a dma-bound
/// SharedFrame window down onto the bound domain's second-level page
/// tables (the A-D1-3 named out-of-scope item: "a follow-on slice
/// wires the context-table programming door"); A-D1-11 widened the
/// program coverage to the whole bound device-set (the §8
/// deferred-cell "multi-device programming" item). RDI = shared-frame
/// CPtr (WRITE), RSI = VirtioDevice cap CPtr (READ — the
/// `SYS_DMA_ATTACH_DEVICE`@64 device-selector convention, naming the
/// anchor member), RDX = 0 reserved. The `iommu-program` program leg
/// must be armed, the bound domain must be DID-stamped by a prior
/// attach, and the anchor device must already carry that DID's
/// assignment; the door then extends the domain's bound authority by
/// the window's span, plants every LIVE install's
/// `iova = gpa -> hpa` SLPT row at the install's effective perms, and
/// re-programs EVERY bound member's context under the domain — a
/// member's refusal fails the door typed with the set left
/// un-stamped (not transactional; the idempotent re-run completes the
/// remaining members). The window's recorded device-set lets later
/// `SYS_SHAREDFRAME_MAP` installs plant their SLPT twin at commit;
/// the unmap/destroy cascades drain it. Record class (w9-iommu-
/// nested-shadow, the A-D1-11 named 'nested/shadow programming'
/// residual): on coverage carrying the first-level arm (ECAP.NEST
/// && ECAP.ECS on every covering unit) the door family also plants
/// each bound install's shadowed first-level `gva -> gpa` record at
/// the same effective perms and drains it in the same holds;
/// coverage without the arm takes the second-level-only path
/// byte-identically. Idempotent (re-runnable
/// after a mid-door refusal). RAX = 0 (RDX = installs programmed) /
/// `SYS_ERR_DMA_UNSUPPORTED` when the program leg or the DID stamp is
/// absent, `SYS_ERR_DMA_DENIED` for the cap, lifecycle, binding, and
/// assignment gates.
pub const SYS_SHAREDFRAME_DMA_PROGRAM: u64 = 84;
/// A-D1-9 (row 85): `SYS_SHAREDFRAME_DMA_UNBIND` — the lifecycle
/// counterpart to `SYS_SHAREDFRAME_DMA_PROGRAM`@84, draining the
/// hardware legs the program door planted so a window's DMA
/// footprint can be retracted without tearing the window or its
/// claim-ledger binding down. RDI = shared-frame CPtr (WRITE),
/// RSI = 0 reserved (the window's recorded device is the program
/// provenance — no selector is re-resolved at teardown), RDX = 0
/// reserved-in / installs-drained out, RAX = 0. The `iommu-program`
/// leg must be armed, the window must be dma-bound, and the bound
/// domain must be live + DID-stamped — the same provenance gates
/// the program door runs; under one `CAP_SPACE` hold the door
/// unmaps every live install's SLPT twin off the bound domain
/// (drain-by-record — an absent twin is a no-op), then clears the
/// window's recorded device, re-arming `SYS_SHAREDFRAME_MAP`'s
/// stamped-domain refusal (F-IOMMU-1-3 verbatim). The claim-ledger
/// rows and the device↔domain attachment stay — those lifecycles
/// belong to `SYS_SHAREDFRAME_DMA_BIND`'s binding record and the
/// `SYS_DMA_ATTACH/DETACH_DEVICE` pair respectively, not to this
/// door. Idempotent: an unprogrammed window drains nothing and
/// returns 0, and a re-run after a mid-door refusal completes the
/// drain (the window's program proof clears last).
/// `SYS_ERR_DMA_UNSUPPORTED` when the leg or the DID stamp is
/// absent, `SYS_ERR_DMA_DENIED` for the cap, lifecycle, and
/// binding gates.
pub const SYS_SHAREDFRAME_DMA_UNBIND: u64 = 85;

/// A-D1-12 (row 86): `SYS_SHAREDFRAME_DMA_WIDEN` — widen a live bound
/// window's domain-visibility ceiling on its live binding, the
/// A-D1-10 named out-of-scope residual ("Widening a bound window's
/// domain visibility on a live binding — refused by design"). RDI =
/// SharedFrame CPtr (WRITE); RSI = `widen_perms`, the new ceiling
/// word over `DMA_PERM_READ | DMA_PERM_WRITE` — the row-79 mask
/// alphabet: 0 is the unrestricted `R | W` default, nonzero narrows
/// to the mask's alphabet, bits outside refuse `InvalidArgument`
/// before any binding state is consulted; RDX = 0 reserved-in. The
/// compare is over effective masks (`0 ≡ R | W`): identical ⇒
/// `Ok(0)` idempotent, a word that drops a currently-held bit —
/// narrowing or disjoint — refuses before any record moves
/// (narrowing stays with row 79's strict-subset installs-free
/// re-bind); otherwise the recorded ceiling re-stamps FIRST, then
/// every live install's claim row + window-side record widen in
/// lockstep to `install_perms & new_ceiling` (the install's own
/// post-demote rights still cap the row), and the SLPT twin drains +
/// replants through the recorded device-set in the same hold. RAX =
/// 0 (RDX = installs replanted) / typed `SYS_ERR_VM_*` —
/// `SYS_ERR_VM_DENIED` for the cap/WRITE/CDT/liveness gates,
/// `SYS_ERR_VM_INVALID` for the mask, reserved, and binding-state
/// refusals.
pub const SYS_SHAREDFRAME_DMA_WIDEN: u64 = 86;

/// IPC-FASE1 (row 87 — additive allocation past the SharedFrame/DMA
/// block; rows 84–86 are the A-D1 SharedFrame door chain):
/// bind/unbind a TCB's IPC buffer. RDI = tcb CPtr (Tcb+WRITE, bound,
/// same isolation rule as the other TCB doors), RSI = frame CPtr
/// (Frame+READ|WRITE over a page-sized live object; `0` unbinds),
/// RDX = user vaddr where the target maps the buffer — recorded
/// only, the kernel NEVER dereferences it (all buffer access runs
/// through the frame's `phys_base` via the direct map). The bound
/// frame is pinned (`any_ipc_buffer_binding`, the THREADS binding
/// scan inside `free_frame_object`/`reclaim_pins`) until unbind or thread
/// teardown; binding over a thread parked in a blocking IPC wait
/// refuses. RAX = 0 / `u64::MAX`.
pub const SYS_TCB_SET_IPC_BUFFER: u64 = 87;

/// A-EXP-IRQ-1 (row 88 — renumbered off 87 by the corr leg closing
/// F-EXPIRQ-REV-1, which belonged to IPC-FASE1): `SYS_IRQ_CONTROL` —
/// the capability-governed IOAPIC mint+bind door. RDI =
/// `control_cptr`, an `Interrupt` cap with GRANT whose encoded range
/// covers the requested line (the IRQControl authority — the
/// bootstrap global `0xFF0000` cap, a minted sub-range, or a
/// claim-minted singleton); RSI = the IDT `vector`, servable window
/// 33..=151 (IOAPIC lines 1..=119 at `vector - 32`; 0..=31
/// exceptions, 32 the kernel-owned LAPIC timer, 152..=167 the row-77
/// MSI band, 168..=249 unrouted, 250..=254 the kernel IPI cluster,
/// and 255 spurious all refuse `SYS_ERR_IRQ_VECTOR`); RDX =
/// `notification_cptr`, a Notification cap with WRITE (the signal
/// right — READ is not required, matching rows 32 and 77); R10 =
/// `badge`, nonzero (`SYS_ERR_IRQ_BADGE` on 0) — stamped into the
/// binding at mint: the ISR ORs only the recorded badge, never
/// delivery-time bits; R9 = `out_slot`, an empty slot in the
/// caller's root CNode that receives the minted handler cap
/// (`CapType::Interrupt` singleton for the line — type 9 is the
/// IrqHandler object; READ|GRANT, CDT child of the control cap's
/// edge, the control cap's authored INTx record propagated). Gate
/// order: vector, badge, control-cap type/rights/edge, coverage,
/// notification type/WRITE/liveness, out_slot, then the bound-line
/// dedupe (`SYS_ERR_IRQ_BOUND`) and registry space
/// (`SYS_ERR_IRQ_DENIED`). The binding installs masked; the first
/// `SYS_IRQ_ACK` (row 36, unchanged) re-arms the line. RAX = 0 /
/// typed `SYS_ERR_IRQ_*`.
pub const SYS_IRQ_CONTROL: u64 = 88;
/// IPC-FASE2 (row 89 — additive allocation past
/// `SYS_TCB_SET_IPC_BUFFER`; row 88 is parked for the sibling
/// `SYS_IRQ_CONTROL` lane): non-blocking SEND. Same register map as
/// `SYS_SEND` (RDI = ep CPtr, Endpoint+WRITE; RSI/RDX/R10/R8/R9/R12
/// verbatim); R15 is unused — the row itself is the "timeout zero".
/// Delivers to a ready receiver exactly like `SYS_SEND`; with no
/// deliverable peer it returns `SYS_ERR_IPC_WOULD_BLOCK` WITHOUT
/// queuing the caller, stamping its TCB, or arming a deadline. A
/// refused head-receiver window still answers
/// `SYS_ERR_IPC_NO_RECV_SLOTS`.
pub const SYS_NBSEND: u64 = 89;
/// IPC-FASE2 (row 90): non-blocking RECV. Same register map as
/// `SYS_RECV` (RDI = ep CPtr, Endpoint+READ; R14 = out ptr, ignored
/// on the buffered path); R15 is unused. Receives a waiting sender —
/// refused-sender sweep and reply-link pairing verbatim — or returns
/// `SYS_ERR_IPC_WOULD_BLOCK` WITHOUT queuing or marking the caller.
pub const SYS_NBRECV: u64 = 90;
/// IPC-FASE3 (row 91): standalone REPLY leg — replies to the implicit
/// `reply_owed` target with the `SYS_SEND` envelope verbatim
/// (RSI=word0, RDX=label, R10=extra_count, R8=extra_ptr unbuffered /
/// `send_words` buffered, R9=num_caps, R12=caps_ptr unbuffered /
/// `send_cptrs` buffered); RDI/R14/R15 reserved — ignored. Never
/// blocks: `0` on a committed reply, `SYS_ERR_IPC_NO_RECV_SLOTS` on a
/// client-window refusal (binding restored), `u64::MAX` on misuse.
pub const SYS_REPLY: u64 = 91;
/// IPC-FASE4 (row 92 — ADR-IPC-FASE4, decision B): bind/unbind the
/// target TCB's bound notification. RDI = tcb CPtr (Tcb+WRITE, bound,
/// TCB-door isolation — the row-87 door verbatim); RSI = notification
/// CPtr (Notification+READ), `0` unbinds. The pairing installs
/// atomically under one `CAP_SPACE -> THREADS[target]` hold
/// (`Notification.bound_tcb` <-> `Tcb.bound_notification`, generation
/// re-checked inside); refused while the target is IPC-blocked,
/// `dying`/`Suspended`, already bound elsewhere, or while the
/// notification is already bound to another TCB — the binding is 1:1
/// both directions. RAX = 0 / `u64::MAX`.
pub const SYS_TCB_BIND_NOTIFICATION: u64 = 92;
/// W19 (vm-reset-op, row 93 — F-DA-6 closure): the VM-wide reset
/// transaction. RDI = vm CPtr (Vm+WRITE, valid CDT). Atomically
/// discards every prior-epoch interrupt-delivery occupant — the
/// VM-level pending latch, per-vCPU staged head/code/tail/age,
/// reported exception + #PF qualification, last-exit-hlt mark, and
/// the backend entry-event/window surface — and advances the
/// nonwrapping `boot_generation`. Refuses before any mutation when
/// any vCPU is not safely parked (entered, dying, kicked into entry,
/// or bound to a runner's prepare->run window; `SYS_ERR_VM_INVALID`)
/// or the generation is exhausted (`SYS_ERR_VM_DENIED`).
/// RAX = 0 + RDX = new boot generation on success.
pub const SYS_VM_RESET: u64 = 93;
/// Target INIT (phase 0) or release after SIPI authoring (phase 1).
/// Vm+WRITE, valid CDT; target table slot must be populated and nonzero.
/// Busy target refuses before mutation; shared pending and siblings are retained.
pub const SYS_VM_VCPU_INIT: u64 = 94;
/// Exit-status word encoding (ADR-0013): `class << 32 | code`.
/// `class` is kernel-assigned at the terminal transition — a
/// `SYS_PROCESS_EXIT` caller supplies only the low-32 `code`, so
/// userland cannot forge KILLED/FAULTED.
pub const EXIT_CLASS_EXITED: u64 = 1;
/// The thread's TCB was torn down. `code` is the kernel-assigned
/// reason — `EXIT_REASON_TCB_DELETE` (0), `EXIT_REASON_KERNEL_TEARDOWN`
/// (1), or `EXIT_REASON_FAULT_REPLY_PARK` (2); kill causes are kernel
/// evidence, never caller-supplied.
pub const EXIT_CLASS_KILLED: u64 = 2;
/// The thread parked on `ThreadState::Faulted` (no live fault handler).
/// `code` = `(error_code & 0xFFFFFF) << 8 | vector`.
pub const EXIT_CLASS_FAULTED: u64 = 3;
/// Kernel-assigned `code` for the KILLED class: the thread's TCB was
/// torn down by the `SYS_TCB_DELETE` door.
pub const EXIT_REASON_TCB_DELETE: u64 = 0;
/// KILLED `code` (exit-status-r1-corr): the thread was torn down by a
/// kernel-internal `delete_thread` — PROCESS_EXIT sibling teardown,
/// component/spawn rollback — never by the `SYS_TCB_DELETE` door.
pub const EXIT_REASON_KERNEL_TEARDOWN: u64 = 1;
/// KILLED `code` (exit-status-r1-corr): the fault handler's
/// `SYS_TCB_FAULT_REPLY` restart action parked the thread on
/// `ThreadState::Inactive` — a kill authored by the registered
/// handler's reply, not by the delete door.
pub const EXIT_REASON_FAULT_REPLY_PARK: u64 = 2;

/// `SYS_VM_CREATE` backend hint / return encodings.
pub const VM_BACKEND_AUTO: u64 = 0;
pub const VM_BACKEND_VMX: u64 = 1;
pub const VM_BACKEND_SVM: u64 = 2;

// ── C1/C3 (PLAN-PHASE7 7.4) — IPC timeout + copyout policy ─────────────
//
// POLICY (pre-R0.12 discipline — ABI/wire change note):
// * R15 on the blocking IPC syscalls (SEND/RECV/CALL/REPLY_RECV) carries
//   the deadline in MICROSECONDS — IPC-FASE5: an ABSOLUTE instant on the
//   published scheduler clock `TelemetryData.sched_now_us` (the BSP
//   `local_ticks` face); 0 blocks forever (unchanged sentinel), and a
//   deadline already reached expires immediately as SYS_ERR_IPC_TIMEOUT
//   without queueing. (Pre-Fase-5 it was a relative per-arm budget —
//   retry loops accumulated skew because every re-arm restarted it.)
// * On expiry the caller wakes with SYS_ERR_IPC_TIMEOUT — a typed error,
//   never an ambiguous success; the one-shot sender-error semantics are
//   unchanged. A SYS_CALL's R15 binds the WHOLE call — send leg and reply
//   wait share the one absolute instant (each re-arm discounts elapsed).
// * C3 copyout-after-commit: if the receiver's output buffer rejects the
//   copy after the message/caps committed, the message is lost, deposited
//   caps REMAIN in the receiver's CSpace (no rollback of a committed
//   transfer), and the receiver gets SYS_ERR_IPC_COPYOUT. This holds at
//   EVERY copyout site — receiver-context (SYS_RECV) and sender-context
//   (SYS_CALL delivery into the woken server, SYS_REPLY_RECV reply into
//   the woken client) alike; a woken thread never observes a success
//   shape over an unwritten buffer. The arch register-switch fastpaths
//   (CALL/REPLY_RECV) are copyout-free by construction: any out-struct
//   request (a REPLY_RECV receive out-ptr in R14, or a non-CALL reply
//   target's out-ptr in RSI) is gated to the complete slowpath
//   (PLAN-PHASE10 10.1).
// * ADR-0010 (RATIFIED-B, 2026-09-08) — REVOKED by IPC-FASE3
//   (ADR-IPC-FASE3, 2026-09-30): the reply carries the `SYS_SEND`
//   envelope verbatim — extra words ride `send_words`/R8 like any
//   send-side message and land in the client's `RecvOutput`/`out_*`.
//   The words-only asymmetry is removed, not extended: bulk data can
//   still move over the service chunk stream (ADR-0009) or a granted
//   frame, it simply no longer has to.
// * F-22-2 (Phase 22.4e): the receive-window inputs — RECV RDX,
//   REPLY_RECV R8, CALL R13 — were validated and stored but never
//   consumed by delivery. The `ipc_receive_window` TCB field, both
//   stores, and the validation are removed; the registers are
//   reserved — ignored, callers pass 0 († in the table above). The
//   kernel passes 0 into the woken peer's frame rather than echoing
//   the caller's stale value.
pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
pub const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;

// ── R0.5 typed VM errors (Phase 14.2/A2) ───────────────────────────────
//
// Generic `u64::MAX` is insufficient to distinguish an unsupported backend
// row from a rights/authority/CDT denial. The kernel's `VmmError` surface
// maps onto these typed return codes.
pub const SYS_ERR_VM_UNSUPPORTED: u64 = u64::MAX - 3;
pub const SYS_ERR_VM_DENIED: u64 = u64::MAX - 4;
pub const SYS_ERR_VM_INVALID: u64 = u64::MAX - 5;

// ── R0.6 typed DMA-domain errors (Phase 18) ────────────────────────────
pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;
pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;
pub const SYS_ERR_DMA_INVALID: u64 = u64::MAX - 8;

// ── R-19-3/A-19-5 (Phase 19.9) ─────────────────────────────────────────
/// `SYS_CNODE_REVOKE` success-with-information: Phase A removed the
/// authority unconditionally; Phase B retained at least one object for
/// the deferred drain (e.g. a non-`Quiesced` `DmaDomain`). The caller can
/// distinguish "authority gone, resources pending" from a clean `0`.
pub const SYS_ERR_RECLAIM_RETAINED: u64 = u64::MAX - 9;

// ── F-20-6 (Phase 20.6f) ───────────────────────────────────────────────
/// Returned to a thread woken because the endpoint/notification it was
/// blocked on was destroyed (drain-and-fail): the wait can never
/// complete — the object no longer exists. Distinct from
/// SYS_ERR_IPC_TIMEOUT: the deadline did not fire, the peer is gone.
pub const SYS_ERR_OBJECT_DESTROYED: u64 = u64::MAX - 10;

// ── R0.8 typed device-claim errors (Phase 24; contract-ahead-of-code) ──
/// Claim target not present in the frozen platform inventory.
pub const SYS_ERR_DEVICE_UNKNOWN: u64 = u64::MAX - 11;
/// Device already claimed under a live generation.
pub const SYS_ERR_DEVICE_CLAIMED: u64 = u64::MAX - 12;
/// A prior claim's revocation is indeterminate (cleanup unconfirmed) —
/// re-claim is blocked until the lifecycle resolves (GCP-6).
pub const SYS_ERR_DEVICE_INDETERMINATE: u64 = u64::MAX - 13;
/// The device's lifecycle state is `Failed` (terminal).
pub const SYS_ERR_DEVICE_FAILED: u64 = u64::MAX - 14;
/// Malformed claim encoding: unknown namespace, non-zero reserved bits
/// 55:48, bad slot window/access value, or unusable anchor slot.
pub const SYS_ERR_CLAIM_INVALID: u64 = u64::MAX - 15;

// ── A-36-2 typed MSI-bind errors (Phase 36.3; contract-ahead-of-code) ──
/// Interrupt remapping is absent or unarmed on the device's covering
/// IOMMU unit — the door fails closed, never a compatibility-format
/// message (P36-R3).
pub const SYS_ERR_MSI_IR_ABSENT: u64 = u64::MAX - 16;
/// The covering unit's allocatable IRTE band (indices above the
/// direct-mapped source-id ceiling) has no free slot.
pub const SYS_ERR_MSI_BAND_EXHAUSTED: u64 = u64::MAX - 17;
/// The claimed device's frozen record declares no message-signaled
/// interrupt kind (MSI/MSI-X) — the door binds no INTx or absent
/// source.
pub const SYS_ERR_MSI_KIND_ABSENT: u64 = u64::MAX - 18;

// ── a-sch-corr (A-SCH-1-1): typed suspend-cancel error ────────────────
/// A blocked IPC wait was cancelled by `SYS_TCB_SUSPEND` while the
/// thread was suspended. Distinct from `SYS_ERR_IPC_TIMEOUT` (the
/// deadline did not fire) and `SYS_ERR_OBJECT_DESTROYED` (the object
/// still exists) — the wait was revoked by capability authority.
pub const SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19;

// ── IPC-FASE1 (ADR-IPC-FASE1, decision A): typed window refusal ────
/// A SEND/CALL carrying capabilities was refused before the rendezvous
/// because the head receiver's declared receive window cannot hold
/// them — delivered to the *sender* only: a live sender returns it, a
/// queued sender is woken with it (`pending_send_error`), and a
/// `SYS_CALL` client never enters the reply wait. A receiver never
/// observes this error — `RECV`/`REPLY_RECV` skip the refused senders
/// and proceed to the next one or block. The sender keeps its caps;
/// no partial state exists.
pub const SYS_ERR_IPC_NO_RECV_SLOTS: u64 = u64::MAX - 20;

// ── A-EXP-IRQ-1 typed IRQ-control errors (row 88) ────────────────────
// Band MAX-21..=24 adjoined past IPC-FASE1's MAX-20, declared in the
// door's gate order (vector → badge → authority → dedupe) so the
// floor lands on the last-checked refusal — the corr leg's renumber
// off `MAX-20..23` per F-EXPIRQ-REV-1.
/// The `vector` arg names no servable line: outside the IOAPIC window
/// 33..=151 (reserved exceptions <32, the kernel-owned LAPIC timer
/// vector 32, the row-77 MSI band 152..=167, unrouted IDT space
/// 168..=249, the kernel IPI cluster 250..=254, spurious 255, or
/// >= 256).
pub const SYS_ERR_IRQ_VECTOR: u64 = u64::MAX - 21;
/// `badge == 0` — a zero-bit signal can never wake a waiter, so a
/// zero badge is refused at bind rather than wedging the line.
pub const SYS_ERR_IRQ_BADGE: u64 = u64::MAX - 22;
/// Authority/capability refusal: control cap not `Interrupt`, missing
/// GRANT, or dead CDT edge; the line not covered by its range; the
/// notification cap wrong type, missing WRITE, or dead; `out_slot`
/// occupied; the binding registry full; or an RTE/mint/ownership
/// failure past the gate battery (the binding is evicted — no
/// half-committed binds).
pub const SYS_ERR_IRQ_DENIED: u64 = u64::MAX - 23;
/// The line already has a bound notification — the per-vector handler
/// object is allocated once; a second bind must first tear down the
/// existing binding's lifecycle (notification death, claim sweep).
pub const SYS_ERR_IRQ_BOUND: u64 = u64::MAX - 24;

// ── IPC-FASE2 (ADR-IPC-FASE2): typed would-block refusal ────────────
// Re-aim (corr-ipc-fase2): renumbered off `MAX-21` — the fused tip
// arms the `SYS_ERR_IRQ_*` band at `MAX-21..=24`, so the first free
// word below it is `MAX-25` (F-IPC2-REV-1).
/// A `SYS_NBSEND`/`SYS_NBRECV` poll found no deliverable peer —
/// the caller never blocked, was never queued, armed no deadline, and
/// its TCB carries no wait residue. Distinct from `SYS_ERR_IPC_TIMEOUT`
/// (a wait *was* armed and the deadline fired — flag/purge/consume ran)
/// and from `u64::MAX` (the generic refusal). The word guarantees the
/// whole no-commit shape: nothing about the caller's IPC state moved.
pub const SYS_ERR_IPC_WOULD_BLOCK: u64 = u64::MAX - 25;
// ── IPC-FASE3 (ADR-IPC-FASE3): typed reply-channel-death wake ───────
/// The caller's reply debt died before a reply committed — the server
/// was suspended, deleted, torn down by `SYS_PROCESS_EXIT`, or its
/// reply channel died to `SYS_TCB_FAULT_REPLY` while the client sat in
/// `BlockedOnReply` (`BlockedOnReceive` + `reply_thread`). Distinct
/// from `SYS_ERR_IPC_CANCELLED` (the caller's *own* wait revoked by
/// suspend) and `SYS_ERR_OBJECT_DESTROYED` (the rendezvous object
/// died) — here the reply *peer* died. The consume clears
/// `reply_thread` and the sibling wake classes like the timeout/
/// destroyed/cancelled consumes.
pub const SYS_ERR_IPC_REPLY_LOST: u64 = u64::MAX - 26;
// ── IPC-FASE4 (ADR-IPC-FASE4, decision A): typed unbadged-signal ────
/// `SYS_SIGNAL` on a Notification cap whose `badge == 0` — signals
/// are authenticated by the cap's own badge (the kernel ORs it, never
/// a caller-supplied word), and a zero badge can never produce a
/// distinguishable word, so the call refuses before any state moves.
/// The cap stays valid for `SYS_WAIT`/mint/bind — only the signal
/// leg is gated.
pub const SYS_ERR_NOTIFICATION_UNBADGED: u64 = u64::MAX - 27;
// ── a-shared-corr (F-SHARED-1-1): the pull-classification floor ─────
/// The floor of the pull-classification lapse band, declared equal to
/// the LOWEST armed refusal in the `SYS_ERR_*` alphabet — never a
/// hand-picked code. Every armed `SYS_ERR_*` refusal and the generic
/// `u64::MAX` sit at or above it, so a bounded pull can classify any
/// of them `Lapsed` (the reply never arrived usefully); a word below
/// the floor is never a kernel refusal. A newly minted `SYS_ERR_*`
/// adjoins under this tail (`u64::MAX - 25`, …) and the floor moves
/// down to it by name — the host pins census every armed refusal
/// against the floor so the class cannot silently open again.
// Re-aim (ipc-fase3): the floor moved down to REPLY_LOST (`MAX-26`).
// Re-aim (ipc-fase4): the floor moved down to UNBADGED (`MAX-27`).
pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;

/// Pull-word lapse test, the single source the four pull sites consume:
/// `w` is a transport lapse — generic `u64::MAX` or any armed
/// `SYS_ERR_*` refusal — iff it sits at or above [`LAPSE_BAND_FLOOR`].
/// This is a classification bound on pulled reply words, not a wire
/// value: nothing about the request/reply encodings changes.
#[inline]
pub const fn is_lapse_word(w: u64) -> bool {
    w >= LAPSE_BAND_FLOOR
}

// ── R0.5 guest-memory map permission flags (Phase 14.2/A2) ─────────────
pub const GMAP_PERM_READ: u64 = 1 << 0;
pub const GMAP_PERM_WRITE: u64 = 1 << 1;
pub const GMAP_PERM_EXEC: u64 = 1 << 2;

// ── R0.5 intercept flag bits (Phase 14.2/A2) ───────────────────────────
pub const MSR_INTERCEPT_READ: u64 = 1 << 0;
pub const MSR_INTERCEPT_WRITE: u64 = 1 << 1;
pub const IO_INTERCEPT_IN: u64 = 1 << 0;
pub const IO_INTERCEPT_OUT: u64 = 1 << 1;
pub const IO_INTERCEPT_SIZE_SHIFT: u64 = 2;
pub const IO_INTERCEPT_SIZE_MASK: u64 = 0x7 << IO_INTERCEPT_SIZE_SHIFT;
pub const IO_INTERCEPT_SIZE_1: u64 = 1;
pub const IO_INTERCEPT_SIZE_2: u64 = 2;
pub const IO_INTERCEPT_SIZE_4: u64 = 4;

// ── R0.5 `SYS_VCPU_RUN` exit encoding (Phase 14.3/A3) ────────────────
// On success `RAX=0` and the VmExit is delivered in RDX/R8/R9:
//   RDX = kind, R8 = payload0, R9 = payload1.
pub const VCPU_RUN_EXIT_HALT: u64 = 1;
pub const VCPU_RUN_EXIT_PAUSE: u64 = 2;
pub const VCPU_RUN_EXIT_IO: u64 = 3;
pub const VCPU_RUN_EXIT_MSR: u64 = 4;
pub const VCPU_RUN_EXIT_CPUID: u64 = 5;
pub const VCPU_RUN_EXIT_EXCEPTION: u64 = 6;
pub const VCPU_RUN_EXIT_EPT_VIOLATION: u64 = 7;
pub const VCPU_RUN_EXIT_NPF: u64 = 8;
pub const VCPU_RUN_EXIT_SHUTDOWN: u64 = 9;
pub const VCPU_RUN_EXIT_INVALID_INSTRUCTION: u64 = 10;
pub const VCPU_RUN_EXIT_EXTERNAL_INTERRUPT: u64 = 11;
pub const VCPU_RUN_EXIT_TIMER: u64 = 12;
pub const VCPU_RUN_EXIT_NESTED_PAGING_FAILURE: u64 = 13;
pub const VCPU_RUN_EXIT_DEBUG: u64 = 14;
pub const VCPU_RUN_EXIT_UNKNOWN: u64 = 15;
/// A-36-1 (DQ-36-2(a)): the consuming run observed a `SYS_VCPU_KICK` —
/// either parked-consume at entry or the resident-IPI exit fold. No
/// payload; the VMM's dispatch never confuses it with a host-vector
/// `VCPU_RUN_EXIT_EXTERNAL_INTERRUPT`.
pub const VCPU_RUN_EXIT_KICK: u64 = 16;

// ── A-29-1 `SYS_VCPU_REGS` op + reg-id encoding (Phase 30.1, row 71) ──
// `op` (RSI): ops 0/3 return the register value in RDX on success; ops
// 1/2 take the value in R10. Op 2 (`SET_RIP`) is the draft's
// "advance RIP := NRIP" verb — it ignores `reg_id` and writes the VMCB
// `RIP` field directly; op 3 likewise ignores `reg_id`.
pub const VCPU_REGS_OP_READ: u64 = 0;
pub const VCPU_REGS_OP_WRITE: u64 = 1;
pub const VCPU_REGS_OP_SET_RIP: u64 = 2;
pub const VCPU_REGS_OP_READ_NRIP: u64 = 3;
// `reg_id` (RDX): the closed enumeration, in `SvmExitFrame` field order
// for the 15 frame-held GPRs, then the VMCB-held `RSP`, then
// `RIP`/`RFLAGS`/`NRIP` (NRIP is read-only — `WRITE`/`SET_RIP` never
// target it). Unallocated ids (>= `VCPU_REG_END`) → SYS_ERR_VM_INVALID.
// Closed-extensible: A-30-1's sreg block (row 72, `SYS_VCPU_SREGS`)
// appends at `VCPU_REG_END` without renumbering.
pub const VCPU_REG_RAX: u64 = 0;
pub const VCPU_REG_RBX: u64 = 1;
pub const VCPU_REG_RCX: u64 = 2;
pub const VCPU_REG_RDX: u64 = 3;
pub const VCPU_REG_RSI: u64 = 4;
pub const VCPU_REG_RDI: u64 = 5;
pub const VCPU_REG_RBP: u64 = 6;
pub const VCPU_REG_R8: u64 = 7;
pub const VCPU_REG_R9: u64 = 8;
pub const VCPU_REG_R10: u64 = 9;
pub const VCPU_REG_R11: u64 = 10;
pub const VCPU_REG_R12: u64 = 11;
pub const VCPU_REG_R13: u64 = 12;
pub const VCPU_REG_R14: u64 = 13;
pub const VCPU_REG_R15: u64 = 14;
/// `RSP` — architecturally a GPR but VMCB-held (the `SvmExitFrame`
/// carries the other 15).
pub const VCPU_REG_RSP: u64 = 15;
pub const VCPU_REG_RIP: u64 = 16;
pub const VCPU_REG_RFLAGS: u64 = 17;
/// `NRIP` — the VMCB next-RIP field; meaningful under NRIP-save,
/// read-only at the door (op 3, or op 0 read).
pub const VCPU_REG_NRIP: u64 = 18;
/// One past the last allocated reg-id — the first unallocated id.
pub const VCPU_REG_END: u64 = 19;

// ── A-30-1 `SYS_VCPU_SREGS` op + sreg-id encoding (row 72 — the
// DQ-31-3 deferral discharged at the first K-capable phase) ──────────
// `op` (RSI): op 0 returns the field value in RDX on success; op 1
// takes the write value in R10. Two ops only — the sreg space carries
// no named verb (no row-71 `SET_RIP`/`READ_NRIP` analogues).
pub const VCPU_SREGS_OP_READ: u64 = 0;
pub const VCPU_SREGS_OP_WRITE: u64 = 1;
// `sreg_id` (RDX): the closed-extensible append — allocated at
// `VCPU_REG_END` without renumbering (the row-71 space below stays
// 0–18). Per-segment blocks in ES,CS,SS,DS,FS,GS,LDTR,TR order —
// selectors, bases, limits, access-rights words — then GDTR/IDTR
// base+limit, then CR0/CR3/CR4/EFER. Ids < `VCPU_REG_END` or >=
// `VCPU_SREG_END` → SYS_ERR_VM_INVALID.
// `*_AR` values are the VMCS access-rights word (32-bit; bit16 =
// unusable — the LDTR's legal posture). The SVM backend translates
// to/from the 16-bit VMCB `attrib` packing ((ar&0xff)|((ar>>4)&0xf00))
// and drops bit16 — the unusable marker has no VMCB twin.
pub const VCPU_SREG_ES_SEL: u64 = 19;
pub const VCPU_SREG_CS_SEL: u64 = 20;
pub const VCPU_SREG_SS_SEL: u64 = 21;
pub const VCPU_SREG_DS_SEL: u64 = 22;
pub const VCPU_SREG_FS_SEL: u64 = 23;
pub const VCPU_SREG_GS_SEL: u64 = 24;
pub const VCPU_SREG_LDTR_SEL: u64 = 25;
pub const VCPU_SREG_TR_SEL: u64 = 26;
pub const VCPU_SREG_ES_BASE: u64 = 27;
pub const VCPU_SREG_CS_BASE: u64 = 28;
pub const VCPU_SREG_SS_BASE: u64 = 29;
pub const VCPU_SREG_DS_BASE: u64 = 30;
pub const VCPU_SREG_FS_BASE: u64 = 31;
pub const VCPU_SREG_GS_BASE: u64 = 32;
pub const VCPU_SREG_LDTR_BASE: u64 = 33;
pub const VCPU_SREG_TR_BASE: u64 = 34;
pub const VCPU_SREG_ES_LIMIT: u64 = 35;
pub const VCPU_SREG_CS_LIMIT: u64 = 36;
pub const VCPU_SREG_SS_LIMIT: u64 = 37;
pub const VCPU_SREG_DS_LIMIT: u64 = 38;
pub const VCPU_SREG_FS_LIMIT: u64 = 39;
pub const VCPU_SREG_GS_LIMIT: u64 = 40;
pub const VCPU_SREG_LDTR_LIMIT: u64 = 41;
pub const VCPU_SREG_TR_LIMIT: u64 = 42;
pub const VCPU_SREG_ES_AR: u64 = 43;
pub const VCPU_SREG_CS_AR: u64 = 44;
pub const VCPU_SREG_SS_AR: u64 = 45;
pub const VCPU_SREG_DS_AR: u64 = 46;
pub const VCPU_SREG_FS_AR: u64 = 47;
pub const VCPU_SREG_GS_AR: u64 = 48;
pub const VCPU_SREG_LDTR_AR: u64 = 49;
pub const VCPU_SREG_TR_AR: u64 = 50;
/// GDTR/IDTR carry base+limit only — the VMCB selector/attrib slots
/// in their segment blocks have no architectural meaning.
pub const VCPU_SREG_GDTR_BASE: u64 = 51;
pub const VCPU_SREG_GDTR_LIMIT: u64 = 52;
pub const VCPU_SREG_IDTR_BASE: u64 = 53;
pub const VCPU_SREG_IDTR_LIMIT: u64 = 54;
pub const VCPU_SREG_CR0: u64 = 55;
pub const VCPU_SREG_CR3: u64 = 56;
pub const VCPU_SREG_CR4: u64 = 57;
pub const VCPU_SREG_EFER: u64 = 58;
/// One past the last allocated sreg-id — the first unallocated id.
pub const VCPU_SREG_END: u64 = 59;

// ── Fault Reply Actions ────────────────────────────────────────────

/// Transition a faulted thread back to `Inactive` (for explicit reconfigure/start).
pub const FAULT_REPLY_RESTART: u64 = 0;

/// Transition a faulted thread directly to `Ready` (retry current context).
pub const FAULT_REPLY_RESUME: u64 = 1;

/// Rebuild user context at a supplied entry point and transition to `Ready`.
/// Kernel side expects the new entry in `RDX`.
pub const FAULT_REPLY_RESTART_AT: u64 = 2;

/// Rebuild user context from fault snapshot with a patch mask.
/// Kernel side expects:
/// - `RDX`: patch mask (`FAULT_PATCH_*`)
/// - `R10`: patched RIP when `FAULT_PATCH_RIP` is set
/// - `R8`: patched RSP when `FAULT_PATCH_RSP` is set
/// - `R9`: patched RFLAGS when `FAULT_PATCH_RFLAGS` is set
/// - `R12`: patched RAX when `FAULT_PATCH_RAX` is set
pub const FAULT_REPLY_PATCH_CONTEXT: u64 = 3;

pub const FAULT_PATCH_RIP: u64 = 1 << 0;
pub const FAULT_PATCH_RSP: u64 = 1 << 1;
pub const FAULT_PATCH_RFLAGS: u64 = 1 << 2;
pub const FAULT_PATCH_RAX: u64 = 1 << 3;

/// Structured fault snapshot payload used by `SYS_TCB_FAULT_GET_SNAPSHOT`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FaultSnapshotAbi {
    pub vector: u64,
    pub fault_addr: u64,
    pub error_code: u64,
    pub rax: u64,
    pub rip: u64,
    pub rsp: u64,
    pub rflags: u64,
}

// ── Capability Object Types ────────────────────────────────────────

pub const CAP_TYPE_NULL: u64 = 0;
pub const CAP_TYPE_UNTYPED: u64 = 1;
pub const CAP_TYPE_TCB: u64 = 2;
pub const CAP_TYPE_CNODE: u64 = 3;
pub const CAP_TYPE_ENDPOINT: u64 = 4;
pub const CAP_TYPE_NOTIFICATION: u64 = 5;
pub const CAP_TYPE_VSPACE: u64 = 6;
pub const CAP_TYPE_FRAME: u64 = 7;
pub const CAP_TYPE_IOPORT: u64 = 8;
pub const CAP_TYPE_INTERRUPT: u64 = 9;
pub const CAP_TYPE_POLICY: u64 = 10;
pub const CAP_TYPE_IOMEM: u64 = 11;
pub const CAP_TYPE_SHARED_FRAME: u64 = 12;
pub const CAP_TYPE_VIRTIO_DEVICE: u64 = 13;
/// R0.5 (Phase 14): Vm-family object types. Their legal rights set is
/// `CAP_RIGHT_READ|WRITE|GRANT|REVOKE` — EXECUTE is never legal
/// (`shared/src/r05_vm_policy.rs`).
pub const CAP_TYPE_VM: u64 = 14;
pub const CAP_TYPE_VCPU: u64 = 15;
pub const CAP_TYPE_GUEST_MEMORY: u64 = 16;
/// R0.6 (Phase 18): `DmaDomain` — kernel `CapType::DmaDomain`. Same legal
/// rights set as the Vm family (`READ|WRITE|GRANT|REVOKE`); created by
/// `SYS_DMA_DOMAIN_CREATE`, never retypeable from Untyped.
pub const CAP_TYPE_DMA_DOMAIN: u64 = 17;
/// R0.8 (Phase 24): `Authority` — kernel `CapType::Authority`. A
/// kernel-issued grant of a non-device capability class; issued ONLY by
/// `SYS_DEVICE_CLAIM`. Non-retypeable, non-delegable over every channel
/// (COPY/MINT/MOVE reject; IPC transfer rejects), mint-once per claim
/// per class, generation-exact via the claim generation. Legal rights
/// are exactly `READ|WRITE` — fixed at issuance, never `GRANT`.
/// `object_ref` packs the u8 grant class (`AUTHORITY_GRANT_*`).
pub const CAP_TYPE_AUTHORITY: u64 = 18;

// ── R0.8 Authority grant classes (object_ref payload, §6) ────────────

/// Grant class 1 — VM-hosting authority (`SYS_VM_CREATE` input).
pub const AUTHORITY_GRANT_VM_HOSTING: u64 = 1;
/// Grant class 2 — device-DMA authority (`SYS_DMA_DOMAIN_CREATE` input).
pub const AUTHORITY_GRANT_DEVICE_DMA: u64 = 2;
/// Grant class 3 — broker/claim-facing (the claim anchor class).
pub const AUTHORITY_GRANT_BROKER_FACING: u64 = 3;

// ── Capability Rights Bits ─────────────────────────────────────────

pub const CAP_RIGHT_READ: u32 = 1 << 0;
pub const CAP_RIGHT_WRITE: u32 = 1 << 1;
pub const CAP_RIGHT_EXECUTE: u32 = 1 << 2;
pub const CAP_RIGHT_GRANT: u32 = 1 << 3;
pub const CAP_RIGHT_REVOKE: u32 = 1 << 4;
pub const CAP_RIGHT_ALL: u32 = 0x1F;

// ── Frame Map Flags ────────────────────────────────────────────────

pub const FRAME_MAP_WRITE: u64 = 1 << 0;
pub const FRAME_MAP_EXEC: u64 = 1 << 1;
pub const FRAME_MAP_WC: u64 = 1 << 2;
/// A-D1-2: `SYS_SHAREDFRAME_MAP`-only flag bit — when set, the door
/// installs one 2 MiB huge-PDE leaf over a contiguous 512-page,
/// 2 MiB-aligned extent of the delegated window backed by one live
/// 2 MiB `FrameObject` at a 2 MiB-aligned `user_vaddr`. Deliberately
/// not part of `FRAME_MAP_KNOWN_BITS` (which lives kernel-side):
/// sibling map doors (SYS_FRAME_MAP, MAP_ANON, DMA) keep refusing
/// bit 3 as an unknown flag.
pub const SHAREDFRAME_MAP_HUGE: u64 = 1 << 3;
/// A-D1-5: `SYS_SHAREDFRAME_MAP`-only flag bit — when set, the door
/// installs one 1 GiB PDPT-PS leaf over a contiguous 262144-page,
/// 1 GiB-aligned extent of the delegated window backed by one live
/// 1 GiB `FrameObject` at a 1 GiB-aligned `user_vaddr`. Deliberately
/// not part of `FRAME_MAP_KNOWN_BITS` (which lives kernel-side):
/// sibling map doors (SYS_FRAME_MAP, MAP_ANON, DMA) keep refusing
/// bit 4 as an unknown flag. Mutually exclusive with
/// `SHAREDFRAME_MAP_HUGE`.
pub const SHAREDFRAME_MAP_1G: u64 = 1 << 4;

// ── Retype Object Size Bits ────────────────────────────────────────

pub const ENDPOINT_SIZE_BITS: u8 = 6; // 64 bytes
pub const NOTIFICATION_SIZE_BITS: u8 = 6; // 64 bytes
pub const TCB_SIZE_BITS: u8 = 11; // 2 KiB
pub const FRAME_4K_SIZE_BITS: u8 = 12; // 4 KiB
/// G8 (architect ruling): a 2 MiB frame cap — the grant's hugepage
/// granularity, minted one per aligned 2 MiB span (1 CDT node per
/// 2 MiB instead of 512 per span).
pub const FRAME_2M_SIZE_BITS: u8 = 21; // 2 MiB
/// A-D1-5: a 1 GiB frame cap — the gigantic-page granularity a
/// `SHAREDFRAME_MAP_1G` install's whole-extent backing requires.
pub const FRAME_1G_SIZE_BITS: u8 = 30; // 1 GiB

// ── IPC Constants ──────────────────────────────────────────────────

/// Maximum data words per IPC message.
pub const IPC_MAX_DATA_WORDS: usize = 8;

/// Maximum capabilities transferred per IPC message.
pub const IPC_MAX_EXTRA_CAPS: usize = 3;

/// IPC-FASE1 — the per-TCB IPC buffer layout (`SYS_TCB_SET_IPC_BUFFER`,
/// row 87). The kernel accesses this structure ONLY through the bound
/// frame's physical address via the direct map — the recorded user
/// vaddr is never dereferenced — which makes the output write
/// infallible by construction. 512 bytes; a bound frame must be at
/// least one page.
///
/// Regions: the *send envelope* (`send_words` carries words 1..=7
/// when R10 says they exist — R8 ignored; `send_cptrs` carries the
/// cap CPtrs when R9 says they exist — R12 ignored), the *receive
/// window* (declared by the receiver, read and revalidated by the
/// kernel inside the delivery commit hold), and the *output block*
/// (kernel-written `RecvOutput` shape — `out_cap_slots` reports the
/// indices the caps took inside `recv_dest_cnode` for window
/// deposits, or the root-CNode slots for the unbuffered path).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IpcBufferAbi {
    /// Extra message words beyond word0 (word1..=word7); R10 stays the count.
    pub send_words: [u64; 7],
    /// CPtrs in the sender's CSpace of the caps to transfer; R9 stays the count.
    pub send_cptrs: [u64; IPC_MAX_EXTRA_CAPS],
    /// Receive window: CPtr (in the receiver's root CSpace) of the
    /// destination CNode, the first slot index, and the declared
    /// capacity (`<= IPC_MAX_EXTRA_CAPS`). `slot_count == 0` declares
    /// no window — any cap-carrying sender is refused.
    pub recv_dest_cnode: u64,
    pub recv_first_slot: u64,
    pub recv_slot_count: u64,
    /// Kernel-written delivery output — same shape as `RecvOutput`.
    pub out_sender_tid: u64,
    pub out_badge: u64,
    pub out_label: u64,
    pub out_length: u64,
    pub out_words: [u64; 8],
    pub out_extra_caps_count: u64,
    pub out_cap_slots: [u64; IPC_MAX_EXTRA_CAPS],
    /// Reserved for later IPC phases — must be zero on bind.
    pub reserved: [u64; 35],
}

const _: () = assert!(core::mem::size_of::<IpcBufferAbi>() == 512);

// ── Registry IPC Protocol ──────────────────────────────────────────

pub const REGISTRY_CMD_REGISTER: u64 = 0x1000;
pub const REGISTRY_CMD_LOOKUP: u64 = 0x1001;

pub const REGISTRY_MAX_NAME_BYTES: usize = 32;
pub const REGISTRY_MAX_NAME_WORDS: usize = 4;

// ── CSpace Bootstrap Slot Conventions ──────────────────────────────
//
// a-shared-corr (F-SHARED-1-4): the canonical literals live in
// `crate::slot_layout` (`BOOTSTRAP_ROOT_*` — that file is the declared
// SSOT for the bootstrap root CNode's frozen layout). The
// `CSPACE_*_SLOT` names below are literal-equal aliases kept for the
// existing import paths — the two families can never drift. Host pins
// assert the equality structurally.

/// Slot 0: self-capability (CNode pointing to root CNode itself).
pub const CSPACE_SELF_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT;

/// Slot 1: bootstrap untyped memory (4 MiB — kernel `BOOTSTRAP_UNTYPED_ORDER` = 10).
pub const CSPACE_BOOTSTRAP_UNTYPED_SLOT: u64 =
    crate::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;
pub const CSPACE_IOPORT_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT;
pub const CSPACE_INTERRUPT_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT;
pub const CSPACE_POLICY_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT;

// ── Telemetry & Scheduling Policies ────────────────────────────────

use core::sync::atomic::AtomicU64;

/// Shared telemetry page layout
#[repr(C)]
pub struct TelemetryData {
    pub context_switches: AtomicU64,
    pub syscall_count: AtomicU64,
    pub page_faults: AtomicU64,
    pub cpu_ticks: AtomicU64,
    pub context_switches_cores: [AtomicU64; 4],
    /// Bitmask of scheduler CPUs that have registered online
    /// (`ONLINE_TLB_CPUS`). The AI daemon's imbalance migrator gates on
    /// this so absent cores (which read as permanently-zero counters) are
    /// never migration targets.
    pub online_cpus: AtomicU64,
    /// IPC Fase 5 — the published scheduler clock: the BSP queue's
    /// `local_ticks` face, a monotonic µs count written by the single
    /// mutation point of that clock (the BSP's `timer_tick` advance).
    /// Every IPC deadline (R15 on SEND/RECV/CALL/REPLY_RECV) is an
    /// absolute instant on THIS clock: `0` = block forever,
    /// `deadline <= sched_now_us` = already lapsed — expires
    /// immediately as `SYS_ERR_IPC_TIMEOUT` without queueing.
    /// Advances with BSP scheduler activity; a fully-idle BSP arms a
    /// 1 ms heartbeat so the face never freezes unboundedly.
    pub sched_now_us: AtomicU64,
    /// Wall clock (additive, offset 80): `WALL_STATUS_SET` (1) when the
    /// boot-time CMOS RTC read produced a plausible UTC time, else
    /// `WALL_STATUS_NOT_SET` (0) = "clock not set". Written once by the
    /// kernel before any user domain runs, never again.
    pub wall_status: AtomicU64,
    /// Wall clock (additive, offset 88): Unix seconds (UTC) at the instant
    /// `sched_now_us == wall_mono_ref_us`. Valid only when `wall_status`==1.
    pub wall_unix_s_at_ref: AtomicU64,
    /// Wall clock (additive, offset 96): the `sched_now_us` value sampled
    /// when the RTC was read. User space computes
    /// `now = wall_unix_s_at_ref + (sched_now_us - wall_mono_ref_us) / 1e6`.
    pub wall_mono_ref_us: AtomicU64,
}

/// Dynamic scheduling policy rules sent by the AI daemon
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct PolicyRules {
    pub target_tid: u64,
    pub new_budget: u64,
    pub new_period: u64,
    pub priority_cap: u8,
}

/// ADR-0005 memory-grant ABI: dedicated SystemManager untypeds (one 4 MiB
/// buddy-safe block each) from which the loader pre-provisions child heaps
/// and worker stacks, so children never need the uncapped anon-mapping
/// concession. Children get mapped memory, not caps — they cannot unmap,
/// share, or grow the grant.
///
/// G7 (R-AI-4 profile budget): the assistant's declared grant is 96 MiB —
/// the original 24..28 band plus 1040..1058, the first free run above
/// the console band (r28_1 init-root audit). w13-guest-oom grew the
/// pool to 72 slots (288 MiB): the vmm_smoke carrier's guest-RAM floor
/// (256 MiB) plus the staged payload window cannot ride 24 — the
/// 1065..1112 block is the U5-vintage pool territory, surveyed vacant
/// since the U11 relocation to 3760..3888 (pm spawn_pool.rs census).
pub const AGENT_MEM_UNTYPED_SLOTS: [u64; 72] = [
    24, 25, 26, 27, 28, 1040, 1041, 1042, 1043, 1044, 1045, 1046, 1047, 1048, 1049, 1050, 1051,
    1052, 1053, 1054, 1055, 1056, 1057, 1058, 1065, 1066, 1067, 1068, 1069, 1070, 1071, 1072, 1073,
    1074, 1075, 1076, 1077, 1078, 1079, 1080, 1081, 1082, 1083, 1084, 1085, 1086, 1087, 1088, 1089,
    1090, 1091, 1092, 1093, 1094, 1095, 1096, 1097, 1098, 1099, 1100, 1101, 1102, 1103, 1104, 1105,
    1106, 1107, 1108, 1109, 1110, 1111, 1112,
];
/// Bytes each [`AGENT_MEM_UNTYPED_SLOTS`] retype can cover (one
/// FRAME_UNTYPED_ORDER window, 4 MiB) — a declared domain memory grant
/// is validated against this pool total.
pub const AGENT_MEM_SLOT_BYTES: u64 = 4 * 1024 * 1024;
/// Pool total the ADR-0005 agent-memory untypeds can provision
/// (72 × 4 MiB = 288 MiB) — the audit bound every declared domain
/// grant shares with the agent heap/staging draws.
pub const AGENT_MEM_POOL_BYTES: u64 = AGENT_MEM_SLOT_BYTES * AGENT_MEM_UNTYPED_SLOTS.len() as u64;
/// Declared weight-staging grant for the `assistant` domain (G4 /
/// R-AI-4): the loader pre-provisions this zeroed, RW range inside the
/// child's VSpace before the claim loop — mapped memory, never caps —
/// and the domain stages its model blob into it through the vfs READ
/// stream. Fail-closed both ways: the spawn refuses an invalid or
/// unprovisionable declaration, the domain refuses a stream that would
/// overrun the grant. The address follows the established convention —
/// `0x6000…` is the reserved weight-payload band in any child VSpace
/// (init/src/runtime.rs: safetensors/initramfs payload mappings stage
/// there for agents).
pub const ASSISTANT_WEIGHT_BASE: u64 = 0x6000_0000_0000;
/// Declared bytes at [`ASSISTANT_WEIGHT_BASE`] — the assistant
/// domain's whole staging budget. G8 (architect ruling — the G7
/// 96 MiB ruling stands): the CDT bound was structural, not a
/// node-count problem — grant frames mint at 2 MiB granularity where
/// the region allows (1 CDT node per 2 MiB → 48 frame nodes + stores
/// for the whole 96 MiB grant) instead of 4 KiB (24,576 nodes ≫
/// `MAX_CDT_NODES`=2048, the verbatim death at grant page 1783).
/// Sub-hugepage residue and sub-huge untyped spans stay 4 KiB.
/// 96 MiB <= the ADR-0005 pool total (288 MiB since w13-guest-oom —
/// the declared grant is unchanged; the pool now also carries the
/// vmm carrier's guest RAM) — SmolLM2-135M-Instruct Q4_0 (91.9 MB)
/// plus its KV/scratch carve fits inside it.
pub const ASSISTANT_WEIGHT_BYTES: u64 = 96 * 1024 * 1024;
pub const AGENT_HEAP_BASE: u64 = 0x5000_0000_0000;
pub const LLM_HEAP_SIZE: u64 = 16 * 1024 * 1024;
pub const VISION_HEAP_SIZE: u64 = 2 * 1024 * 1024;
pub const LLM_WORKER_STACK_BASE: u64 = 0x5200_0000_0000;
pub const LLM_WORKER_STACK_STRIDE: u64 = 0x10000;
pub const LLM_WORKER_STACK_SIZE: u64 = 0x4000;
