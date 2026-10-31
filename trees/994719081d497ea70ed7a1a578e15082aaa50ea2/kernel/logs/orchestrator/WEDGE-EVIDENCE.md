# Scripted-gate mid-print stall — evidence for L04 RCA
## Signature (3 runs, post-bb9b57e, smp=4 TCG)
- run1: step 28/41 (ESC[A+ESC[B+ver) — guest answered 'VeridianOS v0.1.0 x86_64'
  + kernel line cut at 'init+shell lane', NO prompt, silent 120s timeout.
- run2: step 25/41 (run no_such_component) — full reply printed, hint line
  cut at '  hin', no prompt, silent timeout.
- run3: step 28/41 — same stall signature as run1 (serial this file).
- No #PF / panic / [L04-DIAG] in any serial. Output stops MID-PRINT —
  serial TX can't block, so the shell THREAD stops (lost wakeup /
  runqueue strand — recv-residue family, or an IPC send for console
  output parking mid-message).
- 13/13 boot markers PASS every run — wedge is post-boot, interactive.
- Pre-cursor baseline: step-25 stall also observed once at 29 steps —
  wedge predates cursor-edit; longer step lists raise per-run exposure.
## Repro
powershell -File tools/ci-boot-smoke.ps1 -Profile default -ScriptedShell
## Files
- wedge-step28-run3.serial.txt (run3; run1/run2 serials overwritten —
  same signature, check git history of target/ci if needed)
