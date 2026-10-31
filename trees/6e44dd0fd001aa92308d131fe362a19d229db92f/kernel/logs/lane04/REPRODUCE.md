# lane04 — Linux guest boot under WSL2-KVM (nested SVM)

## Environment

- Host: Windows 11, AMD Ryzen (SVM+NPT+nrip_save), WSL2 `Ubuntu` distro with
  nested virtualization enabled (`/dev/kvm` present, `kvm_amd nested=1`).
- Windows QEMU cannot run this (TCG-only, no safe nRIP advance). All guest
  runs go through `tools/run-qemu-wsl2-kvm.sh` which execs QEMU inside WSL2
  with `-accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save`.

## Build (git-bash, worktree root)

```bash
# Take the shared build lock first (spin on contention; holder.txt AFTER mkdir):
#   mkdir ../.lck-build && echo "lane04 <desc> $(date -Iseconds)" > ../.lck-build/holder.txt

# NOTE: post-merge (lane05 guest-control), a channel-free build STOPS the
# guest at the /init marker (svm.rs stop_after_emulation). The post-init
# window only runs when `guest-control` is compiled in, so keep it in the
# feature list or the run ends at InitReached by design.

VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
# ... rmdir ../.lck-build when done
```

For the lane04 diagnostic payload (multi-path marker init):

```bash
VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux-lane04diag/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
```

For the lane04 deep-init payload (post-UserspaceReached sequence):

```bash
VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux-lane04deep/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
```

For the lane04 interactive-shell payload (`busybox sh -i` on guest
ttyS1 — required by the host `guest` verb):

```bash
VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux-lane04shell/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
```

## Interactive guest console (`guest` verb → bidirectional COM1↔COM2 bridge)

`SYS_GUEST_RUN(op)` (abi **77** — renumbered from 73 at the integration
merge, slots 73–76 belong to other lanes; feature `guest-control`)
claims COM1 for the operator: host keystrokes drain through the `~.`
BOL-escape parser into the guest's emulated COM2, guest COM2 TX mirrors
verbatim back onto COM1 (`write_byte_raw`), and `~.` at line start
detaches back to the VeridianOS shell. While armed, ordinary COM1 TX is
gated off (klog keeps the bytes) so kernel logs/`SYS_PRINT` can't
interleave into the guest stream; fatal paths clear the gate first. One
session at a time, CPU0-only, dedicated 1 MiB launch stack + 256 KiB
underflow tripwire guard.

### Persistent session (park → reattach → kill), SVM backend

`op` on RDI: `GUEST_RUN_OP_ATTACH` (0) resumes a `~.`-parked session or
boots fresh; `GUEST_RUN_OP_FRESH` (2) retires the park first
(`guest new`); `GUEST_RUN_OP_KILL` (1) tears the parked session down —
§9.5 `SvmAsidFlush` doorbell on the recorded run-CPU mask, then free
(flush failure quarantines fail-closed: retained, never freed).

What the SVM park holds (and what it costs): a `SvmGuestSession` owns
its VMCB page (the shared `BSP_SVM` VMCB cannot hold it — every
`init_bsp_svm` wholesale-zeros that slot), the `SvmExitFrame` GPR set
the VMCB never saves, the full `SvmLinuxGuest` (96 MiB guest RAM in the
`linux-guest-96m` profile, NPT, IOPM/MSRPM, COM1/COM2 device state,
PIC, accumulator-PIT), and the cumulative `SvmLinuxRunState` budget —
attach/detach cycles buy no new exits. A parked guest executes NOTHING
(no CPU, no background vCPU driver — "persistent" means *resident and
resumable*, not running in the background); it holds ~100 MiB of pages
+ ASID 2's TLB residency until `guest kill` or any non-detach end
(poweroff/quiet/cap/fault) tears it down.

VMX boundary: `vmlaunch_linux_entry` runs the session inside one
activation and `vmxoff_bsp` owns every end — a park would need
VMCLEAR→VMXOFF with `BSP_HOST` retained plus a VMLAUNCH-resume entry
loading guest GPRs from a saved `VmExitFrame` (feasible — VMCLEAR
demotes launch-state to "clear" so re-entry must be VMLAUNCH — but
unprovable on this lane's AMD-only KVM path). So on VMX `~.` detaches
AND tears down: report bit4 set, bit6 (`parked`) clear, next attach is
an honest fresh boot, `guest kill` returns `NoParked`.

Run (git-bash, worktree root — the driver stages the ESP into WSL and
owns the QEMU mutex side internally via its own lock discipline):

```bash
mkdir ../.lck-qemu && echo "lane04 gconsole $(date -Iseconds)" > ../.lck-qemu/holder.txt
python tools/lane04-guest-console-session.py --timeout 300 --memory 512
# persistent-session lifecycle proof (park/reattach/kill):
python tools/lane04-guest-persist-session.py --timeout 300 --memory 512
# ... rmdir ../.lck-qemu when done
```

Evidence (both KVM, all 6 phases, `SESSION_RC=0`):
`guest-console-20261021-211837.serial.txt` (512 KiB stack — exposed the
underflow: `stack_hw=524288B`, `UNDERFLOW 123368B into guard`),
`guest-console-20261021-212304.serial.txt` (1 MiB stack — `stack_hw=647656B`
≈632 KiB real appetite, clean). `.com2-transcript.txt` companions hold
the parallel scripted COM2 session.

Persistent-session evidence: `guest-persist-*.serial.txt` — 15 phases:
`guest kill` on empty park → fresh boot → `V=lane04persist` set in the
guest shell → `~.` parks → `guest` RESUMES (same shell —
`echo RESUMED-[$V]` prints `RESUMED-[lane04persist]`, impossible on a
fresh boot) → `~.` → `guest kill` tears down (`[GCONS] session #N torn
down: asid=2 flush mask=0x1`) → `guest` boots fresh → `echo fresh[$V]`
prints `fresh[]` (negative control — new shell, var gone) → `~.` →
`guest kill` → `guest kill` again (`NoParked`, idempotent).

Post-detach PMM #PF root cause (2026-10-20): launch+session stack
appetite ≈647 KiB vs the then-512 KiB `GUEST_LAUNCH_STACK` — the
underflow reached `DIRECT_MAP_READY` in the older layout and the buddy
allocator then treated raw phys addrs (0x16800000) as direct-mapped
VAs. Fixed by the 1 MiB stack; the guard + flag-page diff + `dmap`
read-back stay on as regression tripwires (benign steady-state:
~15–21B/4 KiB flag-page diff = neighbouring statics rotating).

## Run (git-bash, worktree root)

```bash
# mkdir ../.lck-qemu && echo "lane04 <desc> $(date -Iseconds)" > ../.lck-qemu/holder.txt
tools/run-qemu-wsl2-kvm.sh --distro Ubuntu --timeout 300 --memory 512 \
    --log kernel/logs/lane04/<name>.serial.txt
# ... rmdir ../.lck-qemu when done
```

QEMU inside WSL: `qemu-system-x86_64 -m 512M -serial stdio -no-reboot
-no-shutdown -drive if=pflash OVMF_CODE_4M/OVMF_VARS -drive fat:rw:esp
-display none -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save -smp 4`.

**Memory envelope update (2026-10-20):** `-m 256M` no longer fits. Since
`ad01b3f48` (256 KiB kernel stacks), `KERNEL_STACKS` alone is a 64 MiB
BSS array and the kernel load span grew to ~90 MiB; a 256 MiB VM then
exposes only ~70 MiB of order-10 PMM frames and `linux-guest-96m` dies
at `OutOfMemory("linux-guest-ram")` after 16/24 chunks
(`wsl2-kvm-tipverify-20261020-103902.serial.txt:160`). Use `-m 512M`
(`tools/lane04-run-work-wsl2.sh` now defaults `--memory 512`). Verified
at `95172e0` + this note: `wsl2-kvm-tipverify512-20261020-104600.*` —
`result=UserspaceReached payload_done=true`, 13/13 COM2 commands,
`LANE04-WORKLOAD: PASS 8/8`.

## Payloads

- `kernel/payloads/linux/` — stock phase-11.5 payload: `bzImage` (Alpine
  netboot kernel) + `initramfs.cpio` (single static glibc `/init`, ~800 KiB:
  `puts(banner) x3` then `while(1) sleep(10)` — banner is at VA 0x486040,
  `_IO_2_1_stdout_` FILE at VA 0x4b0320).
- `kernel/payloads/linux-lane04diag/` — lane04 diagnostic initramfs (same
  `/init` name): writes the exact marker via (A) raw `write(1)`, (B)
  stdio `printf`+`fflush`, (C) `ioperm`+`outb` direct to COM1 (bytes reach
  the emulated UART through the VMM IOIO intercept even at CPL3), then
  `nanosleep` loop. Rebuild: `gcc -static -O2 -o init init.c` + newc-cpio
  pack of a single `init` entry mode 0100755.
- `kernel/payloads/linux-lane04deep/` — lane04 deep-init initramfs: emits
  the contract marker first (UserspaceReached still lands if a later step
  wedges), then `mkdir`+`mount` procfs/sysfs/devtmpfs, reads
  `/proc/{version,uptime,cmdline}`, `getdents64` listing of `/dev`,
  open+write `/dev/console`, `fork`+`execve("/helper")`+`waitpid` (the
  helper is a second static binary proving a fresh ring-3 address space
  and exit status), the terminal marker `lane04 deep-init sequence
  complete`, `tcdrain`+settle, then `reboot(RB_POWER_OFF)`. Rebuild:
  `gcc -static -O2 -o init init.c; gcc -static -O2 -o helper helper.c`
  then newc-cpio pack of `{init,helper,proc/,sys/,dev/}` (dirs as
  mountpoints — devtmpfs needs `/dev` to exist before it can mount).
  Every step prints via raw `write(1)` with the errno on failure, so the
  wire shows exactly which syscalls the guest kernel services.

## Markers

- `Linux version` — guest kernel banner on emulated COM1.
- `Run /init as init process` — InitReached.
- `VeridianOS Linux guest init reached` — UserspaceReached (the contract
  marker; must come over the emulated UART).
- `lane04 deep-init sequence complete` — payload-done marker (deep-init
  payload only); reported as `payload_done=true` in the stopped/smoke
  summary, stops the run after a 2048-exit drain.
- Post-init forensics: `[SVM][LINUX] init cr3 pinned`,
  `post-init CPL3 exit`, `post-init UART in/out`,
  `stdout forensic` dump of `_IO_2_1_stdout_` + stdio buffer bytes.

## Results

### Deepest milestone: payload-done (deep-init `run9`) — guest ran a
### multi-syscall init sequence, exec'd a second program, powered off

The stock `/init` does nothing past its banner: `puts(banner) x3` then
`while(1) sleep(10)` — no service loop, no mounts, no shell, no further
syscalls. To exercise the post-init window the lane04 deep-init payload
walks a syscall ladder instead. `run9` reached **payload-done**: every
step's wire line below is a distinct guest syscall the VMM/16550 model
carried end-to-end — `mount(2)`, `getdents64`, `open`/`write` on a
devtmpfs node, `fork`+`execve`+`waitpid` (a *second* static binary ran
at ring 3 as pid 356 and returned its own exit status 42), and
`reboot(RB_POWER_OFF)`, which the guest kernel serviced all the way to
`device_shutdown` → `machine_halt` (`reboot: System halted` — this VM
has no ACPI PM; `[PIC] mask=0xff` is the shutdown masking all IRQs).

Runs on the merged tree (integration/native-alpha, incl. lane05
guest-control channel):

| run | payload | result | evidence |
|-----|---------|--------|----------|
| run5 | lane04diag, pre-THRI | UserspaceReached via **path C** (`ioperm`+`outb`) only | `wsl2-kvm-linux-guest-userspace-run5-diag-gcp.serial.txt` |
| run6 | lane04diag, THRI fix | UserspaceReached via **tty write()** (paths A+B) **and** path C | `wsl2-kvm-linux-guest-userspace-run6-thri.serial.txt` |
| run7 | **stock** payload, THRI fix | UserspaceReached via `puts()` → tty | `wsl2-kvm-linux-guest-userspace-run7-stock-thri.serial.txt` |
| run8 | **deep-init** payload | payload sequence ran to `reboot`; post-`/dev/console` tty bytes lost at serial shutdown (xmit ring discarded before IRQ drain — faithful 16550 async-tx behaviour) | `wsl2-kvm-linux-guest-deepinit-run8.serial.txt` |
| run9 | **deep-init** payload + `tcdrain` settle | **payload-done**: full sequence on the wire incl. `exec'd ok pid=356`, `status=42`, done marker, `reboot: System halted` | `wsl2-kvm-linux-guest-deepinit-run9.serial.txt` |

run9 verbatim (deep-init `/init`, post-UserspaceReached):

```
[SVM][UART] lane04 deep-init: marker emitted, starting sequence
[SVM][UART] lane04 deep-init: mount /proc failed errno=19 (No such device)
[SVM][UART] lane04 deep-init: sysfs mounted
[SVM][UART] lane04 deep-init: devtmpfs mounted
[SVM][UART] lane04 deep-init: /proc/version failed errno=2 (No such file or directory)
[SVM][UART] lane04 deep-init: /dev entries: mem null port zero full random urandom
            kmsg tty console tty0 ... tty63 ptmx ttyS0 ttyS1 ttyS2 ttyS3 rtc0
            cpu_dma_latency (87 entries)
[SVM][UART] lane04 deep-init: /dev/console write ok
[SVM][UART] lane04 deep-init: fork+exec /helper starting
[SVM][UART] lane04 helper: exec'd ok argc=1 argv0=helper pid=356
[SVM][UART] lane04 helper: stderr path ok
[SVM][UART] lane04 deep-init: /helper exited status=42
[SVM][UART] lane04 deep-init sequence complete
[SVM][LINUX] payload sequence marker reached via UART
[SVM][UART] lane04 deep-init: requesting poweroff
[SVM][UART] [   54.439295] reboot: System halted
[SVM][LINUX] stopped: result=UserspaceReached exits=45659 cpuid=712 io=44881 msr=44
             npf=0 hlt=22 unknown=0 cpl3=33 payload_done=true uart_bytes=14109
             uart_lines=216 failure=0x0 last_exit=0x78
[HYP-LINUX] smoke complete: result=UserspaceReached ... payload_done=true ...
```

Notes on run9:

- `mount /proc` fails ENODEV — this Alpine netboot kernel has no procfs
  registered (`ENODEV` = unknown fstype); sysfs and devtmpfs mount fine,
  and the subsequent `/proc/*` ENOENTs are consistent. Procfs coverage on
  this bzImage is not available — the `/dev` getdents64 listing over a
  live devtmpfs is the equivalent filesystem-depth evidence.
- The nanosleep settle windows show the PIT IRQ0 injection path working
  post-init: `[IRQ] inject irq=0 vector=0x30` + `[HLT] wake by timer irq`
  pairs fire while the payload sleeps (guest `nanosleep` =
  hlt-until-timer). 22 HLT exits total.
- After the smoke completes, VeridianOS continues booting its own
  userland; `KVM internal error. Suberror: 3` at the tail is the known
  nested-virt L1 emulation limit when VeridianOS itself enters ring-3 —
  post-milestone and unrelated to the guest run.

run7 verbatim (stock `/init`, kernel tty write path):

```
[SVM][UART] ========================================
[SVM][UART] VeridianOS Linux guest init reached
[SVM][LINUX] userspace marker reached via UART
[SVM][UART] ========================================
...
[SVM][LINUX] stopped: result=UserspaceReached exits=40987 cpuid=680 io=40234 msr=36 npf=0 hlt=37 unknown=0 cpl3=32 uart_bytes=12896 uart_lines=200 failure=0x0 last_exit=0x7b
[HYP-LINUX] smoke complete: result=UserspaceReached ... userspace=true ...
```

### Root cause of the post-InitReached stall (fixed)

The guest reached `Run /init as init process` and *executed* ring-3 code
(post-init CPL3 exits at user RIPs = glibc CPU feature probing), but no
`/init` output ever reached the UART:

- `uart_bytes` frozen at the kernel-log count — zero post-init THR writes.
- Post-init UART IOIO trace shows only `out 0x3f9` (IER arm) + `in`
  0x3fd/0x3f8/0x3fa (ISR draining channel RX); **never `out 0x3f8`**.
- Cause: the emulated 16550 modelled `printk`'s polling console path
  (LSR.THRE always set) but **never reported `IIR.THRI` and never injected
  IRQ4 for TX-empty**. `write(1,…)` → `uart_write` → xmit ring →
  `serial8250_start_tx` arms `IER.THRI`, reads `IIR`, sees `NO_INTERRUPT`
  (we returned `iir|0x01`), so the synchronous `serial8250_tx_chars` kick
  was skipped and the level-triggered TX interrupt never arrived — guest
  tty TX enqueued but never transmitted. `write()` still returned
  (enqueue is async), so `/init` ran to completion and slept — guest
  alive, wire silent.
- Fix (this lane): model THRI level semantics — `IIR` reports
  `UART_IIR_THRI` (0x02) whenever `IER.THRI` is armed (THR is always
  empty in the instant-transmit model), and `maybe_inject_com1_irq`
  delivers IRQ4 for *any* pending UART source (GCP RX **or** THRI).
  File: `kernel/src/arch/x86_64/svm.rs` — consts ~L196, `thri_pending`/
  `irq_pending`/`read_iir` ~L1960, `irq_asserted` latch field ~L1803,
  injector ~L3100, run-loop call ~L3128.
- VMX parity (this lane): the Intel-side model had the identical gap —
  `read_iir` returned `iir|NO_INTERRUPT` unconditionally and no TX IRQ
  path existed. Fixed symmetric to SVM: `VirtualUart16550` now delegates
  to the shared `uart16550` module (`iir_readback`, `thri_pending`,
  `irq_pending`), carries its own `irq_asserted` latch, and
  `maybe_inject_com1_irq_vmx()` delivers IRQ4 at every Resume boundary
  via `VM_ENTRY_INTR_INFO` (vector = `pic1_base+4`, tracked with the
  same ICW2-vs-OCW1 heuristic as SVM). Delivery is gated on guest
  `RFLAGS.IF`, `GUEST_INTERRUPTIBILITY` (STI/MOV-SS shadows) and the
  PIC1 IRQ4 mask; the field is written 0 whenever nothing is injected —
  unlike the VMCB's EVENTINJ the VMCS field persists, so a stale valid
  bit must never ride a later entry. A PIC1_CMD OCW2 EOI write releases
  the latch (same as SVM). Not runtime-tested here (AMD host); the pure
  state logic is host-test covered (`lane04_uart16550_tests`, 9 tests).
- Cross-lane: this also unblocks lane05 — a guest-side GCP agent writes
  its HELLO answer through the same tty TX path (`write()` to `/dev/ttyS0`
  or `/dev/console`), which was silently stalled for exactly the same
  reason. With THRI+IRQ4, `VGCP…` echo traffic is visible on the wire
  (run6/run7 logs) — COM1 is now genuinely bidirectional.

### Note on the post-init exit budgets

Post-init exits are dominated by guest-idle traffic: PM-timer port reads
(ACPI PM base) + HLT wakes on injected PIT IRQ0 + context-switch WRMSRs
(FS/GS base). Three bounds now apply: `LINUX_POST_INIT_GRACE_EXITS`
(16_000) after `Run /init` if UserspaceReached never lands;
`LINUX_POST_USERSPACE_GRACE_EXITS` (40_000, was 512) after the contract
marker so the deep-init sequence has room to run; and
`LINUX_PAYLOAD_DRAIN_EXITS` (2_048) after the payload-done marker, which
covers the poweroff printk + halt without riding the whole grace.

## THRI / IRQ4 edge-case audit (lane04)

The interrupt state is computed from register state at every access
(level-triggered, never latched); `irq_asserted` in each backend is only
an *injection-edge* latch. Audited cases:

- **THR-empty while guest RX unread**: modelled as two independent
  sources. `irq_pending = RDAI || THRI` stays asserted while either
  holds; IIR reports RDAI (0x04) before THRI (0x02) so a single-source-
  per-IIR ISR can't starve the receiver. Host tests:
  `thr_empty_while_rx_pending_stays_asserted`, `iir_priority_rdai_before_thri`.
- **FIFO reset during TX**: `FCR.RX_RESET` clears the GCP RX queue (SVM
  only) and the latch is *recomputed* (`irq_asserted = irq_pending()`)
  rather than unconditionally cleared — a still-armed THRI doesn't earn
  a spurious second injection edge. svm.rs ~L2063.
- **Latch deassert/reassert**: cleared when no source is pending
  (`!irq_pending` arm) so the next pending edge re-injects; suppressed
  while the level stays asserted (no IRQ storm); additionally released
  on PIC1 OCW2 EOI (both backends) so a guest ISR that EOI's without
  fully draining (partial RBR read, THRI still armed) gets re-
  interrupted — mirrors a real level-triggered 8259A re-raising IRR once
  the in-service bit clears.
- **Simultaneous RX+THRI at IIR read**: priority order is encoded once
  in `uart16550::pending_iir` — RDAI wins, THRI remains pending and is
  reported on the next read after RX drains; no source is consumed by
  the IIR read itself.
- **VMX stale interrupt-info**: `VM_ENTRY_INTR_INFO` is written on every
  Resume boundary — inject value or 0 — so a valid bit is never left
  behind for an unrelated entry (the field persists in the VMCS, unlike
  the per-VMRUN VMCB EVENTINJ write).
- **Delivery gating**: SVM injects at VMRUN when guest IF set and PIC1
  IRQ4 unmasked; VMX additionally checks `GUEST_INTERRUPTIBILITY`
  bits[1:0] (STI/MOV-SS blocking) since a VM-entry injection while
  blocked can fail the entry.
- **run8** demonstrated a *faithful* loss case rather than a model bug:
  tty `write()` is async (xmit ring drained by IRQ4); bytes queued after
  the last THRI drain were discarded when `device_shutdown` masked the
  PIC and tore down the port (`[PIC] mask=0xff` → `reboot: System
  halted`). Payload-side fix: `tcdrain`+settle before `reboot()` (run9).

## Persistent guest session (`~.` park / `guest` resume / `guest kill`)

`SYS_GUEST_RUN(op)` (abi **77**, feature `guest-control`) — ops
`ATTACH=0` / `KILL=1` / `FRESH=2`; kills return `GUEST_KILL_*` codes,
runs return the packed report (reason bits[2:0], bit4 detached,
bit5 resumed, bit6 parked, tx/rx counters, session id byte 56..63).

**Audit verdict (pre-WIP semantics).** `guest` always booted a *fresh*
guest and `~.` *tore the vCPU down* — detach was a full teardown, not a
park. The persistence work makes `~.` park a live `SvmGuestSession`
(guest RAM + NPT/IOPM/MSRPM + VMCB page + ASID/TLB obligations; no host
CPU held, guest does not execute while detached) and `guest` resume it.
`guest new`/`FRESH` retires any park through the §9.5 teardown before
booting; `guest kill` runs the merged ASID-flush doorbell/INVEPT
teardown, is idempotent (`NoParked`), and quarantines (never frees) on
flush failure. VMX honestly reports `parked=false resumed=false` —
every attach is a fresh boot there (park boundary documented at
`vmx.rs` `launch_linux_guest_console`).

**Evidence driver:** `tools/lane04-guest-persist-session.py` — 15-phase
COM1 phase machine; needles use the *kernel* `[GCONS]` prints (direct
UART writes) rather than the shell's c2p report lines, because queued
shell output races the COM1 gate arm.

**Live WSL2 KVM run — all 15 phases passed (~35s):**
`kernel/logs/lane04/guest-persist-20261023-213314.serial.txt`
(+ `.com2-transcript.txt`, `.qemu-int.log`).

Verbatim beats:

```
[GCONS] kill done: outcome=Some(NoParked)            # guest kill, nothing parked
[GCONS] enter — COM1 claimed for guest console     # fresh boot -> ~ #
[GCONS] exit session=1 reason=0 resumed=false parked=true com2(tx=252 rx=30) dmap=true
[GCONS] enter — COM1 claimed for guest console     # reattach (resumed path)
~ # echo RESUMED-[$V]
RESUMED-[lane04persist]                            # shell-local state survived the park
[GCONS] exit session=1 reason=0 resumed=true parked=true com2(tx=368 rx=68)
[GCONS] session #1 torn down: asid=2 flush mask=0x1 — guest RAM/NPT/VMCB freed
[GCONS] kill done: outcome=Some(TornDown)
[GCONS] enter — COM1 claimed for guest console     # fresh boot after kill
~ # echo fresh[$V]
fresh[]                                            # V empty — new shell, state reset
[GCONS] session #2 torn down: asid=2 flush mask=0x1 — guest RAM/NPT/VMCB freed
[GCONS] kill done: outcome=Some(TornDown)
[GCONS] kill done: outcome=Some(NoParked)          # idempotent kill
HOST_BACK                                          # host shell restored
```

**Stack/session-size fixes (root causes found during the lane).**
- `SvmGuestSession` is ~49 KiB; moving it by value (take → new_fresh →
  prep → run → teardown) overflowed the private launch stack into the
  low-BSS page holding `DIRECT_MAP_READY`, flipping it false and making
  `phys_to_ptr` dereference raw phys addrs (#PF at pop_free). The
  parked session now lives in a static and every path mutates it
  *in place* (`&mut SvmGuestSession`; teardown drops in place —
  quarantine forgets, never frees). Launch stack 4 MiB + 256 KiB fill-
  pattern guard + high-water report (`stack_hw` in `[GCONS] exit`).
  Observed high-water ≈ 998 KiB fresh boot, ≈ 267 KiB resume.
- Kill with nothing parked originally ran teardown on the caller's
  256 KiB stack → live double fault. Kill now rides the same launch
  stack (`LAUNCH_JOB_KILL`); `kill done: outcome=Some(NoParked)
  stack_hw=465B` is the healthy empty-kill.

**Console/UX bugs found by the driver.**
- The `[guest] attaching` banner used to vanish on reattach: init wrote
  it into the c2p shmem queue, which the console server only drains on
  its next wake — while `SYS_GUEST_RUN` arms the COM1 gate in µs, and a
  post-arm drain drops queued bytes to klog. Banner now goes through
  `SYS_PRINT` (synchronous COM1) at `init/src/main.rs`
  `shell_guest_console`.
- The r15 wait-deadline unit is *scheduler ticks*, not µs — a "25_000"
  settle sleep cost ~25 s of real time. `console_srv_poll_us`/`shell_
  poll_us` = 5_000 ticks ⇒ console flush latency is up to ~5 s, not
  5 ms — report lines can legitimately lag; kernel `[GCONS]` lines are
  the authoritative ordering.

**Host tests:** `cd /tmp && cargo test --release lane04
--manifest-path kernel/tests/r01a-host/Cargo.toml` (run from outside
the worktree so the parent `.cargo/config.toml`'s build-std does not
leak in — running inside the tree yields a duplicate-`core` E0152;
`RUST_MIN_STACK=8388608` if the default test-thread stack overflows on
`e2e_msr_coverage_is_backend_dependent`). **103 passed / 0 failed**
(lane04_guest_console 25, intercept-bitmap, pit-accum, uart16550,
vmx-com2, kernel-stack, recv-stale-repair).

**Known limitations.**
- WSL2 nested-KVM L1 emulation intermittently refuses ring-3 re-entry
  or stalls the boot smoke itself (QEMU `internal error, suberror 3`
  and ~1-in-3 boot flakes) — environmental, not a lane defect; rerun.
- A COM1 byte typed while a *parked* session exists is still delivered
  to the host queue — a queued `guest` line executes as a real reattach
  the moment the shell pops it (this is honest behavior, but a script
  that blindly resends can queue a phantom attach — the driver now
  waits on kernel markers).
- A detached-park retains ~96 MiB guest RAM + tables + one VMCB + ASID
  obligations indefinitely by design; `guest kill` / `guest new` are
  the bounded retirement paths; quarantined sessions leak by fail-
  closed policy.
- Diagnostics retained intentionally: `<L*>`/`<R*>` launch/VMRUN
  beacons, `<l:*>`/`<s:*>` heartbeats (all `hypervisor-linux-smoke`
  gated), `[GCONS][WARN]` flag-page diff + stack high-water, PMM diag
  prints (runtime flag `PMM_POP_DIAG`, off by default).
