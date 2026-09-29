# W3-LINUX-GUEST-R2 — KI-2 retry on nested-VMX KVM (feat/w3-linux-guest-r2)

**Mission** (brief): retry the KI-2 leg — boot a Linux guest inside
the VMM on nested-VMX KVM — parked by `feat/w1-linux-guest-kvm` and
re-bounded by `feat/w2-i3b-kvm-intel`. Push as far as hardware
allows; if it parks again, name the exact blocking condition. The
brief's accepted honest floor: a flat-binary guest exercising the
VMCS path end-to-end (vmlaunch→exit→resume loop).

**VERDICT: KI-2's honest floor ACHIEVED (ran-class) — 3/3 release
carrier reps completed the real VMX path to the teardown marker;
the debug carrier parks at KV-U-1 (mechanism root-caused, below);
the literal `/init` leg is parked on carrier coverage, not
environment.** Nothing below claims a serial marker, leg verdict,
or gate that did not actually appear.

## Host / environment (verbatim probe)

```
/dev/kvm present, chmod 666; kvm_intel nested=Y; grep -c vmx /proc/cpuinfo = 16
qemu-system-x86_64 6.2.0; OVMF_CODE_4M/VARS_4M at /usr/share/OVMF/ (VARS fresh-copied per rep)
host: Linux devin-box 6.8.0-1061-aws; Intel(R) Xeon(R) Platinum 8375C @ 2.90GHz
```

## Legs

### L1 — release linux-guest carrier, `-cpu Icelake-Server-v5,+invtsc,+vmx` (KVM-Intel, **RAN**)

`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
'Icelake-Server-v5,+invtsc,+vmx' --smp 1 --memory 512 --timeout 200
--release` → `kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.log`
(sha256 `417f67da53f1abff32037ad9291b1f647963a5e1e6d60a754e66a04c962f7a93`,
sidecar `carrier-release.icelake-vmx-smp1-m512.cmd.txt`).

Verbatim arm + exit matrix:

```
[HYP] CPUID VMX: supported, revision=0x11e57ed0, true_ctls=true, ept=true, unrestricted_guest=true
[HYP] IA32_FEATURE_CONTROL already locked for VMX
[HYP] VMXON ok at phys 0x1bf73000
[HYP] VMCS controls ok: pin=0x16, proc=0x852061f2, secondary=0x82, exit=0x36ffb, entry=0x11fb
[HYP] VMCS host state ok: rip=0xffffffff8000d2d4, rsp=0xffff80001bf75000
[HYP] VMCS guest state ok: real-mode rip=0x0
[HYP] vmcs guest sregs: 7 door fields applied (first-entry image)
[HYP] VM-entry vmlaunch phys=0x1bf72000
[HYP] VM-exit reason=0xa qual=0x0 rip=0x6 -> stop
[vmm_smoke] vcpu_run[0] exit=CPUID p0=0x0 p1=0x0
[HYP] VM-entry vmresume phys=0x1bf72000
[HYP] VM-exit reason=0x1e qual=0xe90000 rip=0x10 -> stop
[vmm_smoke] vcpu_run[1] exit=IO p0=0x10100e9 p1=0x56
[HYP] VM-exit reason=0x1f qual=0x0 rip=0x17 -> stop
[vmm_smoke] vcpu_run[2] exit=MSR p0=0xc0010114 p1=0x0
[HYP] VM-exit reason=0x20 qual=0x0 rip=0x25 -> stop
[vmm_smoke] vcpu_run[3] exit=MSR p0=0x1c0010114 p1=0x0
[HYP] VM-exit reason=0x30 qual=0x181 rip=0x27 -> stop
[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000 p1=0x0
[HYP] VM-exit reason=0xc qual=0x0 rip=0x2a -> stop
[vmm_smoke] vcpu_run[5] exit=HALT p0=0x0 p1=0x0
[vmm_smoke] guest exit matrix observed (K-class)
[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000
[vmm_smoke] vcpu_sregs post ds.base=0x4000
[vmm_smoke] vcpu_sregs post cs.ar=0x9b
[vmm_smoke] vcpu_sregs post cr0=0x20
```

Verbatim teardown tail:

```
[vmm_smoke] kicked run reports KICK (class 16)
[vmm_smoke] post-kick run exit EPT_VIOLATION
[vmm_smoke] vcpu_kick refused on non-vcpu VM_DENIED
[vmm_smoke] vcpu_kick refused on dead cap VM_INVALID
[vmm_smoke] gmem_unmap GPA 0x0 ok
[vmm_smoke] gmem_unmap GPA 0x1000 ok
[vmm_smoke] gmem_unmap re-unmap refused VM_INVALID
[vmm_smoke] window cnode revoked
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT   ← terminal marker observed
```

That is the whole K-class surface under **real nested-VMX KVM** —
VMXON, VMCS authored (controls + host + guest state + first-entry
sregs image), `vmlaunch`, six named exits, the door-authored DS base
steering the blob's paging violation to GPA `0x6000`, post-exit
synced sreg reads, the inject/pause/kick matrix, a post-kick EPT
violation, and §9-style teardown. W1's `VMX vmlaunch is host-gated
in A3` wall is gone: wave 2's live `vmxrun::vcpu_run` arm
(`VMX_RUN_GATE` mutex, BSP) carried every entry here.

### L2 — stability + env reps (KVM-Intel, **RAN**)

- rep 2 same shape → `carrier-release.icelake-vmx-smp1-m512.rep2.log`
  (sha256 `8e1b232925571444e469179af050f2655ed4588c7974e3109ba5bd1a44aeb18e`),
  terminal marker observed.
- `-cpu host` rep → `carrier-release.host-smp1-m512.log`
  (sha256 `7ed50d72ec1fc70c7554dd673b9324fc5c7b12e80add957f204c08c595d6cbd0`),
  **also ran the identical matrix to the terminal marker**. W2's
  `-cpu host` bound (leaf-0x15/0x16 zeroed → ZeroDenominator) does
  not fire on this release code path; it remains recorded against
  the debug boots where W2 hit it.

3/3 release reps → terminal marker, `marker_misses=0`.

### L3 — debug linux-guest carrier (KVM-Intel, **PARKED — KV-U-1**)

`--linux-guest-carrier` debug build under
`-cpu Icelake-Server-v5,+invtsc,+vmx` →
`carrier.icelake-vmx-smp1-m512.log`. The HYP probe passes
(`backend=VMX`, ept/unrestricted_guest true) then the serial ends at:

```
[RECLAIM] spawned kernel reclaim thread idx=6
[SCHED] Scheduler started — preemptive multitasking active
[TIMER DEBUG] cpu=0 tick=1
[TIMER DEBUG] cpu=0 tick=2
[TIMER DEBUG] cpu=0 tick=3
<silence — no vmm_smoke output, no vmlaunch, no terminal marker>
```

W1 recorded the identical wall verbatim (`Scheduler started` → ticks
1–3 → nothing; TCG control reaches `Initramfs loaded successfully
at ring 3!` at the same point).

### L4 — debug carrier env gate (KVM-Intel, fail-closed)

`-cpu Icelake-Server-v5,+invtsc` (no `+vmx`) debug →
`carrier.icelake-smp1-m512.log`:

```
[VMX] CPUID VMX: unsupported
[HYP] probe failed: UnsupportedCpu
║ Message:  [HYP] Explicit hypervisor probe failed
```

The W2 accommodation alone is insufficient for this carrier: the
Icelake-v5 model masks CPUID.VMX; `+vmx` unmasks it. This is a new
verbatim env-gate datum appended to W2's leaf-0x15/0x16 record.

## KV-U-1 — mechanism root-caused this lane (gdb on the QEMU stub)

W1 named the finding; this lane located the defect. Attach points
taken during a parked debug run:

- `CORE_QUEUES[0]` spin-mutex is **permanently held** from before/at
  the first armed ~1 µs tick (leaked guard on a dead context —
  `schedule_next_timer` arms `delay=1` whenever `ready_count>0`, so
  the lock is captured inside the first-tick window).
- Every subsequent timer IRQ hits the `try_lock` else-branch at
  `kernel/src/sched/scheduler.rs:2283-2287` →
  `TimerImpl::set_oneshot(10)` → a ~10 µs re-arm storm.
- BSP sits ~100 % inside `timer_tick` →
  `rollback_expired_migrations` (256-slot THREADS scan +
  `apic_to_logical` lookups). Queue state at attach:
  `ready_count=3`, `current=Some(0)`, `local_ticks=0`,
  `last_programmed_delay=1`.
- Ring-3 is never **dispatched** — not "entered and silent". The
  boot thread's post-`start()` `loop { hlt }` breakpoint never hits;
  `vmm_smoke` never prints.
- Deterministic in debug builds under KVM LAPIC timing; the release
  build's timing dodges the capture window (3/3 runs clean); absent
  under TCG (committed W1 control reaches ring 3).

The defect lives in `kernel/src/sched/` — outside this lane's
allowed range (r_rev_w1_linux_guest_kvm lane-range pin) — so the
deliverable is the named mechanism + timing bound, not a fix.

## Committed captures (F-W1-LINUX_GUEST_KVM-1 sideband rule)

- `kv-u1-sideband.icelake-smp1-m512.log` — 50,010-line
  `-d int,guest_errors` capture: 50,006 `Invalid read at addr
  0xFED40000` (QEMU TPM-TIS window) + 4 at +0x14/+0x30, an
  **early-boot (OVMF-phase) burst that ceases before the stall** —
  during the stall, zero guest_errors/int activity. W1's "sustained
  0xFED40000 poll" is re-characterized: the sideband is an OVMF
  TPM-probe artifact, not guest-side execution evidence.
- `kv-u1-serial.icelake-smp1-m512.log`, `userland-kv-smoke.icelake-smp1-m512.log` —
  the parked serials for the kv-smoke leg (`Scheduler started`, no
  `static kv cache smoke passed`).
- Per-rep `.cmd.txt` sidecars carry `backend=nested-VMX-KVM-Intel`,
  verbatim `carrier_cpu=`, host/cpu_model/load_avg, full QEMU
  command, terminal-marker verdicts, sha256s.

## Honest bounds — what remains for the literal `/init` leg

`/init` (`veridian-ldd guest: /init reached (tools/linux-guest
r38-6)`) is **not** reached. The bound is carrier coverage, not
environment:

1. **No domain-side bzImage consumer.** `tools/linux-guest` produced
   `target/linux-guest/bzImage` (14,513,152 B, `HdrS` protocol
   0x020f, code32_start 0x00100000) + `initramfs.cpio` (1,881,600 B,
   `/init`+busybox+vsock-probe). Both ride the carrier's initramfs
   tar as **inert members** — `vmm_smoke` runs its authored
   `blob.bin` real-mode payload at GPA 0; nothing loads or
   long-mode-boots the bzImage.
2. **gmem window.** The r30-2 window (960 frames ≈ 3.75 MiB) is
   under the ~14 MiB bzImage anyway; staging the kernel image needs
   a bigger or paged mapping.
3. **KV-U-1 is not fixed** — it is root-caused. Debug-shape carriers
   on this kernel will still park until the `CORE_QUEUES` lock-leak
   is fixed (a kernel lane, not this one).

## Artifacts

- runner `tools/run-w3-linux-guest-r2.sh` (new; carrier /
  hypervisor-probe / userland-kv-smoke modes, `--cpu/--smp/--memory/
  --repeat/--timeout/--release`, per-rep `.cmd.txt` sidecars).
- pins `kernel/tests/r01a-host/src/r_w3_linux_guest_r2.rs` (8 tests).
- sidecar `kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt`.
- evidence `kernel/logs/w3-linux-guest-r2/` (ran: 3 release serials;
  parked: 2 debug serials + kv-smoke serial + sideband).
- zero production bytes (kernel/src, shared/src, init/src,
  bootloader/src, abi/ untouched).
