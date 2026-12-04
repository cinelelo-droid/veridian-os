# Windows-QEMU-only kernel hang right after the #BP self-test (run14)

Status: **REPRODUCED once, not diagnosed, not fixed.** Windows-host QEMU
only; the same staged image boots to `veridian> ` under WSL/QEMU 10.2.1.
Recorded here because no other lane has this behaviour.

## What was run

Freshly staged image (20:00), Windows QEMU 10.2.0, the same driver and
argv the Windows sessions always use:

    python3 tools/qemu-serial-drive.py \
      --esp target/esp-l1 \
      --disk /tmp/u7-disks/u7_d1.680.img \
      --ovmf-code target/ovmf/OVMF_CODE.fd \
      --ovmf-vars target/ovmf/OVMF_VARS.fd \
      --log kernel/logs/lane01/lane01-run14-serial.log \
      --funcs-log kernel/logs/lane01/lane01-run14-driver.txt \
      --qemu "C:/Program Files/qemu/qemu-system-x86_64.exe" \
      --interactive --timeout 900

Driver log (`lane01-run14-driver.txt`) records the exact argv:

    qemu: C:\Program Files\qemu\qemu-system-x86_64.exe -accel tcg -cpu max
      -machine q35 -m 256M -smp 1 -chardev socket,id=com1,... -serial chardev:com1
      -monitor none -no-reboot -no-shutdown -device intel-iommu,dma-translation=on,intremap=on
      -drive if=pflash,...,file=target/ovmf/OVMF_CODE.fd
      -drive if=pflash,...,file=target/ovmf/OVMF_VARS-runtime.fd
      -drive format=raw,file=fat:rw:...\target\esp-l1  -device virtio-blk-pci,...
    [drive 20:02:13] COM1 socket connected
    [drive 20:02:13] input path: msvcrt-raw

## Observed

Serial log ends mid-line, at 2,321 bytes, and never grows again:

    [KERN]   IDT: 256 vectors installed
    [KERN] Testing breakpoint exception (int3)...
    [EXCEPTION] #BP Breakpoint rip=0xffffffff800029c1
    [KERN] Breakpoint handler returned successfully <-- no CRLF, stream stops

- The last line has **no line terminator**, i.e. the hang is during or
  immediately after that print.
- `qemu-system-x86_64` stayed at ~100% of one core: 439.9 s CPU over
  ~7 min wall (Windows `Get-Process`), working set 283 MB. Not an idle
  wait, not a halted guest.
- Zero serial bytes for 6 min 20 s; a CR injected over the socket at 20:05
  produced no change (so it is not a blocking read on COM1).
- The driver kept its COM1 socket open the whole time; the TCP side was
  healthy. The guest simply stopped writing.

## Controls

| run | host / QEMU | image | outcome |
|---|---|---|---|
| run11, run12 | Windows 10.2.0 | earlier stage | prompt reached, full sessions |
| run14 | Windows 10.2.0 | fresh stage 20:00 | **hang at #BP** |
| run13 | WSL / 10.2.1 | older stage | prompt in ~50 s |
| run15 | WSL / 10.2.1 | fresh stage 20:00 (same bytes as run14) | prompt in 13 s |
| run16 | WSL / 10.2.1 | stage after integration merge | prompt |

So: not the image (run14's exact ESP boots under WSL), not the driver
(COM1 socket healthy), not a UART read wait (CR did not move it). Earlier
Windows runs used the same QEMU and the same argv shape and booted, so it
is at least intermittent on this host — one observation is not a rate.

## Not diagnosed — first probes for whoever picks it up

1. Re-run the same argv twice on Windows with `-D target/qemu-run14.log
   -d int,cpu_reset,guest_errors` to see whether the guest is spinning in
   the #BP handler's `iretq` path or the exception recurs.
2. Compare `-cpu max` against `-cpu qemu64,+invtsc` (the #BP path is the
   first user of the IDT/TSS/IST setup).
3. `-accel tcg,thread=single` to remove MTTCG thread scheduling from the
   picture.
4. Fresh OVMF vars (`cp` the pristine `edk2-i386-vars.fd` again); the
   driver reuses `OVMF_VARS-runtime.fd` between runs.

## Why it matters for this lane

It costs a Windows verification boot exactly when a change needs one
(run14 was staged to verify the `cat` padding fix and could not). The
workaround used here is to verify on WSL, which is the documented POSIX
host — but it means a Windows-only regression would not be caught.
