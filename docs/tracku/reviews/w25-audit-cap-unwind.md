# w25-audit-cap-unwind -- records-only audit of `interrupt_msi_bind`'s unwind arms

Records-only hostile audit lane `w25-audit-cap-unwind` (branch
`devin/1791669034-w25-audit-cap-unwind`), frozen at
`origin/wave1-integration` tip
`bed02437b5272121e0bd2ccb6c01b7ca654ed47a`. Zero `kernel/src` production
bytes; the scope window `bed02437b..CONTENT_HEAD` is confined to records
surfaces by the lane's own scope pin.

## Scope

Deep-walk of `CapabilitySpace::interrupt_msi_bind`'s three unwind arms in
`kernel/src/cap/space.rs` (the sole CAP-side MSI bind door), with
read-only tracing into `crate::iommu::release_msi_route`
(`kernel/src/iommu/mod.rs`), `crate::syscall::{msi_vector_free,
BOUND_INTERRUPTS}` (`kernel/src/syscall/abi.rs`), `ownership::bind_cap` /
`MAX_DEVICE_BINDINGS` (`kernel/src/platform/ownership.rs`), and the
CDT refusal inside `derive_cdt_node` / `insert_derived_cap`
(`kernel/src/cap/{cdt,space}.rs`).

## Verdict: 0c / 0M / 0m / 1n -- F-SB2-5 OPEN, corrective lane pending

`F-SB2-5` continues the numbering of the `F-SB2-*` series minted by the
records-only audit PR #841 (`w25-audit-syscall-boundary2`, not yet
integrated -- this row stands alone at `OPEN` and does not require that
ledger section to read correctly).

## Finding

### F-SB2-5 (n) -- the three `interrupt_msi_bind` unwind arms discard the release verdict beside an unconditional vector free

All three post-mint refusal arms run

```
if !crate::iommu::release_msi_route(&route) {
    crate::serial_println!("[CAP] msi unwind residue: ...");
}
crate::syscall::msi_vector_free(vector);
return Err(..);
```

-- `kernel/src/cap/space.rs:5554/5559` (`msi_insert` Err),
`:5580/5585` (`insert_derived_cap` Err), `:5599/5604`
(`ownership::bind_cap` Err).

`release_msi_route`'s `false` verdict covers **two** distinct cases:
(a) owner-mismatch -- the band slot's stamped owner tag no longer
matches (a teardown+rebind re-minted the slot): nothing is freed, the
new owner keeps its slot and its own vector, and the stale route's
`route.vector` stays reserved (this `false` path predates F-IO-2 --
it already existed at `2227df6cf`, 2026-09-27); and
(b) unprogram/IEC-failure -- ADDED by F-IO-2 (`9e561b689b`,
2026-10-10): the callee freed the band slot but the authored IRTE is
potentially still cached, and the vector stays reserved. In **both**
cases the unconditional `msi_vector_free(vector)` frees the STALE
route's own reserved vector back to the global allocator: under
owner-mismatch the old vector (still associated with the state the
callee refused to revert -- the caller holds no proof the old IRTE is
invalid) is recycled while the callee's fail-closed contract kept it
reserved; under IEC-failure the old vector is recycled beside a
possibly-cached authored IRTE. (The re-minted binding's NEW vector is
a different allocation and is not at stake here -- the hazard is the
old vector the callee deliberately left reserved.)

This is exactly the F-SB2-4 hazard class healed for the two `abi.rs`
callers in PR #846 (`unbind_irq_lines_for_claim` +
`reap_dead_bound_interrupts` now free only `if released`). The desired
narrow shape here -- disclosed by the parent -- preserves the existing
failed-release residue log and moves `msi_vector_free(vector)` under
the release's `else` arm: `true` frees, `false` keeps the vector
reserved. It must NOT conflate slot-allocator state with vector state:
owner-mismatch preserves the current owner's slot; IEC-failure may
have freed the band slot while the stale IRTE cache + vector remain.

**Dedup vs F-SD-6 (explicit, not a rename):** these are literally the
same three arm sites (F-SD-6's `:5417/:5439/:5454`, now
`:5554/:5580/:5599` after later growth). F-SD-6 -- MERGED via
`corr-w25-space-doors` -- resolved the *observability* defect: the arms
used to DISCARD the release result entirely (`let _ = release_msi_route`)
and the heal swapped that for `if !release { serial residue }` --
the observability defect is resolved (MERGED, not reopened). F-SB2-5
is the residual contract violation left beside it: `release_msi_route`
already returned `false` on owner-mismatch before F-IO-2
(`2227df6cf`), and F-IO-2 *extended* `false` to unprogram/IEC-failure
with a possibly-cached authored IRTE (`9e561b689b`) -- so the still-
unconditional `msi_vector_free` beside the residue log now sits on a
materially wider hazard the F-SD-6 heal never claimed to address (it
logged the miss, it did not fail closed). What remains OPEN is the
fail-closed vector contract.

**Distinct from F-SB2-4** (the two ABI callers), **F-IO-2** (the
callee-side verdict contract itself), and class2-r2/r3 (the drain's
gated free + comparator). This lane makes no
"all callers safe" claim: the audit covered the sole MSI-bind door's
unwind arms; other `release_msi_route`/`msi_vector_free` call pairs are
cross-seam follow-ups (see `docs/tracku/CORR_W25_SYSCALL_BOUNDARY.md`
cross-seam note: `cap/space.rs:5491` free on `msi_bind_route` Err vs
`iommu/mod.rs:1289..1296` band-only free after `intel_vtd.rs:1542..1546`
writes the authored IRTE + fence before `iec_invalidate_irte ?` -- dedupe
vs F-IO-*/F-IOMMU-* pending).

## Per-arm reachability

| arm | Err producer | reachable on host? | verdict |
|-----|--------------|--------------------|---------|
| :5554 `msi_insert` | late duplicate/full in `BOUND_INTERRUPTS` publish | NOT demonstrated -- the sole kernel door (`SYS_INTERRUPT_MSI_BIND`, mod.rs:8526) holds `CAP_SPACE` across the whole method (precheck -> mint -> publish); competing bind doors serialize on the same lock; the concurrent reap removes but never adds. The late-Err arm is defensive/theoretical under the current lock set -- no SMP-race claim | retained arm, defensive |
| :5580 `insert_derived_cap` | `derive_cdt_node` -> `cdt.derive(parent)` None on CDT exhaustion | YES -- no CDT-capacity preflight before the route mint; filling the CDT makes the arm fire. Host test drives `interrupt_msi_bind` against an exhausted CDT -> `MsiBindError::CapPlumbing` and observes the true-release free | real refusal candidate |
| :5599 `bind_cap` | `bindings.bind` -> `DeviceCapacityExceeded` at `MAX_DEVICE_BINDINGS` = 256 | YES -- no capacity preflight before the route mint; filling the binding table makes the arm fire (exact-duplicate is unreachable for a freshly stamped handler). Host test fills the table -> `CapPlumbing("MSI bind claim linkage failed")` and observes the true-release free | real refusal candidate |

The `false`-verdict leg inside any arm is NOT reachable on host without
concurrency or an IEC-failure hook (none exists -- checked
`kernel/src/iommu/intel_vtd.rs` + `mod.rs` test surface). It is covered
lexically (healed-shape needle) plus a labeled abstract-contract
proxy + source-site checks (it transcribes the arm contract on a
release-bool parameter and needles the sites -- it executes no
production/IEC path); no dynamic-IEC claim.

## Coverage matrix

| Surface | Lines read | Site |
|---------|-----------|------|
| `interrupt_msi_bind` precheck -> mint -> publish -> unwind | :5252-:5660 | 3 arms verbatim |
| `unwind_msi_route` | :5662-:5681 | registry cleanup only |
| `release_msi_route` verdict contract | iommu/mod.rs:1338-1378 | false = owner-mismatch early-return / IEC-failure post-band-free |
| `derive_cdt_node` + `insert_derived_cap` | space.rs:2504-2511, 4208-4227 | CDT-exhaustion Err reachable |
| `bindings.bind` capacity | ownership.rs:508-529 + `MAX_DEVICE_BINDINGS` :400 | `DeviceCapacityExceeded` reachable |
| `SYS_INTERRUPT_MSI_BIND` hold lifetime | syscall/mod.rs :8526 region | `CAP_SPACE` spans the door |

## Honest negatives

- The cnode/CDT/`BOUND_INTERRUPTS` cleanup legs inside arms 2 and 3
  (`cnode.remove(out_slot)`, `CDT.lock().revoke(installed.cdt_node)`,
  `Self::unwind_msi_route(vector, claim_key)`) are correct and stay
  untouched -- the defect is confined to the vector-free verdict.
- The registry-publish `msi_insert` closure's pre-pass dedupe
  (:5443..5478) is fine; only the *unwind* shape is defective.
- The heal recipe does NOT touch `unwind_msi_route`, `release_msi_route`,
  `IrteBand`, or any IOMMU surface -- the verdict contract is already
  right; the callers discard it.

## Expected-red classes

- `defect_capunwind` -- lexical, armed red: asserts each arm's
  comment-stripped scope carries `msi_vector_free` inside the release
  `else` branch (the healed shape). Flips green via real literals when
  the corrective lands; no `#[ignore]`, no assert relaxation.
- Host true-release refusal tests are green controls (they prove the
  arm is *reached* and that `true` frees); the false-verdict retention
  stays pinned by the lexical defect + labeled abstract-contract
  proxy only.

## Gates

- `cd /home/ubuntu && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_w25_audit_cap_unwind`
  (cwd outside the repo -- the workspace `.cargo/config` builds std and
  trips E0152; `RUST_MIN_STACK` is required, the harness default aborts
  on overflow).
- `bash tools/check-abi-freeze.sh` PASS.
- `cargo check` default + `--features virtio` + `--features
  iommu-program` rc0.
- `rustfmt --edition 2021 --check` own pin rc0; whole modified files
  compared against the frozen base before attribution.
- CI: the 18/18 red systemic pattern recurs on every push with job
  logs returning `BlobNotFound` -- causality remains UNVERIFIED; these
  checks are not treated as green.
