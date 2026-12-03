# Lane L3 — process lifecycle, IPC & native applications (alpha/l3-proc)

Base: `3ccab05b9` (alpha/integration). Worktree: `n3-proc`.
Scope: spawn / execute / exit / kill / reap, observable in the native
userland — the `pm` spawn door, its proc table and band pool, the
shell's `run` / `ps` / `kill` clients, and the SYS_CALL transport the
`run <name> <args>` leg rides.

## 1. What was verified, and how

### 1.1 Host battery (executed)

`kernel/tests/l3-lifecycle-host` mounts the production sources by
`#[path]` and drives them:

```
shared/src/slot_layout.rs
shared/src/syscall_abi.rs
shared/src/spawn_contract.rs
pm/src/proc_table.rs
```

```
$ cd /tmp && cargo test --offline \
    --manifest-path <wt>/kernel/tests/l3-lifecycle-host/Cargo.toml -- --test-threads=1
running 9 tests
test l3_ipc_call_wrappers::tests::every_sys_call_wrapper_declares_rdi_rsi_clobbers ... ok
test l3_ipc_call_wrappers::tests::ipc_copyout_call_ep_is_the_declared_shape ... ok
test l3_lifecycle::tests::l3_record_refuses_an_empty_name ... ok
test l3_lifecycle::tests::l3_record_strips_and_packs_the_name_field ... ok
test l3_lifecycle::tests::l3_spawn_exit_reap_and_kill_reap ... ok
test spawn_contract::tests::entry_field_roundtrip ... ok
test spawn_contract::tests::name_field_geometry ... ok
test spawn_contract::tests::reply_roundtrip ... ok
test spawn_contract::tests::request_band_is_closed_and_ordered ... ok
test result: ok. 9 passed; 0 failed
```

`l3_spawn_exit_reap_and_kill_reap` is the acceptance battery: on the real
`static mut PROC_TABLE` it asserts

* `record("bye", band, true)` → pid, row `LIVE`, `spawned`, name `bye`,
  row word 1 = `LIVE` (the `ps`/`status` wire field);
* `mark_exited(band, EXITED<<32 | 7)` → state `EXITED`, code 7, wire word
  `EXITED | 7<<32` (`run bye 7`'s readback), reap-once on a second mark;
* band reuse: the dead row stays `EXITED` history, the new life is
  `LIVE`, `mark_killed(... KILLED<<32 | TCB_DELETE)` flips only the live
  row;
* the `FAULTED` class;
* F-PMINT-2: a seed row (`spawned = false`) whose anchor collides with a
  band base never takes the mark (the KILL/reap authority boundary).

Log: `kernel/logs/lane3/l3-host-tests.log`.

### 1.2 Runtime session (executed, QEMU/TCG)

`scratch/lane3-boot.sh` builds the manifest image (bootloader, kernel,
init, 20 members), stages the ESP + D1 disk exactly like
`tools/check-boot-smoke.sh`, and `scratch/lane3-drive.py` drives the
session over QEMU's **socket** serial. The repo gate uses `-chardev
pipe`, whose Windows backend opens `\\.\pipe\<path>` named pipes — not
the MSYS FIFO path it passes — so that gate cannot run on this host.

```
kernel/logs/lane3/l3-session-20261203.serial.log
35168  processes (pm door LIST):
35190  spawn bands used=0/4 stage=29-slots region=3760..3888
35203  spawned hello pid=8 state=live
35207  wait pid=8 running
35229  [BYE] exit code=0spawned bye pid=9 state=live
35232  [SPAWN] reaped band 1
35233  wait pid=9 exited code=0
35255  spawned bye pid=10 state=live
35260  [SPAWN] reaped band 1
35261  wait pid=10 exited code=7
35288  spawned filereader pid=11 state=live
35306  wait pid=11 running
35317    pid 8 live hello
35321  spawn bands used=2/4 stage=29-slots region=3760..3888
35341  [SPAWN] killed band 0
35342  killed pid=8
35360    pid 8 kill hello
35364  spawn bands used=1/4 stage=29-slots region=3760..3888
[drive] session=PASS  (boot, ls, ps, run-hello, run-bye-exit0,
                       run-bye7-argv, run-filereader, ps-live-row,
                       kill, ps-killed-row)
```

Read as the acceptance chain:

* **spawn → exit → reap**: `bye` is spawned (pid 9), exits code 0, the
  next sweep prints `[SPAWN] reaped band 1`, and the wait readback is
  `wait pid=9 exited code=0`; the same band is reused by pid 10
  (`bye 7` → `wait pid=10 exited code=7`).
* **kill → reap**: `kill 8` → `[SPAWN] killed band 0` → `killed pid=8`,
  the row reads `  pid 8 kill hello`, and the band accounting moves
  `used=2/4` → `used=1/4` (the band went back to the pool, i.e. reaped).
* **parked program**: `filereader` holds its band with `wait pid=11
  running` — the honest bound-exhausted verdict, not a fabricated exit.

## 2. Defect found and fixed

`ipc_copyout/src/main.rs::call_ep` still declared `in("rdi")` /
`in("rsi")` on `SYS_CALL`. `SYS_CALL` delivery may overwrite both, so an
input-only declaration lets LLVM cache a stale caller value across the
syscall — the exact class aeb16f170 opened and 6498afb8b / 3ccab05b9
closed over "the active manifest inventory". `ipc_copyout` is an
early-phase evidence component, not a `manifest/userland.toml` member,
so a manifest-scoped sweep could not name it.

Fix: `inout("rdi") ep => _` / `inout("rsi") word0 => _`, the same shape
as every other CALL wrapper. No wire, ABI, rights or behaviour change.

Regression pins:

* `kernel/tests/l3-lifecycle-host/src/l3_ipc_call_wrappers.rs`
  `every_sys_call_wrapper_declares_rdi_rsi_clobbers` — sweeps **every**
  `asm!` block that issues `SYS_CALL` across the production trees (a
  floor of 10 wrappers so a scanner regression cannot go green);
* the same file's `ipc_copyout_call_ep_is_the_declared_shape`;
* `kernel/tests/r01a-host/src/r40_3.rs::row33_ipc_call_ipc_copyout_clobbers`
  (the suite's own carrier-by-carrier family).

Armed-pin evidence (`kernel/logs/lane3/l3-pin-red-green.log`): with the
pre-fix shape the sweep fails naming the carrier —

```
"ipc_copyout\\src\\main.rs: in(\"rdi\")"
"ipc_copyout\\src\\main.rs: in(\"rsi\")"
=== RED rc=101 ===
=== GREEN run (committed fix) ===
test result: ok. 2 passed; 0 failed
```

## 3. F-E2E-SVC-4 is healed at this baseline (evidence, not a fix)

`docs/tracku/E2E_USERLAND_SERVICES.md` and `docs/tracku/AUDIT_FINDINGS.md`
still carry **F-E2E-SVC-4 OPEN**: "multi-push SPAWN_OP_ARG frames arrive
at pm's spawn door as phantom deliveries … `run bye 7` gate cannot
pass". The recorded client-side cause was a reply-clobbered register
("the old input-only allowed the returned RSI to be reused as the
operation of the following ARG"), and aeb16f170 fixed exactly that in
`libveridian::syscalls::ipc_call` — the wrapper `spawn_runv` pushes
every ARG through.

Runtime evidence at this baseline: `run bye 7` (argc=2, one ARG push)
spawns and reports `wait pid=10 exited code=7` (serial log line 35261).
The finding's acceptance gate passes.

The finding rows themselves are left untouched: they are another lane's
records and this host cannot run the r01a-host suite that would prove
the surrounding pins stay green (see §4). Recommended for the
integrator: flip `F-E2E-SVC-4` to `MERGED (aeb16f170 + lane3-proc)`
citing `kernel/logs/lane3/l3-session-20261203.serial.log:35261`.

## 4. Environment blockers (honest limits)

1. **`kernel/tests/r01a-host` does not compile on Windows/MSVC.** Ten
   modules import `std::os::unix::fs::PermissionsExt`; `cargo test`
   dies before any pin runs:

   ```
   error[E0433]: failed to resolve: could not find `unix` in `os`
   error[E0599]: no method named `mode` found for struct `Permissions`
   error: could not compile `r01a-host-invariants` (lib test)
   ```

   Log: `kernel/logs/lane3/lane3-r01a-host-windows-blocker.log`. This is
   why the lifecycle battery lives in its own crate; **every r01a-host
   pin (including the one added to `r40_3.rs`) remains unexecuted here**
   and must be run on a Linux host.
2. **`tools/check-boot-smoke.sh` cannot drive this host** (pipe chardev
   vs MSYS FIFOs, §1.2). The lane's own harness is used instead; its
   session is a superset of the smoke's shell-probe phase (it adds
   `run hello`, `run filereader`, `ps`, `kill`, `ps`).
3. `ipc_timeout` / `ipc_copyout` have **no host test targets**: both are
   `#![no_std] #![no_main]` binaries, so `cargo test -p <them>` builds a
   std harness against a freestanding crate and dies with
   `duplicate lang item in crate core: sized` (first observed before the
   /tmp invocation rule was applied). Their evidence surface is the boot
   component run, not a host suite.

## 5. Authority check

No capability, right, slot-layout or wire change was made. The two
edits are (a) an asm clobber declaration in an evidence component and
(b) new test/evidence files. The new battery explicitly re-asserts the
authority boundaries the door relies on: the seed-row provenance gate
(F-PMINT-2 — a boot row's init-root anchor can never take a band mark)
and the `spawned` provenance flag on every door-recorded row.
