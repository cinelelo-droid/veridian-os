# LANE 6 — Windows-host boot: one command, the round-1 stage ceiling (superseded by RESOLUTION.md)

Scope: get the integrated VeridianOS image from UEFI to the native userland on
**this Windows host**, with serial capture, and either fix the highest-impact
platform defect or pin the boot stage where it stops.

State legend used below: IMPLEMENTED / BUILT / BOOTED / OBSERVED-AT-RUNTIME.

> **Round-2 correction (see `RESOLUTION.md`).** The S14/S15 ceiling reported
> below was reproduced four times on the *round-1 binary* but it is not a
> harness- or feature-set-level boundary: an identically featured build reached
> the prompt (`run7-fixed.log`, S16 + `help`/`ls`/`cat hello.txt`) once the
> scheduler-clock re-arm defect F-L6-CLOCK was fixed, and the round-1 markers
> that were missing (`[VFS] serving`, `[SPAWN] registered as pm`,
> `[SHELL] prompt up`) are emitted in that build with `uart-claim-mirror` still
> off. `RESOLUTION.md` carries the feature/image matrix, the `[SCLK]`
> instrumentation and the kick-gating correction.



---

## 1. Verified current state (what works now, and what does not)

| Claim | State | Evidence |
|---|---|---|
| Image builds from `manifest/userland.toml` on Windows | BUILT | `[BUILD] esp staged: init.elf initramfs.tar kernel.bin`, `BUILD_STATUS=0` (`build.log`) |
| OVMF split pflash pair from the QEMU share boots | BOOTED | `[BOOT] VeridianOS Bootloader v0.1.0` on COM1 (`run1.log` S0) |
| Kernel reaches userland and spawns the service domains | BOOTED | S1–S14 in `run1.log.stages.txt`; `[CONSOLE] serving door=97`, `[SHELL] console hello ack ver=1` |
| Shell prompt `veridian> ` on the wire | REACHED in round 2 (`run9-clean.log`, S16) — not on the round-1 binary | 0 occurrences in round-1 runs; `run9-clean.log` has 4 prompts + `help`/`ls`/`cat` |
| Deterministic ceiling across repeated boots | OBSERVED-AT-RUNTIME | identical stage set + identical last markers in 4 runs (run1/run2/run3/run4-wrapper) |
| Root cause of the stall | DIAGNOSED (not fixed) | §6 |

**Stage ceiling: S14 — `[CONSOLE] uart ioport enabled` / `[CONSOLE] serving door=97`.**
(S15, the console's irq4, fires only when the launcher's one-byte LF probe lands
before the stall; it is not a boot-progress step and the QEMU-6.2 reference log
does not print it either.)
The shell domain is alive and writes its banner through the console door
(`\r\nveridian shell (u4) - type help\r\n`), then stops before its first prompt.

---

## 2. The command sequence that works here (cmd → result)

Every path handed to QEMU must be a **Windows** path: `qemu-system-x86_64.exe` is
a native binary and cannot open an MSYS path. First observed failure, verbatim:

```
$ qemu-system-x86_64.exe ... -serial file:/tmp/l6/testA.log
C:\Program Files\qemu\qemu-system-x86_64.exe: -serial file:/tmp/l6/testA.log: open /tmp/l6/testA.log failed
C:\Program Files\qemu\qemu-system-x86_64.exe: -serial file:/tmp/l6/testA.log: could not connect serial device to character backend 'file:/tmp/l6/testA.log'
```

### Build (once)

```
$ bash tools/build-image-win.sh
[BUILD] mode=release features=r02b-i1-logical-topology,pci-program,iommu-program-confirm init_features=blk-conf-profile assistant=1
[BUILD] bootloader (x86_64-unknown-uefi)
[BUILD] kernel (x86_64-unknown-none)
[BUILD] init (x86_64-unknown-none)
[BUILD] member 'registry' <- package registry (kind=service)
... every manifest member ...
[BUILD] D1 disk: target/win-image/disks/u7_d1.img (with model.gguf)
[BUILD] OVMF code <- /c/Program Files/qemu/share/edk2-x86_64-code.fd (3653632 bytes)
[BUILD] OVMF vars <- /c/Program Files/qemu/share/edk2-i386-vars.fd (540672 bytes)
[BUILD] esp staged: init.elf initramfs.tar kernel.bin
[BUILD] image manifest: target/win-image/image.txt
BUILD_STATUS=0        # 2 min, under the .lck-build mutex
```

### Boot (one run)

```
$ python3 tools/qemu-boot-win.py --image-root target/win-image \
      --log kernel/logs/lane06/run1.log --timeout 300
...stage table...
RUN1_EXIT=3            # 3 = ceiling not reached; the run itself is healthy
```

### The one command (build + boot)

```
$ bash tools/run-userland-win.sh --log kernel/logs/lane06/run4-wrapper.log --skip-build --timeout 90
[BUILD] --skip-build: reusing target/win-image/esp
[BUILD] OVMF code <- /c/Program Files/qemu/share/edk2-x86_64-code.fd (3653632 bytes)
[BUILD] OVMF vars <- /c/Program Files/qemu/share/edk2-i386-vars.fd (540672 bytes)
[BUILD] esp staged: init.elf initramfs.tar kernel.bin
== VeridianOS Windows boot: run 1/1 -> kernel/logs/lane06/run4-wrapper.log ==
ceiling_reached=False (veridian> )
stage_ceiling=S15
[RUN 1] exit=3 log=...run4-wrapper.log stages=...run4-wrapper.log.stages.txt
```

`tools/run-userland-win.sh` = build (`tools/build-image-win.sh`) + boot
(`tools/qemu-boot-win.py`) + stage report, and takes `.lck-qemu` for the boot.
The PowerShell entry point `tools/run-qemu.ps1` is now a thin wrapper over it.

---

## 3. Firmware and image files actually used

| Role | File | Bytes | sha256 |
|---|---|---|---|
| code pflash | `C:/Program Files/qemu/share/edk2-x86_64-code.fd` → `target/win-image/ovmf/OVMF_CODE.fd` | 3653632 (0x37C000) | `33090cc07675baa5190d9f1e84bf5176b33bcbfa9bacac522961150cdb6dbb2a` |
| vars pflash | `C:/Program Files/qemu/share/edk2-i386-vars.fd` → `target/win-image/ovmf/OVMF_VARS.fd` | 540672 (0x84000) | `5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e` |
| bootloader | `target/win-image/esp/EFI/BOOT/BOOTX64.EFI` | 48128 | `017e5e0827969d7a65c105b4d4270041dad895999cc07a568d6d857136876fcc` |
| kernel | `target/win-image/esp/EFI/veridian/kernel.bin` | 9573096 | `daab0fdf965a377aa0bf78364605870b8020835f57596b3295f7bbdd4bc8a9a5` |
| init | `target/win-image/esp/EFI/veridian/init.elf` | 237144 | `aa0c7ee109e5160368cb7b969a1fad96f76b960263168ae366b2800fbb43684b` |
| initramfs (21 members) | `target/win-image/esp/EFI/veridian/initramfs.tar` | 2088960 | `3c0cfd13837b9ef8c49f9532febab7655d210344f72f62835e90c597cd28f567` |
| D1 virtio-blk disk | `target/win-image/disks/u7_d1.img` | 8388608 | `15981bfc365e89d48af263745301faa9dc1a2efbfe36760c078dfd052e9910c7` |

Why this pair is the right one: `share/firmware/60-edk2-x86_64.json` declares
`edk2-x86_64-code.fd` + `edk2-i386-vars.fd` for `pc-q35-*`, and their sizes sum
to exactly 0x400000 (4 MiB) — one consistent flash window, code mapped at the
top so the reset vector lands at 0xFFFFFFF0, vars immediately below.
QEMU 10.2 accepts it as `-drive if=pflash` twice (no size complaint).

QEMU command (from `run1.cmd.txt`, ports vary per run):

```
"C:\Program Files\qemu\qemu-system-x86_64.exe" -accel tcg -cpu max -machine q35 -m 256M -smp 1
  -chardev socket,id=com1,host=127.0.0.1,port=62943,server=on,wait=on -serial chardev:com1
  -qmp tcp:127.0.0.1:62944,server=on,wait=off -monitor none -no-reboot -no-shutdown -display none
  -device intel-iommu,dma-translation=on,intremap=on
  -drive if=pflash,format=raw,readonly=on,file=...\ovmf\OVMF_CODE.fd
  -drive if=pflash,format=raw,file=...\ovmf\OVMF_VARS.runtime.fd
  -drive format=raw,file=fat:rw:...\esp
  -drive file=...\disks\u7_d1.img,if=none,id=testdrv,format=raw,cache=writethrough
  -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on
```

---

## 4. Ordered boot stages actually observed

From `run1.log.stages.txt` (same table for every run; `stage_order_monotonic=True`):

| Stage | Marker on COM1 | run1 | run2 | run3 |
|---|---|---|---|---|
| S0 | `[BOOT] VeridianOS Bootloader` | YES | YES | YES |
| S1 | `[KERN] VeridianOS boot` | YES | YES | YES |
| S2 | `[ACPI] probe complete` | YES | YES | YES |
| S3 | `[R02BI1] topology frozen` | YES | YES | YES |
| S4 | `[PCI] device bdf=` | YES | YES | YES |
| S5 | `[PHASE2] platform manifest frozen` | YES | YES | YES |
| S6 | `[IOMMU] program complete` | YES | YES | YES |
| S7 | `[PHASE3] iommu roundtrip PASS` | YES | YES | YES |
| S8 | `[PHASE4] broker provisioned virtio-blk` | YES | YES | YES |
| S9 | `[init] Initramfs loaded successfully at ring 3!` | YES | YES | YES |
| S10 | `[REG] reply-failure tolerated` (the registry probe's typed reply-timeout verdict) | no | no | no |
| S11 | `[D1] VFS mount ok` | YES | YES | YES |
| S12 | `[VFS] serving` | no | no | no |
| S13 | `[ASSIST] serving door=` | no | no | no |
| S14 | `[CONSOLE] uart ioport enabled` | YES | YES | YES |
| S15 | `[CONSOLE] irq4 fired` | no | no | YES (x2) |
| S16 | `veridian> ` | no | no | no |

**Stated ceiling: S14/S15.** The substantive ceiling is the console claim
(`[CONSOLE] uart ioport enabled`, `[CONSOLE] serving door=97`). S15 is the
launcher's one-byte LF probe landing on COM1 (irq4 only fires on a received
byte); it appears in run3 and raced the claim in run1/run2 — it is not a boot
progress step, and the reference QEMU-6.2 log does not print it either. No run
ever reaches **S16 (`veridian> `)**: the stage ceiling of this image on this
host is the userland console claim, one step before the prompt.

Last serial bytes of every run, in order:

```
[SHELL] console hello ack ver=1
\r\nveridian shell (u4) - type help\r\n
[D3] vfs server: mount ok
```

---

## 5. Determinism (3 runs, same image)

| Run | Log | Wall clock | Bytes | Ceiling | Stalled |
|---|---|---|---|---|---|
| 1 | `run1.log` | 300.0 s | 150256 | S14 | yes (no byte after ~60 s) |
| 2 | `run2.log` | 30.9 s | 150740 | S14 | yes (25 s window) |
| 3 | `run3.log` | 31.0 s | 150534 | S15 | yes (25 s window) |
| 4 | `run4-wrapper.log` (one-command wrapper, `--skip-build`) | see `.stages.txt` | | S15 | yes |

All four runs: same ceiling, same three last serial lines, `stage_order_monotonic=True`.

Identical stage sequence, identical final marker set, identical last three
lines, same ceiling — a deterministic stall, not a race or a timeout artifact.
An extra probe with `-cpu qemu64` (instead of `-cpu max`) reproduced S14 in
25.7 s (`probe-cpu-qemu64.log`), so the CPU model is not the trigger.

---

## 6. Boot-stage diagnosis of the stall (S14 → S16)

Evidence chain, each step from a captured artifact:

1. **The userland is up.** `[CONSOLE] serving door=97`, `[SHELL] console hello ack ver=1`,
   and the shell's own banner reaches COM1 through the console door (so the
   console write path and the domain's UART capability work).
2. **vfs_server dies inside `on_mounted()`.** `vfs_server/src/main.rs` prints
   `[D3] vfs server: mount ok`, then calls `on_mounted()`, then prints
   `[VFS] serving`. Runs print the first line and never the third — the mount
   succeeded, the post-mount announcement did not.
3. **The shell stops in its pre-prompt rc leg.** `shell/src/main.rs`:
   `con_write(banner)` → `u26_rc_boot(con)` (sources `tmp:rc`, i.e. binds the
   tmpfs namespace) → `con_write(PROMPT)`. The banner appears; the prompt does
   not; the `[SHELL] tmpfs epoch bound` line the QEMU-6.2 evidence log shows at
   this point is absent.
4. **Both are blocked in IPC, and the designed recovery never runs.** The
   kernel's IPC reply-wait arms a deadline (`[SCHED] IPC_TIMEOUT_ARMED idx=8
   deadline=529001`, `idx=9 deadline=672001`) and its lapse prints
   `[SCHED] IPC_TIMEOUT_FIRED` (scheduler.rs:2715) and purges the waiter.
   `IPC_TIMEOUT_ARMED` is present; `IPC_TIMEOUT_FIRED` never appears — not once
   in 300 s. The Linux/QEMU-6.2 reference log for the same image
   (`kernel/logs/e2e-vfs-storage/track-u7-userland-tcg.log`) shows
   `[SCHED] IPC_TIMEOUT_FIRED idx=20` + `[reg-doomed] call timed out in
   reply-wait` in the same window. Without that lapse, one unanswered reply is
   fatal instead of typed.
5. **The guest CPU is running, not halted.** QMP snapshots 2 s apart
   (`run2.log.qmp.txt`), VM status `running`, CPL=0, IF=1:
   `RIP=ffffffff80094000` = `mm::tlb::current_logical_cpu_id+0x10` (the xAPIC-ID
   read behind the TLB/CPU-index path), then
   `RIP=ffffffff800a4d61` = `sched::scheduler::execute_switch+0x2e1`.
   No triple fault, no exception loop: a scheduler/IPC livelock.
6. **Timer interrupts keep arriving.** With `-d int` (`probe-int.log`,
   `target/l6-test/qemu-int.log`): 462 deliveries of vector `0x20` (the
   scheduler tick, arch/x86_64/timer.rs vector 32), the last one taken at
   **CPL=3** — i.e. ticks are still being delivered into the stalled run.
   So the tick IRQ is not the missing piece.
7. **The stalling instruction sits in the two dead functions.** The `-d int`
   trace's last delivery is taken at CPL=3,
   `IP=0x405f69` (`probe-int-summary.txt`). All userland ELFs link at 0x400000,
   so the address is only resolvable per-ELF: in `vfs_server.elf` it is
   `mount_and_serve+0x109` (the function that prints `[D3] vfs server: mount
   ok` and then `[VFS] serving`), and in `shell.elf` it is
   `u26_run_file+0x566` (the rc-file runner behind `u26_rc_boot`). Those are
   exactly the two sites that stop printing — independent corroboration of the
   stall site from the CPU side.

Leading mechanism, stated as the kernel-side hypothesis this evidence supports:
`timer_tick_inner` charges elapsed time to `q.local_ticks` (the clock every ABI
deadline is compared against) from `tsc_ticks_to_us(now - prev)` **only on the
path that acquires `CORE_QUEUES[cpu]`** (scheduler.rs:2630-2660). If that
`try_lock` fails for the whole run — the "local_ticks=0" wedge class the code
comments at scheduler.rs:2696 already name — IRQs keep firing while
`local_ticks` stops advancing, so armed deadlines become unreachable and every
reply-wait blocks forever. That is exactly the observed shape (IRQs yes,
lapses no), and it is a kernel/scheduler defect, not a QEMU or firmware wiring
defect.

---

## 7. Defects found and fixed in this lane (validated)

1. **No Windows boot path existed.** `tools/run-userland-tcg.sh` is POSIX-only
   (mkfifo COM1, `/usr/share/OVMF`), and passing MSYS paths to native QEMU
   fails outright (verbatim error in §2). Fixed by
   `tools/build-image-win.sh` + `tools/qemu-boot-win.py` +
   `tools/run-userland-win.sh`: manifest-driven staging, `cygpath -w` for every
   QEMU path, COM1 as a TCP chardev drained byte-exact, QMP for a clean quit
   and CPU snapshots. Validated: firmware → userland, 150 KB of serial per run.
2. **`tools/run-qemu.ps1` could never boot this host.** It paired QEMU's
   `edk2-x86_64-code.fd` (0x37C000) with a zero-filled **256 KiB** VARS file
   (a pflash pair must be one consistent window), built a retired roster
   (`llm_agent`/`vision_agent`/`registry` + dummy safetensors), never staged
   `init.elf`/`initramfs.tar`/the virtio-blk disk, and used `-cpu qemu64,+nx
   -smp 4` with no iommu. Rewired as a thin wrapper over the validated path.
3. **`tools/create-disk.ps1` built a different image than the manifest.**
   Same retired roster, and its "64 MiB disk" was never formatted. Rewired to
   delegate to `tools/build-image-win.sh`, so the PowerShell entry points and
   `run-userland-tcg.sh` now stage the SAME ESP.

---

## 8. Blockers and next task

* **Blocker (kernel lane):** the IPC reply-deadline lapse never fires under this
  boot (§6 item 4-6), so the first unanswered door reply wedges the boot at
  S14. Exact error text is absent by construction — the symptom is the missing
  `[SCHED] IPC_TIMEOUT_FIRED` line plus `IPC_TIMEOUT_ARMED` present. Recommended
  next step for the kernel lane: instrument `timer_tick` (scheduler.rs:2620-
  2680) to print `cpu`, `try_lock` outcome and `q.local_ticks` for the first N
  ticks after the last userland spawn; if `try_lock` fails, find the holder of
  `CORE_QUEUES[cpu]` (the code's own `rollback_expired_migrations` note names
  the class).
* **Lane 6 next task:** once the lapse fires, re-run
  `bash tools/run-userland-win.sh --log kernel/logs/lane06/run5.log` and extend
  the stage table past S16 with the scripted command legs (`--commands
  "help;ls;cat hello.txt"`), which this launcher already supports.
* **Not claimed:** KVM/WHPX, SMP > 1, hardware, performance. TCG, `-smp 1`,
  256 MiB, `-cpu max` — the pinned fixture.

---

## 9. Artifacts in this directory

| File | What it is |
|---|---|
| `build.log` | full build transcript (`BUILD_STATUS=0`) |
| `run1.log`, `run2.log`, `run3.log` | raw COM1 byte streams (verbatim, CRLF, ESC sequences included) |
| `runN.log.stages.txt` | ordered stage table + ceiling + last serial lines |
| `runN.cmd.txt` | exact QEMU command, firmware files + hashes, image hashes, timings |
| `run2.log.qmp.txt` | QMP `info registers` / `info status` snapshots at the stall |
| `lane06-run*.console.txt` | launcher stdout/stderr per run |
| `lane06-probe-cpu.txt`, `lane06-probe-int.txt` | launcher output for the `-cpu qemu64` and `-d int` probes |
| `probe-cpu-qemu64.log` (+ `.stages.txt`) | probe run with `-cpu qemu64` — same ceiling S14 |
| `probe-int.log` (+ `.stages.txt`, `.qmp.txt`) | probe run with QEMU `-d int` tracing |
| `probe-int-summary.txt` | vector histogram + last interrupt context (the 634 KB raw trace stays in `target/l6-test/qemu-int.log`) |
| `build.log` | build transcript, salient lines (full log: `target/lane06-build.log`) |
| `RESOLUTION.md` | round 2: feature/image matrix, `[SCLK]` instrumentation, F-L6-CLOCK |
| `run5-probe.log`, `run6-clock.log` (+ `.cmd.txt`, `.qmp.txt`, `.stages.txt`) | instrumented pre-fix boots (clock freeze) |
| `run7-fixed.log` / `run8-raw.log` (+ sidecars) | the two fix-v1 builds: S16 with commands / S14 |
| `run9-clean.log` (+ sidecars) | clean build (no probe), F-L6-CLOCK v2 |
