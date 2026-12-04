# LANE-4 — Linux driver-domain boot: measured evidence

**Branch:** `alpha/l4-linux-boot` · **Baseline:** `3ccab05b9`
**Host:** AMD Ryzen 5 7500F (Zen 4), Windows, QEMU 10.2.0, `HypervisorPresent=True`.

This file records what was **observed**, separated from what was inferred. Every
claim below names the command that produced it.

---

## 1. Host acceleration reality (measured, not assumed)

```
$ "/c/Program Files/qemu/qemu-system-x86_64.exe" --version
QEMU emulator version 10.2.0 (v10.2.0-12105-g0f12d445bd)

$ qemu-system-x86_64 -accel help
Accelerators supported in QEMU binary:
tcg
whpx

$ qemu-system-x86_64 -accel whpx -machine none -display none -S
WHPX: setting APIC emulation mode in the hypervisor
Windows Hypervisor Platform accelerator is operational
```

- **WHPX: available and operational.**
- **KVM: absent** — expected; QEMU's Windows build has no KVM and there is no
  `/dev/kvm`. The repo's carrier runners (`run-w3-linux-guest-r2.sh`,
  `run-qemu-linux-kvm.sh`) hard-require Linux + `/dev/kvm`, so **neither could
  ever run on this host.**
- HAXM: not present in the accelerator list.

### 1a. What each accelerator presents to the guest (the decisive bit)

QEMU's `-cpu` feature validation is the authoritative statement, because it
reports what the accelerator can actually implement:

```
$ qemu-system-x86_64 -accel tcg -machine q35 -cpu 'qemu64,+svm,+npt,+bogus-prop-xyz' -display none -S -serial none
qemu-system-x86_64: Property 'qemu64-x86_64-cpu.bogus-prop-xyz' not found      # control: unknown props DO error

$ qemu-system-x86_64 -accel tcg -machine q35 -cpu 'qemu64,+svm,+npt,+nrip-save' -display none -S -serial none
qemu-system-x86_64: warning: TCG doesn't support requested feature: CPUID[eax=8000000Ah].EDX.nrip-save [bit 3]

$ qemu-system-x86_64 -accel tcg -machine q35 -cpu 'qemu64,+vmx' -display none -S -serial none
qemu-system-x86_64: warning: TCG doesn't support requested feature: CPUID[eax=01h].ECX.vmx [bit 5]
```

`nrip-save` **is** a real settable CPU property (no "Property not found"), and
`nrip` is not — so the warning is a genuine capability mask, not a typo.

**Conclusion: TCG implements neither SVM NRIPS nor VMX.** Confirmed in-guest by
the kernel's own SVM probe (§2).

---

## 2. Serial log — furthest real stage reached

Runner: `tools/run-linux-guest-tcg.sh` (new, this lane).
Log: `target/l4-linuxboot/serial-tcg.log` (990 115 bytes, 10 530 lines).

```
$ tools/run-linux-guest-tcg.sh --accel tcg --memory 1024
```

Decisive marker lines, verbatim:

```
1093: [SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
1097: [SVM] feature nrips=false
4227: [loader] Spawning driver domain 'vmm_smoke.elf'...
9079: [vmm_smoke] w4 consumer: payload window live, members=2 window@200 grants=512..584
9080: [vmm_smoke] w4 bzImage: protocol=0x20f code32_start=0x100000 init_size=0x20d1000 pref=0x1000000
9081: [vmm_smoke] w4 plan: ram=0x10000000 kernel=[0x100000,0xada000) initrd=[0xfe00000,0x10000000)
9376: [vmm_smoke] w4 vcpu_run FAILED rc=0xfffffffffffffffc
```

`rc=0xfffffffffffffffc` = `u64::MAX - 3` = **`SYS_ERR_VM_UNSUPPORTED`**
(`shared/src/syscall_abi.rs:986`), the typed projection of
`VmmError::MissingCapability("nrips")` from `kernel/src/vm.rs:3599`.

### The stage ladder actually crossed

| stage | observed |
|---|---|
| bootloader | ✅ `[BOOT] VeridianOS Bootloader v0.1.0` |
| kernel boot | ✅ `[KERN] VeridianOS boot` |
| SVM capability probe | ✅ `np=true nrips=false` |
| `vmm_smoke` driver-domain spawn | ✅ `[loader] Spawning driver domain 'vmm_smoke.elf'` |
| payload window staged (bzImage **and** initramfs.cpio) | ✅ `w4 consumer: payload window live, members=2` |
| bzImage boot-protocol header parsed from real bytes | ✅ `w4 bzImage: protocol=0x20f ...` |
| guest-RAM plan + GPA map + entry-state authoring | ✅ `w4 plan: ram=0x10000000 ...` |
| `SYS_VCPU_RUN` → guest entry | ❌ **refused** `rc=0xfffffffffffffffc` |
| guest console / `Linux version` | ❌ never — no guest instruction executed |
| `/init` | ❌ never |

**No guest instruction ran. This is not Linux boot. No Linux compatibility is
claimed.**

---

## 3. The blocker removed (non-hardware, validated)

At the phase doc's implied guest size the payload never even staged:

```
$ MEM=256 tools/run-linux-guest-tcg.sh       # my first attempt, -m 256
[KERN] Total usable RAM: 58 MiB
[CAP] retype_into_slot: untyped failure source=12 dest_slot=263 requested_type=Frame
      size_bits=12 count=1 base=0x8400000 watermark=4194304 size=4194304 free=0
      error=insufficient memory in Untyped region
[loader] payload grant copy failed
[loader] payload staging FAILED -- spawn denied
[init] domain 'vmm_smoke.elf' spawn refused (see [loader] reason)
```

The `vmm_smoke` spec stages the payload out of a 72-pool untyped band
(`init/src/loader.rs:2467`), so staging is **RAM-sensitive**. At `-m 1024` the
same tree stages and reaches the run gate (§2). The canonical carrier runner
already uses 512 (`tools/run-w3-linux-guest-r2.sh:44`); the new runner defaults
to 512 and documents why.

Second, smaller blocker removed: **the phase doc pointed at a code path that
does not exist** — 2 feature names, 5 `run-qemu.ps1` switches and 4 cited
symbols are all absent from this tree (§`docs/phase-11_5-linux-guest-payload.md`
now carries the correction table).

---

## 4. Hardware-gating statement

Guest entry is gated on **`SVM NRIPS` (CPUID 0x8000000A.EDX bit 3) together
with NPT**, checked at `kernel/src/vm.rs:3596-3599`. On this host:

- **TCG cannot supply it.** QEMU masks the bit and the kernel reads
  `nrips=false`. This is a QEMU-emulation limit, not a VeridianOS defect.
- **WHPX cannot carry this tree at all** — it dies inside OVMF before
  VeridianOS runs (`WHPX: Failed to emulate MMIO access ... status: 2`,
  empty serial). See §5.

A real Linux boot therefore requires an accelerator that implements SVM+NRIPS
(or VMX+EPT) for a *nested* guest. The reproducible unblock is any of:

1. a Linux host with `/dev/kvm` and nested SVM enabled, running
   `tools/run-w3-linux-guest-r2.sh --vendor amd --cpu host` (the recorded
   canonical carrier), or
2. bare metal with `SVM`/`NRIPS` in CPUID, running the same script, or
3. this lane's `tools/run-linux-guest-tcg.sh --accel kvm --memory 1024` on such
   a host — same staging path, same stage census.

## 5. WHPX settled — the accelerator cannot execute any guest here

### Round 1 — every machine/CPU combination, full VeridianOS image

Four variants, fresh writable VARS each, serial captured to a file:

| variant | machine | CPU | serial bytes | result |
|---|---|---|---|---|
| `pc-max`  | `pc`  | `max,+nx,+xsave,+svm,+npt,+nrip-save` | 0 | firmware fault |
| `q35-max` | `q35` | `max,+nx,+xsave,+svm,+npt,+nrip-save` | 0 | firmware fault |
| `pc-host` | `pc`  | `host` | 0 | firmware fault |
| `q35-host`| `q35` | `host` | 0 | firmware fault |

All four are identical:

```
Windows Hypervisor Platform accelerator is operational
qemu-system-x86_64.exe: WHPX: Failed to emulate MMIO access with EmulatorReturnStatus: 2
qemu-system-x86_64.exe: WHPX: Failed to exec a virtual processor
```

So machine type and CPU model are **not** the variable — which removes the last
doubt left by §5's original "next step".

### Round 2 — is it OVMF, or WHPX itself? (the localising test)

The same checked-in `bzImage` + `initramfs.cpio` booted **directly** with
`-kernel`/`-initrd`, so no firmware is involved at all:

```
APP="console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr panic=1 nosmp"

$ qemu-system-x86_64 -accel whpx -machine q35 -cpu max -m 512 -smp 1 -display none     -serial file:whpx-linux-kernel.log     -kernel target/linux-guest/bzImage -initrd target/linux-guest/initramfs.cpio -append "$APP"
  rc=124  size=0
  WHPX: setting APIC emulation mode in the hypervisor
  Windows Hypervisor Platform accelerator is operational
  whpx: injection failed, MSI (0, 0) delivery: 0, dest_mode: 0, trigger mode: 0, vector: 0, lost (c0350005)
  qemu-system-x86_64.exe: WHPX: Unexpected VP exit code 4

$ # control: identical invocation, -accel tcg -cpu qemu64,+svm,+npt
  rc=124  size=21051
  [    0.000000] Linux version 6.6.14-0-virt (buildozer@build-3-19-x86_64)
                (gcc (Alpine 13.2.1_git20231014) 13.2.1 20231014,
                 GNU ld (GNU Binutils) 2.41) #1-Alpine SMP PREEMPT_DYNAMIC
```

The control proves the payload, the cmdline and the serial plumbing are sound:
TCG produces **21 051 bytes** and reaches `Linux version 6.6.14-0-virt`. The
same invocation under WHPX produces **0 bytes** and `Unexpected VP exit code 4`.

**Conclusion: it is WHPX, not OVMF.** On this host the Windows Hypervisor
Platform cannot execute a virtual processor to the point of guest output, with
or without firmware, on either machine type or CPU model.

### What this means for the nested-SVM question

No in-guest `[SVM] CPUID 0x8000000A` line is obtainable under WHPX here, because
no guest output is obtainable at all. Nested SVM/NRIPS exposure therefore stays
**formally unmeasured — and moot**: an accelerator that cannot run a guest
cannot run a *nested* guest either. The question is closed for this host, not
deferred.

Note the failure mode differs from TCG's. TCG executes the guest correctly and
merely lacks the SVM/VMX implementation; WHPX fails at virtual-processor
dispatch (`Unexpected VP exit code 4`, plus an MSI injection failure that the
QEMU warning `c0350005` reports as `lost`).

## 6. Bottom line for this host

| accelerator | present | can enter a nested guest? |
|---|---|---|
| TCG | yes | **no** — QEMU masks SVM `nrip-save` and VMX `vmx`; kernel reads `nrips=false` |
| WHPX | yes | **no** — cannot execute any guest here: `Unexpected VP exit code 4`, 0 serial bytes, with or without firmware (§5) |
| KVM | **no** — QEMU's Windows build has no KVM, no `/dev/kvm` | n/a |
| HAXM | no | n/a |

**No accelerator available on this host can enter the Linux guest.** The
furthest stage reachable here is a fully staged guest that the `nrips` gate
refuses (`w4 vcpu_run FAILED rc=0xfffffffffffffffc`), which is what §2 records.

---

## 7. F-L4-EXIT-1 — the post-refusal teardown `#GP` (fixed and verified)

### What was happening

`vmm_smoke` finishes, announces `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT`, and the kernel refuses the exit:

```
[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: cspace still owns a TCB object (A3 ordering)
```

The refusal is deliberate. `CapabilitySpace::reclaim_pass`
(`kernel/src/cap/space.rs:16674`) runs the A3 TCB-ordering preflight **before any
mutation** and rolls the speculative exit back (`release_pending_exit` in
`kernel/src/syscall/mod.rs:2695`), then returns `u64::MAX` to userspace.

Userspace could not survive that return. `libveridian::exit` ended with:

```rust
loop { unsafe { core::arch::asm!("hlt", options(nomem, nostack)) } }
```

**`hlt` is privileged.** At CPL3 it does not hang the thread — it raises `#GP(0)`.
So every refused exit was filed as a ring-3 crash:

```
[#GP DEBUG] RIP=0x43c86c CS=0x23 err=0x0 RSP=0x7ffffffefea8
[USERFAULT] ring-3 fault, no fault_handler — parking thread 7 as Faulted (vector=13 rip=0x43c86c)
```

An orderly-shutdown refusal, recorded as a fault. This is not new. **Seven
repository logs carry the refusal+`#GP` pair**, and an eighth observation was
this lane's own pre-fix run (since overwritten by the post-fix run below):

```
kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log
kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log
kernel/logs/w23-irq-storm/carrier-before.host-smp1-m768.log
kernel/logs/w23-irq-storm/carrier-after.host-smp1-m768.log
kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log
kernel/logs/rev-w21-cf9-reset/evidence-slices.log
kernel/logs/rev-w25-exit-freeze/evidence-slices.log
```

Only the RIP moves with the ELF: `0x43c86c` in `w25-exit-freeze`, `0x481579` in
the L4 leg. `llvm-nm` puts `0x481579` 0x2F3 bytes past `_start` (0x481286) — the
linked `exit` fallback.

### Root cause of the refusal

`vmm_smoke` creates a watchdog thread (`w15_watchdog_spawn`,
`vmm_smoke/src/linux_leg.rs:4030`) whose TCB cap is retyped into its **own**
cspace at `W15_WATCHDOG_TCB_SLOT` and is **never deleted before exit**. That cap
is what the A3 preflight finds. Exit never succeeds for this domain.

Contrast: `[A3] process exit: thread N exiting` — the success path — appears in
**353 repo logs**, so exit is not structurally refusable; this domain is the
outlier.

### The fix

`libveridian/src/syscalls.rs::exit` — bounded cooperative retry, then a
non-privileged park:

1. re-issue `SYS_PROCESS_EXIT` up to `EXIT_REFUSAL_RETRIES` (8) times, with
   `SYS_YIELD` between attempts so the thread holding the blocking cap can run
   (resolves the *transient* sibling refusal);
2. park in a `core::hint::spin_loop()` loop — `pause` is unprivileged at every
   CPL, so unlike `hlt` it genuinely hangs.

The retry count is bounded specifically so a *stable* refusal cannot unbound the
kernel log (the kernel serial-prints on every refusal).

### Verified at runtime

`target/l4-linuxboot/serial-tcg.log` (990 527 B / 10 533 lines), same ESP,
`-m 1024`, `-accel tcg`:

```
1093:  [SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false
9376:  [vmm_smoke] w4 vcpu_run FAILED rc=0xfffffffffffffffc        <- unchanged: no regression
10525: [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
10526..10533: [SYSCALL] SYS_PROCESS_EXIT: cspace destroy: cspace still owns a TCB object (A3 ordering)   <- exactly 8
```

```
$ grep -acE 'USERFAULT|#GP DEBUG|vector=13' serial-tcg.log
0
```

Exactly 8 refusals — the configured bound, not a coincidence — and then the park.
**The fabricated `#GP` is gone: 0 faults in the whole boot, down from 1.**
This is now the only refusal-without-fault log in the tree; the 7 above still
carry the pair. The
guest-entry stage is byte-for-byte unchanged (`nrips=false`,
`w4 vcpu_run FAILED rc=0xfffffffffffffffc`), so nothing regressed.

### What is still owed (domain-side, not fixed here)

The refusal itself is correct — the domain really does leak a TCB cap. The real
repair is `vmm_smoke` deleting `W15_WATCHDOG_TCB_SLOT` (and stopping the
watchdog) before calling `process_exit`, which makes the exit *succeed* like the
353 other runs. Until then this lane's fix only removes the phantom fault: the
domain parks instead of crashing. Not attempted here because the watchdog is a
live `-> !` thread inside a 34 k-line leg and stopping it needs its own
evidence, not a drive-by edit.
