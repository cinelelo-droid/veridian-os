# TEST-ACCOUNTING — Phase 3 host suite

Date: 2026-08-18. Harness: kernel/tests/r01a-host
(invocation: `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`).

- Baseline (Phase 2 closure, Step 2): 523 passed; 0 failed; 1 ignored.
- Phase 3 (Steps 3–8 + Step 9 PREP + AMD-EN): **598 passed; 0 failed; 1 ignored**.

Net: +75 new Phase 3 tests (DMAR/IVRS golden+negative, domain authority,
broker IOMMU-unit ownership, authority-enforced boundary, self-test mirrors,
AMD-Vi encoding golden vectors). The single ignored test is the intentionally
aborting broker negative baseline (C-2 disposition, unchanged from Phase 2).

0 failed, 0 measured.
