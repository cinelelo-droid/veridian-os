# LANE-06 MILESTONE — integration-tip boot proof (scripted shell)

---

## CURRENT-TIP VERDICT TABLE (regression cadence, 2026-10-15 ~18:15–19:35 UTC+1)

**Runner:** lane06 worktree (`lane/06-boot-platform`), merged to each tested tip
before gating — tested tree ≡ `integration/native-alpha` tip content exactly.
Host: Windows QEMU 10.2 TCG, own PIDs only, `.lck-{build,qemu}` spin honored
(scripted runs never reclaim; ~1.5 ks cumulative contention waits this session).

| # | Row (all `-ScriptedShell`) | Tested SHA | Verdict | Detail |
|---|---|---|---|---|
| A | `-Profile default` (in `_integration`, its own script) | `118ed27` | **FAIL exit 1** | 13/13 markers OK; shell starved at `ps` — see flake note below |
| B | `-Profile default` | `d61d8eb` | **PASS exit 0** | 13/13 + all 11 scripted responses (`run hello`×2, `run ..`, `run nosuch` incl.) |
| C | `-Profile default` | `32eb770` | **PASS exit 0** | 13/13 + 11/11 (lane07 merge incl.) |
| G | `-Profile default` | `a5c4597` | **PASS exit 0** | 13/13 + 11/11 — milestone GREEN through lane10 sched merge |
| D | `-Profile storage` | `d3aca88`, `32eb770` | **FAIL exit 3** ×3 | deterministic kernel #PF RIP=0 at vision_agent spawn (pre-fix) |
| H | `-Profile storage` | `a5c4597` | **FAIL exit 3** | crash HEALED at vision spawn; now dies at `run hello` exec-spawn (8/12 shell steps OK first) |
| E | `-Profile linux-guest-96m` | `32eb770` | **FAIL exit 3** | fails closed, no hang — but see updated mechanism below |
| I | `-Profile linux-guest-96m` | `a5c4597` | **FAIL exit 3** | still deterministic — same site, fault moved to `RIP=0x200` |
| F | storage raw run, pure `-serial file:` (no input possible) | `32eb770` | crash reproduces | input-independence proof for D |

**Milestone verdict:** default profile is GREEN at tip `a5c4597`
(13/13 markers + 12/12 scripted steps incl. the lane11 `run` family),
and green at `d61d8eb`/`32eb770` earlier in the session.
Serial logs: `kernel/logs/milestone/native-alpha-13of13-{d61d8eb,32eb770,a5c4597}.*`
(run A's FAIL log kept as `kernel/logs/lane06/native-alpha-118ed27-psstarve-fail.*`).

### Finding 1 — spawn-path null-RIP kernel crashes in feature builds (partially healed)

**Pre-`a5c4597` (d3aca88/32eb770):** every non-default feature build tested
panicked at the same point — creation of managed user thread `idx=8`
(vision_agent), right after `[INIT] agent llm_agent spawned`:

```
[SCHED] Created managed user thread "tcb-child" idx=8, stack_top=0xffffffff80952000
[#PF DEBUG] addr=0x0 RIP=0x0 CS=0x8 err=0x10 RSP=0xffffffff80911f80
║ Address: 0x0000000000000000   RIP: 0x0000000000000000   ║
║ Error:   not-present read supervisor [I-FETCH]         ║
[FATAL] unhandled page fault origin=kernel — halting CPU
```

- Byte-identical across 3 runs (RSP `0xffffffff80911f80`, CR3 `0x2a93000`),
  twice scripted + once with pure `-serial file:` where no guest input is
  possible → **not input-triggered**; ScriptedShell is exonerated.
- Ring-0 instruction fetch at address 0 = null fn-ptr call or a thread
  dispatched with a zeroed entry frame; faulting stack region (…911f80) sits
  just under `tcb-child idx=6`'s stack_top `0x80912000`. Adjacent to lane13's
  TCB generation-stamp fix (88e4cf3, present in tested builds) — recurrence
  domain, not proven cause.
- Absent on the default build (agents spawn to idx≥20, vision banner prints).
- Evidence: `kernel/logs/lane06/storage-scripted-32eb770.serial.log`,
  `storage-noinput-32eb770.serial.log`, `linux-guest-96m-tcg-32eb770.serial.log`.
- **Owner hint:** kernel/sched spawn path under feature builds — likely
  lane10/lane13/lane08 RCA.

### Finding 2 — scripted-shell flake class: registry-storm starvation (run A)

On `118ed27` (code-identical to the PASS at `402cb2a`), the gate reached all
13 markers but the `ps` response (`Active system threads:` + new prompt) never
landed inside the remaining ~95 s bound → BOOT_TIMEOUT exit 1. Serial log shows
**1468+ `[registry] Returning error status! Words: UNKNOWN`** vs 67 in the
passing run: vision_agent's `OP_LOOKUP llm_agent` retry loop
(`vision_agent/src/main.rs:36-61`, `yield_now()` between tries) floods the
console/serial path while llm_agent is still in its microtensor validation.
Shell *input* was echoed (`ps` at log line 533) but the response never printed —
output starvation under the storm, not a guest hang (`[AI-DAEMON] Telemetry`
lines kept flowing). Same code passed 25 min earlier → timing-dependent flake,
pre-existing, not a merge regression. Mitigation idea for whoever owns
vision_agent: bounded retry/backoff or REGISTER-then-notify instead of poll.

### linux-guest-96m row — updated TCG contract (stale doc note)

The row recipe's comment *"under Windows TCG it fails closed at the SVM
marker"* is **stale as of QEMU 10.2**: TCG `-cpu max` now advertises
`vendor=AuthenticAMD` + SVM (`np=true nrips=false decode_assist=false
asid_count=16`), so `[HYP] selected backend=SVM` (marker 5/15) **matches**.
The honest closed failure moved one marker deeper: with no embedded payload,
`[SVM][LINUX] payload missing … VMRUN Linux is not attempted` →
`smoke complete: result=PayloadMissing` → marker 6
(`[HYP-LINUX] prepared guest RAM: 96 MiB`) unreachable → then the Finding-1
spawn crash fires at ~10 s → `[FATAL]` reject → exit 3. Net: still fails closed
promptly with no hang — contract holds, mechanism is now
`PayloadMissing` + shared spawn crash, not SVM-capability refusal.

### storage row vs ScriptedShell — lane17 notes

- Profile mechanics fully tolerate `-ScriptedShell`: `-ScriptedShell` forwards
  to the child, 16 storage markers resolve and all matched (~4.4 s), the socket
  serial transport + command dispatch work; scratch D1 image auto-created
  (sha256 `5863086a…`, real VRD1FS via `tools/build_d1_disk.py`).
- **The row cannot currently reach the shell**: Finding-1's crash fires during
  vision_agent spawn, before `[init] Interactive shell is live`. Until that is
  fixed, `storage + ScriptedShell` will always end FATAL at ~4.5 s.
- Deeper storage proof markers exist in lane02's local table (observed in a
  live run 19:09): `virtio_blk_driver.elf`/`vfs_server.elf` spawn,
  `[VFS] alive`, `[VFS] blk provider endpoint ok`, `[D3] provider hello ok`,
  `[D3] vfs server: mount ok`, `[VFS] registered as vfs`,
  `[D3] client read/write via server: PASS`. The integration `storage` profile
  stops at `llm_agent.elf` spawn. Blocker for those: default
  `create-disk.ps1` does **not** pack `vfs_server.elf`/`virtio_blk_driver.elf`
  into initramfs (default boot prints
  `[init] File 'vfs_server.elf' not found in initramfs`) — lane17 would need
  staging for those ELFs before the deep markers are reachable.

### Session bookkeeping

- Lock protocol honored: mkdir + `holder.txt` first; scripted spins only.
  Observed foreign holders: lane04 (manual + script), lane10, lane02.
  Two of my runs exited 2 (LOCK_TIMEOUT) under rush-hour contention — retried.
- Cleanup hazard acknowledged: one manual `Stop-Process` sweep by
  StartTime<3 min killed two QEMU PIDs (4192 mine, 19284 possibly a foreign
  lock-free run) — foreign kills were not intended; use PID-exact tracking.
- `kernel/logs/lane06/row.stdout.txt` (58 lines) is a stray CI transcript
  committed by merge `19989c5` — left in place; lane17 may want it removed.

---

## Historical: milestone proof at `a5ab656` (scripted shell)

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

Verbatim (run B log, `milestone-a5ab656-agentskip-scripted.serial.log`):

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
scripted commands + zero rejects — `milestone-lane06fix-13marker-scripted.serial.log`.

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
| `milestone-a5ab656-13marker-VERBATIM.serial.log` | Run A — verbatim `-Profile default -ScriptedShell` on tip; FAIL 11/13, agent skips |
| `milestone-a5ab656-agentskip-scripted.serial.log` | Run B — PASS 15/15 + all command outputs on tip (honest skip chain) |
| `milestone-a5ab656-agentskip-scripted.commands.txt` | Injected commands + timestamps |
| `milestone-lane06fix-13marker-scripted.serial.log` | Run C — PASS 13/13 incl. agent banners on lane06 tree (+verified fix) |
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
