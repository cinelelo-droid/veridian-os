# Phase 5 VFS Fuzz Statistics

## Summary

zero crash/timeout/leak

All three libFuzzer targets ran for 300 seconds each against the VFS
crate (veridian-vfs-proto) on the phase5-vfs branch. No crashes, timeouts,
or memory leaks were detected. All targets exceeded the >=1M runs gate
well before the 300s time limit.

## Targets

### path_fuzz
- duration: 301s
- executed_units: 57222650
- average_exec_per_sec: 190108
- new_units_added: 516
- crashes: 0
- peak_rss_mb: 501
- coverage: cov=124 ft=358 corp=106

### mount_fuzz
- duration: 301s
- executed_units: 11646468
- average_exec_per_sec: 38692
- new_units_added: 3089
- crashes: 0
- peak_rss_mb: 462
- coverage: cov=127 ft=730 corp=378

### fd_table_fuzz
- duration: 301s
- executed_units: 32832019
- average_exec_per_sec: 109076
- new_units_added: 519
- crashes: 0
- peak_rss_mb: 468
- coverage: cov=78 ft=336 corp=134

## Gate compliance

- >=1M runs OR 300s: ALL THREE targets exceeded both (>=11M runs each, 301s each)
- 0 crashes: CONFIRMED (all 3 targets rc=0)
- Stop-on-red: NOT triggered (no RED)

## Build configuration

- RUSTFLAGS: sancov-module + ASan + debug-assertions + codegen-units=1
- Target: x86_64-unknown-linux-gnu, release profile
- libfuzzer-sys =0.4.13, arbitrary =1.4.2
- Crate: veridian-vfs-proto 0.1.0 (crates/veridian-vfs-core)
