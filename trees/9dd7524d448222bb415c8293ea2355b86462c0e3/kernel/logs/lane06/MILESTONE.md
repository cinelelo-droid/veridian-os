# LANE-06 MILESTONE — integration-tip boot proof (scripted shell)

**Date:** 2026-10-15 (nightly toolchain 2026-09-02, Windows QEMU TCG)
**Tree under test:** `veridian-wt\_integration` (worktree on `integration/native-alpha`)
**Tree SHA:** `a5ab65609be9ed9ccfe27c8872aaea71f6bf628c`
 (= tip; includes apex wait-queue+CDT+spawn-gate+scripted-shell, lane03, lane05,
 lane09 CDT=12288, lane11 regex fix, lane12 test_sync+bootstrap, lane13
 virtio-owner, lane14 funnel+depth, lane15 bounds waves, lane16 detach-repoint)
**Host accelerator:** TCG (`-cpu qemu64,+nx -smp 4 -m 256M`), QEMU
 `C:\Program Files\qemu\qemu-system-x86_64.exe`

## QEMU invocation (verbatim, scripted-shell row)

```
qemu-system-x86_64.exe -m 256M -monitor none -no-reboot -no-shutdown \
  -chardev "socket,id=ci_serial,host=127.0.0.1,port=<dyn>,server=on,wait=on,logfile=<serial>" \
  -serial chardev:ci_serial \
  -bios target\ovmf\OVMF.fd \
  -drive format=raw,file=fat:rw:target\esp \
  -display none -cpu qemu64,+nx -smp 4
```

## Headline verdict

| Claimed run | Tree | Result |
|---|---|---|
| **A. Commanded verbatim** (`-Profile default -ScriptedShell` inside `_integration`, its own script copy) | `a5ab656` | **FAIL 11/13** — agent banners absent: spawn-gate regression |
| **B. Scripted-shell completion** (`-Markers lane06-agentskip -ScriptedShell -TargetRoot _integration`, lane06 harness) | `a5ab656` | **PASS 15/15 + 6/6 commands, zero rejects** — honest `skipped:` label |
| **C. Remediation check** (`-Markers default -ScriptedShell` on `lane06` tree = a5ab656 + one-line init fix) | lane06 @ a5ab656+fix | **PASS 13/13 incl. agent banners + 6/6 commands** — fix verified |

**Scripted label (honest):** on integration tip `a5ab656` the agents are
deterministically **skipped** (`[INIT] agent … skipped`), not spawned. The
scripted shell milestone itself is fully proven (prompt + all five commands +
zero rejects). Agent spawn is restored by a verified one-line init fix
(`init/src/loader.rs` rights `0xFFFF_FFFF` → `CapRights::ALL`), carried on
`lane/06-boot-platform`.

---

## Marker-by-marker verdict (task contract)

### 1. OVMF → bootloader → kernel selftests — **PASS**

Verbatim (run B log, `milestone-a5ab656-agentskip-scripted.serial.txt`):

```
BdsDxe: loading Boot0002 "UEFI QEMU HARDDISK QM00001 " from PciRoot(0x0)/Pci(0x1,0x1)/Ata(Primary,Master,0x0)
BdsDxe: starting Boot0002 ...
[ INFO]: bootloader\src\main.rs@064: [BOOT] VeridianOS Bootloader v0.1.0
[ INFO]: bootloader\src\main.rs@070: [BOOT] Kernel loaded: 8164288 bytes
[ INFO]: bootloader\src\main.rs@123: [BOOT] Initramfs loaded: 15667200 bytes at phys 0xac4b000
[KERN] VeridianOS boot
[KERN] BootInfo validated
[KERN] Memory management initialized
VeridianOS Phase V: Userland Transition
[KERN] Found initramfs
[LOADER] Process spawned and scheduled
[SCHED] Scheduler started
```
(plus kernel selftest lines later in boot, e.g. `[init-tx] cspace stress test
OK`, `[init-tx] unhandled fault park OK`, `[init-tx] frame cross-root share
test OK`.)

### 2. init alive → registry up — **PARTIAL**

```
[init] Initramfs loaded successfully at ring 3!
[init] Found and spawning 'registry.elf' (Naming Server)...
[SYSCALL] SYS_CNODE_MINT: rights value has unknown bits 0xffffffff
[INIT] agent registry skipped: failed to inject scratch frame
[REG] reply-failure tolerated: SKIP (registry not spawned)
```

init is alive; **registry spawn-gate FAILED** (see bisect). The standalone
`[registry-srv] online` service still starts, but init's agent-path registry
was skipped, so `registry up` never prints.

### 3. Agent-side banners — **SKIPPED (honest label; spawned = goal, blocked by regression)**

```
[init] Found and spawning 'llm_agent.elf'...
[INIT] agent llm_agent skipped: registry not spawned
[init] Found and spawning 'vision_agent.elf'...
[INIT] agent vision_agent skipped: registry not spawned
```

`[llm_agent] Heap initialized` / `[vision_agent] Booting` **absent** on tip.
On lane06's fixed tree they print (run C log lines):

```
[INIT] agent registry spawned
[INIT] registry up
[INIT] agent llm_agent spawned
[llm_agent] Booting...
[llm_agent] Heap initialized (pre-provisioned)!
[INIT] agent vision_agent spawned
[vision_agent] Booting...
[vision_agent] Heap initialized (pre-provisioned)!
```

### 4. `veridian>` prompt — **PASS**

```
[init] Interactive shell is live: veridian> prompt on console
[init]   input: PS/2 keyboard + COM1 serial (polled)
[init]   output: framebuffer console + COM1 serial mirror
```
and live prompt echo `veridian> ` before/after every injected command.

### 5. Scripted commands — **PASS, each with real output** (run B, all injected
over the serial socket; `boot-smoke.commands.txt` timestamps 8.1–8.8s)

```
veridian> help
Available commands:
  help          Show this help message
  echo <msg>    Echo the message back
  mem           Show memory and system telemetry
  ps            List active system threads
  cap           Show capability slots layout
veridian> echo hi
hi
veridian> mem
System Telemetry Statistics:
  Context Switches: 300
  System Calls:     4614
  Page Faults:      0
  CPU Ticks:        76
veridian> ps
Active system threads:
  TID  PRIO  NAME
    0   128  idle
    1   128  idle
    2   128  idle
    3   128  idle
    8   140  init-tx
    9   128  init-rx
   10     7  keyboard_driver
   11     8  console_server
   12     9  interactive_shell
veridian> cap
Shell Process Capability Slots Layout:
  Slot 0:  CSpace Root (radix 6)
  Slot 10: Shell Wait Notification
  Slot 11: Console Signal Endpoint
```

### 6. ZERO rejects — **PASS**

Greps over the full serial logs (both runs):

- `receiver.*reused` / `receiver slot` — **0 hits**
- `unhandled … fault` on any line not containing `park` — **0 hits**
  (the only unhandled fault is the intentional lane03 selftest:
  `[FAULT] unhandled ring-3 fault vector=6 … thread 9 parked (Faulted)` +
  `[init-tx] unhandled fault park OK`)
- `[FATAL]` — **0 hits**; also `KERNEL PANIC` / `DOUBLE FAULT` /
  `INVALID OPCODE` — 0 hits.

---

## Regression bisect — why the banners are missing on tip

**Mechanism (verbatim, run A log):**

```
[init] Found and spawning 'registry.elf' (Naming Server)...
[VMM] Created new VSpace: PML4 at 0x2a8a000, kernel entries copied from 0x2a0f000
[SYSCALL] SYS_CNODE_MINT: rights value has unknown bits 0xffffffff
[INIT] agent registry skipped: failed to inject scratch frame
```

- `init/src/loader.rs` (agent spawn, `CHILD_CSPACE_SCRATCH_FRAME_SLOT`) calls
  `cnode_mint(…, 0xFFFF_FFFF, 0)` — "every right" wildcard.
- Lane15's strict syscall arg decode added a rights-validity check in
  `kernel/src/syscall/mod.rs` (`SYS_CNODE_MINT`): `r10 & !(CapRights::ALL.bits()
  as u64) != 0` → reject. `CapRights::ALL = 0x1F`; `0xFFFF_FFFF` has 27 unknown
  bits set → deterministic rejection → `failed to inject scratch frame` →
  registry skipped → llm/vision skipped (`registry not spawned`).

**Introducing merge:** `af3594e` — *Merge branch 'lane/15-sec-syscall-ipc'
into integration/native-alpha* (2026-10-15 10:13:36 +0100), carrying
`8c4b0c9` *sec-15: syscall/IPC residual hardening — … strict arg decode*.

- `git show af3594e:kernel/src/syscall/mod.rs | grep -c "rights value has unknown
  bits"` → **1**; `af3594e^` (= `1daab65`, lane16 merge) → **0**.
- Runtime correlation:
  - 10:09 run on pre-`af3594e` tip → registry spawned, agents booted,
    13/13 markers (then hit only the unrelated CRCRLF harness flake).
  - 10:25 transitional run + fresh run A on `a5ab656` → identical
    `rights value has unknown bits 0xffffffff` → skip cascade. Deterministic.

**Root cause:** latent caller bug in init's loader (unmasked wildcard rights),
exposed by lane15's deliberate reject-rather-than-truncate hardening. Correct
fix is caller-side: pass `CapRights::ALL` instead of `0xFFFF_FFFF`.

**Verified remediation (run C):** `init/src/loader.rs` now passes
`libveridian::types::CapRights::ALL.0`. Booting lane06's tree (a5ab656 +
this fix) passes **all 13 markers including both agent banners** + all 6
scripted commands + zero rejects — `milestone-lane06fix-13marker-scripted.serial.txt`.

## Harness note (not a kernel regression)

`_integration\tools\ci-boot-smoke.ps1` still strips only `\r\n` when matching
scripted replies; on this host QEMU's socket-chardev `logfile=` writes every
guest newline as CRCRLF, so the multi-line `echo hi` expectation never matches
(10:09 run: `BOOT_TIMEOUT: shell step 2/5 'echo hi'`). Lane06's copy carries
the fix (commit `790aae5`, strip all `\r`). Run A used `_integration`'s own
script verbatim — it failed earlier at marker 12 (agent regression), so the
CRCRLF flake was not re-hit on tip; it remains latent on integration's script.

## Files

| File | Content |
|---|---|
| `milestone-a5ab656-13marker-VERBATIM.serial.txt` | Run A — verbatim `-Profile default -ScriptedShell` on tip; FAIL 11/13, agent skips |
| `milestone-a5ab656-agentskip-scripted.serial.txt` | Run B — PASS 15/15 + all command outputs on tip (honest skip chain) |
| `milestone-a5ab656-agentskip-scripted.commands.txt` | Injected commands + timestamps |
| `milestone-lane06fix-13marker-scripted.serial.txt` | Run C — PASS 13/13 incl. agent banners on lane06 tree (+verified fix) |
| `milestone-lane06fix-13marker-scripted.commands.txt` | Injected commands + timestamps |

## Lane bookkeeping

- Locks: `.lck-build` / `.lck-qemu` at `veridian-wt\` — mkdir + holder.txt
  protocol honored by the gate script; scripted runs never reclaim foreign
  locks; 646s+212s of documented contention waits (other lanes active).
  One stale `.lck-qemu` from a killed lane06 probing run (dead holder) was
  released manually by lane06.
- Only own QEMU PIDs killed (Stop-Process -Id / taskkill on own proc tree).
- `_integration` worktree left clean (no source edits made there; evidence
  artifacts under its `target/ci/` are CI outputs, untracked).
