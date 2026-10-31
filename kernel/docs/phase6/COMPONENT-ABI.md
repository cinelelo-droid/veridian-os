# COMPONENT-ABI — VeridianOS native component ABI (Phase 6 / S5)

Status: **UNSTABLE** (ARCH-DECISION-2 §5). No stability promise before
Phase 8/9. Designed for three consumers: the VMM, native drivers, native
apps.

Sources of truth (kept in sync by the `abi_gates` host tests):

- `kernel/src/syscall/abi.rs` — kernel dispatch surface
- `shared/src/syscall_abi.rs` — user-space contract (numbers, capability
  types, rights, IPC message layout)

## 1. Spawning

Components are spawned **only** by the boot consumer (`consume()` /
`consume_collection_and_spawn`) from a fail-closed manifest collection
(`manifest.vcmf`, `component/collection.rs`). There is **no `SYS_SPAWN`**:
a syscall that creates authority from nothing would bypass the
declaration→validation→pin pipeline.

Spawn pipeline (per component, S3): USTAR resolve by entrypoint symbol →
SHA-256 → pinned-allowlist verify (constant time) → fresh VSpace + MINIMAL
CSpace root (ADR-0005) → `loader::elf::load_elf` → kernel-owned stack pages
→ `sched::scheduler::create_user_thread` → `BootSet` record. Any failure ⇒
nothing spawns (`[CM] rejected reason=…`, BSP-only idle).

### RootTask and collection ABI

RootTask is an ordinary ring-3 component: it receives the same bounded model,
minimal CSpace, VSpace, ELF loading, and explicit capability grants as every
other component. There are no RootTask-private kernel hooks. VMX/SVM remains a
separate ring-0 isolation mechanism; component identity does not imply a VM.

The VCMC collection header carries the component ABI version and exactly one
RootTask frame index: byte 5 = ABI major, byte 6 = ABI minor, byte 7 = root
index. ABI 1.0 requires root index zero (RootTask starts first), supports
RootTask/Service collection roles, and uses exact version matching while the
ABI is UNSTABLE. ABI 1.0 is defined in `veridian_shared::component_abi`;
unsupported versions or root indexes reject the collection before spawn.

## 2. Entry convention

`create_user_thread` (kernel) delivers: `rdi = 0`, `rsi = 0`,
`user_arg0 = 0` today; the component finds its identity via `SYS_THREAD_ID`
/ `SYS_THREAD_ARG0`. Stack top is `0x7FFF_FFFF_F000` (4 pages, no-execute).
Entry point = ELF `e_entry` (resolved by the loader, verified by the pin).

## 3. Capability layout

Every component starts with a MINIMAL CSpace root (ADR-0005): its self
CNode + one bootstrap Untyped. Everything else arrives by explicit grant
(F-16: reject-at-declaration in the manifest, mask-at-delegation in
`Capability::mint`). Abstract manifest capability requests (service /
filesystem / network / device / compute) are validated and recorded; they
are minted as real capabilities only through the S6 broker delivery
interface (`deliver_mmio` / `deliver_irq` / `deliver_dma_domain`) — never
by the manifest alone.

## 4. IPC contract

Rendezvous synchronous IPC (seL4-like): 8 words + up to 3 capability
transfers per message (`SYS_SEND` / `SYS_RECV` / `SYS_CALL` /
`SYS_REPLY_RECV`). `SYS_SIGNAL` / `SYS_WAIT` are notification semantics
(NOT POSIX signals/waitpid — see INV-POSIX below).

## 5. INV-POSIX (hard rule)

POSIX (`open`/`fork`/`dup`/`pipe`/…) lives **only** in user-space
libraries. The kernel ABI contains no POSIX verb — enforced by the
`abi_gates` host tests (banned-name scan of both ABI sources, drift gate
between the twin files, dense-numbering gate 0..N with no insertions).

## 6. ABI hygiene

Syscall numbers are contiguous from 0; new syscalls append, never insert.
Both ABI files carry the same `SYS_*` set; the drift gate fails the build
if they diverge.
