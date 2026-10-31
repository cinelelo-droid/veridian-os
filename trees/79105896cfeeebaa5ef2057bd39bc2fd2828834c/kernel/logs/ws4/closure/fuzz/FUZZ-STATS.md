# FUZZ-STATS.md — MADT normalize/freeze fuzz campaign (Directive E2)

Target: `madt_normalize` — `madt::parse` → `madt::normalize` → push to
`NormalizedMadtTopology` → `select_bootstrap_topology` → `FrozenCpuTopology::freeze_with_cardinality`,
with fail-closed invariants asserted on every successful freeze.

Harness: `kernel/tests/r02bi3ar2-fuzz/fuzz/fuzz_targets/madt_normalize.rs`
Production sources included by `#[path]` (no rewritten copy):
- `kernel/src/acpi/madt.rs` (parse/normalize)
- `kernel/src/arch/x86_64/smp_bootstrap_model.rs` (select/freeze)

Run: `tools/fuzz-r02bi3ar2.sh madt_normalize 600` (ASan + sancov),
log `kernel/logs/ws4/closure/fuzz/madt_normalize_run.log`.

## Bounded campaign (Directive E2)

| Metric                  | Value              |
|-------------------------|--------------------|
| Duration                | 601 s              |
| Executed units          | 242,089,684        |
| Exec/s (avg)            | 402,811            |
| Coverage (cov)          | 229                |
| Coverage features (ft)  | 391                |
| New units added         | 24                 |
| Peak RSS                | 480 MiB            |
| **Crashes**             | **0**              |

## Corpus (committed)

`kernel/tests/r02bi3ar2-fuzz/fuzz/corpus/madt_normalize/` — 93 unit files:
- 3 hand-authored seeds: `valid-1cpu`, `valid-4cpu`, `bad-checksum`
- 90 fuzzer-derived SHA-1-named units (grown from seeds + smoke + this campaign)

## Fail-closed invariants asserted

On every successful freeze:
- frozen set is non-empty;
- cardinality respects `min(boot_candidate_count, MAX_CPUS)`;
- selected mask is non-zero;
- a singleton freeze is BSP-only;
- mask / logical-id / identity are mutually consistent.

Any `Err` from parse/normalize/push/select/freeze is a legal fail-closed outcome.

## Notes

- BSP APIC id is input-derived (first 4 LE bytes of input, zero-padded) rather
  than read from CPUID as in production. This is strictly broader than the
  single host value and widens fail-closed coverage without changing logic.
- `ASAN_OPTIONS=detect_odr_violation=0`; address sanitizer active throughout.
- Zero crashes ⇒ Directive E2 satisfied without triage.
- Seed provenance: `seed-gen.py` (committed alongside) regenerates the three
  hand-authored seeds deterministically.