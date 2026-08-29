# Phase 5 Reconciliation Fuzz Statistics

## Summary

zero crash/timeout/leak

Both libFuzzer targets ran for 60 seconds each against the production
VirtIO queue parser and PCI transport capability walker on the
phase5-reconciled branch. No crashes, timeouts, or memory leaks were
detected. The fuzz binaries were built from the phase4-user-space-sandboxing
evidence tree (code identical on phase5-reconciled — master merge added
only 3 documentation files).

## Targets

### virtio_queue_fuzz
- duration: 60s
- executed_units: 27163708
- average_exec_per_sec: 445306
- new_units_added: 3
- crashes: 0
- peak_rss_mb: 473

### virtio_transport_fuzz
- duration: 60s
- executed_units: 32413391
- average_exec_per_sec: 531367
- new_units_added: 0
- crashes: 0
- peak_rss_mb: 474
