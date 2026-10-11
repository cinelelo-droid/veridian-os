# CORR-W25-MM -- corrective leg

Lane `corr-w25-mm` (branch `corr/w25-mm`), forked at
`wave1-integration` tip `6182be939` (the w25-audit-mm merge, PR
#882), healing the five OPEN findings minted by `w25-audit-mm`
on `kernel/src/mm/`. PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-MM-1 | m | CLOSED -- `PhysFrame::from_number` (`kernel/src/mm/frame.rs`) computes the start via `n.checked_mul(PAGE_SIZE)` gated on the 52-bit physical space (`Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v`) and panics on refusal; a frame number that cannot name a page can no longer wrap the multiply and re-enter through `PhysAddr::new`'s 52-bit mask as a plausible LOW physical address. |
| F-MM-2 | m | CLOSED -- `VirtAddr::to_phys` and `PhysAddr::to_virt` (`kernel/src/mm/address.rs`) reuse the file's own `checked_to_phys`/`checked_to_virt` and `panic!` honestly on refusal: a VA below the direct-map base underflows the subtract checked, and a phys overflowing the add past u64::MAX is refused before it can wrap into a non-canonical address. The documented "Panics" contract is now real on both doors. |
| F-MM-3 | m | CLOSED -- `send_tlb_shootdown_ipi_apic` and `send_tlb_shootdown_ipi` (the non-topology arm, `kernel/src/mm/tlb.rs`) return `Result<(), TlbShootdownError>`: the bounded `icr_wait_idle` timeout propagates `Err(TlbShootdownError::UnsupportedCpu)` -- the same send-failure variant the logical-topology arm reports -- and the `TLB_INDEX_TO_APIC` call site mirrors the topology arm's fault path (`ShootdownState::Faulted` + `r01d_trace("TLB_FAULT")` + `return Err`), so a dropped send can no longer proceed to `WaitingForAcks` and quarantine a healthy un-IPI'd target. |
| F-MM-4 | n | CLOSED -- `unquarantine_tlb_cpu` (`kernel/src/mm/tlb.rs`) clears `QUARANTINED_TLB_CPUS` only under a still-ONLINE re-check after the local flush, and re-arms the quarantine record + returns `false` when a `mark_tlb_cpu_offline` is observed inside the ONLINE-set..flush window -- the file's own consult->RMW->recheck->undo idiom (as at `register_online_cpu_index`), so the terminal-for-boot eviction contract stands. |
| F-MM-5 | n | CLOSED -- `PhysAddr::align_up`/`align_up_to` and `VirtAddr::align_up` (`kernel/src/mm/address.rs`) add the round-up bias via `self.0.checked_add(PAGE_SIZE - 1)` / `self.0.checked_add(align - 1)` and `panic!` honestly on refusal -- no align-up can wrap to 0 (or a low page) at the top of the address space; the R-INIT-REV-1-1 checked-arithmetic convention now covers the address primitives. |

## Discipline kept

- Minimal production heals on `kernel/src/mm/frame.rs`,
  `kernel/src/mm/address.rs` and `kernel/src/mm/tlb.rs` (+68 lines
  net); no speculative refactors; every heal is the shape the
  armed defect pin names (verified: all five `defect_mm*` flip
  GREEN via real literals).
- Frozen surfaces verbatim: the `defect_mm*` fn bodies in
  `r_audit_mm.rs`, every other corr/rev/audit pin file, and all
  prior finding texts are byte-untouched. Sanctioned
  `Re-aim (corr-w25-mm)` edits inside the paired audit pin only:
  `defective_sites_verbatim_at_pin` (healed-site literals),
  `lexical_spine_recount` and `census_re_derived_at_pin_point`
  (live counts).
- Ledger: the five `| F-MM-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-mm | MERGED |`
  (assignee + status cells only).
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-mm)` in `docs/tracku/AUDIT_MM.md`.
- Residual disclosed: ambient live-census cells asserting stale
  `dir_loc(kernel/src)` / `dir_loc(kernel/src/mm)` counts in
  sibling pins read stale under the heal (+68 kernel/src / +68 mm
  lines) -- per lane convention those ambient cells are re-aimed
  by the integrator at merge, not by this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<t> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_mm` --
  own pin GREEN.
- `cargo test --lib r_audit_mm` -- defect_mm1..5 GREEN; all
  non-defect pins green after the sanctioned re-aims.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean.
- Marker scan + US-ASCII on every authored surface.
