# W25-EPT-FIXES: the two ext-ept-proven defects, implemented in kernel/src

Base: `601faa43e` (`origin/wave1/integration` tip at branch, carries the
ext-ept-correctness merge `448ea065d`). Branch: `feat/w25-ept-fixes`.

The ext-ept-correctness formal lane (`docs/tracku/EXT_EPT_CORRECTNESS.md`,
products `docs/verification/run-ept-products.py` + `ept-products.rs`)
proved two production defects with executed witnesses and stopped at the
kernel/src boundary (its own STOP (a)). This lane implements exactly those
two defects -- the dispatch's kernel-src grant, per the ext-smp precedent:
a defect proven with a production-executed witness grants the fix.
Nothing else under `kernel/src` is touched.

## F-EPT-2 -- `translate_gpa` aperture aliasing (fixed)

`Ept::translate_gpa` (`kernel/src/arch/x86_64/vmx.rs`) derived its four
table indices before any bound check: `((gpa >> 39) & 0x1ff)` and friends
name only the low 48 bits of the guest-physical aperture, so a gpa at or
above `crate::vm::GUEST_PHYS_LIMIT` (1<<48) aliased into the low-space
walk -- the executed witness was
`translate_gpa GPA=0x1000000003000 -> Some(2147483648); translate -> None`.

Fix -- the report's own minimal correction: the same pre-index bound
`translate` carries now opens `translate_gpa`:

```rust
if gpa >= crate::vm::GUEST_PHYS_LIMIT {
    return Err(());
}
```

`Err(())` matches the function's existing refusal type; the callers
(vmxrun.rs PDPTR refresh read and the two translate sites) already treat
`Err` as unbacked. Products re-derived: the aperture edge now prints
`translate_gpa GPA=0x1000000003000 -> None; translate -> None` and the
F-EPT-2 graphs report 2/2/0 per size, 6/6/0 aggregate (was 2/2/1, 6/6/3).
The untouched sibling bounds (`map_4k`'s `GuestMemoryOutOfRange`,
`unmap_4k`, `map_range_4k`, `translate`) are unchanged.

## F-EPT-1 -- INVEPT unwired at GuestMemory teardown (fixed, bounded)

section 9.5 requires the guest-TLB flush for the retired root on the run-CPU
history mask (`flush_cpu_mask`, accumulated at every `run()` entry). The
VMX arm previously refused unconditionally -- the executed witness was
`production teardown mask=0x0 -> Err(...)` -- so `free_gmem` quarantined
every VMX guest-memory object, including never-run ones.

Fix, in three pieces:

- `invept_single_context(eptp)` (vmx.rs, beside the other instruction
  helpers): real `invept {typ}, [{descriptor}]` asm -- INVEPT type 1
  (single-context) over the 128-bit descriptor `{eptp, 0}`; `setna`
  failure maps to `VmxError::VmxInstructionFailed{instruction:"invept"}`.
- `Ept::flush_retired_invept(mask)` (inside `impl Ept`): checks every
  recorded run-CPU against `current_cpu_index()`; any remote bit makes
  the set undeliverable -- `Err` and the root stays retained fail-closed
  (no fabricated broadcast; no remote delivery machinery exists). When
  the whole recorded set is the issuing CPU, issues the instruction
  once. `mask == 0` ran nowhere: nothing was ever cached -- `Ok`.
- `GuestMemoryObject::teardown` (vm.rs): the Vmx arm now delegates to
  `ept.flush_retired_invept(mask)`; the doc names the new contract. The
  SVM arm's bound is untouched by this lane.

Products re-derived: `production teardown mask=0x0 -> Ok(())`,
`mask=0x1 -> Ok(())` (the fixture records the issued invalidation against
the root's own EPTP), `mask=0x2/0x3 -> Err("...remote run-CPU delivery is
not wired")`. The graph reports 12/24/2 (was 12/24/4): the remaining 2
violations are the honest residual bound -- recorded remote run-CPUs --
not the removed "invalidation unavailable" defect.

## Residual bounds (recorded, not fixed)

- Remote run-CPU delivery: no generic per-CPU function-call delivery
  exists in-tree (`send_ipi_to_logical` is vCPU-kick scoped; the TLB
  shootdown protocol is vspace-scoped). A flush set naming remote CPUs
  stays retained fail-closed -- a bound, never an unsafe free. Closing
  it is a delivery-machinery lane of its own.
- Real instruction execution stays host-bound: `invept` executes only on
  a CPU in VMX operation -- exactly the recorded run-CPU set -- and this
  host has no VT-x (`/dev/kvm` absent, as the ext-ept sidecar recorded).
  The software products execute the production bodies and record each
  issued invalidation; hardware execution remains not-run.
- The run path keeps its documented shape (`vmxrun.rs` "No INVEPT":
  post-launch map edits are the named section 9.5 bound, KI-6) -- unchanged and
  outside this grant.

## Scope and re-anchors

`kernel/src` bytes are limited to `vmx.rs` + `vm.rs` -- pinned by
`scope_kernel_src_limited_to_proven_sites`. Test/record domain: this pin
file, the ext-ept `bound_f_ept_*` re-anchors (tagged
`Re-aim (w25-ept-fixes)`, now `f_ept_*_fixed_*`), the products fixture's
model seam (issuing-CPU stub + issued-invalidations ledger inside
`mod fixture` -- the instruction body stays production), lib.rs x3
admits, TRACK-U END row, `.gitignore` +2 negations.

Collateral expected-red (integrator-owned): `r41_1`'s teardown asymmetry
check asserts the pre-fix twin-refusal literal in vm.rs -- stale-lexical
class; the integrator's re-aim owns it. The ext-ept lane's pinned
`BASE..LANE_HEAD` window predates this lane and stays green.

## Gates

- `cargo +nightly-2026-09-02 check -p veridian-kernel --target x86_64-unknown-none --features guest-apic-bus` -- clean (the acpi-including VMX feature set; `hypervisor-vmx` alone is a pre-existing non-building combination, `crate::acpi` gated separately).
- `python3 docs/verification/run-ept-products.py` -- post-fix counts as above; lifecycle 1728/6912/0 and exit decoder 9217/9216/0 unchanged.
- r01a-host suite, paired base-vs-head legs -- verbatim commands and classified red sets in `kernel/logs/solo-integration/w25-ept-fixes.cmd.txt`; tails under `kernel/logs/w25-ept-fixes/`.
- `bash tools/check-abi-freeze.sh` -- no host-boundary ABI change: the fix is an internal helper + a mask-driven Err->Ok within the existing teardown contract; no new syscall, no struct/ABI surface.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target x86_64-unknown-none` -- consumer build unchanged.

## Hazards for successors

- `invept_single_context` is callable only on a CPU in VMX operation;
  executing it elsewhere is `#UD`. `flush_retired_invept` enforces the
  recorded-run-CPU == issuing-CPU precondition and stays all-or-nothing
  -- do not weaken the preflight to a partial flush: a partial invalidation
  buys nothing and would free a root that can still translate remotely.
- `current_cpu_index` resolves through vmx.rs's `use` (bare name inside
  `impl Ept`) so the products fixture can substitute its single-CPU stub;
  a `crate::`-qualified call there would break the verbatim extraction.
- Remote delivery, when it lands, must issue on each recorded CPU
  (single-context per CPU), not broadcast as a shortcut -- the SDM
  all-context type 2 exists but flushes every EPTP system-wide, not the
  recorded set.
