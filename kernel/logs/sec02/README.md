# SEC-02 runtime verification — declared-window IoMem retype ownership gate

**Subject:** `alpha/integration` @ `822a169f0` — *«merge(alpha): lane 7 — SEC-02
fail-open declared-window retype (fix + pin)»* (fix commit `d4519f39e`).
**Verdict: FIX VERIFIED AT RUNTIME** (TCG observation, not KVM / not hardware).

## Harness

Lane 9's Windows-native gate `tools/ci-boot-smoke.ps1` (branch `alpha/l9-ci`,
`3ddfdc7e0`/`284a637ee`/`bc1af9d79`), copied into this worktree and pointed at
the integration tree with an added `-ProjectRoot` parameter (no file written
into `i-alpha`). Serial rides a localhost TCP chardev; OVMF comes from the QEMU
share; `llvm-objcopy` from the pinned toolchain.

Run (the one difference from the gate's default feature set is the evidence
flag `uart-claim-mirror`, without which bootcheck's `[init]` markers are
diverted into the 8 KiB UART held ring and the decisive line is unobservable):

```
powershell -File tools/ci-boot-smoke.ps1 -Mode Boot -NoLock \
  -ProjectRoot <…>/i-alpha \
  -KernelFeatures r02b-i1-logical-topology,pci-program,iommu-program-confirm,uart-claim-mirror \
  -InitFeatures blk-conf-profile -TimeoutSec 300 -ProbeTimeoutSec 120
```

Captured log: `kernel/logs/sec02/serial-l8-sec02.txt` (2420 lines, 152 358 bytes).

## The four decisive lines

| line | marker | status |
|------|--------|--------|
| 2177 | `[init] ✓ Usable RAM to IoMem rejected correctly` | still refuses |
| 2179 | `[init] ✓ MMIO to Frame rejected correctly` | still refuses |
| 2181 | `[init] ✓ declared-device retype refused without ownership` | **SEC-02 healed** |
| 2182 | `[init] Phase 7 Part 4 successful!` | phase completes |

`[init] ERROR: unowned declared-window retype minted a cap!` — **0 occurrences**
(baseline `n2-vfs/…/serial-l2.log:25553` had it, and never reached the
`Phase 7 Part 4 successful!` line).

`veridian> ` prompt occurrences on the same wire: **5**.

## Gate phases

```
[OK  ] P1 boot                    3/3
[OK  ] P2 service domains alive   3/3
[OK  ] P3 shell prompt            2/2
[OK  ] P4 one command executed   13/13
[FAIL] P0 forbidden-line scan     0/1  <- forbidden 'FAIL' ([REG] reply-failure tolerated: FAIL)
```

The only red is the P0 forbidden-token scan tripping on a *registry diagnostic*
at line 2086, `[REG] reply-failure tolerated: FAIL`, which contains the literal
token `FAIL`. The boot itself completed every phase. This is a gate false
positive **and** an independent observation to route: the spine expects
`[REG] reply-failure tolerated: PASS` (see `tools/check-boot-smoke.sh`
`SMOKE_PRESENCE`); on this run the registry's own tolerance probe reported
`FAIL` while `[REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1`
preceded it. Registry reply-failure tolerance is a different subsystem from
SEC-02 and must not be read as an SEC-02 regression.

## Positive control

`kernel/tests/r01a-host/src/r_sec_regress1.rs`
`::declared_window_iomem_retype_gates_on_ownership_with_positive_control`
drives the boot's own record shape (`ns=1, id=2, Generic(0x20)`,
window `(0x800000, 0x1000)`, boot memory map): the unowned retype refuses with
the ownership-gate text, then the *same* call mints after the owner claim. A
fix that refused every declared window unconditionally would fail this pin.
Observed: `3 passed; 0 failed` (see the lane report).
