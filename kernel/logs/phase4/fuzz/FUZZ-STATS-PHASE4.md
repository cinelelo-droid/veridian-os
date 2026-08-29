# FUZZ-STATS-PHASE4 — Phase 4 VirtIO + Transport fuzz campaign (R-8)

Date: 2026-08-29. Harness: kernel/tests/phase4-fuzz (libFuzzer, ASan + sancov),
runner: tools/fuzz-phase4.sh. Both harnesses run with -max_total_time=300.

| harness | runs | exec/s | corpus size | crashes | wall time (raw log) |
|---|---|---|---|---|---|
| virtio_queue_fuzz | 142,191,755 | 472,397 | 26/1745b | 0 | 301 s |
| virtio_transport_fuzz | 165,053,728 | 548,351 | 13/867b | 0 | 301 s |

Both harnesses exceed the >= 1M-run bound with > 307M combined runs. 0 crashes,
0 timeouts, 0 leak/oom artifacts (artifact prefix `kernel/logs/phase4/fuzz/`
contains no `crash-*`/`timeout-*`/`leak-*` files). Summary: zero crash/timeout/leak.

Wall time consistency: both campaigns report "Done N runs in 301 second(s)" in
the raw libFuzzer output, consistent with -max_total_time=300 within 1s tolerance
(libFuzzer rounds up and includes shutdown overhead).

Raw campaign logs:
- kernel/logs/phase4/fuzz/virtio_queue_fuzz-campaign.log
  sha256: c6f123cb4d823dfeef3f3f7bf107a66bcee51f36739c903f9d32d4d0b3dff281
- kernel/logs/phase4/fuzz/virtio_transport_fuzz-campaign.log
  sha256: 5f56045f303bb27727f8297795a73812fd196556dd528ff3fbe6dafee17a3a3c

- virtio_queue_fuzz: drives the production descriptor chain validator, cycle
  detection, and ring format parsing against arbitrary byte streams.
- virtio_transport_fuzz: walks PCI capability linked lists and decodes BAR
  and offset configuration against arbitrary bytes.

PHASE4-EVIDENCE-INTEGRITY-1: original FUZZ-STATS quoted 6s/5s wall times with
no raw campaign logs. This is the real campaign with raw libFuzzer stdout/stderr.
