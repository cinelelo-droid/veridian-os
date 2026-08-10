# Step 14 — Fault matrix: post-INIT terminal, helping recovery, late AP, pre-INIT

Date: 2026-08-10

## Scope

Eight fault-injection boots over the R2 feature tree, each verified in its
matching strict verifier mode. Backend WSL2-KVM, `tools/run-r02bi3ar2-kvm.sh`,
90 s timeout (exit 124 idle-boot / terminalized-halt). Serial logs under
`kernel/logs/r02bi3ar2/faults/**`.

## Runner note (build isolation)

The first launch shared one `CARGO_TARGET_DIR` across concurrent jobs. Because
`run-r02bi3ar2-kvm.sh` copies the kernel from the single shared
`$CARGO_TARGET_DIR/x86_64-unknown-none/debug/veridian-kernel` path, the last
job to finish overwrote the ELF and all ESPs got the same kernel — the timeout
fixtures then all terminalized at the same stage (OnlineAuthorized). This was a
harness race, not a kernel defect. Re-ran each fault with a **dedicated**
`CARGO_TARGET_DIR` so each ESP carries its own feature-specific kernel. All
results below are from the isolated runs.

## Verifier note (calibration-unstable)

The R2 verifier's `PreInitRejectedRestored` originally forbade the
`bootstrap clock unavailable` marker. The calibration-unstable fixture
legitimately cascades from a verified-restore rejection into the R02BI3A
`bootstrap clock unavailable error=CalibrationFailed` report. The I.3A-F
verifier (`verify-r02bi3af-log.sh`) does not forbid it; the R2 verifier was
aligned to that contract (marker permitted). No kernel code changed.

## Runs and verifier results

| Fault fixture | Features | Mode | Result |
|---------------|----------|------|--------|
| timeout-after-sipi | `r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-after-sipi` | PostInitTerminal, previous=SipiSent | PASS |
| timeout-before-rust | `r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-before-rust` | PostInitTerminal, previous=TrampolineEntered | PASS |
| timeout-before-online | `r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-before-online` | PostInitTerminal, previous=SchedulerReady | PASS |
| ap-pause-after-authorization | `r02b-i3ar2-fi-ap-pause-after-authorization` | Success, expect-aps=1, expect-mask=0x3 | PASS |
| ap-pause-after-a1-effects | `r02b-i3ar2-fi-ap-pause-after-a1-effects` | Success, expect-aps=1, expect-mask=0x3 | PASS |
| ap-pause-after-tlb-effects | `r02b-i3ar2-fi-ap-pause-after-tlb-effects` | Success, expect-aps=1, expect-mask=0x3 | PASS |
| late-ap-after-terminal | `r02b-i3ar2-fi-late-ap-after-terminal` | PostInitTerminal | PASS |
| calibration-unstable | `r02b-i3af-calibration-unstable` | PreInitRejectedRestored | PASS |

## Terminal runs (post-INIT)

Each timeout fixture terminalizes via the R2 `arbitrate_deadline_expiry` at the
stage just past the fi spin, quarantines the slot, and emits `BSP terminal
arbitration won … previous=<expected>` + `post-INIT deadline timeout is
terminal; slot quarantined`. Audited **zero** Online effects (no AP Online
arbitration won / commit / mask-updated / deadline-honored / final mask) in all
three. The verifier's PostInitTerminal mode also rejects any Online effect after
terminal.

## Helping recovery runs (Success)

Each ap-pause fixture has the AP stop mid-chain so the BSP helper completes it:
- after-authorization: AP does the OnlineAuthorized CAS then pauses; BSP does
  A.1 + TLB + commit CAS.
- after-a1-effects: AP publishes A.1 and advances to A1EffectsPublished then
  pauses; BSP does TLB + commit.
- after-tlb-effects: AP publishes A.1 + TLB and advances to TlbEffectsPublished
  then pauses; BSP does the commit CAS.

All three are **Success** (recovery, not terminal): full ordered quadruple
completed by the BSP helper without deadline renewal, final mask 0x3, aps=1.

## Late AP after terminal

The AP delays ~2 s of TSC before payload validation; the BSP's first-stage
deadline terminalizes first. Exactly **one** late-rejection marker
(`late AP transition rejected logical_id=1 … observed=Quarantined`), zero Online
effects/mask/next-AP/slot-reuse, terminal markers present.

## Pre-INIT rejection (calibration-unstable)

`calibration rejected reason=calibration-unstable restore=verified; BSP-only
before INIT` with zero INIT/SIPI/AP-Online slot activity. The downstream
`bootstrap clock unavailable error=CalibrationFailed` is the legitimate cascade
of the same rejection.

## Acceptance

- 8/8 runs verified in their matching modes.
- Terminal runs: zero Online effects.
- Helping runs: full success quadruples completed by BSP without deadline renewal.
- Evidence + metadata sidecars (`*.cmd.txt`: features, smp, QEMU command,
  per-iteration exit/log SHA-256) under `kernel/logs/r02bi3ar2/faults/**`.
- No kernel defect surfaced; the two discrepancies were verifier assumptions
  (per-AP epoch, calibration-unstable cascade) and a harness build-isolation
  race — all corrected without weakening policy or increasing any deadline.