# LEDGER-PHASE2 — Phase 2 running ledger (the sealed Phase 1 ledger at
# kernel/logs/ws4/closure/LEDGER.md is NOT edited — LEDGER-HYGIENE-1 remains
# an architect decision).

| ID | Date | Type | Entry |
|---|---|---|---|
| BUNDLE-DEV-1 | 2026-08-16 | deviation-record | The initial defensive PMM stack-reservation hunk landed inside S7 WIP commit 4810d92 (halt-state preservation during the C-1 red-run investigation). Completed and superseded by S7a (commits acb61ac, c6fa795, 9222d5a, S7a-5) which completes the whole reservation class. No history surgery performed (per operator guardrail). |
| EVIDENCE-LOSS-1 | 2026-08-16 | evidence | Session-local bisect logs (/tmp/p2-rr/**) lost to a WSL tmpfs recycle before S7a start. Canonical record: S7-BLOCKER.md bisect ledger + committed investigation/RED-lapic-storm.log. No fabricated replacements. |
| PHASE1-MEM-1 | 2026-08-16 | inherited-defect | Latent Phase 1 memory-management defects (PMM trusting contradictory Usable labels; 256 KiB boot stack under-provisioning) — full analysis and fix: ADDENDUM-PHASE1-MEM.md. |
| HOOK-INFRA-1 | 2026-08-14 | closed-false-alarm | (carried from intake record) require-plan.sh / require-approved.sh present and wired at user-level ~/.claude (Windows) / settings.local.json; the Phase 2 verification "absent" finding was a WSL $HOME path-scoping miss. |
| HOOK-INFRA-2 | 2026-08-16 | follow-up | Stop-hook is keyed to .claude/APPROVED presence in session cwd, not phase content; must be made phase-aware before any campaign relies on it (operator follow-up; not relied upon by this campaign). |
| LEDGER-HYGIENE-1 | 2026-08-16 | architect-item | Sealed Phase 1 ledger lacks a HOOK-INFRA-1 row; sealed ledger must not be edited — architect decision (carried). |
| DANGLING-13 | 2026-08-16 | hygiene | 13 dangling commits in the kernel MAIN repo, all pre-closure; do NOT prune without architect approval (carried; untouched). |
