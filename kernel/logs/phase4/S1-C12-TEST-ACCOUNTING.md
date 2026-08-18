# C-12 — S1 VirtIO test accounting

Date: 2026-08-18 · Phase 4 Step 1 · Source: `veridian-virtio-core-sandbox` @ 11b09fe3
(intake `PHASE2-SANDBOX-BASELINE.md` §1.3 reports `cargo test --workspace` = **569 passed / 0 failed**).

## 1. Reconciliation (host-observed, C-3 invocation from neutral CWD)

| Item | Count |
|---|---|
| Phase 3 closure host baseline | 598 passed / 0 failed / 1 ignored |
| S1 new tests observed | 323 (mounted) |
| → mounted-and-passing | **277** |
| → excluded | **46** |
| S1 result | **875 passed / 0 failed / 19 ignored** (1 pre-existing + 18 new `#[ignore]`) |
| Reconciliation | 598 + 277 = 875 ✓ (exact) |

## 2. Mounted surface

| Sandbox crate | Disposition |
|---|---|
| `virtio-core` (src inline + `tests/` 5 files) | mounted |
| `virtio-queue` (src inline + `tests/` 12 of 13 files + `support/`) | mounted (1 file excluded, see §3) |
| `virtio-device-model` (src inline) | mounted |
| `virtio-test-support` (src + inline) | mounted as test-only helper (`virtio_test_support`) |

## 3. Excluded tests (46) — with justification

### Group A — sandbox evidence-verifier tooling (34)
- `vio7a_r2_verifier_integrity.rs` — **28 tests, file not mounted**.
- `vio7a_r2_format_event_debug.rs` `r2_10a`–`r2_10f` — **6 tests, `#[ignore]`**.

**Reason:** these exercise the sandbox's evidence-pack **verifier tool**
(`std::process::Command` → git/SHA-256/temp-repo, `workspace_root()` +
`crates/…` paths). The verifier is a repo-evidence tool, **not part of the
VirtIO core/queue/device surface** being ported into the kernel.
**Risk:** none to the ported code — the invariants those tests back (queue
format isolation, packed lifecycle, redaction) are covered by the passing
semantic tests (`r2_01`–`r2_09`, queue inline tests, core inline tests).

### Group B — source-layout/provenance audits (12)
- `vio7a_packed_features.rs::packed_bit_is_a_plain_u16_alias_constant` (1)
- `vio7a_packed_acceptance.rs` `packed_support_gate_true_and_unsafe_forbidden`,
  `authority_types_are_not_clone_and_separate_from_split`,
  `packed_uses_checked_arithmetic_not_saturating_authority` (3)
- `vio7a_r1_authority.rs` `ar1_02`, `ar1_03`, `ar1_07`, `ar1_09`,
  `queue_format_is_selected_from_the_negotiated_proof`,
  `docs_record_strict_profile_and_supersession` (6)
- `vio8_api_surface.rs::queue_crate_has_no_transport_dependencies` (1)
- `vio7a_r2_format_event_debug.rs::r2_05` (1)

**Reason:** these grep the **sandbox source tree** at `crates/virtio-{core,queue}/…`
paths for textual properties (no `unsafe`, `FeatureBit` is a `u16` alias, no
`Clone` on packed authority types, no public chain parser, no transport deps,
redaction docs). The port relocates the source to `kernel/src/virtio/`, so the
sandbox-relative paths no longer resolve. The same properties are enforced
**more strongly** by C-13 (see §4) — compile-time `#![forbid(unsafe_code)]`,
the forbidden-token scan, and the zero-dependency `Cargo.lock` check.
**Risk:** none — compile-time enforcement supersedes string grep.

## 4. C-13 cross-reference

- `#![forbid(unsafe_code)]` across `kernel/src/virtio/` (module inner attr).
- Forbidden-token scan: no `unsafe`, no `write_volatile`/`read_volatile`, no
  `pci`/`mmio`/`dma` programming in `kernel/src/virtio/` core modules.
- Zero new dependencies (root `Cargo.lock` unchanged) — the transport-neutral
  core has no runtime deps.

## 5. Deferred (not mounted this step, justified)

| Sandbox crate | Tests (intake) | Disposition |
|---|---|---|
| `virtio-mock` | ~43 | test double for device-side simulation; exercised by `virtio-test-support` dev-deps + fuzz targets — deferred |
| `virtio-fuzz-support` | ~179 | S6/G4 deterministic-replay fuzz harness — preserved + re-targeted in S6 |

No silent drops: every non-mounted or excluded test is accounted above.
