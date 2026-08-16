# S10 — WS4-CANON-1 boot matrix (Phase 2 gate + post-fix Phase 1 regression re-proof)

Date: 2026-08-16. Runner: tools/s10_matrix.sh (base tools/run-r02bi3ar2-kvm.sh;
image built once, iterations 2+ reuse the staged ESP via --skip-build — identical
binary, only QEMU -smp differs, matching the sealed Phase 1 profile).

## Result: 23/23 GREEN (matrix/RESULT.txt; stop-on-red never triggered)

| tier | runs | verdicts | invariants per run |
|---|---|---|---|
| smp1 | 3 | CLASSIFICATION=BspOnly x3 | 0 #PF; [PHASE2] manifest marker (mask=0x1) + broker-initialized + reservation self-test (17 ranges); exit 124 expected |
| smp2 | 10 | PASS R2 Success aps=1 mask=0x3 x10 | same invariants (mask=0x3) |
| smp4 | 10 | PASS R2 Success aps=3 mask=0xf x10 | same invariants (mask=0xf) |

Every sidecar carries the full WS4-CANON-1 env string, timeout_s=90,
iter1_exit_status=124, and iter1_log_sha256 (raw logs + hashes committed).

## Phase 1 regression re-proof

The sealed Phase 1 marker contract (BspOnly semantics; final online mask
aps=1/0x3 and aps=3/0xf; Online commit; AP deadline honored; exit-124
idle terminal) passed in all 23 runs on the S7a-fixed kernel+bootloader —
the memory-management corrections did not disturb any sealed behavior.
