# CORR-W24 AP-BRINGUP-BOUND -- corrective leg

Lane `corr-w24-ap-bringup-bound` (corr/w24-ap-bringup-bound off
origin/wave1/integration @50bc5a094, the tip carrying the
review's merge) closing all four findings of the hostile review
`rev-w24-ap-bringup-bound`
(`docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md`, verdict REVISE --
0c/0M/2m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes.
F-W24AP-REV-1 and F-W24AP-REV-2 are machinery fixes in the
lane's declared test domain (`vmm_smoke/src/linux_leg/
smp_entry.rs`, the `w24_ept_diag` arm); F-W24AP-REV-3 corrects
the impl TRACK-U row's pin cell; F-W24AP-REV-4 corrects the impl
sidecar's companion-run recipe. Zero `kernel/src`/`shared`/
`init`/`tools` bytes.

No corrective carrier re-run is owed: `w24_ept_diag` is
bound-side machinery that fired zero times on both committed
carriers (the review itself verified this -- nothing mislabeled
ever shipped in evidence), so the committed carrier
(`kernel/logs/w24-ap-bringup-bound/carrier-release.
host-smp1-m768.log`) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w24_ap_bringup_bound.rs` -- the corrected match is
re-read against the door's real enum, the widened band is
re-parsed off the source line and probed with the kernel-VA
classes the committed carrier itself records, the impl pin's
test count is re-counted live, and the sidecar's companion
window is re-read for the named toggle.

## Finding -> fix map

**F-W24AP-REV-1 (m) -- the access-class decode names the door's
real enum.** `w24_ept_diag` decoded `match p1 >> 60` as
`1 => "read", 2 => "exec", 3 => "cond", _ => "?"` while the
door encodes `p1 = gva | ((access as u64) << 60)` over
`MemAccess { Read=0, Write=1, Exec=2, ReadWrite=3 }`
(kernel/src/vm.rs) -- Write printed "read", Read printed "?",
and "cond" named a class neither backend emits. The decode is
now `0 => "read", 1 => "write", 2 => "exec", 3 => "read-write",
_ => "?"`: every live class carries its real label, and the `_`
arm stays honest for the one case the encoding cannot disambiguate
-- a kernel-VA gva ORs its own bits 60-63 into the field, so a
nibble above 3 is a corrupted class, not a real one. The decode
cannot un-corrupt that field (the fold happens at the door's own
encoder, kernel/src -- out of this lane's scope), so it refuses
to lie about it. Re-derived live in
`corr_rev1_acc_decodes_real_classes` (the MemAccess
discriminants and the `<< 60` encoding re-read off vm.rs, each
match arm asserted to name its real class, `1 => "read"` /
`3 => "cond"` / any `"cond"` asserted absent).

**F-W24AP-REV-2 (m) -- the kptr scan band covers the kernel-VA
classes the comment names.** The band
`(0xffff_ff80_0000_0000..0xffff_ffff_0000_0000).contains(&v)`
was a VA hole: kernel text (the `trampoline_header->start`
pointer the scan exists to find, observed landing
~0xffffffff81xxxxxx) sits above the exclusive upper bound and
physmap (0xffff8880..) sits below the lower. The predicate is
now `(0xffff_8800_0000_0000..=0xffff_ffff_ffff_ffff).
contains(&v)` -- the whole kernel-VA top half from the physmap
base, covering physmap, vmalloc/vmemmap, and kernel text alike.
Re-derived live in `corr_rev2_kptr_band_covers_kernel_vas` (the
band's bounds re-parsed off the source line exactly as the
defect pin parses them, then probed against the kernel-VA
classes the committed carrier itself records -- the exit-11
rip 0xffffffff812a058b and the exit-21 GS_BASE
0xffff88808bc8c000; the dead band asserted absent verbatim).

**F-W24AP-REV-3 (n) -- the TRACK-U row records the real
count.** The `| w24-ap-bringup-bound |` row's pin cell read
"5 tests" against the committed pin file's six `#[test]` fns
(the sidecar already said 6/6). The cell now reads "6 tests",
re-counted live in `corr_rev3_tracku_row_recounted`.

**F-W24AP-REV-4 (n) -- the companion-run recipe names the
toggle.** The impl sidecar's COMPANION RUN section recorded
"Same command, run-root /tmp/w24-run2" -- but no runtime knob
exists, so the recorded commands produce `perms_rwx` twice. The
section now names the mechanism: run 2 ran with the three
authored-page map sites (ZPAGE, GDT, ACPI in `linux_leg.rs`)
reverted from `perms_rwx` back to `perms_rw` as an uncommitted
source toggle, restored after the run. Re-derived live in
`corr_rev4_companion_recipe_names_toggle` (the section window
re-read for the named mechanism, and the toggle's object
re-derived off linux_leg.rs -- the three sites carry `perms_rwx`
at HEAD, so "reverted to perms_rw" names a reconstructible edit).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_ap_bringup_bound.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The defect pins assert the corrected states and flip green by
  real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`tools` production bytes;
  the only code touch is `vmm_smoke/src/linux_leg/smp_entry.rs`
  -- the declared test domain, and the review put the diag-arm
  fix in scope ("fix the decode (vmm_smoke-side)").
- w24-cpuhp-online owns the cpuhp handshake bound -- this lane
  closes the review findings only and does not drive the AP
  online.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the four `defect_*_w24ap_rev*` pins flip green on the
  committed tree; paired base-vs-head FAILED-name diff recorded
  verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the authored
  pin file and smp_entry.rs hunks; lib.rs is NOT
  rustfmt-normalized (the crate tree is not rustfmt-clean at
  tip; authored hunks follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The four defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- `r_rev_w24_ap_bringup_bound::impl_scope_zero_production_bytes`
  -- the frozen review pin asserts the lane's merge-base..HEAD
  delta carries zero vmm_smoke bytes; it trips on this lane's
  mandated F-1/F-2 fix (`vmm_smoke/src/linux_leg/smp_entry.rs`).
  The review itself put the diag-arm fix in scope; classified,
  not chased.
- Head-relative self-purity pins on prior lanes reading this
  lane's vmm_smoke/docs edits as a production touch of their own
  frozen scope (`r_rev_w16_nohz_broadcast::
  zero_production_bytes`, `r_rev_w16_unsafe_docs::bookkeeping`,
  `r_rev_w20_pdptr_shadow`, `r_rev_w21_blk_write`,
  `r_rev_w21_console_open`, `r_rev_w22_blk_persist`
  ::zero_unowned_production_bytes) -- the same class the impl
  and sibling corr lanes recorded; integrator-owned, green again
  at the next fuse.
- Sibling census-literal drift from the +1 TRACK-U END row, the
  +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
