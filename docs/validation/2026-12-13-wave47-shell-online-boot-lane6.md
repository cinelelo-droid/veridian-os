# Wave 47 Lane 6 — shell online in TCG boot (task5)

Date: 2026-12-13. Branch: `orch47/lane6`. Base: `ea64e7859`.
Profile: **release**, QEMU TCG (no `/dev/kvm` on this host), smp=1.
Claim: **BOOTED with shell/console/keyboard/VFS tasks spawned and the
simulated `help`/`mem` commands rendered on the framebuffer.**
Not INTERACTIVELY VALIDATED: QEMU `sendkey l s ret` produced no
visible change (identical screendumps), so the PS/2 input path to the
shell is not yet demonstrated end-to-end.

## What blocked the shell

Diagnosis chain (release boots out14–out24), each blocker fixed:

1. `sender_loop` ran ioport/fastpath/iomem/AI-daemon/demand-paging/
   VM-pager validations before keyboard/console/shell; on TCG the AI
   telemetry flood and init-image copies starved everything behind
   them, and any validation failure parked `sender_loop` in
   `yield_now` forever with no shell. Fix: interactive path first
   (ioport → keyboard → shmem → console/shell → VFS), remaining
   validations after, AI daemon last (its policy loop competed with
   the fault-IPC validations).
2. Demand paging refused mid-copy: init image is 609 pages (release)
   and the old frame slot bases (3100/3700) collide with LLM worker
   slots and exceed the 4096-slot root. Fix: child CNode (slot 64,
   radix 11) + staging slot 65, frames moved into the child CNode
   (slot 0 left empty: nested CPtr walk ambiguity), copied frames
   reused by the VM-pager validation instead of a second whole-image
   copy exhausting the 4 MiB frame untyped.
3. Shell I-fetch #PF at `memset` (0x43d2e0) after half the banner:
   runtime helpers live in `.echo_srv.text`, not copied into the
   console/shell vspaces. Fix: map the helper page into both.
4. Success tail of `validate_console_and_shell` deleted the console
   server and cleared the keyboard bridge globals, leaving the
   retained shell without input/rendering. Fix: retain console +
   shell + KB bridge on success; failure paths still clean up fully.
5. `boot_vfs_server` stack-overflowed init (16 KiB stack, then still
   >256 KiB of temporaries): `Box::new(Table::new())` materialises
   each VFS table as a stack temporary. Fix: `new_boxed()`
   heap-construction in place for the large tables (namespace,
   driver registry, open files, delegation, delivery, process
   security) and in-place arrays for mount registry / FS pool;
   init stacks raised to 256 KiB with tops spaced 1 MiB apart.
6. After `sender online`, the AI daemon migrated a thread to Core 1
   on an smp=1 boot and the kernel panicked in the IPI path
   ("scheduler IPI target must resolve in the frozen topology").
   Fix: `migrate_thread_core_identity` and
   `request_current_thread_migration` refuse offline target CPUs
   (`ONLINE_TLB_CPUS` check) instead of panicking.

## Evidence boot (out25)

Command:
`tools/run-r02bi3ar2-kvm.sh --run-root boot47-out25 --smp 1 --timeout 300 --release`
Exit 124 (300 s timeout, system still running; not a pass by itself).
Log: `boot47-out25/logs/r02bi3ar2-smp1.log`, 4059 lines,
sha256 `6d27c10fa839d2bc25b4cea82c04933852a2bdf95784c3a5fe4f5a74fca6d69d`.
No `KERNEL PANIC` in the log.

Anchored markers (line numbers):
- 313 `[init] Keyboard driver thread spawned successfully!`
- 315 `[KEYBOARD] User-space keyboard driver thread online!`
- 320 `[shmem-srv] online`
- 329 `[console-srv] TTY online`
- 330 `[shell] online`
- 340 `veridian> … [init] Help command verified!`
- 345 `[init] VFS server constructed and retained`
- 348/350 `[init] VFS server task spawned` (caps granted slots 12/13)
- 380 `[init] ✓ Demand Paging validation successful!`
- 396 `[init] ✓ VM Pager Exception IPC validation successful!`
- 402 `[init-tx] sender online`
- 408+ `[SYSCALL] SYS_TCB_MIGRATE error: migration target CPU is offline`
  (AI daemon migration refused, no panic; daemon keeps flooding
  telemetry for the rest of the window)

Note line 343–344: init's own console/shell validation still reports
UNVERIFIED for the `mem` telemetry leg because the output went to
console-srv — the screendump below shows it rendered on the
framebuffer, but the in-guest check does not observe it. Claim stays
scoped accordingly.

## Screendump (out26)

Same ESP as out25, QEMU monitor attached. Serial log 583 lines,
sha256 `dd79f0887386a5203beb13e1ad74788d4977be78a7ec55064ec8da6c5ad48ddf`.
`shell-before.ppm` (1280×800, sha256
`63a627598d8ffbae4996390c3a643b7b782b9e824af2b09fa789c4f65a2fa298`)
shows the shell help listing, `System Telemetry Statistics`
(Context Switches 540, System Calls 27574, Page Faults 0, CPU
Ticks 120) from the simulated `mem`, and a fresh `veridian>` prompt.
After `sendkey l`, `sendkey s`, `sendkey ret` the screendump was
byte-identical: PS/2 input is **not** reaching the shell yet.

## Intermittent fault-delivery loop (residual)

Boots out18 (ioport #GP), out22 (demand #PF), out23/out24 (VM-pager
#PF) intermittently flooded serial with the same fault RIP: the
faulted thread re-ran without the handler rendezvous completing.
Out21 and out25 (AI daemon moved after the fault validations)
completed all validations. Root cause not isolated; treat as a
known intermittent in fault IPC delivery/scheduling, not fixed by
this change. Shell/VFS markers were reached in every one of those
boots before the flood.

## Host tests

- `tools/check-cspace-slots.sh`: PASS.
- r01a filtered: `lane8_wave34` 5/5, `shell_filecmds` 62/62,
  wave46 retype-cnode census + wave5 VFS-continue pins flipped for
  the new call site / validation order and passing.
- r01a full on this lane: 2341 passed / 10 failed / 19 ignored
  before the two pin flips above (so 2343/8 expected after).
  The remaining 8 failures reproduce at base `ea64e7859`
  (verified by stashing this change: wave27/wave29/wave31 census
  pins fail identically) — pre-existing census flips owed at
  integration, not introduced here.
- `crates/veridian-vfs-core` host tests: 1430 passed / 0 failed
  (lane base; Lane 2's 1439 arrives at integration).
