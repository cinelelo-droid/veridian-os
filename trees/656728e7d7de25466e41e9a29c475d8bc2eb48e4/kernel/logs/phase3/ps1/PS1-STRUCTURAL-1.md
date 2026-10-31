# PS1-STRUCTURAL-1 — reconciliation of the earlier structural-only .ps1 check

Date: 2026-08-18. Phase 3, Step N-3.

Earlier in Step 11 the `.ps1` twin could only be verified **structurally**
(13/13 `Emit` labels identical to `validate_phase3.sh`) because `pwsh` was not
present in the WSL shell. N-3 now executes `tools/validate_phase3.ps1`
**natively** on Windows PowerShell 5.1 (5.1.26100.9168, via `powershell.exe`):

- exit 0
- 13/13 CHECK labels identical
- `VERDICT: PHASE 3 VALIDATION PASS`

The raw output (`validate_phase3.ps1.out.txt`) is **byte-identical** to the
committed `validate_phase3.sh` output at
`kernel/logs/phase3/step12/validate_phase3.out.txt` (verified by `cmp`, 0 diff).
This closes PS1-STRUCTURAL-1; no divergence, fast path preserved.
