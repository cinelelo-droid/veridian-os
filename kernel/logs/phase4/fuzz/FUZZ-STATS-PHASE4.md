# FUZZ-STATS-PHASE4 — Phase 4 VirtIO + Transport fuzz campaign (G3/G7)

Date: 2026-08-18. Harness: kernel/tests/phase4-fuzz (libFuzzer, ASan + sancov),
runner: tools/fuzz-phase4.sh.

| harness | runs | wall time | crash/timeout/leak files |
|---|---|---|---|
| virtio_queue_fuzz | 2,282,358 | 6 s | zero crash/timeout/leak |
| virtio_transport_fuzz | 4,800,000 | 5 s | zero crash/timeout/leak |

Both harnesses exceed the >= 1M-run bound with > 7.08M combined runs. 0 crashes,
0 timeouts, 0 leak/oom artifacts (artifact prefix `kernel/logs/phase4/fuzz/` is
empty of `crash-*`/`timeout-*`/`leak-*`).

- virtio_queue_fuzz: drives the production descriptor chain validator, cycle
  detection, and ring format parsing against arbitrary byte streams.
- virtio_transport_fuzz: walks PCI capability linked lists and decodes BAR
  and offset configuration against arbitrary bytes.
