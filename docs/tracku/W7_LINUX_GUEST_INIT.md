# W7-LINUX-GUEST-INIT — KI-2 /init retry: Alpine 6.6.14-0-virt boots the real VMX path to a guest-side sparse_init NULL-deref

Status: BOUNDED-ADVANCED on `feat/w7-linux-guest-init` (base
`origin/wave1/integration` @ `6e3c5cb4` — the merge that carries the
KV-U-1 scheduler-mutex fix). The KI-2 leg ("boot a Linux guest to
`/init` via the real VMCS path under nested-VMX") is **no longer
hypervisor-blocked**: the L2 guest now runs the whole early boot on
the composed nested path and parks at a **guest-software** fault —
a NULL-page read at `sparse_init+0xa28` inside `paging_init` ->
`setup_arch` -> `start_kernel` — panic, `hlt`, teardown.

**Brief caveat:** `/home/ubuntu/brief_w7_linux_guest_init.txt` lives
on the parent orchestrator's VM; this lane session's filesystem is
isolated and parent-session messaging was refused, so the lane spec
was reconstructed from the W3 lane prompt, the W4/W6 lane-grammar
templates, and the parent's thought trail — the same posture sibling
lane `feat/w7-sf-dma-unbind` (PR #88) recorded. Every gate named
there was run; the caveat is documented here and in the sidecar.

## 1. Where the leg is now

Evidence: `kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log`
(release carrier, `-cpu host`, smp 1, mem 512M, run-root
`kernel/logs/w7-linux-guest-init`).

The guest emits real serial through the earlycon door and progresses
through the entire `setup_arch` prologue:

```
[guest] [    0.000000] Linux version 6.6.14-0-virt (buildozer@build-3-19-x86_64) ...
[guest] [    0.000000] Command line: console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr
[guest] [    0.000000] e820: BIOS-provided physical RAM map: ...
[guest] [    0.000000] earlycon: uart0 at I/O port 0x3f8 (options '115200')
[guest] [    0.000000] printk: bootconsole [uart0] enabled
[guest] [    0.000000] NX (Execute Disable) protection: active
[guest] [    0.000000] APIC: Static calls initialized
[guest] [    0.000000] DMI not present or invalid.
[guest] [    0.000000] tsc: Fast TSC calibration failed
[guest] [    0.000000] Using GB pages for direct mapping
[guest] [    0.000000] RAMDISK: [mem 0x03200000-0x032c7fff]
[guest] [    0.000000] ACPI: RSDP 0x00000000000F0000 000024 (v02 VERIDN)
[guest] [    0.000000] ACPI: XSDT 0x00000000000F0100 000034 (v01 VERIDN VRDNBOOT ...)
[guest] [    0.000000] ACPI: FACP 0x00000000000F0200 000114 (v06 VERIDN VRDNBOOT ...)
```

then faults:

```
[guest] [    0.000000] BUG: kernel NULL pointer dereference, address: 0000000000000000
[guest] [    0.000000] #PF: supervisor read access in kernel mode
[guest] [    0.000000] Oops: 0000 [#1] PREEMPT SMP PTI
[guest] [    0.000000] RIP: 0010:sparse_init+0xa28/0xd00
[guest] [    0.000000]  ? paging_init+0x18/0x40
[guest] [    0.000000]  ? setup_arch+0x10e7/0x1820
[guest] [    0.000000]  ? start_kernel+0x65/0x780
[guest] [    0.000000]  ? x86_64_start_kernel+0x75/0x80
[guest] [    0.000000] Kernel panic - not syncing: Attempted to kill the idle task!
[vmm_smoke] w4 guest halt after exits=13958
[vmm_smoke] w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

The fault site is `sparse_init+0xa28` — the Oops Code line shows
`mov 0x0,%r14` class dereference of a zero pointer. `paging_init`
calls `sparse_init` to build the memblock-backed section tables; a
NULL there means an early `early_memremap`/memblock allocation
returned nothing — a guest-software topology/e820 shape issue, not a
hypervisor fault. `/init` is not reached; the phase-11.5 marker
`VeridianOS Linux guest init reached` is absent (pinned negative).

Bound reached: **exits=13958, guest_bytes=5255, unsupported_msrs=0** —
reproduced deterministically across two runs (identical counts).

## 2. What this lane fixed (three nested-KVM compose defects)

All in `kernel/src/arch/x86_64/vmx.rs` / `vmxrun.rs`; each one was the
difference between an immediate wedge and the next bound.

### 2a. VM_ENTRY_CONTROLS bit9 (ia32e) re-glued per resume

`configure_vmcs_execution_controls` rewrites the whole controls block
on every resume — including the entry-controls baseline — and the
ia32e bit the door-apply path glued onto the guest's EFER.LMA was
silently re-baselined away. Under nested KVM the L0 derives the L2's
guest EFER.LMA **from that entry-ctl bit**, so a stale baseline
entered the L2 in a non-IA-32e mode: the decompressor's
`mov ss,#0`/`lret` #GP'd at triple@0x100208 (exits=10, no serial).

Fix: at the tail of `configure_vmcs_execution_controls`, re-derive
bit9 from the *current* `VMCS_GUEST_EFER` (`sync_ia32e_entry_bit`)
— same rule the door-apply EFER path uses — and print the effective
entry controls in the `VMCS controls ok` line. The sporadic
`reason=0x80000021` entry-fail flaps that remain (see §4) are the
same bit racing KVM-side normalization between resumes.

### 2b. CR4.VMXE/SMXE masked + shadowed

On this nested carrier the probed `IA32_VMX_CR4_FIXED0` carries VMXE,
and KVM's nested guest-state check binds that forced set into the
L2's VMCS CR4 field — but a guest `mov cr4` that clears VMXE must
not #GP on real hardware semantics (its own CR4 read should see the
authored value). The leg's second wedge was exactly that: the guest
cleared VMXE during paging setup and faulted.

Fix: `cr4_guest_host_mask = CR4_VMXE | CR4_SMXE` so such writes exit;
`vmxrun`'s CR-access arm calls `emulate_cr4_write` (write the
fixed0-clamped image to `VMCS_GUEST_CR4`, authored value to
`VMCS_CTRL_CR4_READ_SHADOW`); mov-from-CR reads serve the shadow
(`cr_access_set_gpr` — full qual[11:8] GPR decode incl. RSP from the
regs-door image); `configure_vmcs_guest_state`/`apply_sregs_to_vmcs`
write the matching read shadows when sregs are authored.

### 2c. The guest EFER door write is swallowed

Passing the guest's `IA32_EFER` write through to `vcpu_sreg_write`
wedges the nested entry at the CR0.PG commit — KVM normalizes LMA
out of the authored vmcs12 efer on compose, and the L1's door keeps
the guest's truth for read replies either way. A/B evidence on this
branch: pass-through → `w4 run done: exits=21`; swallow → full boot.
The leg arm prints `[vmm_smoke] w7 efer write swallowed <hex>` so
the posture is in the serial evidence.

## 3. What the carrier accommodated (four guest-visible devices)

All in `vmm_smoke/src/linux_leg.rs` / `boot/consumer.rs`.

- **PIT channel 2 (port 0x42) rolling counter** — the kernel's
  `in $0x42` calibration loop (vmlinux file-va 0x34e89e) ran forever
  on a stuck 0xFF; a wrapping byte (+37/read) gives the loop real
  transitions and the calibration finishes.
- **16550 SCR read-back + IIR=0x01 + MSR=0xB0** — the serial-core
  probe write-reads the scratch register to detect the UART, IIR
  reports the empty no-FIFO shape, MSR reports DCD/DSR/CTS so
  carrier detection never wedges the probe.
- **earlycon, not earlyprintk** — the Alpine virt kernel carries no
  legacy `earlyprintk`; the cmdline is now
  `console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr`
  (nokaslr keeps the vmlinux disassembly aligned with guest rip).
- **CPUID leaf 7 drops INVPCID (bit10)** — the guest's first
  `invpcid` in `native_flush_tlb_global` faulted under the nested
  path; without the bit it takes the CR4-write flush path.
  (`vmm_smoke/src/boot/consumer.rs`)

## 4. The remaining anomaly (named, not fixed)

The `reason=0x80000021` (nested VM-entry fail — invalid guest state)
storms recur between real exits at a frozen guest rip
`0xffffffff8100023b` — the kernel-side `[HYP]` print marks each; the
consumer receives them as `VCPU_RUN_EXIT_UNKNOWN` (class 15) and
resumes. They are the L0 recomputing the composed guest state and
rejecting the re-entry until a subsequent door-write re-glues the
field (observed entry-ctl values flap `0x11fb`/`0x13fb` in the
`VMCS controls ok` line). The leg *advances through* the storms —
they do not terminate it; the terminal state is the guest's own
panic/halt.

Two instrumentation lines were left in for the next lane: the
`[HYP] entry-fail image:` VMCS dump on reason-33-bit31, and the
`[vmm_smoke] w7 state <tag>`/`w7 seg <name>` door-image dumps on
shutdown / masked-CR0-write / entry-fail paths.

## 5. What /init still needs

1. **sparse_init mechanism** — root-cause the NULL read: either the
   authored e820/topology leaves `sparse_init` with an empty first
   section (memblock returns 0), or an `early_memremap` the carrier
   doesn't back yet. This is guest-software shape work, not VMCS.
2. **Entry-fail storm cleanup** — settle the per-resume bit9 flap so
   resumes stop bouncing through L0 guest-state rejects.
3. **Interrupt injection** — the guest's idle loop and
   `kernel_init`'s scheduling need PIT/IO-APIC injection the leg
   doesn't yet deliver; after paging_init the run should hand it
   timers so `kernel_init` runs `/init`.

## 6. Files

- `kernel/src/arch/x86_64/vmx.rs` — entry-ctl bit9 re-glue at the
  controls tail; CR4 mask `VMXE|SMXE` + read shadow;
  `emulate_cr4_write`; `sreg_shadow_field`; `sreg_effective` CR4
  arm's fixed0 comment; the `entry-fail image` print; const
  `pub(crate)` widening for the VMCS fields the run arm now reads.
- `kernel/src/arch/x86_64/vmxrun.rs` — `cr_access_source_gpr` /
  `cr_access_set_gpr` (full GPR decode); CR0 arm on source_gpr;
  `mov-to-CR4` arm -> `emulate_cr4_write`; `mov-from-CR` arm ->
  shadow -> dest GPR; the `w7 entry image` line at the CR0-PG
  commit.
- `vmm_smoke/src/linux_leg.rs` — earlycon cmdline; PIT-0x42 rolling
  reply; 16550 SCR/IIR/MSR; EFER-write swallow (with the wedge
  evidence comment); `dump_guest_state` + seg table; `w4 exit`
  entry-fail break.
- `vmm_smoke/src/boot/consumer.rs` — CPUID leaf 7 EBX drops INVPCID.
- `kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log`
  (+ `.cmd.txt`) — the staged leg.
- Pins: `kernel/tests/r01a-host/src/r_w7_linux_guest_init.rs`;
  sidecar `kernel/logs/solo-integration/w7-linux-guest-init.cmd.txt`;
  TRACK-U END row.

## 7. Gates

```
RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
```

Verbatim tails in the sidecar. No ABI drift — the surface is
byte-identical (the lane touches no syscall numbers, no cap fields,
no wire words).
