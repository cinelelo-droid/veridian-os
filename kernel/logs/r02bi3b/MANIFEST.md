# R0.2B-I.3B code-level evidence manifest

Status: **COMPLETE (code-level)**
Branch: `r02b-i3b-logical-topology` (created from sealed `552c5e7`)
Seal ref: `refs/seals/r02b-i3b-head` (branch tip = I3B_HEAD)
Boot-gate execution: **EXCLUDED** this session by directive; this is
code-level validation only. No boot-gate success is claimed.

## 1. Mandate coverage

| Requirement | Implementation | Proof |
| --- | --- | --- |
| Firmware-derived logical identities | `boot_aps` (R2 + modern) materializes targets via `frozen_ap_targets(topology)`; payload/ICR already use `topology.logical_to_apic` | smp.rs diff; host tests `frozen_ap_targets_use_firmware_apic_ids_not_fixed_indices`, `dense_topology_targets_match_legacy_layout` |
| Strict topology-epoch validation on AP CAS observation | R2 `ap_start_64_rust` adds `ap_cas_topology_epoch_valid(payload.topology_epoch, frozen)` to the validated conjunction before the first AP CAS; non-R2 I.1 path checks before `observe_ap` | host test `ap_cas_topology_epoch_validation` |
| Reject inconsistent MADT CPU entries | `madt.rs normalize` returns `InconsistentCpuEntry`; model `select_bootstrap_topology` falls back `InvalidTopology` | madt inline test `inconsistent_cpu_entry_is_rejected`; host test `inconsistent_madt_entries_reject_selection_fail_closed` |
| Explicit smp=1 semantics | `BspOnly` predicate (`is_bsp_only`), mask `0x1`, zero AP targets; runtime logs `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets` + `attempts=0`, returns before trampoline/IPI | host test `smp1_semantics_bsp_only_mask_0x1_zero_ap_targets` |
| MADT boot-candidate cardinality during freeze | `freeze_with_cardinality(plan, topology.boot_candidate_count)`; `selected_count == min(cardinality, MAX_CPUS)` | host tests `freeze_cardinality_matches_boot_candidate_count`, `freeze_cardinality_mismatch_is_rejected`, `freeze_cardinality_caps_at_max_cpus` |
| Preserve scheduler/TLB ordering | `help_commit_chain` (`OnlineAuthorized -> A1EffectsPublished -> TlbEffectsPublished -> OnlineCommitted`) untouched; publish closures untouched | reviewer audit; diff scope |
| parser -> normalize -> freeze coverage | madt parse/normalize inline tests + model freeze tests + runtime freeze | host suite 226/226 |
| Host harness path anchors | `r02bi3b_logical_targets` module anchored on existing `r02b_model`/`r02b_test_support` paths | lib.rs |
| Remove all fixed [1,2,3] references | `legacy_boot_cpu_count`, dense list, fixed tuples removed | FORBIDDEN-SCAN.txt (0 hits) |

## 2. Deliberate fail-closed behavior changes vs sealed baseline

1. **Bare profiles (no A.1, no I.1) are now BSP-only.** The historical fixed
   `1..4` AP list is removed. Pre-I profiles have no topology source; without
   firmware-derived identities they must not boot fixed targets.
2. **`freeze_with_cardinality` is stricter than the old `freeze` gate.** Any
   MADT where the selectable count is below the boot-candidate cardinality
   (e.g. x2APIC-only APs, APIC IDs > 255) now rejects freezing -> BSP-only,
   instead of booting the selectable subset. QEMU `-smp 1/2/4` semantics are
   unchanged (cardinality always matches selection).
3. **The legacy compatibility gate is removed from the modern path.** Any
   valid frozen topology is bootable via its firmware-derived targets; the
   fixed-APIC assumption that required `Compatible` no longer exists.
   `r02bi1_legacy_compatibility` is retained as public API for model-level /
   diagnostic compatibility reporting and host tests only.

These are the mandated I.3B semantics, not regressions. Dense QEMU topologies
(BSP apic 0, APs 1..n) produce byte-identical boot lists to the sealed R2
profile (host regression anchor `dense_topology_targets_match_legacy_layout`).

## 3. Validation

| Check | Result | Log (sha256) |
| --- | --- | --- |
| Host invariant suite `r01a-host-invariants` (baseline at seal: 217/217) | **226/226 passed, 0 failed** (217 + 9 new I.3B tests) | `host-invariants-226-226.log` `cb7023b7d2e39eace82f2fbe1b7ff16c62094b03d1d31ba5cb8b1ed03da00830` |
| Kernel build `r02b-i3ar2-linearizable` | EXIT 0 | `build-r02b-i3ar2-linearizable.log` `c41568ff57ac9529e6866d26e1cc6918400800e043725dc96f51a7e2ce947922` |
| Kernel build `r02b-i3af-hpet-tsc-calibration` | EXIT 0 | `build-r02b-i3af-hpet-tsc-calibration.log` `57f8b0b70d14a33185de679118a7f176218b6717734f9f4450f1bf2985451495` |
| Kernel build `r02a1-topology-reconcile` | EXIT 0 | `build-r02a1-topology-reconcile.log` `a8297072497b5d04974322a74046a8650153869631e1d740211782a73f1d27be` |
| Kernel build `acpi` | EXIT 0 | `build-acpi.log` `61b1cc2044bf18479d1881174bb278a82066c95d9b2574431d30445f5680f142` |
| `rustfmt --check` on changed files | 0 fmt hunks in I.3B code; pre-existing baseline drift identical at sealed `552c5e7` (toolchain drift, not I.3B-introduced) | `fmt-scan.txt` |
| `git diff --check` | CLEAN | — |
| Forbidden fixed-target scan | 0 hits | FORBIDDEN-SCAN.txt |
| Regression vs sealed R2 baseline | host 217 baseline preserved (226 total); builds pass; dense boot list identical; verifier contracts for `verify-r02bi3ar2-log.sh` / `verify-r02bi3af-log.sh` unbroken (removed markers not required) | — |

Build asset note: kernel builds used the WS1-resolved font asset
(`kernel/src/font8x16.raw`, SHA-256
`5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f`, committed
on `ws1-font-asset` @ `8e96d70` from the deterministic SeaBIOS-derived
generator). The I.3B branch build input is that resolved asset, not the
opaque pre-WS1 file (`cef40873...`).

## 4. Commits (I.3B branch)

- `ad8789e` C1 model + host anchors
- `c31e5f8` C2 MADT inconsistent-entry rejection
- `0170787` C3 runtime target materialization + AP topology-epoch validation
- `aa3a19c` C4 freeze cardinality + smp=1 logging
- `C5` (tip) reviewer fixes (non-R2 smp=1 explicit semantics), PLAN.md,
  REVIEW.md, this manifest

Full diff stat vs sealed baseline:

```
 kernel/src/acpi/madt.rs                       |  21 ++++
 kernel/src/arch/x86_64/smp.rs                 | 141 ++++++++---------- (review fixes +20)
 kernel/src/arch/x86_64/smp_bootstrap_model.rs |  74 ++++++++++++++
 kernel/src/main.rs                            |  24 ++++-
 kernel/tests/r01a-host/src/lib.rs             | 127 ++++++++++++++++++
```
