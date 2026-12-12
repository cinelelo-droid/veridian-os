# VAL-01 — TCG boot probe `tcg-probe-smp1-01` (smp=1)

**Evidence class:** serial capture from **emulated TCG** on Linux (`backend=LINUX-TCG`,
`-accel tcg`, `-cpu qemu64`). This is not KVM and not bare-metal hardware.

Date: 2026-12-12. Run id: `tcg-probe-smp1-01`. Branch:
`cursor/tcg-boot-runner-8300`. Repository SHA built:
`8c851e6bbe369b71ebe4c59541486b8ee116f144`. Host kernel: `6.12.115+`. QEMU:
`QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)`. OVMF:
`/usr/share/OVMF/OVMF_CODE_4M.fd` (read-only) and per-run vars under the run root.

Runner: `tools/run-r02bi3ar2-kvm.sh --run-root /tmp/tcg-probe-smp1-01 --smp 1
--timeout 180 --memory 256` with `CARGO_BUILD_JOBS=2` (debug profile; no
`--release`). Cold debug build of bootloader, kernel, init, registry,
`llm_agent`, and `vision_agent` completed; QEMU started once.

## Sidecar summary

| Field | Value |
|---|---|
| `command=` | see full sidecar below |
| `backend=` | `LINUX-TCG` |
| `timeout_s=` | `180` |
| `exit_status` / iteration | `124` (`iter1_timeout_status=timed_out`) |

The runner and QEMU wrapper exited **124** because the wall-clock timeout fired
while the guest had already halted after a kernel panic. This probe is
**documented as complete**; the timeout does not invalidate the serial record.

## Serial outcome

### R02B I.3 topology markers (kernel)

| Marker | Present |
|---|---|
| `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets` | yes |
| `[R02BI3AF0] BSP-only before INIT` | yes |
| `[R02BI1] topology frozen` (with compatibility token) | yes — `[R02BI1] topology frozen logical_id=0 apic_id=0 selected_mask=0x1 topology_epoch=1 compatibility=BspOnly` |

### Userland / VFS / shell

| Check | Outcome |
|---|---|
| Last log line starting with `[init]` | **absent** (init never ran) |
| VFS | **absent** (no `VFS shell caps granted (slots 12/13)`, `VFS server NOT started`, or `VFS fallback`) |
| Shell validation | **absent** (no `Console Server & Shell validation successful` or `UNVERIFIED`) |

Boot reached kernel userland transition and ELF load of `init.elf`, then panicked:

`[ELF] PT_LOAD segment too large (521 pages)` followed by `Failed to load ELF binary`
at `kernel/src/loader/mod.rs:122`.

First `BootInfo` line in the log:

`[KERN] Validating BootInfo...`

(Validated immediately after: `[KERN] BootInfo validated (magic=0x564552494449414e)`.)

## Probe limits

`ls` and `cat` were **not** typed by this probe. The guest filesystem at boot is
an empty in-memory mock root, so a hypothetical `VFS unavailable` shell line would
not prove the VFS server is down. This note does **not** claim any guest file was
read interactively.

## Artifacts

- Serial log: `/tmp/tcg-probe-smp1-01/logs/r02bi3ar2-smp1.log`
- SHA-256 (serial log): `72788abdce4559bb4ea64bf0cfe6f3aec46fc6eb1cf395b8667fc5b2ac127eeb`
- Runner combined stdout/stderr: `/tmp/tcg-probe-smp1-01/runner-stdout.txt`
- Run root retained on host (not committed).

### Full command sidecar (`r02bi3ar2-smp1.cmd.txt`)

```
timestamp_start=2026-12-12T21:38:12+00:00
features=r02b-i3ar2-linearizable
smp=1
timeout_s=180
repeat=1
backend=LINUX-TCG
host=Linux cursor 6.12.115+ #1 SMP PREEMPT_DYNAMIC Sat Dec 12 00:25:36 UTC 2026 x86_64 x86_64 x86_64 GNU/Linux
cpu_model=Intel(R) Xeon(R) Processor
load_avg= 21:38:12 up 23 min,  0 user,  load average: 0.94, 0.32, 0.14
command=qemu-system-x86_64 -accel tcg -cpu qemu64 -machine q35 -m 256M -smp 1 -serial stdio -no-reboot -no-shutdown -drive format=raw,file=fat:rw:/tmp/tcg-probe-smp1-01/esp -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=/tmp/tcg-probe-smp1-01/ovmf/OVMF_VARS-r02bi3ar2.fd -display none
iter1_exit_status=124
iter1_timeout_status=timed_out
iter1_log_sha256=72788abdce4559bb4ea64bf0cfe6f3aec46fc6eb1cf395b8667fc5b2ac127eeb
timestamp_end=2026-12-12T21:41:12+00:00
exit_status=124
timeout_status=timed_out
```

### Last 40 lines of serial log

```
[ACPI] table WAET found phys=0xf775000 length=40
[ACPI] table BGRT found phys=0xf774000 length=56
[ACPI] RSDT found phys=0xf77d000 tables=6
[ACPI] table MCFG found phys=0xf776000
[ACPI] table DMAR missing
[ACPI] table IVRS missing
[ACPI] table APIC found phys=0xf778000 length=120
[ACPI] table HPET found phys=0xf777000 length=56
[ACPI] table FACP found phys=0xf779000 length=244
[ACPI] HPET descriptor frozen phys=0xfed00000 vendor=0x8086 rev=1
[ACPI] PM timer descriptor frozen space=SystemIo addr=0x608 width=24
[R02A1] logical/APIC mapping validated=true selected_mask=0x1
[R02A1] stable online topology compared classification=CompatibleDifference selected_mask=0x1 online_mask=0x1 ready_mask=0x1 tlb_online_mask=0x1
[R02A1] topology reconciliation passed
[R02BI1] logical topology integration passed
[R02BI2] bootstrap slot protocol passed
[KERN] System call interface (syscall/sysret) configured

═══════════════════════════════════════════════════
  VeridianOS Phase V: Userland Transition
  Syscalls + ELF Loader initialized
  Awaiting init process...
═══════════════════════════════════════════════════
[R02A1] OBSERVE_BEFORE_USERLAND selected_mask=0x1 online_mask=0x1 ready_mask=0x1
[KERN] Found initrd at phys 0xc44d000 (9252800 bytes)
[KERN] Found initramfs at phys 0x9d92000 (15667200 bytes)
[LOADER] Spawning new user process...
[ELF] Loading segment: VAddr 0x400000 - 0x59a7f6 (411 pages) flags: P|U
[ELF] Loading segment: VAddr 0x59b000 - 0x5e3458 (73 pages) flags: P|U|NX
[ELF] PT_LOAD segment too large (521 pages)

╔══════════════════════════════════════════════════╗
║            KERNEL PANIC                          ║
╠══════════════════════════════════════════════════╣
║ Location: kernel/src/loader/mod.rs:122: 58
║ Message:  Failed to load ELF binary
╚══════════════════════════════════════════════════╝

[FATAL] System halted. Reset required.
qemu-system-x86_64: terminating on signal 15 from pid 13800 (timeout)
```

## Classification

| Layer | Result |
|---|---|
| Bootloader → kernel handoff | reached kernel entry; BootInfo validated |
| R02B smp=1 / BSP-only topology markers | **present** (all three requested lines) |
| Init user process | **not reached** — ELF loader panic on debug `init.elf` PT_LOAD size |
| VFS / console shell | **not observed** |
| Overall boot colour | **red** — halted kernel panic before init; timeout exit 124 on idle halt |

No kernel, init, or runner changes were made for this probe.