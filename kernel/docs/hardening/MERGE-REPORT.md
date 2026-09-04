# Merge Report — Round 11 (hardening-B + swe17-ring3-hardening)

**Branch:** `hardening-integration`  
**HEAD SHA:** `f8fdcdbce6059401e1d96693d5c92e50b2683e4b` (`f8fdcdb`)  
**Pushed to origin:** yes  
**Status:** QUARANTINED — must not be merged into any base branch, tagged, or used as a release head until the architect's QEMU boot smoke passes.

> Boot smoke deferred to architect solo phase (no QEMU on merge host); hardening-integration quarantined until pass.

---

## Conflict resolutions (architect rulings applied)

### 1. `kernel/src/arch/x86_64/interrupts.rs`
- Preserved the `cpu < 4` bounds guard from `phase6` (B-011 omitted it on the `hardening-B` side).
- Adopted `hardening-B`'s per-CPU `usercopy_start_rip` / `usercopy_end_rip` window check inside that guard.
- Combined result: recovery redirect only happens when `cpu < 4` **and** `frame.rip` is inside `[usercopy_start_rip, usercopy_end_rip)`.
- Ledger line added to `FINDINGS-B.md` #11: "A implementação B-011 omitiu o guarda `cpu < 4` em `interrupts.rs`, resultando num índice não limitado a `CPU_LOCAL[cpu]`; o guarda foi restaurado na resolução do merge (a janela `[usercopy_start_rip, usercopy_end_rip)` só é verificada dentro de `cpu < 4`)."

### 2. `kernel/src/loader/elf.rs`
- Accepted `hardening-B`'s `read_unaligned` comment and ELF header read.
- Kept `phase6`'s user-space limit enforcement (`USER_SPACE_LIMIT`) and `hardening-B`'s checked page-alignment wrap check.
- Preserved `hardening-B`'s checked `copy_delta` arithmetic for file-offset calculation.

### 3. `kernel/src/loader/mod.rs`
- Preserved `phase6`'s `map_page` `Result` propagation (`.expect` only on OOM, no silent ignore).
- Adopted `hardening-B`'s `checked_add` for `current_phys` and `current_va` initramfs iteration.

### 4. `kernel/src/mm/vmm.rs`
- Preserved `phase6`'s `map_page_no_flush` `Result` propagation with OOM message.
- Adopted `hardening-B`'s checked `page` advancement using `checked_add(PAGE_SIZE)` and `PhysAddr` construction.

---

## Post-merge harness adaptations (mechanical)

### `kernel/tests/r01a-host/src/lib.rs`
- Mirrored the new `Tcb` fields `dying: bool` and `generation: u64` into `TestTcb` and initialized them in `TestTcb::new()` so the host test harness compiles against `kernel/src/ipc/endpoint.rs` and `kernel/src/sched/tcb.rs`.

### `kernel/src/cap/space.rs`
- `test_revoke_cap` now maps the `Result<bool, &'static str>` from `revoke_cap_in_slot` to `Result<(), &'static str>` with `.map(|_| ())`, matching its own declared return type.

---

## Build / clippy

| Profile | Build | Clippy |
|---|---|---|
| default | pass | pass |
| `iommu-program,pci-program` | pass | pass |

---

## Pinned gates (run from neutral CWD `C:\Users\leo1l`)

| Gate | Command summary | Result |
|---|---|---|
| A — `phase5-component-manifest` | `cargo test --manifest-path ... --no-fail-fast` | 705 passed; 0 failed |
| B — `r01a-host` | `cargo test --manifest-path ... --no-fail-fast -- --test-threads=1 --skip pmm_reservation::c7_unaligned --skip pmm_reservation::pmm_reservations_and_no_double --skip pmm_reservation::c7_many_nonusable --skip pmm_reservation::c7_multiple_adjacent` | 920 passed; 0 failed; 19 ignored; 4 filtered out |
| C — `phase5-platform-adapters` | `cargo test --manifest-path ... --no-fail-fast -- --test-threads=1` | 1109 passed; 0 failed |

Note: Gate B was run with `--test-threads=1` because the ACPI table test pool is global and not thread-safe under concurrent execution.

---

## Deferred-proof items

1. **B-011 FI #11C** — Runtime fault-injection proof for the `usercopy_start_rip` / `usercopy_end_rip` recovery window:  
   > "Verificação adiada para fase solo do arquiteto pós-merge: (a) com a janela armada, injetar #PF num contexto aninhado cujo RIP esteja FORA de `[usercopy_start_rip, usercopy_end_rip)` — assert que NÃO redireciona (caminho normal de kernel fault); (b) gerar fault no RIP da cópia — assert que redireciona para recovery, a função devolve `UserCopyError`, e os slots `gs:[16]`/`gs:[96]`/`gs:[104]` são limpos. Requer feature em `kernel/Cargo.toml` + corrida no QEMU."  
   — `FINDINGS-B.md` #11C, estado `EM ABERTO (deferred)`.

2. **T1 multi-AP storm** — Multi-AP `alloc_slot` reservation storm:  
   > "Multi-AP reservation storm remains deferred to the architect's QEMU bringup phase."  
   — `.commit_msg_t1seq.txt`.

3. **T6 non-contiguity test** — Runtime proof that `SYS_VIRTIO_DMA_MAP` rejects non-contiguous physical backing:  
   > "Require vaddr and len to be page-aligned and len non-zero. Walk every page in `[vaddr, vaddr+len)` in the caller's VSpace, reject if any page is unmapped, and reject if `phys[i+1] != phys[i] + PAGE_SIZE` anywhere in the window."  
   — `.commit_msg_t6.txt`; runtime negative cases deferred to architect QEMU phase.

4. **T9 chained-handoff proof** — `SYS_REPLY_RECV` chained handoff fidelity:  
   > "Reject SYS_REPLY_RECV calls with `extra_words > 0` (reply extra words are not supported in the ABI) and log a distinct line. The chained handoff now reads the popped client's queued `tcb.ipc_message` (words, cap_transfer and badge) under its `THREADS` lock, deposits the transferred caps into the server's CSpace like every other delivery path, copies the message to the server's receive window, and closes the chain on deposit error."  
   — `.commit_msg_t9.txt`; end-to-end chained cap-deposit proof deferred to architect runtime validation.

5. **T8b sweep proof** — IoPort revocation range recompute (three-phase sweep):  
   > "`cap::space::revoke_cap_in_slot` now reports whether any removed cap was an `IoPort`, without holding any thread or queue locks. Add `CapabilitySpace::ioport_ranges_for_root` to read the remaining IoPort ranges from a CSpace under `CAP_SPACE`. `SYS_CNODE_REVOKE` triggers `recompute_ioport_ranges()` whenever an `IoPort` cap is removed. `recompute_ioport_ranges` runs the accepted three-phase sweep: phase 1 (`THREADS` only) collects cspace roots, phase 2 (`CAP_SPACE` only) computes ranges per distinct root, phase 3 (`THREADS` only) rewrites `tcb.allowed_io_ranges` for affected threads."  
   — `.commit_msg_t8b.txt`; runtime revocation/proof-of-isolation deferred to architect QEMU phase.

---

## Quarantine statement

> Boot smoke deferred to architect solo phase (no QEMU on merge host); hardening-integration quarantined until pass.

This branch must remain isolated from `main`, `master`, `phase6-component-wiring`, or any release/tag until the architect completes a successful default-profile QEMU boot smoke and removes this quarantine notice.

---

## Architect acceptance — boot smoke (2026-09-03)

Verdict: **PASS.** Default-profile QEMU boot smoke of `hardening-integration`
@ `d77a604` (+ `6cedfb6`, llm_agent lint allow) on the architect sandbox:
TCG, q35, 256M, smp=1, OVMF 4M, timeout 180s, exit 124 (expected kill with
kernel alive). Evidence: `kernel/logs/solo-integration/solo-smoke.log` +
sidecar `solo-smoke.cmd.txt` (sha256 recorded).

Pass criteria met: full boot chain (bootloader -> kernel -> BootInfo
validated -> PMM -> scheduler) and userspace reached (registry served
42215 IPC calls; llm_agent/vision_agent active); zero
`[FATAL]`/panics/halts/double-faults.

**Quarantine LIFTED** by this section. The deferred-proof items (1)-(5)
above remain open and owned by the architect's solo phase; they do not
block promotion of this branch, but must be tracked to closure.

Toolchain follow-up recorded: current nightly denies
`#[target_feature(enable="avx2,fma")]` on `x86_64-unknown-none`
(rust#117938). Fixed mechanically by a crate-level
`#![allow(x86_softfloat_sse)]` in `llm_agent` (`6cedfb6`); the repo should
pin a toolchain date in `rust-toolchain.toml` or rework the kernelsim
avx2 path — tracked as an open item.

---

## Deferred-proof resolution (architect solo phase, 2026-09-03)

Evidence: `kernel/logs/solo-integration/proofs2.log` (self-tests profile,
TCG smp1) and `proofs4.log` (storm profile, TCG smp4), sidecars alongside.
Gates re-run on the proof tree: build+clippy clean (default and
iommu-program,pci-program); r01a-host from neutral CWD 920/0/19/4 —
identical to the merge gate.

1. **B-011 FI #11C — PROVEN.** `usercopy_redirect_target(cpu, rip)`
   extracted from both handlers; bringup self-test proves outside-window
   no-redirect, inside-window redirect, half-open bounds, disarmed
   no-redirect; end-to-end hygiene (real copy clears gs:[16]/[96]/[104];
   validate-fail copy leaves no stale window). Ledger #11C → CORRIGIDO.
2. **T1 multi-AP storm — HARNESS LANDED; verdict pending one KVM run.**
   `r01s-alloc-storm` feature; self-arming storm (BSP from self_test, APs
   from ap_idle_loop, last claimant verifies + releases + prints). TCG
   cannot produce the verdict: no invtsc (R2 profile fails safe to
   BSP-only — correct behaviour, see proofs4.cmd.txt). One command on the
   KVM host produces it:
   `tools/run-r02bi3ar2-kvm.sh --features r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm --smp 4`
   expected: `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct`.
3. **T6 non-contiguity test — PROVEN (runtime).** `validate_dma_window`
   extracted (DMA_MAP arm rewired); the test maps a genuinely
   non-adjacent frame pair at adjacent VAs and asserts rejection, plus
   contiguous-accept, unmapped, alignment and length rejections.
4. **T9 chained-handoff — verified by inspection + smoke evidence.** The
   chained handoff reads the popped client's `tcb.ipc_message` (words,
   badge, cap_transfer) and deposits caps via the standard path; the
   multi-client registry REPLY_RECV steady state (42k+ calls, zero
   faults, in solo-smoke.log) exercises it. No dedicated harness.
5. **T8b sweep proof — PROVEN (runtime).** Cap present → sweep derives
   (0, 0xFFFF); cap removed → sweep rewrites empty. Uses the real
   three-phase recompute on a fresh process root + managed thread.

Residual open item: `x86_softfloat_sse` / toolchain pin (see above), and
the T1 storm verdict on KVM.

---

## ADR-0005 follow-up closed: child memory-grant channel (2026-09-03)

The design gap recorded above ("children are mint-limited with NO
memory-grant channel") is closed. The SystemManager bootstrap profile now
carries five dedicated 4 MiB untypeds (slots 24-28, ABI constants in
`veridian-shared`); init's loader pre-provisions each agent's heap (and
the llm worker stacks) zeroed and RW into the child VSpace — per page:
retype, scratch-zero, child map, then revoke to recycle the grant slot.
Children hold mapped memory, not caps. No canonical payload calls
SYS_VSPACE_MAP_ANON anymore; the feature remains default-off and dev-only.

Supporting changes: MAX_REGISTRY_FRAMES 4096 -> 12288 (the frames registry
was the binding capacity wall; +~1.9 MiB kernel BSS); loader provisioning
failure is fatal to the spawn (no agent runs on a partial heap);
libveridian gains cnode_revoke.

**Gate B amendment**: the r01a-host pinned gate now runs with
`RUST_MIN_STACK=16777216` — the 3x-grown frames registry makes
CapabilitySpace ~1.9 MiB and the debug `Box::new` construction overflows
default test-thread stacks (same class as ledger #15). Deterministic on
Windows and Linux.

**Gate B amendment 2 (G2, 2026-09-04)**: the four `pmm_reservation`
`--skip` flags are REMOVED from the pinned gate. The tests were failing
on an environment defect, not reservation-logic defects: the kernel-image
range was computed from a linker symbol with target-specific wrapping
math that produces garbage off-target (host symbol + 0x8000_0000), and
whether it covered the test span depended on ASLR — silently emptying the
pool. Fixed by deriving the range only on `target_os = "none"` (empty
off-target), clipping against a SORTED reservation set (the previous
arbitrary-order clipping could skip a later reservation starting inside
an already-emitted segment), and skipping no-op ranges in
`verify_reservations` (a zero-width range geometrically intersected any
block containing its point). Full suite: 924/0/19 with zero skips.

Evidence: `kernel/logs/solo-integration/memgrant2-boot.cmd.txt` (full
agent function restored with zero anon-mapping calls).

---

## Hypervisor audit — first pass: VMX exit surface (2026-09-03)

Scope: the Guest -> VM-exit trust boundary in `vmx.rs` (the primary
validated backend): exit dispatch, PIO, MSR, CPUID, EPT violations, RIP
advance. SVM and the EPT/NPT setup paths are scoped for a follow-up pass.

**Verdict: CLEAN — no defects found.** The exit surface is narrow,
validated, and fail-closed by construction:

- Dispatch: unknown exits Stop; Linux guests are bounded by an exit-count
  limit (guest-induced kernel work is DoS-bounded per boot).
- PIO: `PortIoExit::decode` validates width in {1,2,4} and rejects
  string/REP forms; ALL emulation is against virtual device state
  (PIC/PIT/CMOS/PS2/PCI in `linux_pio`, virtual UART) — no host hardware
  is touched from any exit path; unsupported ports Stop.
- MSR: strict allowlist; EFER writes masked (LMA forbidden), APIC_BASE
  rejects bit 11, MTRRs absorbed; all state is guest-scoped (`linux_msrs`
  + VMCS guest fields) — no host MSR writes exist on any path.
- CPUID: Linux guests get the fixed emulation table (never raw host
  CPUID); smoke-guest exits pass host CPUID (acceptable: the smoke
  payload is fixed kernel data, recorded as HYD-1 note).
- EPT violations: Linux guests always Stop (deny) — the GPA is logged
  against `ram_bytes` for diagnostics only and never influences a runtime
  mapping decision.
- RIP advance: instruction-length 0 rejected, `checked_add` — no wrap.

Track A's D10/D11 hardening (checked VMCB/VMCS field arithmetic, Drop/Copy
page ownership, OOM propagation) is integrated and consistent with the
above.

Next hypervisor pass (scoped): svm.rs full exit surface (NPF, exitintinfo
injection), EPT/NPT setup + huge-page split paths, and the vmexit asm
stub frame handling.

---

## Hypervisor audit — second pass: SVM exits, stubs, EPT/NPT (2026-09-03)

Scope: the three areas left open by the first pass.

**Verdict: CLEAN — no defects found.**

- **SVM exit surface**: same discipline as VMX, stricter in places. The
  smoke loop verifies every exit RIP against the exact expected
  instruction address; `SvmIoioExit::decode` validates size codes and
  rejects string/REP; the Linux MSR path is fully emulated state with a
  fail-closed unsupported-MSR stop; Linux NPF is ALWAYS terminal (the
  `npt.translate` call is diagnostic only); RIP advance uses validated
  nRIP with no byte-length fallback (`nrip == 0 || nrip == rip` rejected).
  The HLT path's eventinj injection targets the guest itself with
  u8-bounded vectors from emulated PIC state — correct virtual-PIC
  behaviour, not a host surface.
- **Asm stubs**: both verified at source level. `vmexit_stub` (VMX) is in
  lock-step with `VmExitFrame` (struct declares r15 FIRST because the last
  push lands lowest — now documented as an invariant); the Stop path
  resets rsp to the saved launcher stack and VMRESUME failure is
  fail-closed. `svm_vmrun_stub` performs the correct
  VMSAVE(host)/VMLOAD(guest)/VMRUN/VMSAVE(guest)/VMLOAD(host)/STGI dance
  with manual `[rsp+N]` slot arithmetic that is internally consistent —
  now documented as an invariant so future edits keep the 9-push block
  and the post-exit `push rdi` rebase in sync.
- **EPT/NPT setup**: guest physical addresses flow only from the
  validated Linux layout (range + overlap validation), never from the
  running guest; track A's checked arithmetic covers the table walks.

Notes (no defects): the stubs' manual offset arithmetic is the one
brittle spot — both now carry invariant comments (the only code change
of this pass, comment-only).

Hypervisor audit status: both backends' guest->host surfaces are clean.
Remaining unaudited hypervisor area: the launch/configure paths for guest
segment/descriptor state (setup-time, host-authored) — low priority.
