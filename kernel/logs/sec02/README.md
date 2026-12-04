# SEC-02 runtime verification — declared-window IoMem retype ownership gate

**Subject:** `alpha/integration` @ `822a169f0` — *«merge(alpha): lane 7 — SEC-02
fail-open declared-window retype (fix + pin)»* (fix commit `d4519f39e`).
**Verdict: MINT PREVENTED, MECHANISM UNCONFIRMED.** TCG observation, not KVM /
not hardware. The refusal on this boot did **not** come from the ownership
gate — the retype had no source capability to gate (see §3).

---

## 1. Harness

Lane 9's Windows-native gate `tools/ci-boot-smoke.ps1` (branch `alpha/l9-ci`),
pointed at the integration tree. Serial rides a localhost TCP chardev; OVMF
comes from the QEMU share; `llvm-objcopy` from the pinned toolchain.

```
powershell -File tools/ci-boot-smoke.ps1 -Mode Boot -NoLock \
  -ProjectRoot <…>/i-alpha \
  -KernelFeatures r02b-i1-logical-topology,pci-program,iommu-program-confirm,uart-claim-mirror \
  -InitFeatures blk-conf-profile -TimeoutSec 300 -ProbeTimeoutSec 120
```

`-ProjectRoot` is the one addition this lane made to the copy (Lane 9's own
tree derives the project root from the script path; their newer revision
carries the equivalent `-RepoRoot`). **Keep that capability**: without a
retarget parameter a lane must copy the harness into the tree under test.
`uart-claim-mirror` is required for the markers below — without it every
`[init]` line is diverted into the 8 KiB UART held ring.

Captured log: `kernel/logs/sec02/serial-l8-sec02.txt` (2420 lines, 152 358 B).

## 2. The four decisive lines

| line | marker | note |
|------|--------|------|
| 2177 | `[init] ✓ Usable RAM to IoMem rejected correctly` | real check (line 2176 carries `SYS_RETYPE: Usable RAM cannot be retyped to IoMem`) |
| 2179 | `[init] ✓ MMIO to Frame rejected correctly` | **vacuous** — line 2178 is `SYS_RETYPE: invalid capability pointer` |
| 2181 | `[init] ✓ declared-device retype refused without ownership` | **vacuous** — line 2180 is the same `invalid capability pointer` |
| 2182 | `[init] Phase 7 Part 4 successful!` | follows |

`veridian> ` prompts: 5. `ERROR: unowned declared-window retype minted a cap!`:
0 occurrences (baseline `n2-vfs/…/serial-l2.log:25553`).

## 3. Why the mechanism is unconfirmed — the distinguishing lines

```
1399 [CAP] No eligible Reserved/MMIO region for slot 20 (kernel-owned/fb/reserved overlap or none mapped)
…
2178 [SYSCALL] SYS_RETYPE: invalid capability pointer        <- leg 2 (slot 20 -> Frame)
2180 [SYSCALL] SYS_RETYPE: invalid capability pointer        <- leg 3 (slot 20 -> IoMem, SEC-02)
```

Baseline for comparison (`serial-l2.log`):

```
1400 [CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000
(no [SYSCALL] SYS_RETYPE line before the leg, and the leg MINTS: 25553)
```

The fix (`d4519f39e`) makes the carve follow the declared record and carve
**nothing** when the declared base is not an eligible region
(`space.rs` "nothing is carved rather than exposing a window no record
covers (fail-closed)"). On this boot that is what happened: slot 20 is empty,
so both slot-20 legs die at CPtr resolution and the ownership predicate in
`retype_into_slot` never executes. The mint is prevented for a *different*
reason than the one the gate exists for.

**Re-run trigger:** `c51db6b4e` (`test(cap): cover the published-window leg…`)
was **not** an ancestor of `alpha/integration` at `71501f6b3` when this note
was written. When it lands, re-run this command and classify the leg by its
`[SYSCALL] SYS_RETYPE:` line:

* `IoMem retype over a declared device window requires ownership` → **gate is
  the mechanism** (SEC-02 genuinely healed);
* `invalid capability pointer` → still no carve (**mechanism remains absent
  source capability**);
* a mint (no `[SYSCALL]` refusal line, leg prints the ERROR marker) → **fix
  rejected**.

## 4. Positive control (unchanged)

`kernel/tests/r01a-host/src/r_sec_regress1.rs`:
`declared_window_iomem_retype_gates_on_ownership_with_positive_control` drives
the boot's own record shape (`ns=1, id=2, Generic(0x20)`,
`(0x800000, 0x1000)`, boot memory map): unowned → ownership-gate refusal; after
the owner claim the **same** call mints. A fix that refuses every declared
window would fail this pin. Observed `3 passed; 0 failed`.

## 5. The registry red — precise analysis (not a lost reply)

Gate phase P0 trips on line 2086, `[REG] reply-failure tolerated: FAIL`, because
the forbidden-token scan matches the literal `FAIL`.

Producer: `bootcheck/src/gauntlet.rs::validate_registry_reply_failure`
(~1400-1505). PASS requires `doomed_timed_out && (word0 == 0 || word0 == 1)`.
Observed: `probe=1 start=0 timed_out=0 spins=2000001 post=1`.

* `probe=1` — the pre-probe lookup was **served**.
* `post=1` — the post-death lookup was **served**: the registry's reply path
  kept working across the whole leg. Both are success shapes in the leg's own
  predicate.
* `spins=2000001` — the 2 000 000-yield budget was exhausted.
* `timed_out=0` — the doomed client never observed the typed timeout, and the
  log contains **no `[reg-doomed]` line at all** (the entry prints one of two
  lines on return, `gauntlet.rs:1370-1377`).
* Baseline: `25468 [reg-doomed] call timed out in reply-wait` → `25479 …
  tolerated: PASS`.

Minimal sequence (boot-level; the leg needs live priorities and a real IPC
deadline, so there is no smaller unit):

```
2035 [SCHED] IPC_TIMEOUT_ARMED idx=16 deadline=1112001 door=SYS_CALL ep=51 domain=0xcbb8000
2080-2085 [registry] Received IPC! op=OP_LOOKUP  (server serving)
2086 [REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1
2086 [REG] reply-failure tolerated: FAIL
```

(`IPC_TIMEOUT_LAPSED` / `_FIRED` counts are 0 in both this log and the
baseline, so those markers cannot be used as evidence here.)

**Finding:** the FAIL is caused solely by the *negative precondition* — the
doomed call never left reply-wait inside the spin budget — while the property
the leg exists to protect (a served lookup after the doomed client's death) is
green via `post=1`. This is a diagnostic/flakiness defect, **not** a lost
registry reply, and not a P1 on the native path. It also does not prove the
C1 tolerance branch ran (the doomed client never received a reply at all), so
the leg still owes that half.

**Independent corroboration (the same signature elsewhere):** inside the
integration tree's own recorded logs, 196 carry `reply-failure tolerated: PASS`
and 6 carry `FAIL`. Every FAIL examined shows the *identical* diagnostic —
`probe=1 start=0 timed_out=0 spins=2000001 post=1` — with no `[reg-doomed]`
line and a served post lookup:

```
kernel/logs/l5-decoder-boot.log
kernel/logs/lane01/lane01-run5-serial.log
kernel/logs/lane01/lane01-run6-serial.log
kernel/logs/lane06/run6-clock.log        [REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1
```

So the FAIL mode is not a random one-off and never implicates the reply path;
it is always "the doomed client did not observe its 50 ms deadline inside the
2 M-yield budget". Two candidate causes remain, and the wire cannot separate
them: (a) the yield budget elapses before the deadline in wall time, or (b) the
reply-wait deadline does not lapse on this path. `IPC_TIMEOUT_FIRED` and
`IPC_TIMEOUT_LAPSED` appear in **no** recorded boot — including the ones that
PASS — so neither marker can arbitrate. Closing this needs one instrumented
boot (print on the doomed CALL's return, or a contract-length budget), not a
code hunt from logs.

**Recommendation:** split the verdict — `post` served but `timed_out == 0`
should print a distinct `SKIP (budget)` class (or the wait should be
deadline-driven, not spin-count-driven) instead of FAIL; and exempt
`[REG] reply-failure tolerated:` from the gate's forbidden-token scan (it is a
self-describing diagnostic whose value is `PASS`/`FAIL`/`SKIP`).
