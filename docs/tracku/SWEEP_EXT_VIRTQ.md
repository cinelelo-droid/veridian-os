# sweep-ext-virtq -- merge-sweep after feat/ext-virtq-correctness

Lane `sweep/ext-virtq` branched off `origin/wave1/integration` tip
`0c969804f` (post w25-xattr merge). Classification source:
`kernel/logs/ext-virtq-correctness/ad493-final-suite-diff.txt` +
`ad493-final-suite-newly-red-diagnostics.log` -- 41 newly-red pins
at the ext-virtq merge head (baseline `ad4937635ed` vs head
`07488fd63`, both exit101): legacy-IRQ-replay=1, legacy-MSI-repost
=1, legacy-empty-IRQ=3, legacy-reset-latch=1, notify-source-needle
=4, provenance-END=1, sibling-scope=30.

On this lane's head the picture differs from the classification:

- **The 30 sibling-scope pins are already green.** They diff each
  lane's window vs `merge-base HEAD origin/wave1/integration`;
  once ext-virtq merged, every such window sits below the new
  merge-base, so the guards hold zero edits. Verified empirically
  on this head (30/30 pass).
- **The 11 executable old-expectation pins were red** and are
  re-anchored here (listed below).
- **5 collateral pins were also red** -- the w25-xattr union's
  armed-literal move (limit 4062 -> 4063) and the ambient
  END-decl / decl-census drift. Same provenance-END class;
  re-anchored in the same pass.
- **8 `defect_*` pins went newly red** with the xattr merge
  (`r_rev_w25_cap_prctl` x3, `r_rev_w25_mount_api` x5) -- frozen
  review literals, left expected-red for their corr lanes per
  lane discipline. Never touched.

## What the ext-virtq union changed (the corrected contract)

- `SplitQueue.used_at_last_irq_eval`: `needs_irq` returns
  `Ok(false)` while `used_published == used_at_last_irq_eval` --
  a queue with no new completion is quiet.
- `raise_queue_irq` calls `note_irq_eval()` after every eval --
  a suppressed completion can no longer replay when `used_event`
  is rewritten into its window.
- `service_doorbell` + device-owned paths return
  `DeviceNeedsReset` while `needs_reset()`; only a status-zero
  `reset()` (clearing queues + latch) re-arms service.
- Notify dispatch decodes `notify_qid` via `notify_decode(p0)` and
  arms on `notify_qid == net::Q_TX` / `console::Q_TX` -- the
  `page == nb* + 0x1000` source literals are gone.
- `w24_reirq` retired to a wired no-op stub (MSI-X does not
  acknowledge queue messages through the sticky ISR bit; replaying
  `last_inject` would duplicate an edge or replay another queue's
  vector). Census fields + call sites kept.
- Loader prov chain END: `w25-xattr union, FEATURED re-measure`
  clause -- 158 PT_LOAD pages (132+15+11) = demand 175, armed
  `limit: 4063`, band 3888..4063 inside fence headroom 4063..4096.

## Re-anchored pins (16)

| pin | class | re-aim |
| --- | --- | --- |
| `r31_1::isr_and_queue_irq_paths` | legacy-IRQ-replay | suppressed eval consumes the edge; a second `complete()` + `used_event=1` inside (1,2] drives the Inject |
| `r31_1::queue_irq_suppression` | legacy-empty-IRQ | fresh FEAT_NONE queue is quiet until a `complete()` publishes, then `avail.flags` gates |
| `r31_2::msix_hostilities` | legacy-empty-IRQ | quiet raise first, then a real completion, then the `Unmapped` + `ISR_QUEUE` verdict |
| `r31_2::notify_hostilities` | legacy-reset-latch | sibling doorbell now asserts `DeviceNeedsReset`; status-zero reset + re-enable re-arms service |
| `r_w14_virtio_msix::raise_to_sink_end_to_end` | legacy-empty-IRQ | post+doorbell+complete a real chain before `raise_queue_irq` yields the armed entry's message |
| `r_w24_post_exec_io::reirq_arm_wired` | legacy-MSI-repost | anchors the retired no-op stub shape + kept census fields/call sites; no repost internals |
| `r_corr_w12_virtio_net::corr_rev3_rxq_doorbell_routes_service_rx` | notify-source-needle | rxq arm is the `else` of `if notify_qid==crate::virtio::net::Q_TX{` (flat) |
| `r_rev_w20_net_traffic::tx_is_real_guest_chain` | notify-source-needle | `if notify_qid == crate::virtio::net::Q_TX {` |
| `r_w19_net_traffic::doorbell_dispatch_and_service_ledger` | notify-source-needle | ordered needle swapped to the decoded-qid arm (order preserved) |
| `r_w22_virtio_console::dispatch_arms_bound` | notify-source-needle | `if notify_qid == crate::virtio::console::Q_TX {` |
| `r_corr_w25_seccomp::corr_rev1_stage_span_healed_integrator_side` | provenance-END | live END = w25-xattr clause; `limit: 4063`, demand 175, band 3888..4063 |
| `r_w25_cap_prctl::stage_span_reaimed` | provenance-END | armed literal 4062 -> 4063 |
| `r_rev_w25_cap_prctl::stage_span_chain_verbatim` | provenance-END | armed literal 4062 -> 4063 |
| `r_rev_w25_mount_api::stage_span_chain_verbatim` | provenance-END | armed literal 4062 -> 4063 |
| `r_rev_w25_cap_prctl::rev_bookkeeping` | END-decl drift | ours-or-successor via `successor_admits` |
| `r_ext_virtq_correctness::census_module_rows_stage_and_scope` | decl-census drift | `pub mod r_` count 896 -> 901 (900 merge-base +1 this lane's own decl) |

Every edited site carries `/* Re-aim (sweep-ext-virtq): <cause> */`
(15 sites across the pin files; 3 more markers inside lib.rs for
this lane's own MODS insert + ROWS insert + END decl block).

## Zero production bytes

`kernel/src`, `shared`, `init`, `vmm_smoke`, `tools` untouched --
the pin `scope_declared_surfaces` enumerates this lane's whole
merge-base diff against the declared surfaces
(`kernel/tests/r01a-host/src/`, this doc, TRACK-U, `.gitignore`,
the sidecar, `kernel/logs/sweep-ext-virtq/`).

## Gates

- Re-anchored pins green on this head: 16/16 (paired-suite tails
  in the sidecar).
- `bash tools/check-abi-freeze.sh` PASS.
- rustfmt clean on the authored pin file; US-ASCII on all
  authored lines.
- EXPECTED-RED: the 8 newly-red `defect_*` pins (frozen review
  literals -- corr lanes own them) plus the retained-red backlog
  classified in the sidecar.
