# AUDIT_IPC_ENDPOINT_W1 -- lane card

Lane `w25-audit-ipc-endpoint` (`| audit-ipc-endpoint |`),
branch `lane/w25-audit-ipc-endpoint`, record-only deep
audit of the IPC endpoint core in `kernel/src` at
wave1/integration tip `42083ca8f` -- queue discipline
under destroy/migration, badge integrity,
reply-capability ABA, lock ordering, and the
generation machinery; re-verification of merged heals
F-IPC-1, F-TCB-DEEP-1, F-SYS2-1, F-SYS2-5 (all TRUE).

## Artifacts

- Audit doc: `docs/audits/AUDIT-IPC-ENDPOINT-W1.md`
- Findings: `docs/tracku/reviews/w25-ipc-endpoint.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs`
- TRACK-U: `| audit-ipc-endpoint |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt`
- Evidence: `kernel/logs/audit-ipc-endpoint/`

## Verdict

**0c/0M/1m/3n.** Heals all re-derive TRUE at the pin
SHA. F-IE-1 (m): five IPC-family arms keep the
idx-only `unblock_thread` after dropping a resolved
generation (`abi.rs:1317`, `abi.rs:1327`,
`interrupts.rs:852`, `space.rs:6517`,
`space.rs:6525`) -- the F-IPC-1 wake shape unhealed
on peripheral paths; defect pins assert the FIXED
states (expected-red). F-IE-2 (n): `reply_owed`
unconditional overwrite, silent orphan. F-IE-3 (n):
`Notification::signal()` drops popped generation
(latent). F-IE-4 (n): reclaim-thread idx-only wake
at `space.rs:1615` verified safe-by-lifecycle.

## Gates

Own-module pins (`--lib r_audit_ipc_endpoint`),
full `r01a-host` suite, rustfmt, US-ASCII,
`tools/check-abi-freeze.sh` -- verbatim tails in
the sidecar.

-- RECORD-ONLY: zero `kernel/src`, `shared/`,
`init/`, `vmm_smoke`, `tools` bytes authored.
