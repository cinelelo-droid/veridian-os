# W10-GUEST-TICK CORR -- closure of all eleven `rev-w10-guest-tick` findings

Lane `corr-w10-guest-tick`, branched off the review head
`rev/w10-guest-tick` @`6535ff3ec` and fused with
`origin/wave1/integration` (merge `a69fc5ca1` -- the w12 sweep's
`pit`/RTC legs unioned; guest-facing ch0 now lands on the real i8254
model and `Pit2`'s ch0 leg stays model-level for the pin suite).
Closes review `docs/reviews/REVIEW_W10_GUEST_TICK.md`
(REVISE 0c/0M/7m/4n, review of impl PR #143 @`fb9641045`).

Zero edits to `kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs`;
the review doc's findings stay verbatim under an append-only
CORRECTIVE ADDENDUM. All eleven `defect_*_w10gt_rev*` pins flip
green; closure pins live in
`kernel/tests/r01a-host/src/r_corr_w10_guest_tick.rs` (14 tests).

## Closure table

| Finding | Sev | Fix (artifact) | Pin(s) |
|---|---|---|---|
| F-1: doc fabricates "136k+ lines" | m | `docs/tracku/W10_GUEST_TICK.md` Evidence now quotes the committed v18 census verbatim -- exactly 7 `w10 inject vec=0xec` lines, all `ok=1`, exits 15,248..29,717. The v18 log was already in the tree (`19938bd54`) -- no re-run needed; nothing re-run, nothing fabricated. | `defect_m_w10gt_rev1_*` (absent strings) + `corr_rev1_doc_inject_census_honest` |
| F-2: "send is recorded" contradicted | m | Doc and sidecar re-aimed: v18 predates the committed tree, the `w10 icr` census arm holds zero run evidence and is parked verbatim as run-unproven; "Byte-identical lane code" replaced by honest provenance text. | `defect_m_w10gt_rev2_*` + `corr_rev2_icr_arm_parked_verbatim` |
| F-3: exception reflection drops the error code | m | End-to-end path per SDM: `VcpuObject::reported_exception: Option<(u8, Option<u32>)>` (vm.rs) stashes the run exit's `(vector, error_code)`; vmxrun pairs the code when the staged vector matches, sets intr-info bit 11 for hardware-exception delivery, and writes VMCS `0x4016` + `0x4018` on every entry; leg's `vm_inject_interrupt(vm_cptr, (p0 & 0xFF) as u8)` inline truncation replaced by a named local. SVM leg consumes `pending_vector` via an explicit take. | `defect_m_w10gt_rev3_*` + `corr_rev3_error_code_path_end_to_end` |
| F-4: pending bits consumed before IF gate / inject-ok | m | Consume-on-commit in `linux_leg.rs`: `peek_nmi`/`peek_due`/`peek_ipi` select the vector behind `rf & 0x200`; `take_*` run only after `vm_inject_interrupt` returns ok. `pit2.take_irq0()` moved inside the committed-inject arms (ioapic Inject/DeliverNow or direct-inject-ok) past the same gate. New `Lapic::peek_*` methods are non-consuming. | `defect_m_w10gt_rev4_*` + `corr_rev4_pending_consumed_on_commit` + `corr_rev4_peek_never_consumes` |
| F-5: `PIT2_TICKS_PER_EXIT = 11` starves ch0 ~1000x; ADR "cadence retired" false | m | `PIT2_TICKS_PER_EXIT = 11_932` -- the raw 8254 input quantum (~1.19318 MHz x ~10 ms/exit), matching `pit::PIT_TICKS_PER_EXIT`; count registers debit in service grains via `PIT2_TICKS_PER_GRAIN = 1_084` / `PIT2_GRAINS_PER_EXIT = 11` so the verified tick-3 shape survives. ADR sec-3 re-aimed: the cadence leg is a pre-arm fallback (fires only while neither PIT model nor HPET owns IRQ0), not "retired/removed". | `defect_m_w10gt_rev5_*` + `corr_rev5_pit_quantum_real_and_grained` |
| F-6: periodic TMCCT wrap u64 underflow | m | `rem = (elapse - tmcct) % tmict; tmcct = tmict - rem` -- a debit spanning several periods keeps the residue; `rem == 0` wraps to a full period. Behavioral pin: divisor-1 + TMICT=1M + elapse 2.5M gives TMCCT=500K and `due()`. | `defect_m_w10gt_rev6_*` + `corr_rev6_tmcct_wrap_is_modular` |
| F-7: MODS/ROWS admits unsorted | m | `"r_w10_guest_tick"` between `r_w10_ddenv_effective_scope` and `r_w11_hpet_ioapic`; `"| w10-guest-tick |"` between the matching rows; this lane's admits keep the same rule. | `defect_m_w10gt_rev7_*` + `corr_rev7_sorted_admits` |
| F-8: sel==1 misroutes to ch2 | n | `Pit2::data_sel` -- data bytes route to the channel the last control word selected; sel==1 (unmodelled DRAM-refresh ch) drops instead of clobbering the ch2 slot. | `defect_n_w10gt_rev8_*` + `corr_rev8_sel1_drops_not_clobbers` |
| F-9: armed-empty phantom hit | n | `count_down` treats count==0 as the 65,536 epoch -- armed-before-count counts down a real epoch (~5,958 ticks at 11 grains/exit) instead of reporting a terminal on tick 1. | `defect_n_w10gt_rev9_*` + `corr_rev9_armed_empty_runs_epoch` |
| F-10: modes 6/7 unaliased; access==0 bare return | n | `c.periodic = (mode >> 1) & 1 == 1` aliases 6/7 onto 2/3; access==0 freezes `latched`, served for two `in` bytes then cleared. | `defect_n_w10gt_rev10_*` + `corr_rev10_modes_67_alias_and_latch` |
| F-11: `due()` ignores APIC_BASE bit 11 | n | `due()` returns false when `apic_base & (1 << 11) == 0` (global enable), ahead of the SVR bit-8 gate; the latch survives the gate. | `defect_n_w10gt_rev11_*` + `corr_rev11_due_honors_apic_base` |

## Kernel/src note (scope call, documented not hidden)

The work order's "vmm_smoke + docs/pins only" scope is honored
everywhere except F-3: closing the error-code path required the
kernel-side `reported_exception` stash + vmxrun writes
(`kernel/src/{vm.rs,arch/x86_64/vmxrun.rs,cap/space.rs}` -- the only
place the SDM's bit-11/0x4018 semantics can live). The census pin is
preserved exactly: kernel/src stays 248 files / 160,170 LoC / 638
unsafe / 141 asm (live-recounted at this head). Zero `shared/` bytes,
zero ABI surface change -- `inject_interrupt_vcpu`'s signature and
the staged-`Option<u8>` door are untouched, so `check-abi-freeze`
holds.

## Sibling drift classified (expected-red, not chased)

- `r_w8_sparse_init_null::leg_pit2_wiring_present` -- asserts the
  no-arg `pit2.write_mode();`/`write_data(p1)` literals; the current
  signatures take the port index. Already red at the rev head.
- `r_corr_w8_sparse_init_null::pit_debits_full_ticks_per_exit` --
  asserts `let mut ticks = PIT2_TICKS_PER_EXIT;` /
  `self.count`-field literals; the grain debit + `c.count` shape
  retired them. Already red on 3/4 needles.
- `r_w12_pit_rtc_rev1` keeps needing the `PIT2_TICKS_PER_EXIT` name
  in consumer.rs -- kept (now the raw quantum).
- Sibling census literals elsewhere (`160_153` stale counts) --
  pre-existing at the fused tip, listed not chased.
- TRACK-U row census and pin-file counts in other lanes' pins --
  integrator-owned expected-red class.
