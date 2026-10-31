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

**Corrective status:** `corr/w3-linux-guest-r2` closes the REVISE
(0c/0M/2m/3n) of `docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md` on this
doc + the lane's evidence files — the KV-U-1 gdb trail is now
committed (`kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt`) and the
holder named; per-finding detail in
`docs/tracku/CORR_W3_LINUX_GUEST_R2.md`.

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

W1 named the finding; this lane located the defect. The attach
trail is committed verbatim at
`kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt` (reproduced on this
lane's kernel image; corrected on the corr pass per review F-1/F-2).

- `CORE_QUEUES[0]` spin-mutex is **continuously held** — lock byte
  `0x01` at every attach across a ~9.6 M-tick storm, with
  `local_ticks=0` (the `try_lock` success arm at
  `scheduler.rs:2260` never ran once), `ready_count=3`,
  `current=Some(0)`, `last_programmed_delay=1` (the first
  `schedule_next_timer` arm, `delay=1` for `ready_count>0` at
  `scheduler.rs:2396-2399`).
- The holder is a **live, preempted context — not a leaked guard on
  a dead context**: the base of the IRQ stack decodes to
  `_start` → `kernel_main` → `sched::scheduler::start` →
  `MutexGuard<CoreQueue>::deref_mut` → `schedule_next_timer` →
  `set_oneshot` → `lapic_set_oneshot` → `lapic_write` —
  `kernel_main` frozen mid-hold inside `start()`'s queue-critical
  section (`scheduler.rs:3091-3097`) when the first armed tick
  landed.
- Every timer IRQ then hits the `try_lock` else-branch at
  `kernel/src/sched/scheduler.rs:2283-2287` →
  `TimerImpl::set_oneshot(10)` → a ~10 µs re-arm storm
  (~13–22 kHz observed).
- Handlers run with IF=1, and the unconditional
  `rollback_expired_migrations` scan (256 × `THREADS[i].lock()` at
  `scheduler.rs:1299-1336`, called at :2362) outlasts the 10 µs
  window, so ticks preempt ticks — the in-flight IRQ's saved frame
  (vector `0x20`) reads `rip=lapic_write+195`, `rflags=0x296`:
  a previous IRQ interrupted mid-re-arm. Attach residency is ~100 %
  inside `timer_tick`, split between the re-arm path and the scan.
- The wedge is self-sustaining: the only path that could drop the
  queue (rescheduling the frozen `start()` frame) is
  `timer_tick_inner` → `execute_switch`, which is gated by the same
  `try_lock`. So the preempted holder never resumes and the lock
  never releases.
- Ring-3 is never **dispatched** — not "entered and silent". A
  breakpoint on the post-`start()` `loop { hlt }`
  (`main.rs:1783` / `*0xffffffff80004522`) never hit across a 10 s
  continue while TICKS advanced ~131 k and the lock stayed `0x01`;
  `vmm_smoke` never prints.
- Deterministic in debug builds under KVM LAPIC timing; the release
  build's timing dodges the capture window (3/3 runs clean); absent
  under TCG (committed W1 control reaches ring 3).

The defect lives in `kernel/src/sched/` — outside this lane's
allowed range (r_rev_w1_linux_guest_kvm lane-range pin) — so the
deliverable is the named mechanism + timing bound, not a fix.

## Committed captures (F-W1-LINUX_GUEST_KVM-1 sideband rule)

- `kv-u1-sideband.icelake-smp1-m512.log` — 50,010-line
  `-d int,guest_errors` capture: a uniform TPM-TIS reject stream —
  50,006 ops at the base (50,004 `Invalid read` + 2 `Invalid write`
  at addr `0xFED40000`) + 4 `Invalid read` at `+0x14`/`+0x30` — an
  early-boot burst-class capture carrying no timestamps, zero `int`
  records, and no phase markers, so the stall window is not
  locatable in-file (the burst ceasing is visible only as the
  file's end). W1's "sustained 0xFED40000 poll" is re-characterized
  as an OVMF TPM-probe artifact class; the capture itself does not
  bound it relative to the stall.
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

1. **No bzImage consumer is wired on this carrier leg.**
   `tools/linux-guest` produced `target/linux-guest/bzImage`
   (14,513,152 B, `HdrS` protocol 0x020f, code32_start 0x00100000) +
   `initramfs.cpio` (1,881,600 B, `/init`+busybox+vsock-probe). Both
   ride the carrier's initramfs tar as **inert members** —
   `vmm_smoke` runs its authored `blob.bin` real-mode payload at
   GPA 0; nothing loads or long-mode-boots the bzImage on this
   leg. The Phase-30.3 bzImage parser + zeropage/GDT/ACPI/entry
   builders are compiled into the carrier crate (`mod boot;` at
   `vmm_smoke/src/main.rs:40`, exercised by the r30_3 host pin) —
   `vmm_smoke::boot` simply has zero `boot::` call sites on this
   leg's runtime flow (its own header files the live wire as
   K-parked).
2. **gmem window.** The r30-2 window (960 frames ≈ 3.75 MiB) is
   under the ~14 MiB bzImage anyway; staging the kernel image needs
   a bigger or paged mapping.
3. **KV-U-1 is not fixed** — it is root-caused to the committed
   bound: a continuously-held `CORE_QUEUES[0]` whose holder is
   `kernel_main`'s own `start()` frame, preempted mid-hold inside
   the first `schedule_next_timer` and never rescheduled because
   the IRQ-side rescue path is gated by the same `try_lock` (the
   wedge leg named above). Debug-shape carriers on
   this kernel will still park until the wedge is fixed (a kernel
   lane, not this one).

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
