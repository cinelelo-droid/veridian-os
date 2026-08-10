# Step 13 — Normative boot matrix (no-trace smp=1/2/4 ×3)

Date: 2026-08-10

## Scope

Normative KVM boot matrix over the R2 `r02b-i3ar2-linearizable` feature, no trace,
`--features r02b-i3ar2-linearizable`, backend WSL2-KVM, host AMD Ryzen 5 7500F.
Runs via `tools/run-r02bi3ar2-kvm.sh` with `--timeout 90`; each QEMU boot left to
idle until the 90 s timeout (exit 124 = expected idle-boot timeout, the terminal
for a booted monolithic kernel). Serial logs are the classification evidence.

## Verifier reliance note (corrected during this step)

The strict verifier originally asserted that **all APs in a boot share one
`attempt_epoch`**. That holds only for the single-AP smp=2 case. The R2 BSP
serially boots each AP to `OnlineCommitted` and calls `prepare_and_publish` afresh
per AP, so in smp=4 each AP is a **separate serialized attempt** with its own
monotonic epoch (AP1→1, AP2→2, AP3→3). The handoff "Corrected verifier contract"
(fsection 4.8) already specifies the unit as "(logical ID, epoch)" and requires
"the current AP must commit before the next attempt" — i.e. per-AP epochs, not a
global epoch.

`tools/verify-r02bi3ar2-log.sh` was therefore corrected to enforce **per-AP epoch
consistency** (each AP's own won/commit/mask/honor quadruple shares one
`attempt_epoch`) instead of a global identical-epoch check. Per-AP ordering,
commit-before-next-attempt, no-duplicate-won, and full-quadruple completion are
unchanged. This is a verifier correction, not a kernel change: no R2 kernel code
was modified. The Step 11 synthetic suite (16 fixtures / 16 assertions) still
passes after the change.

## Runs and verifier results

| Cell | Logs | Verifier | Result |
|------|------|----------|--------|
| smp=1 ×3 | `matrix/smp1/logs/r02bi3ar2-smp1.log`, `.r1.log`, `.r2.log` | BspOnly (external) | 3× clean BspOnly, 0 AP-won, 0 final-mask, 0 terminal/panic |
| smp=2 ×3 | `matrix/smp2/logs/r02bi3ar2-smp2.r{1..3}.log` | `--mode Success --expect-aps 1 --expect-mask 0x3` | 3× PASS |
| smp=4 ×3 | `matrix/smp4/logs/r02bi3ar2-smp4.r{1..3}.log` | `--mode Success --expect-aps 3 --expect-mask 0xf` | 3× PASS |

smp=2 PASS: `R2 Success aps=1 mask=0x3` (3/3). smp=4 PASS:
`R2 Success aps=3 mask=0xf` (3/3). All 6 Success runs carry the full per-AP
ordered quadruple (won → commit → mask-updated → deadline-honored), the final
anchor mask, `SMP workers online` count matching `--expect-aps`, HPET restore
before first INIT, and calibrated frequency source.

smp=1 is classified as **BspOnly** (external outcome, not a Success fixture):
`legacy_bootstrap_compatibility()` returns `BspOnly` when `selected_count()==1`
and the R2 `boot_aps` returns early before the final-mask marker. This matches the
Step 10 classification and the external-classification alternative of closure
criterion 10 (smp=2/4 Success fixtures; smp=1 classified externally). NOTE: the
earlier draft cited a "plan GATE C" for why smp=1 is excluded from Success mode;
no such gate exists in PLAN.md, the handoff, or any step evidence, and the
reference has been corrected. The true basis is the pre-existing I.LC/I.1
compatibility gate: the R2 `boot_aps` BspOnly early-return is a byte-faithful
replica of the legacy gate at the recorded baseline (selected_count()==1), and
with zero APs the admission machinery is vacuous. Each smp=1 log shows
`[R02BI3AF0] BSP-only before INIT` and zero AP/terminal/panic markers.

## Acceptance

- 6/6 Success verifier PASS (smp=2 ×3, smp=4 ×3), each with exact AP count and
  whole-token final mask.
- smp=1 ×3 clean BspOnly, no failures, preserved as classification evidence.
- No kernel defect surfaced; the only discrepancy was the verifier's global-epoch
  assumption, corrected to per-AP epoch (no `|| true`, no weakened policy).

## Sidecars

`matrix/{smp1,smp2,smp4}/logs/*.cmd.txt` record backend=WSL2-KVM,
host kernel version, cpu_model=AMD Ryzen 5 7500F, load_avg at start, the exact
QEMU command, per-iteration exit status (124 timed_out) and serial-log SHA-256.