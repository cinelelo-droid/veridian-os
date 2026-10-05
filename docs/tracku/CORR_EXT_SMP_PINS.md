# CORR-EXT-SMP-PINS -- sweep leg

Lane `corr-ext-smp-pins` (corr/ext-smp-pins off
origin/wave1/integration tip `2733b891f`) re-aiming the
18 host-suite pins left expected-red by the
`ext-smp-concurrency` merge (`0136f6ebc`, the kernel
implementation grant -- svm.rs `set_guest_efer`
EFER_SVME + sreg idx39 arm, INTR/NMI intercepts
MISC2->MISC1, STI-before-VMRUN, `svm_exit_advances_rip`;
vm.rs guest_apic Bus + guest_apic_runtime mod + the
V_IRQ sibling-preserving write + halted flag; NEW
`kernel/src/guest_apic.rs` +
`kernel/src/vm/guest_apic_runtime.rs` under feature
`guest-apic-bus`; cap/space.rs populated bitmap). The
lane delta is record surfaces only: 15 sibling pin
files get assert-literal flips (each carrying a
`Re-aim (corr-ext-smp-pins)` provenance tag), plus
this lane's own pin file, lib.rs x3 + the dup-arm
fold, the TRACK-U END
row, corr doc, sidecar, gate logs, and the .gitignore
negations. Zero kernel/src bytes -- the kernel fix is
already merged; these pins guard it.

## Classification method

Base = the merge-base (`2733b891f`, the lane's own
base) suite output; each failing pin was classified
from its panic site against the merge diff:

- **STALE-LEXICAL** -- a needle asserting a pre-change
  literal that the grant's diff rewrote. Re-aimed at
  the post-change literal so the pin goes green and
  keeps guarding the FIXED state.
- **SCOPE/census** -- an allow-list or count literal
  that predates the grant's sanctioned new paths.
  Re-aimed to the post-grant membership/count.
- **OTHER** -- would have stopped the lane and been
  reported; none materialized among the
  ext-smp-attributable reds.

Not re-aimed (verified non-ext-smp-class, stay red or
self-heal):

- The eight working-tree scope pins
  (`r_rev_w18_*`, `r_rev_w19_*`,
  `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`)
  diff `merge_base..HEAD`/`integration..HEAD` -- empty
  on a clean committed tree; they self-heal at tip.
- `r_rev_w16_intx_isr` defect pins and the
  `dispatch_arm_set_is_the_frozen_77` family -- red at
  the pre-merge base at the same ungated inject site
  (inherited defect / prior-lane residual), not stale
  literals the ext-smp diff moved.

## Re-aim table (18)

Stale-lexical (15):

| pin | stale literal -> re-aimed literal |
|---|---|
| `r29_4::nrips_precondition_precedes_guest_state` | `if result.is_ok() {` -> `if result.is_ok() && completed_guest_exit {` (vm.rs:2241) |
| `r30_6::currency_records_stay_behind_the_is_ok_gate` | same gate literal |
| `r41_1::run_gate_asymmetry` | same gate literal |
| `r29_7::every_guest_efer_writer_keeps_svme_pin` | armed set gains `.set_guest_efer(value)` -- the sreg-idx39 arm delegates to the setter which ORs EFER_SVME (svm.rs:1157,1380) |
| `r41_1::injection_staged_vs_live` | `Some(vector) => (vector as u32, 1 << 8), // V_IRQ` -> `vmcb.set_int_control(ctl \| (1 << 8))` sibling-preserving write (vm.rs:3256-59) |
| `r_class_audit3::c3a_drop_callsite_census_exact` | EXPECTED += `kernel/src/vm/guest_apic_runtime.rs:1` (drop(bus) :315); total 105 -> 106 |
| `r_corr_w17_producer_absence::corr_rev1_model_64bit_replies_verbatim` | `con::MsrWrite::Efer => efer,` -> `con::MsrWrite::Efer => {` cfg-gated block arm (linux_leg.rs:18223,18298) |
| `r_rev_w13_guest_oom::halt_semantics_from_code_and_log` | latch window 4_000 -> 4_600 (`halt_streak >= 48` at +4482) |
| `r_rev_w14_console_echo::census_shape_sites_and_ordering_rederived` | latch window 400 -> 2_600 (`w9_halt_census` at +2495; w14 stays outside at +2800) |
| `r_rev_w14_userfault_thread7::fault_site_entry_chain_rederived` | latch window 400 -> 2_600 |
| `r_w14_console_echo::halt_arm_census_ordering` | latch window 400 -> 2_600 |
| `r_vmm_audit1::f_vmm_1_8_table_mut_direct_map_deref` | MISC2 write/read/r-m-w needles -> MISC1 (svm.rs:1108-11) |
| `r_vmm_corr::f_vmm_1_8_safety_docs_and_owned_bits_rmw` | misc2->misc1 needles + `constINTR_MISC1_INTERCEPTS:u32=` (svm.rs:132,1108-11) |
| `r_vmm_rev1::minors_and_notes_needles_verified` | `(misc1&!INTR_MISC1_INTERCEPTS)\|INTR_MISC1_INTERCEPTS` |
| `r_w25_exit_freeze::enter_marker_and_snapshot_wired` | flat `}matchvcpu_run(...)` -> `}#[cfg(feature="ext-smp-concurrency")]letrun_result=ifletSome((kind,info,value))=ap_io{exit=kind;p0=info;p1=value;Ok(())}else{vcpu_run(...)}` |

Census literals (3):

| pin | stale count -> re-aimed count |
|---|---|
| `r_audit_merge37::decl_census` | 1_118 -> 1_127 (+9 decls landed post-union incl. this lane's END decl) |
| `r_audit_merge37::merge_unions_verified` | 900 -> 908 TRACK-U rows (+7 post-union +1 this lane); loader band literals `limit: 4047`/`demand 159 x3` -> `limit: 4048`/`demand 160 x4` (post-union FEATURED re-measures, same census-literal class); the `=> 5_260` arm census stays 1 via the dup-arm fold below |
| `r_audit_merge37::defect_states_verbatim` | `769 + 11` -> `773 + 11` (union 773 = audited 759 + rev-memfd 5 + rev-rlimit 5 + ext-smp-concurrency 2 + rev-w25-unshare 2; own file adds 0 `fn defect_`) |

## Healed-by-fix (2, not re-aims)

The `w25-sched` union splice committed TWO
`"init/src/loader.rs" => 5_260` match arms (lib.rs)
with divergent provenance chains -- the F-AM12-1 dup
arm class, already tracked expected-red by
`r_audit_merge12_w1::defect_am12_1_dup_loader_arm`.
The lane folded the splice onto one surviving row:
`heal (corr-ext-smp-pins)` tag at the head, the
shared chain kept verbatim, the `w25-ipv6` tail
entry grafted verbatim from the dead row; live
recount 5_260 == `wc -l init/src/loader.rs`, the row
still sits immediately before the claim_span arm.
Two pins flip green on the heal:

| pin | why |
|---|---|
| `r_audit_merge37::healed_09c0a491f_splice_verified` | its `arm census == 1` assert holds again |
| `r_audit_merge12_w1::defect_am12_1_dup_loader_arm` | F-AM12-1's documented heal (one arm, value == live recount) lands |

Six more pins flip green on the same fold: the dup
row had double-counted `Re-aim (audit-merge-21)` and
`heal (audit-merge-27)` provenance marks, and the
fold restored each singleton census --
`r_audit_merge21::lane_bookkeeping`,
`r_audit_merge22::lane_bookkeeping`,
`r_audit_merge_28::heals_and_dedup_honest`,
`r_audit_merge31::heals_and_dedup_honest`,
`r_audit_merge32::heals_and_dedup_honest`,
`r_audit_merge33::heals_and_dedup_honest`.

## Own pins

`kernel/tests/r01a-host/src/r_corr_ext_smp_pins.rs` -- 5
tests: `corr_reaimed_literals_verified` (every re-aim
target present + stale literals gone, plus the
re-derived latch-window offsets and the folded
arm's singleton/position/provenance asserts),
`corr_reaim_provenance_tags` (26 tags over the 15
files), `corr_healed_pin_census` (all 20 healed pin
names present in their files and named on this lane's
doc + sidecar), `corr_scope_declared_surfaces` (the
lane delta is record surfaces only),
`corr_bookkeeping` (TRACK-U END row, lib.rs x3, docs +
sidecar, US-ASCII, .gitignore negations).

## Gates

- Pin suite
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  paired base-vs-head FAILED diff: 26 base-reds
  flip green at head (18 swept + 2 fix-heals + 6
  fold-caused census heals); 9 newly-red, all the
  sanctioned integrator-owned frozen-scope class
  (prior lanes' `corr_scope_*`/bookkeeping pins
  cannot name a successor lane's file -- the class
  `corr-w25-unshare`'s sidecar documents):
  `r_corr_w25_dns_resolve::corr_scope_records_and_declared_surfaces_only`,
  `corr_scope_record_surfaces_only` on
  `r_corr_w25_{eventfd,fifo_pipe,fileio_persist,signalfd,splice,sysv_msq,sysv_shm}`,
  `r_rev_w16_unsafe_docs::bookkeeping`. Logs under
  `kernel/logs/corr-ext-smp-pins/`.
- `bash tools/check-abi-freeze.sh` PASS.
- US-ASCII on authored surfaces; rustfmt on the own pin
  file; zero kernel/src/shared/init/libveridian/
  vmm_smoke/tools/crates bytes.

PR base `wave1/integration`.
