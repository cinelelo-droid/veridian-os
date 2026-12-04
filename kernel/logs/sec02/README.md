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

---

## 2026-12-04 — SEC-02 runtime classification: GATE-IS-THE-MECHANISM (TCG)

Source under verification: `alpha/integration` @ **33988f921** (descendant of
Lane 7's head `7bee95432` via `bece0533d`). Booting the shared `i-alpha`
worktree turned out to be unsound — it moved mid-run and, worse, the harness
built the wrong tree twice — so the boot runs from an **immutable snapshot**:

```
git -C ../i-alpha archive 33988f921 | tar -x -C scratch/l8/tree-pinned
```

`i-alpha` was only read: nothing committed there, nothing copied into it.

### Three harness defects found while attempting this boot (all mine, none the tip's)

1. **Cross-tree build.** `tools/ci-boot-smoke.ps1` scopes `Push-Location
   $ProjectRoot` to the git stamp only (lines 1124-1135); `Invoke-Build` runs
   cargo in the *PowerShell process CWD* while staging reads
   `$ProjectRoot/target`. Launching the gate from my worktree therefore built
   **my pre-fix tree** and staged from `i-alpha/target`. The 10:12 run that
   printed `[init] ERROR: unowned declared-window retype minted a cap!` was
   that cross-tree image: its staged kernel contained **0** copies of
   `refusal-gate F-L7-SEC02-1`. Fix: run the gate with CWD = the tree under
   test, and verify the booted kernel for the token afterwards (guard below).
2. **Moving target.** `i-alpha` advanced `e639737f9 -> 33988f921` during my
   build. Fix: `git archive` snapshot, pinned.
3. **Ancestor config merge.** The snapshot lives under my worktree, so cargo
   merged both `.cargo/config.toml` files:
   `rustflags = [<kernel flags>, <kernel flags>]` and
   `build-std = ["core","alloc","compiler_builtins","core","alloc","compiler_builtins"]`
   — two copies of `core`/`compiler_builtins`, which linked as
   `.rodata range [0x200000,0x21CE8F]` / `.data range [0x200000,0xA3C2E7]`
   (`rust-lld: error: section .rodata load address range overlaps with .data`).
   Fix: move the worktree's `.cargo` aside for the run (restored by trap).

### Evidence — `serial-l8-sec02-gate.txt` (2514 lines)

| line | text |
| --- | --- |
| 1399 | `[CAP] SEC-02: declared reserved page 0x9f000 is not an eligible Reserved/MMIO region -- re-anchoring the carve to the eligible page` |
| 1400 | `[CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000` |
| 1401 | `[CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000` |
| 2169 | `[SYSCALL] SYS_RETYPE: Usable RAM cannot be retyped to IoMem` → 2170 `✓ Usable RAM to IoMem rejected correctly` |
| 2171 | `[SYSCALL] SYS_RETYPE: Non-RAM/Reserved memory can only be retyped to IoMem` → 2172 `✓ MMIO to Frame rejected correctly` |
| 2173 | `[SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over a declared device window refused` |
| 2174 | `[init] ✓ declared-device retype refused without ownership` |
| 2175 | `[init] Phase 7 Part 4 successful!` |

Prompt count: **5** `veridian>` occurrences. No `invalid capability pointer`
for the declared-window leg, no `ERROR: ... minted a cap`.

### Verdict

**GATE-IS-THE-MECHANISM (closed)** — all three criteria on one boot:
(1) armed at carve time with a window, (2) the `SYS_RETYPE` line *immediately
preceding* the ✓ carries the versioned `F-L7-SEC02-1` signature, (3) the slot-20
carve exists, so the functional cost is gone and the refusal cannot be a
missing-window artifact. The two neighbouring legs still refuse, so the fix did
not merely shift the failure. Booted-kernel guard: `kernel gate token count: 2`.

**Positive control:** the boot's gauntlet exercises only the refusal leg; the
claimed-window mint is covered at host level by
`kernel/tests/r01a-host/src/r_sec_regress1.rs::declared_window_iomem_retype_gates_on_ownership_with_positive_control`
(claim via `device_claim` -> same retype mints `CapType::IoMem`, 3 passed /
0 failed). This boot shows the ownership plumbing live
(`[loader] claim delivered gen=1 base=64 mmio=2 dma@69 handle@70`, line 1870;
`[loader] platform claim minted ioport=1016..1024 irq=4`, line 1903) but does
not itself mint over the reserved-page window.

**Harness verdict vs the property:** the gate exits BOOT-FAIL, but only on
`forbidden line at 2036` = `[REG] reply-failure tolerated: FAIL` — the known
registry red analysed above, counted as forbidden by Lane 9's marker set.
`P1 3/3, P2 3/3, P3 2/2, P4 13/13` are all OK; the single `[FAIL]` row is
`P0 forbidden-line scan`. Do not read that as an SEC-02 failure.

**Scope:** TCG observation (`qemu-system-x86_64` under TCG with OVMF), not KVM,
not hardware. Image hash of the booted set:
`combined 6c0f928d63fa8a0e66ac201f5fd0c0a4f8b6cc5a41bf2d5a67024c5755011356`,
`kernel.bin cbb593f508970332610241905e0d869e2735d4c98339756ef973e46eadc85bda`.

---

## 2026-12-04 — framebuffer record vs console payload, on `5da9e1638` (TCG)

One guarded boot of `alpha/integration` `5da9e1638` (two chore/ci commits below
the then-HEAD `a54c6df4f`; kernel-identical), pinned as
`git archive 5da9e1638` -> `scratch/l8/tree-5da9` (pruned `kernel/logs` only).
Features `r02b-i1-logical-topology,pci-program,iommu-program-confirm,uart-claim-mirror`,
init `blk-conf-profile`, 256M, TCG. The gate's new `-RequireKernelToken` fired
before boot: `kernel token 'refusal-gate F-L7-SEC02-1': 2 occurrence(s)`.

### 1. Framebuffer carve vs the Display record

| what | value | where |
| --- | --- | --- |
| bootloader fb | 1280x800 @ `0x80000000` | log 9 |
| carve | `[CAP] Created Framebuffer Untyped at slot 21 for phys 0x80000000 (size_bits=21)` | log 1393 |
| Display record | base = `hints.framebuffer.phys`, len = `0x1000` | `kernel/src/platform/wiring.rs:266-274` |

Base **matches** (`0x80000000`); the carved object is 2 MiB (size_bits 21) while
the record is 4 KiB. So the record does not "narrow" the carve base here.

### 2. Console payload and slot 21 — the retype stage is never reached

The console never issues a retype of slot 21. The handoff fails one step
earlier, in the capability copy (`bootcheck/src/gauntlet.rs:3886`,
`cnode_copy(21, CPTR_CON_CSPACE_ROOT, 21)`):

```
2235 [SYSCALL] SYS_CNODE_COPY: invalid source capability pointer
2236 [init] console copy framebuffer untyped failed
```

That is **not** a record-leg refusal and **not** a retype: it is an empty (or
otherwise invalid) source slot in bootcheck's own cnode at slot 21. The
adjacent console retypes in the same block (notification, phase-6 frame) do not
fail. Pre-existing, not caused by `derive_framebuffer_window`: the identical
line appears in `serial-l8-sec02-gate.txt:2246` (33988f921) and in the older
`serial-l8-sec02.txt:2247`.

Consequence: the framebuffer cap never reaches the console domain.

### 3. Does the console serve, does the display work?

Console over UART works and serves the shell: `[CONSOLE] provider ready` 1935,
`console registered` 1956, `hello ack ver=1` 1972, `U3WIRE` 1994, `rx drained
n=3` 2313; 5 `veridian>` prompts; gate P1 3/3, P2 3/3, P3 2/2, P4 13/13.
**Display does not work**: no framebuffer draw/map marker exists anywhere in
8344 lines, because the fb cap never arrives (item 2).

### 4. SEC-02 reproduces after these merges

```
1390 [CAP] SEC-02: declared reserved page 0x9f000 is not an eligible Reserved/MMIO region -- re-anchoring the carve to the eligible page
1391 [CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000
1392 [CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000
2162 [init] ✓ Usable RAM to IoMem rejected correctly          (2161 SYS_RETYPE)
2164 [init] ✓ MMIO to Frame rejected correctly                (2163 SYS_RETYPE)
2165 [SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over a declared device window refused
2166 [init] ✓ declared-device retype refused without ownership
2167 [init] Phase 7 Part 4 successful!
```

Closure holds on 5da9e1638.

### Known-red movement (not silenced)

Registry is **PASS** on this boot (`2026 [REG] reply-failure tolerated: PASS`),
so the gate's red moved: `forbidden line at 2311` =
`[D3] FAIL reason=svc-gen2-reinit`, immediately after `[D3] svc re-claim gen=2`
and `[D3] svc probe: gen-2 handle live`. Recorded as a known-red candidate for
Lane 9; nothing was exempted or edited to make this boot pass.
