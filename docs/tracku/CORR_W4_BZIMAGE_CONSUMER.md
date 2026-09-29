# CORR lane: bzImage-consumer corrective (rev-w4-bzimage-consumer)

Lane `corr/w4-bzimage-consumer`, base `rev/w4-bzimage-consumer` merged
on top of `wave1/integration`, PR into `wave1/integration`. Closes all
six findings of `docs/reviews/REVIEW_W4_BZIMAGE_CONSUMER.md`
(**REVISE — 0c/0M/1m/5n**) — five production fixes + one doc
re-derivation; kernel-internal only, zero wire drift.

## What landed

- **F-W4BZ-REV-1 (m)** — the u16 revoke-worklist bound was a comment
  claim (`MAX_CDT_NODES = 6144` must stay ≤ 65,536 or `revoke()`'s
  `u16` worklists silently alias node ids into wrong-subtree revokes).
  Fixed at `kernel/src/cap/cdt.rs`: the bound is now enforced —
  `const _: () = assert!(MAX_CDT_NODES <= 65536);` fails the build on
  a raise past 65,536 instead of shipping the alias.
- **F-W4BZ-REV-2 (n)** — `parse_info_page` trusted the member
  payload's grant list against `page_count` without bounding the
  staged cursor, and init's `PayloadSkip::BzSetupSects` arm computed
  `(sects+1)*512` on the raw byte — a zero `setup_sects` skipped 512
  bytes too few (boot.rst note (1): 0 means 4, which `BzImage::parse`
  already normalizes). Fixed at `vmm_smoke/src/boot/consumer.rs`: the
  grant band sums through `checked_add` and refuses `grant_end > 4096`
  as well as `grant_count == 0`, and the member loop refuses
  `skip > byte_len`; fixed at `init/src/loader.rs`: the arm applies
  the same `(if sects == 0 { 4 } else { sects } + 1) * 512`
  normalization.
- **F-W4BZ-REV-3 (n)** — the lane doc misdescribed authored state:
  `GDTR 0x9000/0x1F` and `IDTR 0/0xFFFF` where the code authors
  `0x9000/0x27` (5-entry GDT — 0x1F would leave the TSS descriptor
  unreachable) and `0/0`. Re-derived to code in
  `docs/tracku/W4_BZIMAGE_CONSUMER.md`.
- **F-W4BZ-REV-4 (n)** — the vmxrun CR-access arm discarded
  `emulate_cr0_write`'s `Result`, unwrapped the guest CR3 vmread to 0,
  and dropped the PDPTR vmwrite chain's `Result`. Fixed at
  `kernel/src/arch/x86_64/vmxrun.rs`: every step propagates through
  `vmx_err_to_vmm`/`VmmError::ProbeFailed` — emulate `.map_err(..)?`,
  CR3 read `?`, the PD-walk `read_gq` closure is `Result`-typed
  (translate_gpa/phys_to_virt failures propagate), and the PDPTR
  writeback chain `.map_err(..)?`.
- **F-W4BZ-REV-5 (n)** — the in-memory PDPT[0] repair wrote slot 0 of
  the guest's CR3 page unconditionally — correct as PDPT[0] under the
  confirmed PAE composition (the L0 does not carry ia32e), a PML4[0]
  clobber if a carrier ever carries IA32e. Fixed: `vmx.rs` exports
  `VMCS_GUEST_EFER`/`EFER_LMA` `pub(crate)` and the write is gated on
  the authored guest EFER's LMA bit, with the PAE-only precondition
  recorded at the site.
- **F-W4BZ-REV-6 (n)** — `plan_layout` priced the staged member spans
  on top of `ram_size` (double-counting — the spans already live
  inside the committed RAM span) and never bound the header's declared
  load address — `code32_start`/`xloadflags` unread. Fixed: the band
  pays `ram_size` alone, and `code32_start() != KERNEL_GPA ||
  xloadflags() & XLF_KERNEL_64 == 0` refuses rather than staging a
  header the flat-32 entry plan does not cover.

## Verification

The six expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w4_bzimage_consumer.rs`
(`defect_m_w4bz_rev1_u16_worklist_bound_unenforced`,
`defect_n_w4bz_rev2_info_bounds_incomplete`,
`defect_n_w4bz_rev3_doc_state_drift`,
`defect_n_w4bz_rev4_emulate_errors_discarded`,
`defect_n_w4bz_rev5_pdpt_repair_unconditional`,
`defect_n_w4bz_rev6_plan_over_counts`) go green on this head — the
fixes match the shapes the review pinned. Own-lane cells re-aimed in
place where the corr lane owns the delta: `rows, 472`→498 and
`rows, 473`→498 TRACK-U census cells, the impl pin's kernel/src
recount (153_582→154_341) and `init/src/loader.rs` expected_count
(4_721→4_725), the rev pin's stale needles
(`let_=vmx::emulate_cr0_write(value);` → the propagating shape,
`(u64::from(data[0x1F1])+1)*512` → the normalized shape), and R0_14
`cap/`/`arch/`/`**total**` re-derived at the merged head's live
recount (15,343 / 17,633 / 154,341 — the lane's kernel/src union plus
the corr legs). Other lanes' census literals drift integrator-owned
expected-red — classified in the sidecar, not chased.

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w4_bzimage_consumer.rs` (9 tests):
`f1_cdt_u16_bound_const_assert`,
`f2_info_page_bounds_and_setup_sects_normalized`,
`f3_lane_doc_register_values`, `f4_cr_access_arm_propagates`,
`f5_pdpt_repair_pae_gated`, `f6_plan_layout_budget_bound`,
`defect_pins_flip_green`, `review_addendum_records_closure`,
`evidence_and_bookkeeping` (END ledger row + impl/rev Evidence cells
amended, MODS/ROWS/END lib.rs admissions, kernel_loc provenance arm
`154_341`, R0_14 live recounts, TRACK-U census 498).

## Evidence shape

**host-model** only — the corr legs are bound-checks, error
propagation, and doc re-derivation; no new runtime path needs carrier
evidence (the review's own K-leg re-run stands as the carrier
baseline; the L2 still parks at the settled nested-KVM bound). Gates:
host r01a suite (defect pins flipped green; own-lane census cells
re-aimed in place; other lanes' census drift is integrator-owned
expected-red), `bash tools/check-abi-freeze.sh` PASS (kernel-internal
only — no wire or surface movement; no amendment marker needed),
`cargo check -p veridian-kernel --target x86_64-unknown-none` clean.
Verbatim tails in
`kernel/logs/solo-integration/corr-w4-bzimage-consumer.cmd.txt`.
