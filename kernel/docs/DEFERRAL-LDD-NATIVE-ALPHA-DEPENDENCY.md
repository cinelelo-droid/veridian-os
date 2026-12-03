# DEFERRAL — the Linux-driver-domain (LDD) path as a Native Alpha dependency

**Status: DEFERRED. Linux compatibility is NOT claimed. No guest has been
executed on any host this lane can reach, and no in-tree log records one.**

Lane 5 (`alpha/l5-linux-bridge`). Written at `c4db033a3` on the architect's
ruling of the same date: make the path's status undeniable and stop it
consuming lane capacity. This note is the record; it is not a plan of work
and it authorises nothing.

What is deferred is the **dependency**: nothing on the Native Alpha critical
path needs a program to run inside a Linux guest. The native userland already
boots to a `veridian>` prompt and runs programs from its own backends
(`kernel/logs/l5-decoder-boot.log`: 31 prompts, one scripted session), so the
LDD path is an optional capability, not a milestone gate.

## 1. What exists

| Surface | Where | State |
|---|---|---|
| Guest payload bytes | `kernel/payloads/linux/bzImage` (10 342 208 B, sha256 `255b9bcf…86f001`), `kernel/payloads/linux/initramfs.cpio` (817 808 B, sha256 `cd4d0416…fda52d`) | **present in-tree** |
| Payload contract (lookup paths, cmdline, 128 MiB cap, required `/init` marker) | `docs/phase-11_5-linux-guest-payload.md` | **exists** |
| SVM backend: VMCB, IOPM/MSRPM, NPT leaf machinery | `kernel/src/arch/x86_64/svm.rs` | **exists** (host-pinned; never driven on silicon here) |
| Run arm capability gates — `np` then `nrips`, **before any VMCB write** | `kernel/src/vm.rs:3595` / `:3598`, rationale comment `:3586-3590`; `svm::ensure_bsp_host_svm()` only at `:3611` | **exists, fail-closed** |
| Ring-3 carrier (the LDD track) | `vmm_smoke/` — `linux_leg.rs`; exit → host-duty decoder applied at `linux_leg.rs:17746` (`shared/src/run_exit_duty.rs`) | **exists, host-verified** |
| Bridge contract | `shared/src/vbridge_contract.rs` (VB1, frozen); `kernel/docs/ADR-0016-…-PROC-FAMILY.md` **UNRATIFIED**; `shared/src/ldd_app_contract.rs` **inert** | **frozen / unratified** |
| Provider-symmetry gate | `tools/check-inv-sym-parity.sh` → `conformance/parity/` | **exists, CI-wired** |
| KVM entry point | `tools/run-qemu-linux-kvm.sh --linux-guest-carrier` | **exists, run-ready** |
| Hardware leg recipe (host preconditions + launch block) | `kernel/logs/r29-k/NOTES.md` | **run-ready, never executed** |
| TCG refusal leg | `tools/run-r30-1-tcg.sh` | **exists** |

## 2. What was measured

All of the following is **recorded evidence in this tree**, not a claim of
guest execution. Every line quoted is verbatim.

**(a) The host cannot meet the run arm's precondition.** TCG's pinned profile
`qemu64,+svm,+npt` advertises `svm`+`npt` but not `nrip-save`
(`kernel/src/vm.rs:3586-3590`, DQ-29-1):

```text
# kernel/logs/r30-1/r30-1-tcg.log
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
[SVM] feature nrips=false
[VM] SYS_VCPU_RUN: nrips
[VMM] VCPU_RUN refused: nrips
```

**(b) The carrier therefore never enters the guest.**
`kernel/logs/kvm-linux-guest/linux-guest-carrier-release.tcg.log` (345 lines)
carries the same refusal pair and closes with:

```text
entered=false
[TEARDOWN] GuestMemory 1 quarantined: SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4
```

**(c) No in-tree log contains guest output.** `grep -c` over all ten files in
`kernel/logs/kvm-linux-guest/` returns **0** for `Linux version` and **0** for
`VeridianOS Linux guest init reached`. The required `/init` marker of
`docs/phase-11_5-linux-guest-payload.md` has never been observed.

**(d) The Intel KVM box does not substitute.** On Intel there is no SVM at
all, and the carrier run on that box stopped before any vCPU work:

```text
# kernel/logs/kvm-linux-guest/linux-guest-carrier-smp1.kvm-intel.log
[HYP] probe complete: HypervisorCapabilities { backend: IntelVmx, …, svm_nested_paging: false, svm_nrips: false }
[FATAL] … Failed to create process CSpace root: "failed to allocate agent-memory untyped"
[FATAL] System halted. Reset required.
```

**(e) The Windows accelerator is not a route either.** The platform policy
records it: "The available WHPX backend faults in OVMF before the kernel"
(`docs/ring0/HARDWARE_SUPPORT_POLICY.md:64-65`). TCG boots the native path
fine; it cannot carry an SVM guest.

**(f) The bridge is host-verified only.** 27 host pins (`r_l5_bridge` 17 +
`r_l5_exit_duty` 10), the decoder's own unit tests, and the INV-SYM gate
(`IDENTICAL cases=28 excluded=0`) run on a host that never executes the code
paths they pin. Raw output: `kernel/logs/l5-bridge/pins.txt`.

## 3. What a KVM or hardware host would have to show

The pass condition is **not** "the VMM exits". It is guest output, printed by
the guest, from a payload the host did not simulate. In order:

1. **Host preconditions** (verbatim from `kernel/logs/r29-k/NOTES.md`):
   ```text
   test -e /dev/kvm
   grep -m1 '^flags' /proc/cpuinfo | grep -qw svm
   grep -m1 '^flags' /proc/cpuinfo | grep -qw npt
   grep -m1 '^flags' /proc/cpuinfo | grep -qw nrip_save
   cat /sys/module/kvm_amd/parameters/nested   # must print 1 (or Y)
   ```
2. **The gate must not fire**: `[SVM] feature nrips=true` and **no**
   `[VM] SYS_VCPU_RUN: nrips` / `[VMM] VCPU_RUN refused: nrips` pair — the
   refusal leg's own K-1 criterion (`kernel/logs/r29-k/NOTES.md`).
3. **Real entries**: `entered=true`, plus `[vmm_smoke] vcpu_run[i] exit=…`
   rows from the run loop's exit dispatch.
4. **Guest console output**: `Linux version` on COM1, then the payload
   contract's `/init` marker `VeridianOS Linux guest init reached`.
5. **The NPT flush placeholder resolved or re-scoped**: the teardown line
   `SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4` must stop being the
   last word on that path.
6. Only then does the *application-execution* question open — and it would
   still need a ratified family (ADR-0016 is **UNRATIFIED**; `PROC` stays
   inert, and a v1 peer answers an unknown class with
   `VB_ERR_UNKNOWN_OP`). Guest application execution is out of scope until
   both 1–5 and that ratification exist.

## 4. Reproduction commands

Nothing here is guest evidence; each line states what it proves.

```bash
# (i) This host, native path — proves the native boot is unaffected.
#     (Inside WSL: Git Bash has no objcopy, no /usr/share/OVMF, no FIFOs.)
MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash \
  /c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge/kernel/logs/l5-run-boot-tcg.sh
#   -> log kernel/logs/l5-decoder-boot.log; 31 x "veridian> ", 1 x
#      "[SHELL] prompt up", runner exit 124 as designed.

# (ii) This host, SVM refusal leg — proves the gate refuses without NRIPS.
MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- env \
  L5_RUNNER=tools/run-r30-1-tcg.sh \
  L5_BOOT_LOG=<repo>/kernel/logs/l5-r30-1-nrips.log \
  L5_BOOT_ESP=/tmp/l5-esp-r30 L5_SERIAL_DIR=/tmp/l5-serial-r30 \
  bash <repo>/kernel/logs/l5-run-boot-tcg.sh
#   -> expect "[VM] SYS_VCPU_RUN: nrips" + "[VMM] VCPU_RUN refused: nrips"
#      and NO guest line. Not a pass: a refusal.

# (iii) The host gates that do run (host-native; run from any cwd).
bash tools/check-inv-sym-parity.sh                       # INV-SYM: exit 0
MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash <repo>/kernel/logs/l5-run-r01a-host.sh --lib r_l5_

# (iv) KVM/hardware — Linux host with the §3(1) preconditions. Never run here.
tools/run-qemu-linux-kvm.sh --linux-guest-carrier --vendor amd
#   (needs read/write access to /dev/kvm — group `kvm`, not necessarily root)
#   plus the full build+launch block in kernel/logs/r29-k/NOTES.md ("The
#   runner shape"), whose expected serial delta is the §3 acceptance list.
```

## 5. Why this is deferred, and what stays parked

- **Not a Native Alpha dependency.** The native userland boots and runs
  programs without a guest (`TRACK-U-NATIVE-USERLAND.md`,
  `kernel/logs/l5-decoder-boot.log`). Guest execution buys no Alpha row.
- **Unvalidated ratification is refused.** Ratifying a wire family (ADR-0016 /
  `PROC`) for a path that has never executed a guest would be exactly the
  unvalidated claim this lane's reports must not make.
- **It cannot be advanced on this box.** (a)–(e) above are host facts, not
  effort gaps. Further work here would spend lane capacity re-deriving the
  same refusals.
- **Reactivation trigger.** An owner-provisioned AMD nested-KVM host meeting
  §3(1), or hardware with `nrip_save`. Until then the run-ready recipe
  (`kernel/logs/r29-k/NOTES.md`) is the whole plan.
- **Parked, untouched:** ADR-0016 / `PROC` (inert, do not build on it); the
  **F-GC-2 remote leg** (`docs/tracku/AUDIT_FINDINGS.md:1070` — IoPort
  revocation never disarms a live IOPB; remote-CPU victim window; fix lane
  pending, not this lane).

## 6. Non-claims

This note does **not** claim: Linux compatibility; that any Linux process,
kernel or `/init` ever ran; that the SVM run arm works; that `nrips`/NPT
gating is correct on silicon (it is correct in source and pins only); that
WHPX can host this path; or that the bridge contract has been exercised
against a live LDD provider. Rows 20, 22, 23 and 26 of
`kernel/docs/LINUX-BRIDGE-STATUS.md` (VB1 guest side, AF_VSOCK end-to-end, a
program-starting family, and app execution inside the guest) remain
**MISSING / guest-gated** there, and this note does not move them.
