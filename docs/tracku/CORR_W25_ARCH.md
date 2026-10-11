# CORR-W25-ARCH -- corrective leg

Lane `corr-w25-arch` (branch `corr/w25-arch`), forked at
`wave1-integration` tip `b3ecdc7b8` (the w25-audit-arch merge, PR
#875), healing the five OPEN findings minted by `w25-audit-arch`
on `kernel/src/arch/`. PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-ARCH-1 | m | CLOSED -- `vpid_alloc` (`kernel/src/arch/x86_64/vmx.rs`) returns `Option<u16>` and REFUSES once the bump reaches past the 16-bit tag space: `next >= 0xffff` -> `None`, so `0xffff` is issued exactly once and every later allocation refuses (the counter keeps climbing). `Vmcs::new` maps the refusal to the new typed `VmxError::VpidTagSpaceExhausted` -- a retired VMCS's VPID can never alias a live VMCS's, which is what the allocator's no-INVVPID contract requires. |
| F-ARCH-2 | m | CLOSED -- the halt-swallow arm in `vcpu_run` (`kernel/src/arch/x86_64/vmxrun.rs`) propagates the `vmwrite_field(0x4824, ...)` refusal typed via `vmx_err_to_vmm` -- the same `.map_err(...)?` convention every sibling vmwrite in the file uses -- and the local `intst` shadow clears only after the write lands, so the deliverability gate below can never compute on a shadow diverged from the VMCS. |
| F-ARCH-3 | m | CLOSED -- `calibrate_lapic_timer` (`kernel/src/arch/x86_64/smp.rs`) bounds the PIT channel-2 OUT poll at `ICR_DELIVERY_SPIN_LIMIT`, the file's own `icr_wait_idle` idiom: the timeout increments `PIT_CH2_TIMEOUTS`, logs `[SMP] PIT ch2 OUT never raised ...`, and returns leaving `LAPIC_TICKS_10MS` at its 0 sentinel so `setup_local_timer` refuses observably instead of the BSP wedging silently. |
| F-ARCH-4 | n | CLOSED -- `pkru()` (`kernel/src/arch/x86_64/context.rs`) runs `let max_leaf = __cpuid(0).eax; if max_leaf < 7 { return None; }` before the leaf-7 `__cpuid_count(7, 0)` probe -- the same boundary gate `init_fpu` applies at :387-388, so a sub-leaf-7 CPU's aliased leaf-0 vendor bytes can no longer false-positive the PKU-present check. |
| F-ARCH-5 | n | CLOSED -- `FakeHpetRegs` (`kernel/src/arch/x86_64/hpet_temp_enable.rs`) counts entries the bounded traces refuse in `timer_cfgs_dropped` / `stores_dropped`; `store_trace()` and `timer_cfgs.get` consumers can now distinguish a truncated sequence from a complete one. No `let _ =` discard remains on either push site. |

## Discipline kept

- Minimal production heals on `kernel/src/arch/x86_64/vmx.rs`,
  `kernel/src/arch/x86_64/vmxrun.rs`, `kernel/src/arch/x86_64/smp.rs`,
  `kernel/src/arch/x86_64/context.rs` and
  `kernel/src/arch/x86_64/hpet_temp_enable.rs` (+64 lines net); no
  speculative refactors; every heal is the shape the armed defect pin
  names (verified: all five `defect_arch*` flip GREEN via real
  literals).
- Frozen surfaces verbatim: the `defect_arch*` fn bodies in
  `r_audit_arch.rs`, every other corr/rev/audit pin file, and all
  prior finding texts are byte-untouched. Sanctioned
  `Re-aim (corr-w25-arch)` edits inside the paired audit pin only:
  `defective_sites_verbatim_at_pin` (healed-site literals),
  `lexical_spine_recount` and `census_re_derived_at_pin_point`
  (live counts).
- Ledger: the five `| F-ARCH-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-arch | MERGED |`
  (assignee + status cells only).
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-arch)` in `docs/tracku/AUDIT_ARCH.md`.
- Residual disclosed: ambient live-census cells asserting stale
  `dir_loc(kernel/src)` / `dir_loc(kernel/src/arch)` counts in
  sibling pins read stale under the heal (+64 kernel/src / +64 arch
  lines) -- per lane convention those ambient cells are re-aimed by
  the integrator at merge, not by this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_arch` -- own pin GREEN.
- `cargo test --lib r_audit_arch` -- defect_arch1..5 GREEN; all
  non-defect pins green after the sanctioned re-aims.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean.
- Marker scan + US-ASCII on every authored surface.
