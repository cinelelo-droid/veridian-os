# CORR-W25-UNTYPED-REV -- corrective leg for rev-w25-fix-untyped-retype

Lane `corr-w25-untyped-rev`, branch `corr/w25-untyped-rev`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`143c4ad80` (which carries the review merge `143c4ad80` itself --
PR #754, `rev-w25-fix-untyped-retype`).

Review doc: `docs/tracku/reviews/w25-fix-untyped-retype-rev.md`
(verdict REVISE -- 0C/0M/0m/2n/2nn). This lane heals F-UR-REV-1,
F-UR-REV-2, and F-UR-REV-4; F-UR-REV-3 is an integrator-side heal
(the audit pin's F-UR-1/F-UR-2 defect anchors re-aim post-merge) and
is untouched here -- `defect_nn_w25urx_rev3_audit_anchor_stale`
stays red-expected on this lane, by design, and is NOT re-aimed.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_untyped_rev.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-untyped-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-untyped-rev/`.

## F-UR-REV-1 (n) -- KERNEL_OWNED_MMIO misses kernel-programmed
## dynamic MMIO

The slot-20 foreign-untyped overlap scan refused only the two static
bases in `KERNEL_OWNED_MMIO` (IOAPIC 0xFEC00000 / LAPIC 0xFEE00000)
while the kernel also programs MMIO windows at firmware-reported
dynamic bases: every VT-d DMAR DRHD unit's `register_base` page
(`iommu/intel_vtd.rs::VtdRegs::map`), the HPET `physical_address`
window (`acpi/hpet.rs`), and each MCFG ECAM span
(`pci/ecam.rs::map_ecam_page`). A non-Usable descriptor starting on
one of those registers still minted a slot-20 retypeable untyped over
live kernel registers -- the F-UR-6 mechanism, conditional.

Heal: a second, dynamic half of the guard set.
`KERNEL_PROGRAMMED_MMIO` is a bounded (32-entry), dedup'd registry
populated once by `cap::space::register_kernel_mmio_from_acpi(&tables)`
inside `run_phase11a_probe` -- the same parsed ACPI tables
`boot_resource_hints` feeds the phys-deny / inventory join, so the
guard and the deny-list read one source of truth. Each DMAR DRHD
`register_base` page (4 KiB, the alignment `VtdRegs::map` requires),
the HPET `mapping_page_start .. mapping_page_end_exclusive` window,
and every MCFG ECAM span (`base_address` rounded to pages over
`1 MiB * bus count` -- the same extent phys_deny pushes) joins the
registry. The slot-20 scan now refuses a candidate overlapping the
const set OR the dynamic set (`kernel_programmed_mmio_overlaps`),
before `UntypedMemory::new_foreign` mints. Feature honesty: the
populator is `acpi`-gated like its only caller, and the DMAR leg is
gated `any(feature = "iommu", feature = "r02b-i1-logical-topology")`
-- exactly the builds where the kernel programs DRHD registers; a
build without those features has nothing to register. Registry bound
32 provably covers the sources (8 DRHD + 8 MCFG + 1 HPET window), so
a dropped push cannot under-guard. Verified by
`corr_rev1_dynamic_mmio_guard` + `corr_rev1_probe_registration`
and the green flip of
`defect_n_w25urx_rev1_kernel_mmio_set_incomplete`.

## F-UR-REV-2 (n) -- frames table unquota'd for Frame/IoMem

The F-UR-2 quota bound only the four 256-entry object tables;
Frame/IoMem retypes minted into the shared 12,288-entry `frames`
registry under the `_ => 0` / `_ => usize::MAX` wildcards, so the
registry-exhaustion class persisted for the phys-bearing types.

Heal: the carved bytes were never the scarce resource -- the
registry slot is. `live_children` gains a
`CapType::Frame | CapType::IoMem` arm counting `self.frames`
slots by generation-exact `ParentRef`, and `registry_quota` gains
`MAX_REGISTRY_FRAMES / 4` for the same types -- the identical
mechanism and the identical pre-watermark ordering as the
256-entry tables (the refusal `untyped registry-object quota
exhausted` still precedes the carve). One arm covers both types
because both mint into the single shared frames table -- a mixed
parent cannot split its footprint across two budgets. The byte
bound still applies on top. Verified by `corr_rev2_frames_quota`
and the green flip of
`defect_n_w25urx_rev2_frames_table_unquota`.

## F-UR-REV-4 (nn) -- up-to-1-GiB scrub under the single
## CAP_SPACE lock, bound unaccounted

The F-UR-1 scrub-at-carve memsets the carved Frame extent -- up to
1 GiB at `object_size_bits == 30` -- inside `retype_into_slot`,
which runs under the single `CAP_SPACE` lock, so one maximally-sized
retype stalled every capability-space operation for the memset and
no surface accounted for the bound.

Heal: the memset chunks into `FRAME_SCRUB_CHUNK_BYTES` (2 MiB --
one huge page) `write_bytes` bursts inside `retype_into_slot`, so
no single write runs unbounded, and the bound is disclosed where
the finding demanded it: the fix doc's F-UR-1 section now carries
an "Under-lock bound (F-UR-REV-4 / corr-w25-untyped-rev)"
paragraph naming the CAP_SPACE lock hold, the 1 GiB worst-case
extent, and the honest residual -- the whole scrub still completes
under the same hold before the mint, because splitting the
carve/mint critical section would re-open the untyped to
concurrent revoke/retype between halves (an ordering change this
lane does not take; the bound is accounted, not eliminated).
Verified by `corr_rev4_scrub_bounded_disclosed` and the green
flip of `defect_nn_w25urx_rev4_scrub_under_global_lock`.

## Re-aimed (tagged)

Per the F-CFX-REV-2 convention, stale binds this lane's own
heals legitimately moved are re-anchored in place, each tagged
`Re-aim (corr-w25-untyped-rev)`:

- `r_fix_w25_untyped_retype.rs` -- `fix_ur1_frame_carve_scrubbed_at_retype`
  bound the unbounded memset literal the F-UR-REV-4 heal chunked;
  both sites now bind `write_bytes(frame_ptr.add(offset), 0, chunk)`.
- `r_rev_w25_fix_untyped_retype.rs` -- census/shape cells only
  (zero defect-assert edits): `rev_fur1_scrub_arm_shape`'s scrub
  needle re-anchored to the chunked literal; the TRACK-U row /
  `pub mod` decl / cap-scope / kernel-src total-LoC cells
  re-derived to live (1,170 / 1,383 / 19,494 / 168,036). The
  three healed findings' `defect_*` pins flip green by the
  production heals alone, and
  `defect_nn_w25urx_rev3_audit_anchor_stale` stays red-expected
  until the integrator re-aims the audit pin's F-UR-1/F-UR-2
  anchors post-merge.

## Not re-aimed

- `r_audit_untyped_retype.rs` -- untouched; no
  `Re-aim (corr-w25-untyped-rev...)` tag anywhere (the audit-pin
  anchor re-aim is the integrator's F-UR-REV-3 heal, not this
  lane's).
- `docs/tracku/AUDIT_FINDINGS.md` -- untouched; ledger rows are
  the integrator's to flip.
- `r_rev_w25_fix_untyped_retype.rs` defect asserts -- verbatim;
  only the census/scrub-shape cells above carry the tag.

## Surfaces

Production: `kernel/src/cap/space.rs` (dynamic guard set +
registration + slot-20 scan consult + quota arms + scrub chunking +
consts/comments), `kernel/src/main.rs` (one registration call inside
`run_phase11a_probe`).

Records: `docs/tracku/FIX_W25_UNTYPED_RETYPE.md` (disclosure
paragraph), `docs/tracku/reviews/w25-fix-untyped-retype-rev.md`
(append-only `## Corrective addendum (corr-w25-untyped-rev)`),
`docs/tracku/CORR_W25_UNTYPED_REV.md` (this doc),
`kernel/tests/r01a-host/src/r_corr_w25_untyped_rev.rs` (pin),
`kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs`
(tagged census/scrub re-aims), `kernel/tests/r01a-host/src/
r_fix_w25_untyped_retype.rs` (tagged scrub re-aim),
`kernel/tests/r01a-host/src/lib.rs` (sorted MODS + sorted ROWS +
END decl + comment), `TRACK-U-NATIVE-USERLAND.md` (+1 END row),
`.gitignore` (evidence + sidecar negations),
`kernel/logs/solo-integration/corr-w25-untyped-rev.cmd.txt`,
`kernel/logs/corr-w25-untyped-rev/` (gate receipts).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own module green,
the three healed `defect_*` pins flipped green,
`defect_nn_w25urx_rev3_audit_anchor_stale` red-expected
(integrator-side F-UR-REV-3); `cargo check -p veridian-kernel
--target x86_64-unknown-none` (plus `--features acpi` and
`--features iommu` spot-checks over the new gated legs);
`bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021` on the
pin; US-ASCII on authored surfaces. Verbatim tails in the sidecar.
