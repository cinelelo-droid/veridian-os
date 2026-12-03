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
- **WHPX status: see the addendum below.**

A real Linux boot therefore requires an accelerator that implements SVM+NRIPS
(or VMX+EPT) for a *nested* guest. The reproducible unblock is any of:

1. a Linux host with `/dev/kvm` and nested SVM enabled, running
   `tools/run-w3-linux-guest-r2.sh --vendor amd --cpu host` (the recorded
   canonical carrier), or
2. bare metal with `SVM`/`NRIPS` in CPUID, running the same script, or
3. this lane's `tools/run-linux-guest-tcg.sh --accel kvm --memory 1024` on such
   a host — same staging path, same stage census.

## 5. Addendum — WHPX nested-SVM result

Recorded at the end of this run; see the final report for the verdict. The probe
used is identical (`[SVM] CPUID 0x8000000A decoded: ... nrips=`) so the WHPX
answer is measured in-guest by the same code path as TCG, not inferred from
QEMU's feature model.
