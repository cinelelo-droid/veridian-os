# Security findings — syscall surface & user-copy path @ c3073c1

Hark Lane-C audit, 2026-10-23. Tree: `integration/native-alpha` @
`c3073c126` (worktree branch `hark/ring0-doc-drift`). Scope: the syscall
dispatcher (`kernel/src/syscall/mod.rs` `dispatch()`), the handlers it
calls for numbers 0–77, and `kernel/src/mm/usercopy.rs`. **No kernel code
was changed by this audit**; every item below is a proposal for the owning
lane. Paths are relative to `kernel/src/` unless stated.

Threat model assumed: a ring-3 component (e.g. a spawned agent) that holds
only the capabilities init gave it, possibly with several threads sharing
one VSpace, trying to break isolation, escalate, or deny service to other
components. There is **no per-component syscall filter** in the kernel
(no allowlist found by grep), so every cap-free syscall is reachable by
every component. Default kernel features are empty (`kernel/Cargo.toml`
`default = []`), so feature-gated findings are rated for the profile that
enables them.

Severity scale: **High** = isolation/TCB property broken or a missing
hardware hardening that makes any kernel bug much worse; **Medium** =
cross-component DoS/integrity of a shared kernel resource, or a plausible
memory-safety race not yet proven; **Low** = limited DoS/info leak or
design-level rights looseness; **Info** = worth recording, not a defect.

## Ranked summary

| ID | Severity | Title | Where |
|----|----------|-------|-------|
| F-1 | **High** (hardening) — **FIXED** (part 1 SMEP+WP 11633f71e; part 2 SMAP on hark/smap) | SMEP/SMAP never enabled; user copies rely on a validate-then-copy page walk that is not atomic with sibling unmap/protect | `arch/x86_64/context.rs:333-348`, `mm/usercopy.rs:43-53`, `:104-114`, `:242-285` |
| F-2 | **High** (confirmed by code reading) — **FIXED** on hark/ipc-copyout-pin (copy-out fence) | Cross-VSpace IPC copy-out writes through the direct map after a translate that is not serialized against leaf unmap/reclaim | `mm/usercopy.rs:163-229`, `mm/vmm.rs:1338-1350`, `:1763`, `syscall/mod.rs:3887-3916`, `:4355-4380` |
| F-3 | **High** under `hypervisor-linux-smoke` (N/A default) | `SYS_GUEST_RUN` is cap-free: any component can seize CPU0/COM1, kill another session, self-widen affinity | `syscall/mod.rs:6933-6943`, `guest_console.rs:124-172`, `:191-204` |
| F-4 | **Medium** | `SYS_STALLWATCH` is cap-free: any component can mute COM1 (the kernel's evidence channel) for up to ~2×600 000 ticks and spam full TCB dumps | `syscall/mod.rs:6857-6884`, `stallwatch.rs:254-260` |
| F-5 | **Medium** — FIXED round 5 (`hark/klog-random-caps`) | `SYS_KLOG_READ` is cap-free and destructive: any component can erase the shared kernel log and read kernel diagnostics incl. page-table physical addresses | `syscall/mod.rs:6817-6856`, `klog.rs:105-125`, `mm/usercopy.rs:268-273` |
| F-6 | **Low–Medium** — MITIGATED round 5 (per-call cap; CSPRNG still open) | `SYS_GET_RANDOM` is cap-free and drains a single 256-byte pool: entropy starvation of other components | `syscall/mod.rs:6885-6932`, `entropy.rs:37-52` |
| F-7 | **Low** — OPEN (proposal in §F-7 status, round 5) | `SYS_PRINT` is cap-free and unfiltered: serial/log injection of forged kernel/init markers | `syscall/mod.rs:2340-2393` |
| F-8 | **Low** | `SYS_VM_CREATE` allocates backend pages before the authority check | `syscall/mod.rs:6330-6352`, `cap/space.rs:2218` |
| F-9 | **Low** | IRQ bind/ack authorized by `Interrupt READ` | `syscall/mod.rs:3338`, `:5289` |
| F-10 | **Low** — FIXED: rights half (option (b): REVOKE required for subtree revoke only, hark/f10-revoke-enforce); sweep half (O(subtree) via CNode-pool reverse index, hark/f10-sweep) | `SYS_CNODE_REVOKE` checks no right and does an O(all CNode slots) sweep under the global `CAP_SPACE` lock per call | `syscall/mod.rs:2482-2513`, `cap/space.rs:4217-4300` |
| F-11 | **Info** | `SYS_VIRTIO_READ_CFG`: 8-byte all-ones read collides with the error value; no width alignment | `syscall/mod.rs:6266-6309` |
| F-12 | **Info** | Stale in-code comments claim 67–69 are reserved | `syscall/abi.rs:173`, `syscall/mod.rs:6139` |

Checked and **not** flagged (spot-verified at c3073c1): numeric narrowing
on RETYPE/PRINT/CNODE_* (`try_from`, `mod.rs:1017-1037`, `:2343-2353`,
`:1067`); MINT unknown-bit rejection (`mod.rs:2416`, `CapRights::ALL` =
0x1F at `cap/capability.rs:85`); FRAME_MAP W^X + rights + cross-root
REVOKE (`syscall/helpers.rs:103-135`, `mod.rs:1139-1143`); SEND extra-word
bound + null check before copyin (`mod.rs:310-338`); POLICY_INJECT fixed-
size POD copyin (`mod.rs:7699-7703`; `PolicyRules` is all-integer
`repr(C)`, `shared/src/syscall_abi.rs:888-896`); `RecvOutput` /
`FaultSnapshotAbi` byte-viewed for copy-out have no padding (`syscall/abi.rs:789-799`,
`shared/src/syscall_abi.rs:666-674`), so no kernel-stack leak;
VIRTIO_READ_CFG offset overflow (`checked_add`, `mod.rs:6271`);
SYS_KLOG_READ / SYS_GET_RANDOM length clamps (`mod.rs:6829-6830`,
`entropy.rs:47-52`). `SYS_TCB_STATE` (`mod.rs:6801-6816`,
`sched/scheduler.rs:2074-2083`) discloses any tid's scheduler state
without a cap — accepted by design in its own comment; not flagged.

---

## F-1 — SMEP/SMAP never enabled; validate-then-copy is the only U/S enforcement — **High (hardening)**

**Where.** CR4 is written in `arch/x86_64/context.rs:333-348` (sets only
OSFXSR bit 9, OSXMMEXCPT bit 10, OSXSAVE bit 18) and in the AP trampoline
`arch/x86_64/smp.rs:113-116` (PAE, PGE, OSFXSR). `grep -rn SMAP|SMEP`
over `kernel/src` finds only the comment `mm/usercopy.rs:235`; bits 20
(SMEP) and 21 (SMAP) are never set, and there is no `stac`/`clac`. CR0.WP
is set on APs (`smp.rs:130-133`, `or eax, 0x80010001`) but the BSP never
sets it — it inherits whatever the firmware left.

`copy_from_user` / `copy_to_user` (`mm/usercopy.rs:43-101`, `:104-160`)
first walk the page tables (`validate_user_window{,_write}` →
`validate_user_window_perms`, `:242-285`) requiring USER (and WRITABLE
for writes), and only then run `rep movsb` as supervisor (`:53-92`,
`:114-151`).

**Why it matters.**
1. Without SMEP, any kernel control-flow bug (there are 771 `unsafe`
   sites in code, see `docs/ring0/UNSAFE_INVENTORY.md`) can jump straight
   to attacker-mapped user code (ret2usr). Without SMAP, any accidental
   kernel dereference of a user-controlled pointer silently succeeds.
2. The page walk is a time-of-check: a sibling thread sharing the VSpace
   can `SYS_FRAME_PROTECT`/`SYS_FRAME_UNMAP`+`SYS_FRAME_MAP` the page
   between the walk and the `rep movsb`. Unmapping is handled (the
   recovery window turns the #PF into `Unmapped`), but **permission
   downgrades are not**: on the BSP with firmware-cleared CR0.WP a
   copy-out lands in a page that was just made read-only (e.g. a shared
   RO frame), and nothing in hardware re-checks U/S. The file's own
   comment (`:233-238`) states the kernel "must not assume" WP.

**Proposed minimal fix.** Enable CR4.SMEP (bit 20) and CR4.SMAP (bit 21)
on every CPU when CPUID.7.0:EBX[7]/[20] report them; bracket the two
`rep movsb` blocks in `mm/usercopy.rs` with `stac`/`clac` (inside the
recovery window, cleared on both exit paths). Set CR0.WP explicitly on
the BSP early in boot. With SMAP+WP on, the page walk becomes a fast-fail
pre-check rather than the security boundary, and the TOCTOU is closed by
hardware. Add a negative QEMU test (`-cpu ...,+smap,+smep`) that a kernel
read of an unvalidated user VA faults.

**Status (2026-10-24): FIXED on CPUs that report SMEP/SMAP.**

*Part 1 (merged 11633f71e, `hark/smep-wp`).* `arch/x86_64/cpu_hardening.rs::init_this_cpu`
runs on every CPU (BSP `arch/x86_64/mod.rs`, APs `smp.rs` both variants):
CR0.WP set unconditionally; CR4.SMEP set when CPUID.7.0:EBX[7]. Usercopy
#PF/#GP recovery redirect made a volatile frame store (release-build UB fix).
Probe `hark-smep-probe`.

*Part 2 (`hark/smap`).* CR4.SMAP set when CPUID.7.0:EBX[20]; `[SEC]` line is
now `SMEP=on|unsupported SMAP=on|unsupported WP=on cpu=N`.
`SMAP_ACTIVE` (AtomicBool, armed on the BSP before CR4.SMAP) gates every
`stac`/`clac`, which #UD without SMAP. Audit of ring-0 accesses to user VAs:
the only sanctioned ones are the two `rep movsb` windows; every other kernel
touch of user memory (`copy_to_user_in_vspace` / IPC fastpath copy-out, ELF
loader, stack provisioning `syscall/mod.rs` RETYPE/FRAME paths, telemetry,
klog/entropy, gcp mailbox, SVM/VMX guest memory) goes through the direct map
or kernel-only mappings, and SYSCALL entry never dereferences the user stack
(only saves RSP in `gs:[0]`). Sites:

| Site | What |
|---|---|
| `mm/usercopy.rs:81` / `:92` / `:105` | `copy_from_user`: `stac` before `rep movsb`, `clac` on success exit and on the recovery label |
| `mm/usercopy.rs:161` / `:172` / `:185` | `copy_to_user`: same |
| `arch/x86_64/interrupts.rs:373` (#GP), `:450` (#PF) | usercopy recovery redirect also clears RFLAGS.AC in the frame |
| `arch/x86_64/idt.rs:105` | `isr_common_stub`: gated `clac` on every interrupt/exception entry (hardware does not clear AC on gate delivery; iretq restores the interrupted AC) |
| `arch/x86_64/syscall.rs:52` | IA32_FMASK = IF\|DF\|AC (was IF only: ring 3 could enter the kernel with AC=1, i.e. SMAP off, and DF=1 under `rep movsb`) |
| `arch/x86_64/cpu_hardening.rs:110` | `clac` before setting CR4.SMAP |

VM exits: VMX loads host RFLAGS=0x2; SVM #VMEXIT restores the host RFLAGS
saved at VMRUN (kernel AC=0), so neither leaks guest AC into the host.

Evidence (release, smp 4, TCG): `CI_QEMU_CPU=max` → 12/12 PASS, `[SEC]
SMEP=on SMAP=on WP=on` on cpu 0-3, zero `#PF DEBUG` lines in the whole boot
(no missed stac site on the default path). Default `qemu64,+nx` → 12/12 PASS,
`SMAP=unsupported` on all 4, no #UD. `--kernel-features hark-smap-probe`
(max): `ring0-read-user-page no-stac fault-caught=true err=0x1
cr2=0x600000010000` then `copy_from_user(stac) ok=true byte=0x5a
ac_clear_after=true smap verdict=PASS`, 12/12 PASS; same probe on qemu64:
read succeeds (`read=0x5a`), verdict=PASS.

Residual: (1) on CPUs without SMAP the validate-then-copy walk remains the
only U/S check (WP now closes the RO-downgrade case on writes). (2) Paths
not exercised by the default boot profile (guest/hypervisor features,
scripted shell) were audited by reading, not booted with SMAP on. (3) The
F-2 direct-map copy-out race is unaffected by SMAP (kernel mapping).

---

## F-2 — Cross-VSpace copy-out through the direct map is not serialized with leaf unmap/reclaim — **Medium (potential High; exploitability not proven)**

**Where.** `copy_to_user_in_vspace` (`mm/usercopy.rs:163-229`) pins the
receiver VSpace (`pin_vspace_walk`, `:178`), translates each page
(`translate_user(.., true)`, `:200`), then writes the bytes through
`phys + DIRECT_MAP_OFFSET` (`:220-222`). The pin (`mm/vmm.rs:1338-1350`)
is honoured **only** by VSpace destroy (`walk_pins != 0` check at
`mm/vmm.rs:1763` is the sole reader). Callers are the IPC fastpaths that
deliver into a blocked receiver: `SYS_CALL` (`syscall/mod.rs:3887-3916`)
and `SYS_REPLY_RECV` (`:4355-4380`), which hold only the receiver's
per-thread `THREADS` lock (`sched/scheduler.rs:2004-2011`), not
`CAP_SPACE` (no `CAP_SPACE` acquisition in `mod.rs:3470-3990` other than
`with_endpoint_mut` at `:3574`, which is released before the copy).

**Why it matters.** The receiver is blocked, but another thread sharing
its VSpace is not. Between the translate (`:200`) and the write (`:221`)
that sibling can `SYS_FRAME_UNMAP` the leaf (`with_frame_mut`, under
`CAP_SPACE` — a different lock), and then revoke the Frame cap so the
frame is reclaimed. The kernel then writes 152 bytes of `RecvOutput`
(whose `words` are sender-controlled, `syscall/abi.rs:789-799`) into a
physical frame that no longer belongs to the receiver. If that memory can
be re-typed into a kernel object (CNode, page table) inside the window,
this is a capability-forgery / memory-corruption primitive. I did **not**
prove that reclaim+re-retype can complete inside the window (untyped
memory is reused only after `SYS_UNTYPED_RESET`/reclaim, see
`cap/space.rs:4369-4382`), so this is rated Medium pending confirmation.

**Proposed minimal fix (pick one).** (a) Make leaf unmap and frame
reclaim respect the walk pin: refuse/defer `unmap_frame_translations`
and frame reclaim for a VSpace whose record has `walk_pins != 0`
(retry/RETAINED path already exists). (b) Hold `CAP_SPACE` (or a per-
VSpace mapping lock that unmap also takes) across translate+write in
`copy_to_user_in_vspace`. (a) is the smaller change and matches the
pin's documented intent ("pins the live record while it walks",
`syscall/abi.rs:170-172`). Add a 2-CPU stress test: one thread loops
CALL into a receiver whose sibling loops UNMAP/MAP of the receive buffer
page.

**Status (round 4, Lane C, branch `hark/ipc-copyout-pin`, base 422c9512d): CONFIRMED by reading, FIXED.**

*Verdict.* Real. Nothing between the translate and the direct-map write in
`copy_to_user_in_vspace` excludes a concurrent leaf clear + frame reuse:

1. The walk pin is read only by `claim_vspace_destroy` (`mm/vmm.rs:1831`
   after this change; `:1763` at base) — it protects the page *tables*, not
   leaves.
2. `translate_user` takes no lock (`mm/vmm.rs` `translate_user`); every leaf
   clear goes through `PageTableManager::unmap_page`, which serializes only
   against other editors via `PAGE_TABLE_EDIT_LOCK` (`mm/vmm.rs:218`, held
   `:656-680`). The copier never takes that lock.
3. There is **no deferred free / epoch**: the acknowledged shootdown
   (`mm/tlb.rs:358-` `flush_vspace_invalidations_batched`) only waits for
   CPUs whose CR3 is the target root (`ACTIVE_VSPACES`/`PENDING_VSPACES`
   match), i.e. never the copier's CPU, which runs the *sender's* VSpace; and
   a direct-map write does not depend on any user TLB entry anyway. Success
   of the shootdown is documented as authorising immediate reclaim.
4. Concrete free-after-unmap paths reachable by a receiver sibling with no
   further synchronisation: `release_provisioned_user_stack`
   (`syscall/helpers.rs:306-360`: `unmap_page` then `PMM.free(stack_phys)`
   immediately) and the same in `delete_thread` (`sched/scheduler.rs:~4086-4110`)
   — the receiver can aim its `RecvOutput` pointer (r14) into a sibling's
   provisioned stack and delete that sibling; `SYS_FRAME_UNMAP`
   (`syscall/mod.rs:1209-1350`) + revoke → `unmap_frame_translations`
   (`cap/space.rs:6492-6560`) → untyped reclaim; `MAP_ANON` rollback
   (`syscall/helpers.rs` `rollback_anon_user_pages`). A PMM-freed 4 KiB frame
   can be reallocated immediately (page tables, kernel stacks), so the
   152-byte sender-controlled `RecvOutput` write is a kernel memory
   corruption primitive. The window is narrow (one page walk + ≤152-byte
   memcpy), so exploitability needs a precise race, but nothing prevents it.

*Fix.* A per-CPU seqcount copy-out fence (`kernel/src/mm/copyout_fence.rs`,
static in `mm/vmm.rs`):
- copier (`mm/usercopy.rs:251`, `vmm::direct_map_copyout_window`): with
  interrupts off, open the CPU's window (odd seq, root stamped, SeqCst fence)
  **before** the translate, write, then close;
- unmapper (`unmap_page`, `mm/vmm.rs:664`, and the `map_page` shootdown
  rollback `:601`): after the PTE store, SeqCst fence, then spin until every
  window open on the same root has closed — before the shootdown and before
  the frame is returned to any caller that may free it.
Dekker argument: either the unmapper sees the odd seq and waits for the
write, or the copier's translate sees the cleared PTE and fails closed
(`UserCopyError::Unmapped`). Covers all three callers (CALL / REPLY_RECV fast
paths via `helpers.rs` `write_recv_output_to_vspace`).

*Lock ordering.* Deliberately **not** `PAGE_TABLE_EDIT_LOCK`: `unmap_page`
holds it across the shootdown, whose completion calls
`mark_inactive_threads_stale` (`mm/tlb.rs:473/538/651`, locks every
`THREADS[i]`) ⇒ existing order PAGE_TABLE_EDIT_LOCK → THREADS; the IPC fast
paths call the copier under `THREADS[rx]` (`sched/scheduler.rs:2008`) ⇒
taking PAGE_TABLE_EDIT_LOCK in the copier would be AB-BA. The fence window
holds no lock and takes none (bounded walk + memcpy, IF=0), so the
unmapper's spin is bounded and adds no lock edge. A copy on an untracked CPU
index (≥4) or a nested window fails closed.

*Tests.* `kernel/tests/r01a-host/src/f2_copyout_fence.rs` mounts the fence
verbatim and races it with real threads (deterministic "unmap waits for an
in-flight write", late-window-fails-closed, other-root/own-CPU non-blocking,
fail-closed open, 2-thread copy-out vs unmap/free/remap stress, source pins
on the production wiring). Negative control (same stress, fence wait
removed, native aarch64): 1441 / 5 / 1685 writes-after-free in 3 runs;
with the wait: 0 / 0 / 0. Feature `hark-f2-copyout-delay` (default off)
spins inside the window to widen it for boot-level stress.

---

## F-3 — `SYS_GUEST_RUN` has no capability gate — **High under `hypervisor-linux-smoke`; Info in default builds**

**Where.** Dispatch arm `syscall/mod.rs:6933-6943` calls
`guest_console::sys_guest_run(frame.rdi)` with no cap lookup. The real
body (`guest_console.rs:124-172`, feature `hypervisor-linux-smoke`) only
serializes on the `GUEST_CONSOLE_ARMED` flag (`:134`, `:156`). Off CPU0,
it ORs bit 0 into the caller's own `affinity_mask` and arms a
self-migration (`guest_console.rs:191-204`). Without the feature it
returns `SYS_ERR_GUEST_UNSUPPORTED` (`:174-177`). Feature defined at
`kernel/Cargo.toml:134`.

**Why it matters.** In a build with the guest console, any component can
(1) ATTACH and hold CPU0 with interrupts disabled for the whole session
(the attach "parks this thread in kernel for the session", comment at
`mod.rs:6939-6941`; KILL's comment at `guest_console.rs:130-133` confirms
"the running attach owns CPU0 with IF=0") — a whole-core DoS — and claim
the physical COM1 wire; (2) KILL another user's parked guest session,
destroying its state; (3) change its own CPU affinity without the
`Tcb WRITE` cap that `SYS_SET_AFFINITY` requires (`mod.rs:5407-5450`).

**Proposed minimal fix.** Require the same root-gated authority that
`SYS_VIRTIO_BIND` uses — `lookup_typed_cptr(rsi, CapType::Policy,
CapRights::WRITE)` (`mod.rs:6202`) — or the VM authority grant used by
`SYS_VM_CREATE`, before `sys_guest_run`. Pass the cap in RSI so the ABI
stays additive.

---

## F-4 — `SYS_STALLWATCH` lets any component silence COM1 and spam dumps — **Medium**

**Where.** `syscall/mod.rs:6857-6884` (no cap). `MUTE` →
`l04_stall_dump::schedule_mute(rsi, rdx)`; clamps in `stallwatch.rs:254-260`
(`MUTE_MAX_TICKS = 600_000`, "~100 min at ~100 Hz", applied separately to
delay and duration). `DUMP` forces a full TCB-table + core-queue dump.

**Why it matters.** COM1 is the kernel's external evidence channel and
the input of the boot/CI gates. Any component can open a silence window
of up to 600 000 ticks starting up to 600 000 ticks in the future (and
re-arm it indefinitely), during which `write_byte` drops kernel output —
hiding its own later activity and kernel fault reports. `DUMP` in a loop
turns into serial/CPU DoS. The "dump bytes already leave the machine"
justification (`syscall/abi.rs:202-203`) covers confidentiality, not
integrity/availability of the log.

**Proposed minimal fix.** Keep `STATUS` cap-free; require `Policy WRITE`
(as `SYS_VIRTIO_BIND`, `mod.rs:6202`) for ARM/DISARM/MUTE/DUMP, passed in
R10 (unused by the verb today). Optionally rate-limit DUMP.

---

## F-5 — `SYS_KLOG_READ` is cap-free, destructive, and exposes kernel addresses — **Medium**

**Where.** `syscall/mod.rs:6817-6856`. `KLOG_READ_F_CLEAR` drains the ring
without copying (`:6822-6827`); a normal read advances the **shared**
cursor in `Klog::read` (`klog.rs:105-125`) before `copy_to_user` runs
(`mod.rs:6842`), so bytes are lost if the copy faults. Kernel messages
include page-table physical addresses on every failed user-pointer
validation (`mm/usercopy.rs:268-273`, "PML4 {}") and stack VAs
(`mod.rs:2219`).

**Why it matters.** Any component can erase the log for every other
reader (including a supervisor doing post-mortem), and read kernel-
internal layout (PML4 physical addresses, TCB dumps triggered via F-4)
that helps exploit any memory-safety bug. Unknown RDX bits are ignored
rather than rejected (only bit 0 is tested, `:6822`), unlike the strict-
decode policy elsewhere.

**Proposed minimal fix.** Gate CLEAR (and ideally reads) on a log/Policy
cap; reject unknown flag bits; peek-then-commit the cursor only after a
successful `copy_to_user`; drop the PML4 address from the
`[DEBUG USERCOPY]` line (or print it only under a debug feature).

**Status (round 5, Lane C, branch `hark/klog-random-caps`, base 6aa9f5209): FIXED.**

* *(a) strict decode.* `klog::klog_read_mode` (`klog.rs:69`) accepts only
  0 (consume), `KLOG_READ_F_CLEAR` (bit0) and the new `KLOG_READ_F_PEEK`
  (bit1); unknown bits and CLEAR|PEEK return the verb's existing
  `u64::MAX` (`syscall/mod.rs:6835`). ABI bits are compile-time asserted
  equal to the decoder's (`syscall/abi.rs:202-203`).
* *(b) authority.* The modes that move the **shared** cursor (consume and
  CLEAR) require a `Policy` cap with **READ** in R10
  (`syscall/mod.rs:6843`); PEEK stays cap-free. Justification: the verb's
  documented intent was "the bytes already leave the machine on COM1" —
  an argument about *disclosure*, which still holds for a read that
  mutates nothing; it never justified *erasing* the log for other readers.
  `Policy` is the repo's system-manager token (VIRTIO_BIND / TCB_MIGRATE /
  POLICY_INJECT, ADR-0005 seeds it only into root). READ rather than WRITE
  so the operator shell can hold a READ-only mint of it without gaining
  any other authority — every other Policy gate demands WRITE, and the
  host pin `f5_policy_read_confers_only_log_consume` keeps it that way.
  Init mints that token into the shell CSpace (slot 13 — 12 is the spawn endpoint,
  `SHELL_CPTR_LOG_POLICY`) and `dmesg` / `dmesg -c` pass it.
* *(c) no loss on fault.* `KlogRing::peek(offset)` + monotonic
  `commit(start, n)` (`klog.rs:172`, `:203`); the arm commits each chunk
  only after `copy_to_user` succeeded (`syscall/mod.rs:6878`). A fault
  before any byte moved returns `u64::MAX` (nothing consumed); a later
  fault returns the partial count (those bytes are in the caller's buffer)
  (`:6886`). Concurrent consumers get at-least-once delivery (a stale
  commit is a no-op, never a rewind).
* *(d) address disclosure.* The `[DEBUG USERCOPY]` line prints the PML4
  physical address only under the new opt-in `usercopy-debug` kernel
  feature (`mm/usercopy.rs:336-348`, `kernel/Cargo.toml`). Not done here:
  the stack-VA print at `syscall/mod.rs:2219` (a ring-3 VA, lower value);
  F-4 TCB dumps (lane06 WIP).
  Also still in the ring: `[VMM] PML4 at ...` / `[VMM] Created new VSpace:
  PML4 at ...` boot/spawn lines (`mm/` VSpace creation; seen 7x in the
  round-5 gate serial log) — same class of disclosure, follow-up candidate
  for the same `usercopy-debug`-style gate (or a broader `addr-debug`).
* *Residual.* PEEK still lets any component read the whole 64 KiB backlog
  (same bytes as COM1). If production profiles want the log private,
  gate PEEK on Policy READ too — the shell already holds the token, so
  that is a one-line change plus a pin flip.

---

## F-6 — `SYS_GET_RANDOM` lets one component starve everyone's entropy — **Low–Medium**

**Where.** `syscall/mod.rs:6885-6932`; pool is a single global 256-byte
ring (`entropy.rs:37`), len clamped to it (`entropy.rs:47-52`), drain
semantics ("each byte is served at most once", `syscall/abi.rs:225-226`).
Refill is one device request per empty-pool call under `virtio-rng`
(`mod.rs:6900-6905`).

**Why it matters.** A component looping `GET_RANDOM(256)` keeps the pool
empty; others get 0 bytes (honest, but useless for key generation).

**Proposed minimal fix.** Seed a kernel CSPRNG (e.g. ChaCha20) from the
pool and serve non-draining output; or add a per-caller quota / cap.

**Status (round 5, Lane C, branch `hark/klog-random-caps`): MITIGATED.**
`entropy::GET_RANDOM_MAX_LEN` is now 64 B = pool/4 (`entropy.rs:51`,
compile-time asserted `0 < max < pool`), and the arm's bounce buffer is
sized to it (`syscall/mod.rs:6925-6974`). One call can no longer empty
the shared pool; existing callers are unaffected (init's `rand` asks for
32 B; the return value already reports short counts). **Still open:** a
component looping the verb keeps the pool low between refills — the
durable fix remains a kernel CSPRNG (seeded from the pool, non-draining)
or a per-caller quota keyed on the caller's CSpace root.

---

## F-7 — `SYS_PRINT` allows serial/log injection — **Low**

**Where.** `syscall/mod.rs:2340-2393`: cap-free, ≤4096 bytes, written to
COM1 verbatim; non-UTF-8 bytes are emitted as raw chars (`:2371-2378`).

**Why it matters.** Any component can forge kernel/init markers
(`[SYSCALL]`, `[init] ...`, `[WATCHDOG]`) or terminal control sequences
in the same stream that boot gates and humans read as ground truth.

**Proposed minimal fix.** Prefix each SYS_PRINT burst with a
kernel-generated `[u:<tid>]` tag at line starts and strip C0 control
bytes other than `\n`/`\t`; or gate on a debug cap in production
profiles.

**Status (round 5): OPEN — proposal only, deliberately not implemented.**
Boot/CI gates (`tools/ci-boot-smoke.{sh,ps1}` marker chains) match init's
own `[init] ...` lines, and init prints them through the same SYS_PRINT a
hostile component would use, so any kernel-side prefix applied to every
SYS_PRINT burst rewrites the gate markers. Proposed staging:
1. *Control-byte filter (no gate impact):* in the SYS_PRINT arm, replace
   C0 bytes other than `\n`, `\r`, `\t` and ESC-less text with `?` —
   kills terminal-escape injection (ESC `[2J`, cursor moves) without
   touching any marker. Init's `clear` verb emits `\x1b[2J` through the
   shell/console path, so check whether that path is SYS_PRINT before
   enabling (it would need a console-only exemption).
2. *Provenance tag for non-root callers:* prefix line starts with
   `[u:<tid>] ` only when the caller's CSpace root is NOT the bootstrap
   root (or does not hold a Policy cap) — init's markers stay byte-exact,
   every other component is unforgeable. Needs a cheap per-call
   "is-root" check (`current_cspace_root()` compared against the
   bootstrap root stamp) and a per-TCB "at line start" bit so tags land
   only after `\n`.
3. *Gate hardening:* teach the marker matcher to reject `[u:` prefixed
   copies of protected markers, so a forged `[init] ...` from a child is
   visible as a forgery rather than a pass.

---

## F-8 — `SYS_VM_CREATE` allocates before checking authority — **Low**

**Where.** `syscall/mod.rs:6330-6352` probes and provisions VMCB/VMCS
intercept bitmaps and the NPT/EPT root (`vm.rs:1662-1720`) before
`CapSpace::vm_create` performs `lookup_vm_authority` (`cap/space.rs:2218`).
Pages are released by `Drop` on failure (`arch/x86_64/svm.rs:495`, `:929`;
`arch/x86_64/vmx.rs:544`, `:1748`).

**Why it matters.** An unauthorized caller can repeatedly force PMM
allocations, briefly exhausting low memory for concurrent legitimate
allocations (transient DoS). No leak found.

**Proposed minimal fix.** Do a cheap pre-check of the authority cptr
(`lookup_typed_cptr` for VirtioDevice/Vm WRITE) before provisioning; keep
the authoritative check under `CAP_SPACE`.

---

## F-9 — IRQ bind/ack authorized by a READ right — **Low (design)**

**Where.** `SYS_INTERRUPT_BIND` looks up `Interrupt READ`
(`syscall/mod.rs:3338`); `SYS_IRQ_ACK` likewise (`:5289`).

**Why it matters.** Both mutate interrupt-routing state; a component
given a read-only derived Interrupt cap (to observe) can still bind and
acknowledge, contrary to the READ/WRITE convention used for every other
object family in this file.

**Proposed minimal fix.** Require `CapRights::WRITE` for both (check that
init mints Interrupt caps with WRITE first).

---

## F-10 — `SYS_CNODE_REVOKE`: no rights check, global-lock O(N) sweep — **Low**

**Where.** Arm `syscall/mod.rs:2482-2513` → `revoke_cap_in_slot`
(`cap/space.rs:4217-4252`) checks slot range and CDT generation only; the
sweep then iterates every slot of every CNode under the CDT and
`CAP_SPACE` guards (`cap/space.rs:4261-4300`).

**Why it matters.** Holding a cap suffices to revoke its subtree (seL4-
like, acceptable), but the `REVOKE` right defined in
`cap/capability.rs:82` plays no part here, which the docs did not say.
Each call costs a full scan of all CNodes with the global capability lock
held, so a component can loop revokes on its own caps to stall
capability operations on every CPU.

**Proposed minimal fix.** Document the semantics (done in
`SYSCALL_SURFACE.md`); bound the sweep to the revoked subtree via the CDT
instead of scanning all CNodes, or rate-limit per caller.

**Status (round 4): OPEN — proposal, not implemented.** Requiring
`CapRights::REVOKE` on the target cap (`revoke_cap_in_slot`,
`cap/space.rs:4217-4237`, check `cap.has_right(CapRights::REVOKE)` next to
the CDT-node check) is a one-line kernel change, but it is not small to land
safely: there are ~45 userland `cnode_revoke` call sites (init `main.rs`,
`loader.rs` ×20, `runtime.rs`, `dynrows.rs`, `gcp_agent.rs`, `hello`,
`spawn_exit`) whose targets include minted/derived caps (e.g.
`CPTR_MOVED_ENDPOINT`, the `validate_cnode_revoke` stress slots, loader
recycle slots); each one's mint rights mask must be audited to keep
REVOKE, and many of those paths are only exercised by the scripted-shell /
non-default profiles. Recommended sequencing: (1) add a counter-only
"would-refuse" log in the revoke path, boot default + scripted shell, list
call sites that lack REVOKE; (2) fix their mint masks; (3) flip to refuse.
The O(N) global-lock sweep should be bounded via the CDT subtree walk
separately.

**Status (2026-10-25): rights check ENFORCED — design option (b).**

* Phase 1 (audit log, merged 49f3d203b) found exactly 3 call sites whose
  target lacks REVOKE: `validate_cnode_revoke` (boot-self-tests, R|W
  mint moved to `CPTR_MOVED_ENDPOINT`), and the self-TCB release in
  `spawn_exit` / `hello` (slot 0, WRITE-only mint from the init loader).
  All three are **leaf** deletes (no live CDT descendants).
* Phase 2 as first written ("fix their mint masks") would contradict
  ADR-0005: the self-TCB cap is WRITE-only on purpose (REVOKE there is
  gratuitous cross-root control authority if the cap were delegated), yet
  the A3 exit gate requires the child to drop it before
  `SYS_PROCESS_EXIT`. Options were (a) mint WRITE|REVOKE, (b) seL4-style
  Delete/Revoke split, (c) a dedicated self-release path.
* **Decision (orchestrator, 2026-10-25): (b).** `CapRights::REVOKE` is
  required only for a **subtree** revoke — the target has at least one
  live CDT child (`CapDerivationTree::live_child_count > 0`). Deleting a
  leaf only removes the caller's own authority (nothing derived from it
  exists to be pulled from anyone else), so it stays allowed without
  REVOKE. Why (b): keeps ADR-0005's WRITE-only self-TCB and the
  spawn_exit/hello exit contract unchanged, needs no mint-mask or ABI
  change, and still closes the actual hole — a REVOKE-less holder can no
  longer pull caps it delegated (copies, IPC deposits, mints) out of other
  CSpaces.
* Implementation: `revoke_cap_in_slot_audited` (`cap/space.rs`), after
  the CDT generation check and **before** `cdt.revoke`, computes
  `live_children` and, if `f10_subtree_revoke_refused(cap, live_children)`
  (`live_children > 0 && !REVOKE`), returns
  `Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE)` — nothing revoked, swept or
  reclaimed. The arm maps it to `u64::MAX` like every other cap-rights
  refusal (no new ABI code). Serial: `[F10] refused subtree CNODE_REVOKE
  without REVOKE ...` (deduped) and `[F10] revoke totals: checked=N
  refused=M` (log2-bounded). A caller that lacks REVOKE can still dismantle
  its own subtree leaf-first.
* Kernel-internal CDT revokes are **not** gated (they call `cdt.revoke`
  directly on nodes the kernel itself derived or is tearing down):
  `prepare_ipc_deposit` unwind, `publish_ipc_deposit` fail-closed arm,
  `abort_ipc_deposit`, `move_cap_between_slots` rollback, `reclaim_pass`
  (destroy_cspace / process exit). Source-pinned in
  `kernel/tests/r01a-host/src/f10_revoke_audit.rs`.
* Fail-closed corner: while an IPC deposit is prepared but not yet
  published/aborted, the sender cap has a live derived child, so a
  REVOKE-less sender revoking it in that window is refused; the window is
  inside one `CAP_SPACE` hold, so user code cannot observe it today.
* Still OPEN: the O(all CNodes) sweep under the global lock.

**Status (2026-10-25, `hark/f10-sweep`): sweep bounded to the revoked subtree.**

* The CDT links nodes to each other but NOT to the slot holding each
  node's cap, so the slot side was added where every slot already lives:
  the global CNode slot pool (`cap/cnode.rs`). Per CDT node id it keeps
  `node_refs` (slots whose cap carries that id) and `node_hint` (the slot,
  when exactly one). It is updated inside `CNode::insert` / `remove` /
  `free_slots` under the pool lock, so it is exact by construction and
  independent of CDT state.
* `revoke_cap_in_slot_audited`: after the unchanged option-(b) check and
  `cdt.revoke`, `revoke_sweep_indexed` takes `cdt.last_revoked()` (the
  freed node set), resolves it to pool slots, maps them to (registry
  index, slot) and clears them in the same order as the old loop, with
  the same per-cap bookkeeping (`revoke_sweep_take`: IoPort flag, own-root
  exclusion, 256-candidate bound + `omitted`/orphan work). Cost:
  O(k + R log R + k log k), k = freed nodes, R ≤ 256 registry CNodes,
  instead of O(all slots).
* Exact-equivalence fallback to the original loop (`revoke_sweep_full`)
  whenever the index cannot answer exactly: a node held by > 1 slot, an
  unknown slot, or the **stale flag** — "a dead-edge cap may sit outside
  the freed set" (the old sweep removed those on any revoke). The flag is
  raised by `cdt.revoke` freeing a node a slot still holds (outside this
  path), CDT `init`, an insert whose edge is not proven live
  (`f10_note_inserted_edge`: funnel, IPC publish, raw test insert;
  `CDT.try_lock` failure counts as not proven) and an out-of-range node
  id; it is lowered only after a full sweep, an indexed sweep that started
  with it down, or the destroy-path total sweep in `reclaim_pass`.
* Unchanged: option-(b) check and its position, `abort_ipc_deposit`,
  `prepare/publish_ipc_deposit`, `move_cap_between_slots`, `reclaim_pass`
  (including its own destroy total sweep), CDT quotas (refund still in
  `free_node`), reclamation (`reclaim_pass` on the same candidate list).
* The reclaim step that follows the sweep had a second O(all slots) scan
  under the same lock: `object_referenced` / `object_referenced_valid`
  ("does a live cap still name this candidate object"). Both now go
  through `live_cap_names_object`, same predicate, prefiltered by a
  CNode-pool `(cap_type, object_ref)` bucket count: empty bucket → `false`
  in O(1) (the usual case — the revoke just removed the last cap), a
  bucket hint that passes the full predicate in a registry CNode → `true`,
  anything else → the original scan. Exact in every case.
* Counters: `[F10] revoke totals: ... sweep_indexed=N sweep_full=M
  ref_empty=A ref_hint=B ref_scan=C`.
* Host micro-benchmark (qemu-user on the aarch64 sandbox, so absolute
  times are inflated; ratios are what matter), ns per revoke, old (forced
  reference path) vs new: subtree of 4 — 1 280 slots 8.4 ms → 0.30 ms
  (28×), 4 352 → 65×, 16 640 → 102×, 33 024 slots 232 ms → 2.0 ms (116×);
  leaf mint with the object still referenced — 8.5× / 21× / 32× / 41×.
* Host suite `kernel/tests/r01a-host/src/f10_sweep.rs`: indexed vs forced
  full sweep on 24 deterministic random CSpace forests (~2.5k revokes,
  identical per-step results and full state: slots, CDT count, quotas,
  object liveness, orphan flag), > 256-candidate truncation order, stale /
  duplicate / CDT-reinit / destroy fallbacks, index-exactness recount,
  source pins, and an `#[ignore]` micro-benchmark (`f10_sweep_bench`).

---

## F-11 — `SYS_VIRTIO_READ_CFG` return/alignment — **Info**

`syscall/mod.rs:6266-6309`: an 8-byte read of `0xFFFF_FFFF_FFFF_FFFF`
is indistinguishable from `u64::MAX` error; `offset` need not be aligned
to `width` (unaligned MMIO reads may be split or rejected by devices).
Fix: require `offset % width == 0`; return the value via RDX with status
in RAX.

## F-12 — stale comments — **Info**

`syscall/abi.rs:173` ("68–69 stay reserved") and `syscall/mod.rs:6139`
("matching the reserved 67-69 arms") contradict the implemented arms at
`syscall/mod.rs:6733-6800`.

---

## Method & limits

- Dispatch table enumerated by parsing every top-level arm of the
  `match syscall_num` in `dispatch()` (`syscall/mod.rs:247` →
  `:6944`) and joining against `syscall/abi.rs` constants; all 78 numbers
  (0–77) have exactly one arm; kernel numbers equal
  `shared/src/syscall_abi.rs`. Full index in `docs/ring0/SYSCALL_SURFACE.md`.
- Handlers were read for the cap-free verbs, all new verbs (71–77), the
  user-copy primitives and the IPC copy-out path, plus spot checks listed
  above. The R0.5/R0.6 VM/DMA families delegate into `cap/space.rs`,
  `vm.rs`, `dma_domain.rs`; their rights checks were **not** re-audited
  line by line in this pass.
- No kernel build or boot was run (doc-only task); F-2 in particular needs
  a dynamic reproduction before it is escalated or closed.
