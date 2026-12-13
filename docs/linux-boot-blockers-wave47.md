# Linux Driver Domain boot — blocker inventory (wave47, lane4)

Base: `b7e0cbf0c` (wave46, F1 landed). Status: **TESTED only**.
The Linux guest has **never booted to `/init`**. Hardware/KVM
validation is **BLOCKED** on this host: `/dev/kvm` is absent,
and QEMU TCG does not expose VMX/SVM to the guest, so the
hypervisor smoke path cannot run under TCG at all. Nothing
here claims Linux compatibility is operational.

F1 (VFS server dedicated cspace) does not touch the Linux
guest path; the inventory below is unchanged by it except
that native userland blockers no longer mask guest work.

## Verified present (code + shipped payload)

- Real payload in tree: `kernel/payloads/linux/bzImage`
  (10,342,208 B, protocol 0x020f, setup_sects 29,
  kernel_alignment/pref_address 16 MiB, init_size
  0x20d1000) and `initramfs.cpio` (817,664 B, newc, single
  `init` entry, mode 0100755, static x86-64 ELF, no
  PT_INTERP, contains the guest-init marker). Embedding is
  feature-gated (`linux-guest-embedded-payload`,
  `hypervisor-linux-smoke`); default boot never launches it.
- Layout fits 128 MiB guest RAM: kernel at 16 MiB, span end
  ~50.4 MiB, initramfs at the 64 MiB floor. ACPI
  RSDP/RSDT/FADT/MADT/XSDT/DSDT/FACS, E820, boot params,
  cmdline (`console=ttyS0 earlyprintk nokaslr init=/init
  panic=1 nosmp`) all built/validated host-side; waves
  41–46 pinned these matrices with no defect found.
- Exit emulation exists for CPUID, PIO (UART, PIC, PIT,
  CMOS, PS/2, ACPI PM timer, PCI config), MSR, EPT/NPT
  violation (fatal), HLT, unknown (fatal). Exit budget
  100,000 on both backends.

## Blockers to a real boot to /init, priority order

1. **No execution environment (BLOCKED).** Nested VMX/SVM
   required; no KVM on this host, TCG cannot substitute.
   Every runtime claim below is code-read, not observed.
2. **VMX timer wake missing (fixed wave47, unvalidated).**
   SVM injected IRQ0 on HLT (IF + unmasked + PIT
   programmed); VMX stopped unconditionally and tracked no
   PIC base/PIT state. Wave47 adds shared
   `LinuxPicPitState`, VMX PIO tracking, HLT inject+resume
   and stale-injection clear. Needs KVM to validate.
3. **SVM PIC heuristic (fixed wave47 task 2, unvalidated).**
   SVM classified PIC1 data writes by value (mask 0xf8/0x20
   misread as vector base). Both backends now feed the
   shared `LinuxPicPitState` (full ICW1-ICW4 sequence,
   ICW1 mask reset) and wake via `timer_wake_vector`.
   Needs KVM to validate on either backend.
4. **Fatal unknown exits.** Any unhandled exit reason,
   port, MSR, string/rep IO, or EPT/NPT access outside
   guest RAM stops the guest. Real Linux will probe
   devices/MSRs this stub set may not cover. Reporting
   audited wave47 task 3: both backends log rip + reason/
   exitcode + qualification/exitinfo, port + direction +
   size (string/rep included), MSR + RD/WR, and record
   first-unsupported port/MSR/exit in the report and the
   `stopped:` line. First KVM run iterates from that.
5. **Exit budget.** 100,000 exits with unconditional IO
   exiting and serial console output may expire before
   `/init`; measure on first real run before raising.
   Exhaustion now logs explicitly on both backends with
   shared progress bits (UART/version/init/panic/HLT) and
   UART volume, distinct from guest failure/panic (init/
   panic still outrank the limit in the result). Note the
   counting asymmetry: VMX stops before dispatching exit
   100,001, SVM dispatches exit 100,000 then stops.
6. **No periodic timer.** Wake injection is HLT-driven
   only; a guest that spins without HLT gets no tick.
   Acceptable for reaching `/init`, not for a usable
   Linux session (Lane 5 scope).
7. **Single vCPU, 128 MiB, no virtio/block/net in guest.**
   `nosmp` matches MADT; initramfs-only root is enough for
   `/init`, not for applications beyond it.

## Next reproducible step

On a KVM host with nested VMX or SVM: build with
`hypervisor-linux-smoke,linux-guest-embedded-payload`
(plus `hypervisor-svm` on AMD), boot VeridianOS, capture
the `[HYP-LINUX]` report, and record first unsupported
exit/port/MSR. Success criterion is the UART
`Run /init as init process` / guest marker, not exit
counts.
