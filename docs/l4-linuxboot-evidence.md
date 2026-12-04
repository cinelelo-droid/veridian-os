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

---

## 8. `[RECLAIM] CNode drain truncated ... 512-cap bound` — guard, not silent drop

Observed three times in one boot of the carrier profile:

```
9077:  [RECLAIM] CNode drain truncated 295 reclaim candidates at the 512-cap bound
9512:  [RECLAIM] CNode drain truncated 2210 reclaim candidates at the 512-cap bound
10018: [RECLAIM] CNode drain truncated 467 reclaim candidates at the 512-cap bound
```

**Verdict on the truncation itself: a fail-closed safety guard that reports and
defers. It does not silently drop reclaimable caps.**

> **Correction (§10, measured): the deferral is never serviced.** The guard is
> correct; the retry path is unreachable on this profile. See §10 — the
> deferred candidates survive to the end of the boot.

### The mechanism, with file:line

| step | where |
|---|---|
| the candidate buffer is a fixed, heap-free `heapless::Vec<(CapType, ObjectHandle), 512>` | `kernel/src/cap/space.rs:16877` (and `:17212`, `:17862`) |
| a cap beyond the bound fails `drained.push(..)` and increments `drain_dropped` | `kernel/src/cap/space.rs:17284` |
| the count is **folded into `report.retained`** — i.e. reported as *not freed* | `kernel/src/cap/space.rs:17289` |
| the orphan-work pending bit is set so a later pass retries | `kernel/src/cap/space.rs:17290` → `mark_orphan_work()` `:1227` |
| it is printed loudly, never swallowed | `kernel/src/cap/space.rs:17292` |
| the retry re-derives candidates by **scanning the registry**, with a resumable cursor | `CapabilitySpace::orphan_sweep(budget)`, `kernel/src/cap/space.rs:17943` (`orphan_cursor` `:17946`, `:18000`) |

Because `orphan_sweep` walks the registry slot-by-slot instead of replaying the
truncated list, no dropped candidate can be lost — the list is only an
*intra-pass* work queue.

The guard is also **typed all the way out to userspace**. `SYS_ERR_RECLAIM_RETAINED`
is `u64::MAX - 9` (`shared/src/syscall_abi.rs:1000`), and the domain handles it
explicitly:

```
[vmm_smoke] window cnode revoked (reclaim retained)
```

which is `vmm_smoke/src/main.rs`'s `rc if rc == SYS_ERR_RECLAIM_RETAINED` arm.

### The real (mild) finding

The bound is a **capacity assumption**, and this profile exceeds it: 295 + 2210
+ 467 = **2 972 candidates deferred** in one boot, i.e. the cspace held roughly
3.2 K live references at destroy time. Consequences worth naming:

- teardown becomes **multi-pass**: those objects stay allocated until an
  `orphan_sweep` revolution covers them, so a destroy that reports `retained`
  is not a completed reclaim;
- for a bounded-boot harness, objects retained at teardown mean the *next* boot
  starts from a higher baseline if the sweep never runs in between.

Neither is corruption, and nothing is silently leaked — `retained` is the
opposite of claiming a free. Raising the constant is the wrong lever (it is a
stack allocation: 512 × ~24 B ≈ 12 KiB already). If this profile should tear
down in one pass, the fix is to shrink the live-reference count before the
destroy — which is exactly what the domain's §8 window revokes
(`vmm_smoke/src/linux_leg.rs`, "revoke the cap-dense windows so the §9 destroy
pass stays inside its candidate bound") already try to do, and evidently not
enough for the carrier triple.

---

## 9. F-L4-EXIT-2 — the domain-side cap leak: clean exit reached

The §7 fix stopped the fabricated fault but left the refusal in place, because
the leak is real. This is the repair, and it lands the target marker.

### Two things had to change, not one

Deleting the thread alone is **not** enough, and the first attempt proved it:

```
[vmm_smoke] w15 watchdog deleted before exit     <- tcb_delete succeeded ...
cspace still owns a TCB object (A3 ordering)     <- ... and the exit was still refused (x8)
```

`SYS_TCB_DELETE` deliberately does **not** consume the deleting cap --
`unbind_thread` leaves it dead-bound as a `dead_thread` breadcrumb so the killer
can still read the exit-status record (`kernel/src/syscall/mod.rs:2793`). A
dead-bound Tcb cap is still a live *capability*, so it is still an A3 candidate.
The cap itself has to go:

1. `tcb_delete(W15_WATCHDOG_TCB_SLOT)` — stop the twin (bounded retry, because
   `delete_thread_door` refuses a target caught in a switch-out window,
   `kernel/src/sched/scheduler.rs` `"thread is mid switch-out"`);
2. `cnode_revoke(W15_WATCHDOG_TCB_SLOT)` — drop the cap, clearing the A3
   candidate;
3. `cnode_revoke(W15_WATCHDOG_EP_SLOT)` — drop the endpoint too.

Placed at the end of `vmm_smoke/src/linux_leg.rs::run` (§8e), below the existing
window revokes, where the slot is known and the run loop is over. The armed flag
is now carried from the spawn site to that teardown.

### Verified at runtime

`target/l4-linuxboot/serial-tcg.log` (990 107 B / 10 531 lines), same ESP,
`-m 1024`, `-accel tcg`:

```
9373:  [vmm_smoke] w15 watchdog armed
10525: [vmm_smoke] w15 watchdog deleted before exit
10526: [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
10527: [TEARDOWN] vCPU 1 freed ever_entered=false
10528: [TEARDOWN] Vm 1 freed run_cpu_mask=0x0
10529: [TEARDOWN] GuestMemory 1 flush_cpu_mask=0x0
10530: [TEARDOWN] GuestMemory 1 quarantined: SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4
10531: [A3] process exit: thread 7 exiting
```

| measure | before | after |
|---|---|---|
| `cspace still owns a TCB object (A3 ordering)` | 8 | **0** |
| `[A3] process exit: thread N exiting` | 0 | **1** |
| `USERFAULT` / `#GP DEBUG` / `vector=13` | 0 (after §7) | **0** |
| `w4 vcpu_run FAILED` (nrips gate) | 1 | 1 — unchanged |

Zero refusals, zero faults, and the documented success marker on that domain.

**Bonus evidence previously unreachable:** the §9 teardown lines
(`[TEARDOWN] vCPU 1 freed ever_entered=false`, `Vm 1 freed run_cpu_mask=0x0`,
`GuestMemory 1 flush_cpu_mask=0x0`, and the host-gated NPT-flush quarantine) never
printed before, because a refused exit never reached the teardown. They print
now — `tools/run-r30-6-tcg.sh` asserts exactly these markers, so this domain now
satisfies a gate that has been silently unexercised on the carrier profile.

The `[RECLAIM]` counts are byte-identical before and after this fix
(295 / 2210 / 467), so the extra revokes did not shift the candidate population
— consistent with §8's reading that the bound is a capacity assumption, not a
leak this fix perturbs.

### Hardware statement (unchanged)

**No guest instruction executed. No Linux compatibility claimed.** `nrips=false`
and `w4 vcpu_run FAILED rc=0xfffffffffffffffc` are unchanged; the Linux guest is
still refused at entry on this host for the reasons in §1, §2 and §5.

---

## 10. F-L4-RECLAIM-2 — measured: the orphan sweep never drains the deferral

§8 established that the 512-cap truncation is a correct, reporting guard. The
open question was whether its deferral is *serviced*. Measured answer: **no.**
On this profile the reclaim thread performs exactly one round, before any
truncation, and is never woken again — so all 2 972 deferred candidates survive
to the end of the boot.

### Measurement (one boot, instrumented)

`target/l4-linuxboot/serial-tcg.log`, 991 828 B / 10 556 lines, `-m 1024`,
`-accel tcg`, same ESP. The sweep was completely silent before this lane; the
probes added for this measurement are marked `F-L4-RECLAIM-1 (evidence only)`.

| probe | count | meaning |
|---|---|---|
| `CNode drain truncated` | 3 | 295 + 2210 + 467 = **2 972 candidates deferred** |
| `spawned kernel reclaim thread idx=6` / `thread online` | 1 / 1 | the thread exists |
| `thread round pending=` | **1** (line 4222, `pending=0`) | it rounds **once**, before any truncation |
| `orphan work pending but no wake (handed=0)` | **23** | every later drain attempt finds pending work and hands 0 claims |
| `drain-invocation` | **0** | the inline drain never completes either |
| `sweep-enter` | **1** (seq=1, line 10555) | the only sweep in the boot |
| `sweep seq=...` summary | **0** | that one sweep reclaimed nothing worth reporting |

The trace, verbatim:

```
4222:  [RECLAIM] thread round pending=0 sweeps_done=0          <- the only round, before any truncation
9077:  [RECLAIM] CNode drain truncated 295 ... at the 512-cap bound
9513:  [RECLAIM] orphan work pending but no wake (handed=0, sweeps_done=0)
9514:  [RECLAIM] CNode drain truncated 2210 ... at the 512-cap bound
10020: [RECLAIM] orphan work pending but no wake (handed=0, sweeps_done=0)
10021: [RECLAIM] CNode drain truncated 467 ... at the 512-cap bound
...    22 further "no wake" lines, sweeps_done still 0 ...
10555: [RECLAIM] sweep-enter seq=1 pending=1                   <- first and only sweep, at final teardown
10556: [A3] process exit: thread 7 exiting
```

`sweeps_done=0` on every one of the 23 no-wake lines is the whole finding: the
sweep counter does not move while 2 972 candidates are outstanding.

### Root cause, with file:line

All four links are in `kernel/src/cap/space.rs`:

1. `mark_orphan_work()` sets the `ORPHAN_STATE` pending bit **and does nothing
   else** — no wake is signalled (`:1227-1233`).
2. `drain_pending_reclaim_via_thread()` **skips** the inline
   `drain_pending_reclaim()` whenever the thread is spawned (`:1848-1856`), and
   the inline function's tail is one of only two hosts of the sweep (`:1712`).
3. `hand_claims_to_thread()` signals the thread **only when `handed > 0`**
   (`:1807-1809`). Orphan-only work hands over zero DMA claims → no signal.
   This is the 23-line probe.
4. The thread's round — the other sweep host (`:1901`) — runs only on a wake
   (`:1966` `block_current_unless`).

Net: post-spawn, **orphan-only work has no servicer.** The single sweep that did
run came from `destroy_cspace_with` (`:16669`), not from a drain point, and it
produced no summary line — it either scanned no occupied slot or found
`freed = retained = pinned = 0`. Either way it reclaimed none of the deferral.

### Assessment (reported, not fixed — awaiting sign-off)

- **This is a defect, not a designed multi-pass guard**, for this profile: the
  guard promises "the orphan sweep still refinds every dropped candidate"
  (`:17271-17274`) and that promise is not kept, because nothing wakes the only
  sweeper.
- **Nothing is silently mis-accounted.** The candidates are in
  `report.retained`, so no destroy claims a free it did not make. The defect is
  purely that the retry never runs.
- **Impact scales with uptime, not with correctness.** In a bounded boot the
  loss is 2 972 retained candidates at exit. On a long-running system the same
  path accumulates: each truncating destroy retains again and the sweeper never
  runs, so frames/cnodes/untypeds are never returned.
- **Not fixed here, deliberately.** The fix is a wake-policy change on the
  reclaim thread (`hand_claims_to_thread`'s `handed > 0` gate, or
  `mark_orphan_work` signalling), which is scheduler-visible and deserves the
  architect's sign-off rather than a drive-by edit.

### Interim observability kept

The four probes are `serial_println!` only — no control flow, no state, no
timing — and they are what made this measurable at all. They fire 1 + 1 + 23 + 1
times in a boot (plus one line per sweep). They can be dropped in one edit if
the architect prefers the log quiet.

### Linux statement (unchanged)

**No guest instruction executed. No Linux compatibility claimed.**
`nrips=false`, `w4 vcpu_run FAILED rc=0xfffffffffffffffc`, zero faults.
