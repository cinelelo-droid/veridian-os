# LANE 16 — TASK REPORT (sec-dma-iommu)

Status: DONE

Summary: Security-regression audit of the Phase 19 DMA/IOMMU fix range
(`2591d49..c9f3283`) — every exploit path was traced to live code, not
just test names. All advertised closures hold (arg-order pin, detach
polarity, broker/domain epochs, orphan epoch+pending word, cap-owned
destroy_vspace leaves, runtime window validation, PI lock order). Three
residual containment-attestation defects were found and fixed in place;
one characterized hazard (raw notification index) is reported for
design adjudication. 18 new host regression tests pin the closed paths
and the new fixes; mutation-verified (reverting `space.rs` turns the
SEC-16 guards red).

Changes:
- `kernel/src/cap/space.rs` — three minimal fail-closed fixes:
  - SEC-16-A `kernel_quiesce_dma_domain` (~line 2143): the writeback of
    `post_containment_confirmed` was unconditional — a refused quiesce
    on `Quarantined`+`containment_confirmed` stripped the A-16-5
    attestation, so any WRITE-cap holder could permanently pin a
    teardown-eligible domain (nothing re-confirms containment on the
    default profile). Writeback is now gated on a committed transition
    (`result.is_ok() || post_lifecycle != pre_lifecycle`), preserving
    the attached-devices fail-closed quarantine writeback.
  - SEC-16-B `dma_domain_process_fault` (~lines 2429–2496): the
    `Quarantined` arm returned `(Quarantined, false)` and the writeback
    clobbered `containment_confirmed` — a post-quarantine fault (the
    blocked context doing its job) revoked teardown eligibility. The
    attestation now rides through verbatim. Entering `Faulted` under
    budget also clears a stale attestation (fault evidence post-dates
    the quiesce-time proof).
  - SEC-16-C `free_dma_domain` demotion arm (~line 5905): a forced
    quarantine now clears `containment_confirmed` — a lifecycle
    demotion must never carry a stale attestation into the eligible
    class (defense-in-depth; today unreachable post-SEC-16-B).
- `kernel/tests/r01a-host/src/r19_sec_dma.rs` — NEW, 18 tests:
  lifecycle gates on `dma_domain_map`/`unmap` (Quiescing/Faulted/
  Quarantined refuse with zero mutation); detach-while-mapped refuses
  `UnsupportedBackend` with record+epoch+mapping+`dma_ref_count`
  preserved; refused detach never re-arms the broker claim
  (`ResourceAlreadyDelivered`); refused-quiesce and post-quarantine-
  fault containment preservation with reclaim-eligibility kill-shots;
  fault-on-Quiesced revokes eligibility (fail-closed direction);
  under-budget Faulted clears stale containment; fault-count
  saturation; drain frees a mapped orphan and releases frame refs;
  stale-generation cap resolves nothing against the recycled slot;
  stale broker token after slot recycle refused
  (`ResourceGrantMismatch` + detach-scope miss); notification-index
  hazard characterization (see R-16-D); source gates for the
  transition-gated writeback and release-active IOMMU base checks.
- `kernel/tests/r01a-host/src/lib.rs` — `pub mod r19_sec_dma;`

Branch/commit: `lane/16-sec-dma-iommu`, `d3c3fb9` (tests+fixes) and the
companion report commit, on top of `c9f3283`.

Evidence:
- `cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --no-fail-fast -- --test-threads=1`
  → `test result: ok. 1177 passed; 0 failed; 19 ignored` (baseline was
  1159; +18 new) + merged doctests `19 passed`.
- Focused: `cargo test ... r19_sec_dma` → 18/18 ok.
- Mutation check: `git checkout HEAD -- kernel/src/cap/space.rs` +
  focused run → exactly the 4 SEC-16 guards red
  (`refused_quiesce_preserves_containment_attestation`,
  `post_quarantine_fault_preserves_containment`,
  `fault_under_budget_clears_stale_containment`,
  `quiesce_writeback_is_transition_gated`); restored and green.
- `cargo check -p veridian-kernel` (default) — clean.
- `cargo check -p veridian-kernel --features iommu-program` — clean.
- `cargo build -p veridian-kernel --target x86_64-unknown-none`
  (CARGO_TARGET_DIR=target/lane16-check) — clean.
- No new warnings attributable to lane files (182-warning count is
  pre-existing).
- Build mutex `.lck-build` held for every cargo invocation.
- Logs: this file; test stdout in session history.

State reached: TESTED (host suite + freestanding build). No QEMU/TCG
run; no VMX/SVM/IOMMU hardware claim.

Residual findings (all latent/deferred class; none block merge):

- R-16-D — LOW-MEDIUM (latent): `DmaDomainObject.notification`
  (`kernel/src/dma_domain.rs:108`) is a raw `Option<u64>` registry
  index — no generation or object-type binding. A fault signal
  (`kernel/src/cap/space.rs:2503–2507`) lands on whatever object
  occupies the slot; a recycled Notification receives it
  (characterized by `stale_notification_index_signals_recycled_object`).
  Cross-object signal injection by slot aliasing. The field has no
  production binder yet (F-8 class) — fix should ship with the binder
  as a generation-checked `ObjectHandle`; the test is written to flip.
- R-16-E — INFO: `fault_log` is documented "circular"
  (`dma_domain.rs:100`) but only the first fault is ever recorded
  (`space.rs:2434` `if fault_log.is_empty()`) — `MAX_DMA_FAULT_LOG=4`
  is a cap, never a rollover. Matches a4 expectations; post-mortem
  diagnosis loses storm tails by design.
- R-16-F — LOW (latent, needs adjudication): `free_dma_domain`
  (`space.rs:5880`) drops `attached_devices` without clearing the
  broker's `attachment_domain`/`attachment_issued` — a device whose
  domain dies quarantined can never be re-issued
  (`ResourceAlreadyDelivered` forever). Plausibly intended policy
  (quarantined hardware stays blocked); decide when A-18-c lands.
- R-16-G — INFO (latent): `dma_domain_detach_device` has no lifecycle
  gate; on the `iommu-program` arm, detach on Quiescing/Quarantined is
  not refused on lifecycle grounds. Unreachable until the backend arm
  runs.
- R-16-H — INFO (latent): `SYS_DMA_MAP` bookkeeping (`space.rs:1912+`)
  and `bounds::validate_map_range` check alignment+overflow only — no
  addressable-window (AGAW) bound on IOVA. Harmless while the record is
  pure bookkeeping; the materialization path must bound-check.
- Reconfirmed deferred (unchanged): G-19-1 IF=1 reclaim context,
  G-19-2 cross-CPU shootdown, C2-N1 unregistered-vs-destroyed VSpace,
  A-18-a production post-IR attach wiring, A-18-c production
  `attached_devices` writer, F-8 `dma_domain_process_fault` has no
  production caller, OBS-1 epoch-bump saturation.

Blockers: none.

Suggested next task: When `iommu-program` attach/detach lands (A-18-c),
re-run this suite under the feature plus the missing-hardware review
for R-16-F/G/H; fold R-16-D into the notification-binder design.
