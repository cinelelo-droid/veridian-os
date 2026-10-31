# S3 hygiene baseline + C-1 gate record (2026-08-15)

## fmt commit scope (this step)
- `cargo fmt --check` BEFORE: 59 `Diff in` sites, 9 kernel files (matches verdict 8.4).
- `cargo fmt` applied under pinned nightly 1.99.0 (11177f2235 2026-08-02): 9 files, +201/-128.
- `cargo fmt --check` AFTER: exit 0, tree-wide.

## C-1 gate results
1. smp.rs sha256 re-record: BEFORE (sealed) 4f69195f108b3823ee3a02d8a755e214ddda97021bec49c5bf38954ce3c1be0e
   -> AFTER (post-fmt) 680a26111f02871970d88afa5d2316c40f0460505d42cef1527fed74fcc7ac05
   (formatting-only change; const + behavior gates below).
2. AP_ONLINE_TIMEOUT unchanged: kernel/src/arch/x86_64/smp.rs:232
   `const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);`
3. Boot spot-check 1x smp1 + 1x smp2 + 1x smp4 (WS4-CANON-1): 3/3 GREEN
   (boot-spotcheck/: smp1 CLASSIFICATION=BspOnly; smp2 PASS R2 Success aps=1 mask=0x3;
   smp4 PASS R2 Success aps=3 mask=0xf; all exit 124 = expected idle terminal;
   logs + sidecars + artifacts + MANIFEST committed). No red run; no rerun shopping.

## Additional post-fmt gates (build/test neutrality)
- cargo build -p veridian-kernel --target x86_64-unknown-none (default): rc=0 (build-default.log)
- cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable: rc=0 (build-modern.log)
- host suite (sealed invocation): 226 passed; 0 failed; 0 ignored (host-tests.log)

## Incidents (recorded, resolved)
- INV-1: host-suite first attempt rc=101 duplicate core lang item: CWD inside the worktree
  inherits .cargo/config.toml build-std. Correct sealed invocation = CWD OUTSIDE worktree +
  --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1 (C-3 canonical form).
- INV-2: initial spot-check verification used wrong semantics (--expect-aps = QEMU smp count;
  smp1 run through R2 Success verifier). Corrected to closure_boot_matrix.sh contract
  (aps excludes BSP; smp1 = BspOnly classification). The SAME three boot logs stand;
  zero boots re-run. Initial outputs kept as *-initial-misverify.out.
- INV-3: tools/phase2_boot_run.sh v1 had inverted success status (return $ok) — fixed;
  sidecar ws4_* fields regenerated once from the measured artifacts.
